use walkdir::WalkDir;
use std::path::PathBuf;
use std::io::Write;
use std::collections::HashMap;
use regex::Regex;
use serde_json::json;
use clap::Parser;
use anyhow::{Result, Context};
use std::fs::{read_to_string, File, create_dir_all, copy};
use markdown::{self, Options, CompileOptions};
use handlebars::Handlebars;

fn sanitize_name(filename: &str) -> String {
    filename.replace(" ", "_")
        .replace(|c: char| !c.is_alphanumeric() && c != '_', "")
}

fn get_note_map(vault: &PathBuf) -> Result<HashMap<String, PathBuf>> {
    let mut retval = HashMap::new();
    for entry in WalkDir::new(&vault).min_depth(1) {
        let entry = entry.context("could not read entry")?;
        if entry.file_type().is_file() {
            let path = entry.into_path();
            if let Some(note_name) = path.file_stem().and_then(|s| s.to_str()) {
                if path.extension().and_then(|ext| ext.to_str()) == Some("md") {
                    let rel_path = path.strip_prefix(&vault)
                        .context("note not in the expected directory")?;
                    let parent = rel_path.parent().expect("min_depth = 1");
                    let filename = sanitize_name(note_name);
                    let new_path = parent.join(filename).with_extension("html");
                    let root = PathBuf::from("/");
                    let new_path = root.join(new_path);
                    retval.insert(note_name.to_string(), new_path.into());
                }
            }
        }
    }
    Ok(retval)
}

fn convert_links(md_content: &str, note_map: &HashMap<String, PathBuf>) -> String {
    // Replace images in format ![[image_name]] with img tags
    let image_re = Regex::new(r"!\[\[([^\]]+)\]\]").unwrap();
    let md_content = image_re.replace_all(md_content, |caps: &regex::Captures| {
        format!("<img src=\"attachments/{}\">", &caps[1])
    });

    // replace note links using [[note_name]] syntax with [note_name](note_name)
    let link_re = Regex::new(r"\[\[([^\]]+)\]\]").unwrap();
    let md_content = link_re.replace_all(&md_content, |caps: &regex::Captures| {
        let note_title = &caps[1];
        if let Some(dest) = note_map.get(note_title) {
            format!("[{}]({})", note_title, dest.display())
        } else {
            format!("[[{}]]", note_title)
        }
    });

    // replace links using [label text](note_name) with path for note
    let link_re = Regex::new(r"\[([^\]]+)\]\(([^)]+)\)").unwrap();
    let new_content = link_re.replace_all(&md_content, |caps: &regex::Captures| {
        let note_title = &caps[2];
        if let Some(dest) = note_map.get(note_title) {
            format!("[{}]({})", &caps[1], dest.display())
        } else {
            format!("[{}]({})", &caps[1], &caps[2])
        }
    });

    new_content.to_string()
}

fn as_html(path: PathBuf, note_map: &HashMap<String, PathBuf>, reg: &Handlebars) -> Result<String> {
    let title = path.file_stem().and_then(|s| s.to_str()).context("Could not get note name")?;
    let md_content = read_to_string(&path).context("could not read note file")?;
    let md_content = convert_links(&md_content, &note_map);
    let html_content = markdown::to_html_with_options(&md_content, &Options {
        compile: CompileOptions {
            allow_dangerous_html: true, 
            ..CompileOptions::default()
        },
        ..Options::default()
    }).expect("Invalid Markdown: must use valid markdown");

    let content = reg.render("Default", &json!({"title": title, "content": html_content}))
                        .context("Could not apply template")?;
    Ok(content)
}

fn convert_vault(vault: &PathBuf, dest: &PathBuf, note_map: &HashMap<String, PathBuf>, reg: &Handlebars) -> Result<()> {
    for entry in WalkDir::new(&vault).min_depth(1) {
        let entry = entry.context("could not read entry")?;
        if !entry.file_type().is_file() {
            continue;
        }

        let path = entry.into_path();
        let write_path = dest.join(path.strip_prefix(vault).context("note not in vault")?);
        let parent = write_path.parent().expect("min_depth = 1");
        let note_name = path.file_stem().and_then(|s| s.to_str()).context("No filename")?;
        let filename = sanitize_name(note_name);
        let new_path = parent.join(filename).with_extension("html");
        create_dir_all(parent).context("Could not create parent dir")?;

        if path.extension().and_then(|ext| ext.to_str()) == Some("md") {
            let html_content = as_html(path, &note_map, reg)?;
            let mut write_file = File::create(new_path)
                .context("could not create destination file")?;
            write_file.write_all(html_content.as_bytes())
                .context("could not write to destination file")?;
        } else {
            copy(path, write_path).context("Could not copy file")?;
        }
    }

    Ok(())
}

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

    #[arg(short, long)]
    template: String,
}


fn main() -> Result<()> {
    let args = Args::parse();
    let vault = PathBuf::from(args.vault);
    let dest = PathBuf::from(args.dest);

    let mut handlebars = Handlebars::new();
    handlebars.register_template_file("Default", args.template)
        .context("Could not read template")?;

    let note_map = get_note_map(&vault)?;
    convert_vault(&vault, &dest, &note_map, &handlebars)?;

    Ok(())
}
