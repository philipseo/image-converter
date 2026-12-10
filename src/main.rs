use clap::Parser;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageReader, Limits};
use libwebp_sys::{
    WEBP_MUX_ABI_VERSION, WebPData, WebPFree, WebPMuxAssemble, WebPMuxCreateInternal,
    WebPMuxDelete, WebPMuxError, WebPMuxSetChunk,
};
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use webp::Encoder;

// 지원되는 포맷 상수 정의
const SUPPORTED_FORMATS: [&str; 3] = ["webp", "jpg", "png"];

// 큰 사진은 작업자마다 수백 MB를 써서, CPU가 많아도 기본 동시 작업 수는 4로 제한한다
const DEFAULT_MAX_JOBS: usize = 4;

#[derive(Parser)]
#[command(author, version, about)]
struct Args {
    /// Input file or directory (default: current directory)
    #[arg(value_name = "PATH", conflicts_with = "path")]
    input: Option<PathBuf>,

    /// Same as the positional PATH
    #[arg(short, long, value_name = "PATH")]
    path: Option<PathBuf>,

    /// Write outputs here instead of next to each input. Keeps subdirectories with -r
    #[arg(short, long, value_name = "DIR")]
    out_dir: Option<PathBuf>,

    /// Output format (webp, jpg, png). jpeg is accepted as jpg
    #[arg(short, long, default_value = "webp")]
    format: String,

    /// Quality (0–100)
    #[arg(short, long, default_value_t = 80, value_parser = clap::value_parser!(u8).range(0..=100))]
    quality: u8,

    /// Recursively scan subdirectories
    #[arg(short, long)]
    recursive: bool,

    /// Number of images to convert at once (default: number of CPUs, up to 4)
    #[arg(short, long, value_name = "N", value_parser = clap::value_parser!(u16).range(1..))]
    jobs: Option<u16>,
}

// 커스텀 에러 타입 정의
type Result<T> = std::result::Result<T, ImageError>;

#[derive(Debug)]
enum ImageError {
    IoError(io::Error),
    ImageError(image::ImageError),
    EncodeError(String),
    UnsupportedFormat(String),
}

impl From<io::Error> for ImageError {
    fn from(err: io::Error) -> Self {
        ImageError::IoError(err)
    }
}

impl From<image::ImageError> for ImageError {
    fn from(err: image::ImageError) -> Self {
        ImageError::ImageError(err)
    }
}

impl From<image::error::UnsupportedError> for ImageError {
    fn from(err: image::error::UnsupportedError) -> Self {
        ImageError::ImageError(image::ImageError::Unsupported(err))
    }
}

impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageError::IoError(e) => write!(f, "IO error: {}", e),
            ImageError::ImageError(e) => write!(f, "Image error: {}", e),
            ImageError::EncodeError(e) => write!(f, "Encode error: {}", e),
            ImageError::UnsupportedFormat(format) => write!(f, "Unsupported format: {}", format),
        }
    }
}

struct Job {
    source: PathBuf,
    source_format: &'static str,
    output: PathBuf,
}

#[derive(Default)]
struct Summary {
    converted: AtomicUsize,
    skipped: AtomicUsize,
    failed: AtomicUsize,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let input = match args.input.or(args.path) {
        Some(path) => path,
        None => match std::env::current_dir() {
            Ok(dir) => dir,
            Err(e) => {
                eprintln!("❌ Failed to read the current directory: {}", e);
                return ExitCode::FAILURE;
            }
        },
    };
    let target_format = match args.format.to_lowercase().as_str() {
        "jpeg" => "jpg".to_string(),
        format => format.to_string(),
    };

    // 지원되지 않는 포맷 검사
    if !SUPPORTED_FORMATS.contains(&target_format.as_str()) {
        eprintln!(
            "❌ Unsupported format: {}. Supported formats: {:?}",
            target_format, SUPPORTED_FORMATS
        );
        return ExitCode::FAILURE;
    }

    let summary = Summary::default();
    let mut sources = Vec::new();

