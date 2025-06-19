use std::path::{Path, PathBuf};
use std::fs::File;
use clap::Parser;
use image::{DynamicImage, ImageFormat};
use walkdir::WalkDir;

#[derive(Parser)]
#[command(author, version, about)]
struct Args {
  #[arg(short, long, value_name = "PATH")]
  path: Option<PathBuf>,

  #[arg(short, long, default_value = "webp" )]
  format: String,
}

// Save an image to a file
fn save_image(img: &DynamicImage, path: &Path, target_format: &str) -> Result<(), String> {
  let format = match target_format {
    "png" => ImageFormat::Png,
    "jpg" | "jpeg" => ImageFormat::Jpeg,
    "webp" => ImageFormat::WebP,
    _ => return Err(format!("Unsupported format: {}", target_format)),
  };

  let mut file = File::create(path).map_err(|error| format!("Create error: {}", error))?;
  img.write_to(&mut file, format)
    .map_err(|error| format!("Write error: {}", error))?;

  Ok(())
}

// Process a single file
fn process_file(path: &Path, target_format: &str) {
  let format = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();

  if format == target_format {
    // Skip if the file is already in the target format
    return;
  }

  let supported = ["jpg", "jpeg", "png"];
  // Skip if the file is not supported
  if !supported.contains(&format.as_str()) {
    return;
  }

  match image::open(path) {
    Ok(img) => {
      let new_path = path.with_extension(target_format);
      
      if let Err(e) = save_image(&img, &new_path, target_format) {
        eprintln!("Failed to save image: {}", e);
      } else {
        println!("Saved image: {}", new_path.display());
      }
    }
    Err(e) => {
      eprintln!("Failed to open image: {}", e);
    }
  }
}

fn main() {
  let args = Args::parse();
  let target_format = args.format;
  let path = args.path.unwrap_or_else(|| std::env::current_dir().unwrap());

  // If path is a file, process it
  if path.is_file() {
    process_file(&path, &target_format);
  } else if path.is_dir() {
    for entry in WalkDir::new(&path)
      .into_iter()
      .filter_map(Result::ok)
      .filter(|entry| entry.file_type().is_file()) {
        process_file(&entry.path(), &target_format);
      }
  } else {
    eprintln!("Path is not a file or directory");
  }
}