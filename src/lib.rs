use anyhow::{Context, Result};
use colored::Colorize;
use handlebars::{DirectorySourceOptions, Handlebars};
use markdown;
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

const DEFAULT_TEMPLATE: &str = "default";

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

    // replace note links using [[note_name]] or [[note_name|display]] syntax with [display](note_name)
    let link_re = Regex::new(r"\[\[([^\]|]+)(?:\|([^\]]+))?\]\]").unwrap();
    let md_content = link_re.replace_all(&md_content, |caps: &regex::Captures| {
        let note_title = &caps[1];
        let display = caps.get(2).map_or(note_title, |m| m.as_str());
        if let Some(dest) = note_map.get(note_title) {
            format!("[{}]({})", display, dest.display())
        } else {
            // preserve original syntax if note not found
            match caps.get(2) {
                Some(d) => format!("[[{}|{}]]", note_title, d.as_str()),
                None => format!("[[{}]]", note_title),
            }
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

fn note_to_html(
    path: &Path,
    note_map: &HashMap<String, PathBuf>,
    site_title: &str,
    reg: &Handlebars,
) -> Result<String> {
    let file_title = path
        .file_stem()
        .and_then(|s| s.to_str())
        .context("no name")?;

    // Get frontmatter and content
    let content = read_to_string(path).context("could not read note file")?;
    let re = Regex::new(r"(?s)^---\n(.*?)\n---\n(.*)").unwrap();
    let (frontmatter, md_content) = if let Some(caps) = re.captures(&content) {
        let frontmatter: HashMap<String, Value> =
            serde_yaml::from_str(&caps[1]).context("unable to parse frontmatter")?;
        (frontmatter, caps[2].to_string())
    } else {
        (HashMap::new(), content)
    };

    let md_content = convert_links(&md_content, &note_map);
    let mut options = markdown::Options::default();
    options.compile.allow_dangerous_html = true;
    let html_content = markdown::to_html_with_options(&md_content, &options)
        .ok()
        .context("invalid markdown")?;

    let template = frontmatter
        .get("template")
        .and_then(|v| v.as_str())
        .and_then(|template| {
            if reg.has_template(template) {
                Some(template)
            } else {
                eprintln!(
                    "Template '{}' not found for note '{}'. Applying default instead.",
                    template, file_title
                );
                None
            }
        })
        .unwrap_or(DEFAULT_TEMPLATE);
    let default_page_title = format!("{site_title} | {file_title}");
    let page_title = frontmatter
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or(default_page_title.as_str());
    let content = reg
        .render(
            template,
            &json!({"title": page_title, "content": html_content}),
        )
        .map_err(|e| anyhow::anyhow!("could not apply template: {}", e))?;
    Ok(content)
}

pub fn configure_templates(template_path: Option<PathBuf>) -> Result<Handlebars<'static>> {
    let basic_template = "
        <!DOCTYPE html>
        <html>
            <head> <title>{{title}}</title> </head>
            <body> {{{content}}} </body>
        </html>
    ";

    let mut handlebars = Handlebars::new();
    if let Some(path) = template_path {
        if path.is_dir() {
            handlebars.register_templates_directory(&path, DirectorySourceOptions::default())?;
        } else if path.is_file() {
            handlebars.register_template_file(DEFAULT_TEMPLATE, &path)?;
        }
    }
    if !handlebars.has_template(DEFAULT_TEMPLATE) {
        handlebars.register_template_string(DEFAULT_TEMPLATE, basic_template)?;
    }
    Ok(handlebars)
}

pub fn convert_vault(
    vault: &Path,
    dest: &Path,
    title: &str,
    reg: &Handlebars,
    verbose: bool,
) -> Result<()> {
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
            match note_to_html(entry.path(), &note_map, title, reg) {
                Ok(html_content) => {
                    File::create(new_path)
                        .and_then(|mut file| file.write_all(html_content.as_bytes()))?;
                    if verbose {
                        println!(
                            "Converted {}",
                            entry.file_name().to_string_lossy().green().bold()
                        );
                    }
                }
                Err(e) => {
                    eprintln!(
                        "Failed to convert file {}: \n  {}",
                        entry.file_name().to_string_lossy().red().bold(),
                        e
                    );
                    continue;
                }
            }
        } else {
            copy(entry.path(), dest.join(entry.path().strip_prefix(vault)?))?;
            if verbose {
                println!(
                    "Copied {}",
                    entry.file_name().to_string_lossy().green().bold()
                );
            }
        }
    }
    if verbose {
        println!(
            "Site completed at {}",
            dest.to_string_lossy().green().bold()
        );
    }

    Ok(())
}
