# Estrutura

```bash
nkrhuap.github.io/
├── Cargo.toml
├── src/
│   ├── main.rs          # CLI (ex: build) e orquestração
│   ├── notion.rs        # Normalização do .md exportado (slugs, imagens, metadados)
│   ├── markdown.rs      # Conversão Markdown -> HTML + syntax highlighting
│   └── site.rs          # Renderização dos templates e cópia de assets
├── content/             # Exports (.md e pastas de imagens)
├── templates/           # HTML base, página de perfil (index) e página de post
├── static/              # CSS minimalista, fontes, favicon
└── dist/                # Saída gerada (ignorada no git por causa do GitHub Actions)
```

# Comentários de build

Criar um comentário:

```bash
cargo run -- build --comment "texto do comentário"
```

Quebras de linha: use `<br>`, `</br>`, `<br/>` ou quebras reais (no PowerShell, `` `n ``).

Recuo de uma linha: comece a linha com `>`. Use `>>`, `>>>` ou `>>>>` para níveis maiores.

```text
Texto normal
> linha recuada um nível
>> linha recuada dois níveis
```
