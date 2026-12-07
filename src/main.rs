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
            let config = SiteConfig::default();
            let count = build_site(
                Path::new("content"),
                Path::new("templates"),
                Path::new("static"),
                Path::new("dist"),
                &config,
            )?;
            println!("Site gerado com sucesso em dist/ ({count} estudo(s)).");
        }
        other => {
            eprintln!("Comando desconhecido: {other}");
            eprintln!("Uso: cargo run -- [build]");
            process::exit(2);
        }
    }

    Ok(())
}
