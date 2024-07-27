use walkdir::WalkDir;
use std::path::PathBuf;
use std::io::Write;
use std::collections::HashMap;
use clap::Parser;
use anyhow::{Result, Context};
use std::fs::{read_to_string, File, create_dir_all, copy};
use markdown::to_html;


fn get_notes(vault: &PathBuf, dest: &PathBuf) -> Result<HashMap<String, (PathBuf, PathBuf)>> {
    let mut retval = HashMap::new();
    for entry in WalkDir::new(&vault).min_depth(1) {
        let entry = entry.context("could not read entry")?;
        if entry.file_type().is_file() {
            let path = entry.into_path();
            if let Some(note_name) = path.file_stem().and_then(|s| s.to_str()) {
                if path.extension().and_then(|ext| ext.to_str()) == Some("md") {
                    let rel_path = path.strip_prefix(&vault)
                                      .context("note not in the expected directory")?
                                      .with_extension("html");
                    let dest_path = dest.join(rel_path);
                    retval.insert(note_name.to_string(), (path.into(), dest_path.into()));
                }
            }
        }
    }
    Ok(retval)
}

fn copy_stylesheet(stylesheet: &PathBuf, dest: &PathBuf) -> Result<()> {
    let style_content = read_to_string(stylesheet).context("could not find stylesheet")?;
    let dest_file = dest.join("style.css");
    if let Some(parent) = dest_file.parent() {
        create_dir_all(parent).context("could not create destination dir")?
    }
    let mut file = File::create(&dest_file).context("could not create destination file")?;
    file.write_all(style_content.as_bytes()).context("could not write to destination file")?;
    Ok(())
}

fn convert_notes(notes: &HashMap<String, (PathBuf, PathBuf)>) -> Result<()> {
    for (_name, (origin, destination)) in notes {
        let md_content = read_to_string(origin).context("could not open note file")?;
        let html_content = to_html(&md_content);
        if let Some(parent) = destination.parent() {
            create_dir_all(parent).context("could not create destination dir")?
        }
        let mut dest_file = File::create(destination).context("could not create destination file")?;
        dest_file.write_all(html_content.as_bytes()).context("could not write to destination file")?;
    }
    Ok(())
}

// fn copy_attachments(vault: &PathBuf, dest: &PathBuf) -> Result<()> {
//     Ok(())
// }

/// A program to convert an Obsidian vault into a static html site.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Obsidian vault (directory) to convert
    #[arg(short, long)]
    vault: String,

    /// Destination directory for rendered site
    #[arg(short, long)]
    dest: String,

    /// Path to a CSS stylesheet for the site
    #[arg(short, long)]
    stylesheet: String,
}


fn main() -> Result<()> {
    let args = Args::parse();
    let vault = PathBuf::from(args.vault);
    let dest = PathBuf::from(args.dest);
    let stylesheet = PathBuf::from(args.stylesheet);

    let notes = get_notes(&vault, &dest)?;
    copy_stylesheet(&stylesheet, &dest)?;
    convert_notes(&notes)?;
    // copy_attachments(&vault, &dest)?;

    Ok(())
}