    let root = if input.is_file() {
        sources.push(input.clone());
        input.parent().unwrap_or(Path::new(""))
    } else if input.is_dir() {
        let out_dir = args
            .out_dir
            .as_deref()
            .and_then(|dir| fs::canonicalize(dir).ok());
        collect_files(
            &input,
            args.recursive,
            out_dir.as_deref(),
            &mut sources,
            &summary,
        );
        input.as_path()
    } else {
        eprintln!("❌ Invalid path: {:?}", input);
        return ExitCode::FAILURE;
    };

    let jobs = plan_jobs(
        sources,
        root,
        args.out_dir.as_deref(),
        &target_format,
        &summary,
    );
    let workers = match args.jobs {
        Some(jobs) => usize::from(jobs),
        None => thread::available_parallelism()
            .map_or(1, |n| n.get())
            .min(DEFAULT_MAX_JOBS),
    };
    run_jobs(&jobs, workers, &target_format, args.quality, &summary);

    let failed = summary.failed.load(Ordering::Relaxed);
    println!(
        "Done: {} converted, {} skipped, {} failed",
        summary.converted.load(Ordering::Relaxed),
        summary.skipped.load(Ordering::Relaxed),
        failed
    );

    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn collect_files(
    dir: &Path,
    recursive: bool,
    out_dir: Option<&Path>,
    files: &mut Vec<PathBuf>,
    summary: &Summary,
) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("❌ Failed to read directory {:?}: {}", dir, e);
            summary.failed.fetch_add(1, Ordering::Relaxed);
            return;
        }
    };

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                eprintln!("❌ Failed to read an entry in {:?}: {}", dir, e);
                summary.failed.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        };
        let path = entry.path();

        // `entry.file_type()`은 링크를 따라가지 않아, 디렉터리 링크로 같은 파일을 다시 돌지 않는다
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(e) => {
                eprintln!("❌ Failed to read file type of {:?}: {}", path, e);
                summary.failed.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        };

        if file_type.is_dir() {
            // 결과 폴더가 입력 안에 있으면 지난 결과를 다시 입력으로 모으지 않는다
            let is_out_dir =
                out_dir.is_some_and(|out_dir| fs::canonicalize(&path).is_ok_and(|p| p == out_dir));

            if recursive && !is_out_dir {
                collect_files(&path, recursive, out_dir, files, summary);
            }
            continue;
        }

        if path.is_file() {
            files.push(path);
        }
    }
}

fn plan_jobs(
    mut sources: Vec<PathBuf>,
    root: &Path,
    out_dir: Option<&Path>,
    target_format: &str,
    summary: &Summary,
) -> Vec<Job> {
    // 정렬해 두어야 결과 이름이 겹칠 때 어느 입력이 남는지가 실행마다 같다
    sources.sort();

    let mut claimed_files: HashMap<String, PathBuf> = HashMap::new();
    let mut claimed_dirs: HashMap<String, PathBuf> = HashMap::new();
    let mut jobs = Vec::new();

    for source in sources {
        let Some(source_format) = source_format_of(&source) else {
            continue;
        };
        if source_format == target_format {
            continue;
        }

        let output = output_path(&source, root, out_dir, target_format);

        // 이미 폴더인 결과 경로는 쓸 수 없으니, 그 아래 다른 결과를 막지 않도록 예약하지 않는다
        if output.is_dir() {
            println!("⏭️ Skipped (output exists): {:?}", output);
            summary.skipped.fetch_add(1, Ordering::Relaxed);
            continue;
        }

        let key = path_key(&output);
        let parent_keys: Vec<String> = output.ancestors().skip(1).map(path_key).collect();

        // `a.webp` 결과와 `a.webp/b.webp` 결과처럼 파일 경로가 다른 결과의 폴더 경로와 겹쳐도 충돌이다
        let conflict = claimed_files
            .get(&key)
            .or_else(|| claimed_dirs.get(&key))
            .or_else(|| parent_keys.iter().find_map(|k| claimed_files.get(k)));

        if let Some(first) = conflict {
            println!(
                "⏭️ Skipped (output conflicts with {:?}): {:?}",
                first, source
            );
            summary.skipped.fetch_add(1, Ordering::Relaxed);
            continue;
        }

        claimed_files.insert(key, source.clone());
        for parent_key in parent_keys {
            claimed_dirs
                .entry(parent_key)
                .or_insert_with(|| source.clone());
        }
        jobs.push(Job {
            source,
            source_format,
            output,
        });
    }

    jobs
}

