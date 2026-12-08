use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use minijinja::{Environment, context, path_loader};
use serde::Serialize;
use walkdir::WalkDir;

use crate::comments::{render_comment_html, sync_comments};
use crate::markdown::render_markdown;
use crate::notion::{Post, parse_notion_document, slugify, strip_notion_id};

#[derive(Debug, Clone, Serialize)]
pub struct ProjectItem {
    pub title: String,
    pub url: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct NowSection {
    pub paragraphs: Vec<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SiteConfig {
    pub title: String,
    pub author: String,
    pub role: String,
    pub bio: String,
    pub github: String,
    pub linkedin: String,
    pub youtube: String,
    pub email: String,
    pub building: Vec<ProjectItem>,
    pub projects: Vec<ProjectItem>,
    pub now: NowSection,
}

impl Default for SiteConfig {
    fn default() -> Self {
        Self {
            title: "Henzo Ayres, nkrhuap".to_string(),
            author: "Henzo Ayres, nkrhuap".to_string(),
            role: "Suporte à Infraestrutura, DevOps e interessado em low-level".to_string(),
            bio: "Iniciei minha carreira na Locaweb, empresa nacional brasileira de hospedagem de sites, onde fui Analista de Suporte Técnico N1 e N2
            por volta de dois anos. Deixei a Locaweb em dezembro de 2025 e desde então venho me empenhando para desenvolver projetos pessoais. 
            Tenho grande interesse no mundo da computação de alto desempenho e redes de baixa latência, o low-level brilha meus olhos.".to_string(),
            github: "https://github.com/nkrhuap".to_string(),
            linkedin: "https://www.linkedin.com/in/henzo-ayres".to_string(),
            youtube: "https://www.youtube.com/@nkrhuap".to_string(),
            email: "".to_string(),
            building: vec![
                ProjectItem {
                    title: "nkrhuap-engine".to_string(),
                    url: "https://github.com/nkrhuap/nkrhuap-engine".to_string(),
                    description: "Um motor gráfico e computacional de baixo nível em C++23 e Vulkan 1.4, consumido por um cliente em Rust.".to_string(),
                },
                 ProjectItem {
                    title: "nkrhuap-cloud-native-lab".to_string(),
                    url: "https://github.com/nkrhuap/nkrhuap-cloud-native-lab".to_string(),
                    description: "Um laboratório K8s para funções de rede O-RAN/O-Cloud para sistemas distribuídos de baixa latência em Rust.".to_string(),
                },
                 ProjectItem {
                    title: "nkrhuap-p2p-nic".to_string(),
                    url: "https://github.com/nkrhuap/nkrhuap-p2p-nic".to_string(),
                    description: "Ainda prototipando este aqui...".to_string(),
                },
            ],
            projects: vec![
                ProjectItem {
                    title: "nkrhuap.github.io".to_string(),
                    url: "https://github.com/nkrhuap/nkrhuap.github.io".to_string(),
                    description: "Blog pessoal e caderno de estudos publicado via GitHub Actions.".to_string(),
                },
            ],
            now: NowSection {
                paragraphs: vec![
                    r#"Empenhado em dominar as habilidades de DevOps descritas pelo <a href="https://www.ibm.com/br-pt/think/topics/devops" target="_blank" rel="noopener">artigo da IBM</a>. Desenvolvendo minha engine em paralelo, focando em otimização. Tenho adorado consumir conteúdo de O-RAN e O-Cloud, estou buscando meu lugar neste ambiente, com diversos interesses."#.to_string(),
                ],
                updated_at: "07/12/2026".to_string(),
            },
        }
    }
}

pub fn build_site(
    content_dir: &Path,
    templates_dir: &Path,
    static_dir: &Path,
    dist_dir: &Path,
    comments_path: &Path,
    new_comment: Option<&str>,
    site: &SiteConfig,
) -> Result<usize> {
    if dist_dir.exists() {
        fs::remove_dir_all(dist_dir)
            .with_context(|| format!("Failed to clean output directory {}", dist_dir.display()))?;
    }
    fs::create_dir_all(dist_dir)
        .with_context(|| format!("Failed to create output directory {}", dist_dir.display()))?;

    if static_dir.exists() {
        let target_static = dist_dir.join("static");
        copy_dir_all(static_dir, &target_static)?;
    }

    let posts = load_posts(content_dir, dist_dir)?;
    let comments = sync_comments(comments_path, new_comment)?;

    let mut env = Environment::new();
    env.set_loader(path_loader(templates_dir));
    env.add_filter("comment_html", |value: &str| render_comment_html(value));

    let index_tmpl = env
        .get_template("index.html")
        .context("Missing templates/index.html")?;
    let index_html = index_tmpl.render(context! {
        site => site,
        posts => &posts,
        comments => &comments,
    })?;
    fs::write(dist_dir.join("index.html"), index_html)?;

    let sobre_tmpl = env
        .get_template("sobre.html")
        .context("Missing templates/sobre.html")?;
    let sobre_dir = dist_dir.join("sobre");
    fs::create_dir_all(&sobre_dir)?;
    let sobre_html = sobre_tmpl.render(context! {
        site => site,
    })?;
    fs::write(sobre_dir.join("index.html"), sobre_html)?;

    let blog_tmpl = env
        .get_template("blog.html")
        .context("Missing templates/blog.html")?;
    let blog_dir = dist_dir.join("blog");
    fs::create_dir_all(&blog_dir)?;
    let blog_html = blog_tmpl.render(context! {
        site => site,
        posts => &posts,
    })?;
    fs::write(blog_dir.join("index.html"), blog_html)?;

    let post_tmpl = env
        .get_template("post.html")
        .context("Missing templates/post.html")?;

    for post in &posts {
        let post_dir = dist_dir.join("posts").join(&post.slug);
        fs::create_dir_all(&post_dir)?;
        let post_html = post_tmpl.render(context! {
            site => site,
            post => post,
        })?;
        fs::write(post_dir.join("index.html"), post_html)?;
    }

    Ok(posts.len())
}

fn load_posts(content_dir: &Path, dist_dir: &Path) -> Result<Vec<Post>> {
    if !content_dir.exists() {
        return Ok(Vec::new());
    }

    let mut posts = Vec::new();
    let mut used_slugs = HashSet::new();

    for entry in WalkDir::new(content_dir)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_file())
    {
        let path = entry.path();
        let is_md = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("md"));

        if !is_md {
            if let Ok(rel) = path.strip_prefix(content_dir) {
                let dest = dist_dir.join("assets").join(rel);
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(path, &dest)?;
            }
            continue;
        }

        let raw = fs::read_to_string(path)
            .with_context(|| format!("Failed to read markdown file {}", path.display()))?;
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("post");

        let parsed = parse_notion_document(&raw, stem);
        if parsed.draft {
            continue;
        }

        let base_slug = slugify(strip_notion_id(stem));
        let slug = unique_slug(&base_slug, &mut used_slugs);
        let rendered = render_markdown(&parsed.body_markdown);
        let summary = parsed.summary.unwrap_or(rendered.excerpt);

        posts.push(Post {
            title: parsed.title,
            url: format!("/posts/{slug}/"),
            slug,
            date: parsed.date.unwrap_or_default(),
            tags: parsed.tags,
            summary,
            reading_time_min: rendered.reading_time_min,
            html: rendered.html,
        });
    }

    posts.sort_by(|a, b| {
        b.date
            .cmp(&a.date)
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });

    Ok(posts)
}

fn unique_slug(base: &str, used: &mut HashSet<String>) -> String {
    if used.insert(base.to_string()) {
        return base.to_string();
    }
    let mut idx = 2usize;
    loop {
        let candidate = format!("{base}-{idx}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        idx += 1;
    }
}

fn copy_dir_all(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in WalkDir::new(src).into_iter().filter_map(Result::ok) {
        let path = entry.path();
        let rel: PathBuf = path.strip_prefix(src)?.to_path_buf();
        let target = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(path, &target)?;
        }
    }
    Ok(())
}
