use anyhow::Result;
use clap::Parser;
use std::path::PathBuf;
use vault_to_site::{configure_templates, convert_vault};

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

    /// Single handlebars template or directory of templates
    #[arg(short, long)]
    templates: Option<PathBuf>,

    /// Default name to go before each page name
    #[arg(long)]
    title: Option<String>,

    #[arg(long)]
    verbose: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();

    let handlebars = configure_templates(args.templates)?;
    let title: &str = args.title.as_deref().unwrap_or("Site");
    convert_vault(&args.vault, &args.output, title, &handlebars, args.verbose)?;

    Ok(())
}
