use anyhow::Result;
use clap::Parser;
use handlebars::{DirectorySourceOptions, Handlebars};
use std::path::PathBuf;
use vault_to_site::convert_vault;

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
