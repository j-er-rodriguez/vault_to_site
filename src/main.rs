use 
use walkdir::WalkDir;
use std::path::Path;
use std::collections::HashMap;

fn main() {
    let path = "."; // Replace with the directory you want to iterate over

    for entry in WalkDir::new(path) {
        match entry {
            Ok(entry) => {
                if entry.path().is_file() {
                    let file_path = entry.path();
                    match file_path.extension().and_then(|s| s.to_str()) {
                        Some("md") => println!("Markdown file: {}", file_path.display()),
                        Some("pdf") => println!("PDF file: {}", file_path.display()),
                        Some(ext) if is_image_extension(ext) => {
                            println!("Image file ({}): {}", ext, file_path.display())
                        }
                        _ => println!("Other file: {}", file_path.display()),
                    }
                }
            }
            Err(e) => println!("Error: {}", e),
        }
    }
}

fn is_image_extension(ext: &str) -> bool {
    match ext.to_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tiff" | "tif" | "webp" => true,
        _ => false,
    }
}
