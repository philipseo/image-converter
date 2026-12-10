use clap::Parser;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ColorType, DynamicImage, ImageEncoder, ImageReader};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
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
    #[arg(short, long, default_value = "80")]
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

impl std::fmt::Display for ImageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ImageError::IoError(e) => write!(f, "IO error: {}", e),
            ImageError::ImageError(e) => write!(f, "Image error: {}", e),
            ImageError::UnsupportedFormat(format) => write!(f, "Unsupported format: {}", format),
        }
    }
}

fn main() {
    let args = Args::parse();
    let path = args
        .path
        .unwrap_or_else(|| std::env::current_dir().unwrap());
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
        return;
    }

    if path.is_file() {
        if let Err(e) = process_file(&path, &target_format, args.quality) {
            eprintln!("❌ Error processing file {:?}: {}", path, e);
        }
    } else if path.is_dir() {
        walk_directory(&path, &target_format, args.quality, args.recursive);
    } else {
        eprintln!("❌ Invalid path: {:?}", path);
    }
}

fn walk_directory(dir: &Path, target_format: &str, quality: u8, recursive: bool) {
    let entries = match fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("❌ Failed to read directory {:?}: {}", dir, e);
            return;
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && recursive {
            walk_directory(&path, target_format, quality, recursive);
        } else if path.is_file()
            && let Err(e) = process_file(&path, target_format, quality)
        {
            eprintln!("❌ Failed to process {:?}: {}", path, e);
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

    // Load and convert image
    let img = ImageReader::open(path)?.decode()?;
    let new_path = path.with_extension(target_format);

    save_image(&img, &new_path, target_format, quality)?;
    println!("✅ Converted: {:?}", new_path);

    Ok(())
}

fn save_image(img: &DynamicImage, path: &Path, format: &str, quality: u8) -> Result<()> {
    match format {
        "webp" => {
            let rgba = img.to_rgba8();
            let encoder = Encoder::from_rgba(&rgba, rgba.width(), rgba.height());
            let webp_data = encoder.encode(quality as f32);
            std::fs::write(path, &*webp_data).map_err(ImageError::IoError)
        }
        "jpg" => {
            let file = File::create(path)?;
            let mut encoder = JpegEncoder::new_with_quality(file, quality);
            encoder.encode_image(img).map_err(ImageError::ImageError)
        }
        "png" => {
            let file = File::create(path)?;
            let compression = match quality {
                0..=30 => CompressionType::Fast,
                31..=80 => CompressionType::Default,
                _ => CompressionType::Best,
            };
            let encoder = PngEncoder::new_with_quality(file, compression, FilterType::Adaptive);
            let rgba = img.to_rgba8();
            let (width, height) = rgba.dimensions();
            encoder
                .write_image(&rgba, width, height, ColorType::Rgba8.into())
                .map_err(ImageError::ImageError)
        }
        _ => Err(ImageError::UnsupportedFormat(format.to_string())),
    }
}