// macOS·Windows 기본 파일 시스템은 대소문자만 다른 이름을 같은 파일로 본다
fn path_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

fn source_format_of(path: &Path) -> Option<&'static str> {
    let ext = path.extension()?.to_str()?.to_lowercase();

    match ext.as_str() {
        "jpg" | "jpeg" => Some("jpg"),
        "png" => Some("png"),
        "webp" => Some("webp"),
        _ => None,
    }
}

fn output_path(source: &Path, root: &Path, out_dir: Option<&Path>, target_format: &str) -> PathBuf {
    let Some(out_dir) = out_dir else {
        return source.with_extension(target_format);
    };

    let relative = match source.strip_prefix(root) {
        Ok(relative) => relative,
        Err(_) => Path::new(source.file_name().unwrap_or_default()),
    };

    out_dir.join(relative).with_extension(target_format)
}

fn run_jobs(jobs: &[Job], workers: usize, target_format: &str, quality: u8, summary: &Summary) {
    let workers = workers.min(jobs.len());
    let next = AtomicUsize::new(0);

    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(job) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    record(job, convert(job, target_format, quality), summary);
                }
            });
        }
    });
}

fn record(job: &Job, result: Result<bool>, summary: &Summary) {
    match result {
        Ok(true) => {
            println!("✅ Converted: {:?}", job.output);
            summary.converted.fetch_add(1, Ordering::Relaxed);
        }
        Ok(false) => {
            println!("⏭️ Skipped (output exists): {:?}", job.output);
            summary.skipped.fetch_add(1, Ordering::Relaxed);
        }
        Err(e) => {
            eprintln!("❌ Failed to process {:?}: {}", job.source, e);
            summary.failed.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// 결과 파일이 이미 있으면 변환하지 않고 `false`를 돌려준다
fn convert(job: &Job, target_format: &str, quality: u8) -> Result<bool> {
    // 다시 실행할 때 디코딩을 아끼려는 확인이고, 덮어쓰기는 `write_new_file`이 막는다
    if job.output.exists() {
        return Ok(false);
    }

    let (img, icc_profile) = decode_image(&job.source, job.source_format)?;
    let data = encode_to_bytes(&img, icc_profile, target_format, quality)?;

    if let Some(parent) = job.output.parent() {
        fs::create_dir_all(parent)?;
    }

    write_new_file(&job.output, &data)
}

fn decode_image(path: &Path, source_format: &str) -> Result<(DynamicImage, Option<Vec<u8>>)> {
    let mut decoder = ImageReader::open(path)?.into_decoder()?;

    // webp 디코더는 메타데이터 청크를 파일 길이와 대조하지 않고 선언된 크기(최대 4 GiB)만큼 먼저 할당한다
    let reads_metadata = source_format != "webp";
    let (orientation, icc_profile) = if reads_metadata {
        (decoder.orientation()?, decoder.icc_profile()?)
    } else {
        (Orientation::NoTransforms, None)
    };

    // `ImageReader::decode`가 하던 출력 버퍼 크기 제한을 그대로 건다
    let mut limits = Limits::default();
    limits.reserve(decoder.total_bytes())?;
    decoder.set_limits(limits)?;

    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(orientation);

    Ok((img, icc_profile))
}

fn encode_to_bytes(
    img: &DynamicImage,
    icc_profile: Option<Vec<u8>>,
    format: &str,
    quality: u8,
) -> Result<Vec<u8>> {
    let mut data = Vec::new();

    match format {
        "webp" => {
            let rgba = img.to_rgba8();
            let encoder = Encoder::from_rgba(&rgba, rgba.width(), rgba.height());
            let webp_data = encoder
                .encode_simple(false, quality as f32)
                .map_err(|e| ImageError::EncodeError(format!("{:?}", e)))?;

            match matching_icc_profile(icc_profile, b"RGB ") {
                Some(icc_profile) => data = attach_webp_icc_profile(&webp_data, &icc_profile)?,
                None => data.extend_from_slice(&webp_data),
            }
        }
        "jpg" => {
            let mut encoder = JpegEncoder::new_with_quality(&mut data, quality);
            if let Some(icc_profile) = matching_icc_profile(icc_profile, b"RGB ") {
                encoder.set_icc_profile(icc_profile)?;
            }
            encoder.encode_image(img)?;
        }
        "png" => {
            let compression = match quality {
                0..=30 => CompressionType::Fast,
                31..=80 => CompressionType::Default,
                _ => CompressionType::Best,
            };
            let mut encoder =
                PngEncoder::new_with_quality(&mut data, compression, FilterType::Adaptive);
            let color_space = if img.color().has_color() {
                b"RGB "
            } else {
                b"GRAY"
            };
            if let Some(icc_profile) = matching_icc_profile(icc_profile, color_space) {
                encoder.set_icc_profile(icc_profile)?;
            }
            encoder.write_image(
                img.as_bytes(),
                img.width(),
                img.height(),
                img.color().into(),
            )?;
        }
        _ => return Err(ImageError::UnsupportedFormat(format.to_string())),
    }

    Ok(data)
}

// CMYK JPEG는 픽셀이 RGB로 디코딩돼도 CMYK 프로필이 남아, 그대로 붙이면 뷰어가 색을 잘못 해석한다
fn matching_icc_profile(icc_profile: Option<Vec<u8>>, color_space: &[u8; 4]) -> Option<Vec<u8>> {
    // ICC 헤더 16~19바이트가 데이터 색 공간 서명이다
    icc_profile.filter(|icc| icc.get(16..20) == Some(color_space.as_slice()))
}

// webp 크레이트의 인코더에는 ICC를 넣는 방법이 없어, libwebp mux로 ICCP 청크를 붙여 다시 조립한다
fn attach_webp_icc_profile(webp_data: &[u8], icc_profile: &[u8]) -> Result<Vec<u8>> {
    let image = WebPData {
        bytes: webp_data.as_ptr(),
        size: webp_data.len(),
    };
    let icc = WebPData {
        bytes: icc_profile.as_ptr(),
        size: icc_profile.len(),
    };
    let mut assembled = WebPData {
        bytes: std::ptr::null(),
        size: 0,
    };

    // SAFETY: mux는 복사하지 않고 두 입력 버퍼를 참조하므로(copy_data = 0) 버퍼보다 먼저 지우고,
    // 조립 결과는 libwebp가 할당한 버퍼라 복사한 뒤 `WebPFree`로 돌려준다
    unsafe {
        let mux = WebPMuxCreateInternal(&image, 0, WEBP_MUX_ABI_VERSION as _);
        if mux.is_null() {
            return Err(ImageError::EncodeError("WebPMuxCreate failed".to_string()));
        }

        let mut status = WebPMuxSetChunk(mux, c"ICCP".as_ptr(), &icc, 0);
        if status == WebPMuxError::WEBP_MUX_OK {
            status = WebPMuxAssemble(mux, &mut assembled);
        }
        WebPMuxDelete(mux);

        if status != WebPMuxError::WEBP_MUX_OK {
            return Err(ImageError::EncodeError(format!("{:?}", status)));
        }

        let data = std::slice::from_raw_parts(assembled.bytes, assembled.size).to_vec();
        WebPFree(assembled.bytes as *mut _);

        Ok(data)
    }
}

/// 파일이 이미 있으면 쓰지 않고 `false`를 돌려준다
fn write_new_file(path: &Path, data: &[u8]) -> Result<bool> {
    let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(false),
        Err(e) => return Err(e.into()),
    };

    if let Err(write_err) = file.write_all(data) {
        drop(file);
        if let Err(remove_err) = fs::remove_file(path) {
            let message = format!(
                "{} (failed to remove the partial file, delete it before retrying: {})",
                write_err, remove_err
            );
            return Err(io::Error::other(message).into());
        }
        return Err(write_err.into());
    }

    Ok(true)
}
