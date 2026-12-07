mod comments;
mod markdown;
mod notion;
mod site;

use std::path::Path;
use std::process;

use anyhow::Result;
use site::{SiteConfig, build_site};

fn main() {
    if let Err(err) = run() {
        eprintln!("Erro: {err:#}");
        process::exit(1);
    }
}

fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let command = args.get(1).map(String::as_str).unwrap_or("build");

    match command {
        "build" => {
            let new_comment = parse_comment_arg(&args[2..]);
            let config = SiteConfig::default();
            let count = build_site(
                Path::new("content"),
                Path::new("templates"),
                Path::new("static"),
                Path::new("dist"),
                Path::new("comments.yaml"),
                new_comment.as_deref(),
                &config,
            )?;
            println!("Site gerado com sucesso em dist/ ({count} estudo(s)).");
        }
        other => {
            eprintln!("Comando desconhecido: {other}");
            eprintln!("Uso: cargo run -- build [--comment \"texto\"]");
            process::exit(2);
        }
    }

    Ok(())
}

fn parse_comment_arg(rest: &[String]) -> Option<String> {
    let mut iter = rest.iter();
    while let Some(arg) = iter.next() {
        if arg == "--comment" || arg == "-c" {
            return iter.next().cloned();
        }
        if let Some(val) = arg.strip_prefix("--comment=") {
            return Some(val.to_string());
        }
        if !arg.starts_with('-') {
            return Some(arg.clone());
        }
    }
    None
}
