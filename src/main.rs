use anyhow::{Context, Result};
use clap::Parser;
use handlebars::{DirectorySourceOptions, Handlebars};
use markdown::{self, CompileOptions, Options};
use regex::Regex;
use serde_json::json;
use serde_yaml::Value;
use std::{
    collections::HashMap,
    ffi::OsStr,
    fs::{copy, create_dir_all, read_to_string, File},
    io::Write,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

fn sanitize_name(filename: &OsStr) -> String {
    filename
        .to_string_lossy()
        .trim_end_matches(".md")
        .replace(" ", "_")
        .replace(|c: char| !c.is_alphanumeric() && c != '_', "")
}

fn get_note_map(vault: &Path) -> Result<HashMap<String, PathBuf>> {
    let mut retval = HashMap::new();
    for entry in WalkDir::new(&vault).min_depth(1) {
        let entry = entry?;
        if entry.file_type().is_file() && entry.file_name().to_string_lossy().ends_with(".md") {
            let new_path = PathBuf::from("/")
                .join(entry.path().strip_prefix(vault)?)
                .parent()
                .expect("min_depth = 1")
                .join(sanitize_name(entry.file_name()))
                .with_extension("html");
            let note_name = entry
                .file_name()
                .to_string_lossy()
                .trim_end_matches(".md")
                .to_string();
            retval.insert(note_name, new_path.into());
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

fn note_to_html(path: &Path, note_map: &HashMap<String, PathBuf>, reg: &Handlebars) -> Result<String> {
    let title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .context("Could not get note name")?;

    // Get frontmatter and content
    let content = read_to_string(path).context("could not read note file")?;
    let re = Regex::new(r"(?s)^---\n(.*?)\n---\n(.*)").unwrap();
    let (frontmatter, md_content) = if let Some(caps) = re.captures(&content) {
        let frontmatter: HashMap<String, Value> = serde_yaml::from_str(&caps[1])
            .context("unable to parse frontmatter")?;
        (frontmatter, caps[2].to_string())
    } else {
        (HashMap::new(), content)
    };

    let md_content = convert_links(&md_content, &note_map);
    let html_content = markdown::to_html_with_options(
        &md_content,
        &Options {
            compile: CompileOptions {
                allow_dangerous_html: true,
                ..CompileOptions::default()
            },
            ..Options::default()
        },
    ).expect("Invalid Markdown: must use valid markdown");

    let template = frontmatter.get("template")
        .and_then(|v| v.as_str())
        .unwrap_or("default");
    let title = frontmatter.get("title")
        .and_then(|v| v.as_str())
        .unwrap_or(title);
    let content = reg
        .render(template, &json!({"title": title, "content": html_content}))
        .context("Could not apply template")?;
    Ok(content)
}

fn convert_vault(vault: &Path, dest: &Path, reg: &Handlebars) -> Result<()> {
    let note_map = get_note_map(vault)?;

    for entry in WalkDir::new(&vault).min_depth(1) {
        let entry = entry.context("could not read entry")?;
        if !entry.file_type().is_file() {
            continue;
        }

        let new_path = dest
            .join(entry.path().strip_prefix(vault)?)
            .parent()
            .expect("min_depth = 1")
            .join(sanitize_name(entry.file_name()))
            .with_extension("html");
        create_dir_all(new_path.parent().unwrap()).context("could not create parent dir")?;

        if entry.file_name().to_string_lossy().ends_with(".md") {
            match note_to_html(entry.path(), &note_map, reg) {
                Ok(html_content) => File::create(new_path)
                    .and_then(|mut file| file.write_all(html_content.as_bytes()))?,
                Err(e) => {
                    eprintln!("Failed to convert file {:?}: \n\n{}", entry.file_name(), e);
                    continue;
                }
            }
        } else {
            copy(entry.path(), dest.join(entry.path().strip_prefix(vault)?))?;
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
    vault: PathBuf,

    /// Destination directory for rendered site
    #[arg(short, long)]
    output: PathBuf,

    /// Directory of handlebars templates to render with
    #[arg(short, long)]
    templates: PathBuf,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let mut handlebars = Handlebars::new();
    handlebars.register_templates_directory(&args.templates, DirectorySourceOptions::default())?;

    convert_vault(&args.vault, &args.output, &handlebars)?;

    Ok(())
}
