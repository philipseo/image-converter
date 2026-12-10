use clap::Parser;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageEncoder, ImageReader, Limits};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use webp::Encoder;

// 지원되는 포맷 상수 정의
const SUPPORTED_FORMATS: [&str; 3] = ["webp", "jpg", "png"];
const SUPPORTED_EXTENSIONS: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

#[derive(Parser)]
#[command(author, version, about)]
struct Args {
    /// Input file or directory
    #[arg(short, long, value_name = "PATH")]
    path: Option<PathBuf>,

    /// Output format (webp, jpg, png). jpeg is accepted as jpg
    #[arg(short, long, default_value = "webp")]
    format: String,

    /// Quality (0–100)
    #[arg(short, long, default_value_t = 80, value_parser = clap::value_parser!(u8).range(0..=100))]
    quality: u8,

    /// Recursively scan subdirectories
    #[arg(short, long)]
    recursive: bool,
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

fn main() -> ExitCode {
    let args = Args::parse();
    let path = match args.path {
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

    let failures = if path.is_file() {
        convert_file(&path, &target_format, args.quality)
    } else if path.is_dir() {
        walk_directory(&path, &target_format, args.quality, args.recursive)
    } else {
        eprintln!("❌ Invalid path: {:?}", path);
        1
    };

    if failures == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn walk_directory(dir: &Path, target_format: &str, quality: u8, recursive: bool) -> usize {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("❌ Failed to read directory {:?}: {}", dir, e);
            return 1;
        }
    };

    let mut failures = 0;

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                eprintln!("❌ Failed to read an entry in {:?}: {}", dir, e);
                failures += 1;
                continue;
            }
        };
        let path = entry.path();

        // `entry.file_type()`은 링크를 따라가지 않아, 디렉터리 링크로 같은 파일을 다시 돌지 않는다
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(e) => {
                eprintln!("❌ Failed to read file type of {:?}: {}", path, e);
                failures += 1;
                continue;
            }
        };

        if file_type.is_dir() {
            if recursive {
                failures += walk_directory(&path, target_format, quality, recursive);
            }
            continue;
        }

        if path.is_file() {
            failures += convert_file(&path, target_format, quality);
        }
    }

    failures
}

fn convert_file(path: &Path, target_format: &str, quality: u8) -> usize {
    match process_file(path, target_format, quality) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("❌ Failed to process {:?}: {}", path, e);
            1
        }
    }
}

fn process_file(path: &Path, target_format: &str, quality: u8) -> Result<()> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    // Skip unsupported files
    if !SUPPORTED_EXTENSIONS.contains(&ext.as_str()) {
        return Ok(());
    }

    let source_format = if ext == "jpeg" { "jpg" } else { ext.as_str() };

    // Skip if already in target format
    if source_format == target_format {
        return Ok(());
    }

    let new_path = path.with_extension(target_format);

    // 다시 실행할 때 디코딩을 아끼려는 확인이고, 덮어쓰기는 `write_new_file`이 막는다
    if new_path.exists() {
        println!("⏭️ Skipped (output exists): {:?}", new_path);
        return Ok(());
    }

    let (img, icc_profile) = decode_image(path, source_format)?;
    let data = encode_to_bytes(&img, icc_profile, target_format, quality)?;

    if write_new_file(&new_path, &data)? {
        println!("✅ Converted: {:?}", new_path);
    } else {
        println!("⏭️ Skipped (output exists): {:?}", new_path);
    }

    Ok(())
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
            data.extend_from_slice(&webp_data);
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
