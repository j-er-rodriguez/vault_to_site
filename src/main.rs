// use walkdir::WalkDir;
// use std::path::Path;
// use std::collections::HashMap;
use clap::Parser;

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


fn main() {
    let args = Args::parse();
    dbg!(args.vault);
    dbg!(args.dest);
    dbg!(args.stylesheet);
}
