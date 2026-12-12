//! The Snippets vault — format shared with the Noctalia AF plugin.
//!
//! The canonical snippets store is a `snippets.toml` file at the
//! notebook root, in exactly the format the AF plugin's Rust
//! `af-helper` parses (see `~/workspace/noctalia-af/helper`):
//!
//! ```toml
//! [[snippet]]
//! key = "work-email"
//! title = "Work email"
//! value = "person@example.com"
//! tags = ["email", "work"]
//! ```
//!
//! `key`, `title`, and `value` are required; `tags` is optional.
//! An entry missing a required field is skipped with a warning rather
//! than failing the whole file; unparseable TOML is an error. This
//! module mirrors af-helper's semantics so the two implementations
//! stay interchangeable.
//!
//! Per-page Markdown snippet extraction (a `Snippets/` notebook whose
//! pages carry `## Heading` sections) is the later joint step, once
//! Dykem's notebook format settles; `parse_snippets_page` below is the
//! seed of it.
//!
//! Non-secret text only: passwords never live here. af-helper's
//! `lint` command flags duplicate keys, secret-looking keys/titles,
//! and high-entropy values; Dykem's CI runs the same lint against the
//! sample vault (see .github/workflows/ci.yml).

use serde::Deserialize;
use std::path::Path;

/// One snippet, in af-helper's shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snippet {
    pub key: String,
    pub title: String,
    pub value: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct RawSnippet {
    key: Option<String>,
    title: Option<String>,
    value: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
struct SnippetsFile {
    #[serde(default)]
    snippet: Vec<RawSnippet>,
}

/// Result of parsing: valid snippets plus one warning per skipped entry.
#[derive(Debug)]
pub struct ParseOutcome {
    pub snippets: Vec<Snippet>,
    pub warnings: Vec<String>,
}

/// Parse `snippets.toml` content, af-helper semantics.
pub fn parse_snippets_toml(content: &str) -> Result<ParseOutcome, String> {
    let file: SnippetsFile =
        toml::from_str(content).map_err(|e| format!("unparseable TOML: {e}"))?;
    let mut snippets = Vec::new();
    let mut warnings = Vec::new();
    for (idx, raw) in file.snippet.into_iter().enumerate() {
        let missing: Vec<&str> = [
            ("key", raw.key.is_none()),
            ("title", raw.title.is_none()),
            ("value", raw.value.is_none()),
        ]
        .iter()
        .filter(|(_, m)| *m)
        .map(|(n, _)| *n)
        .collect();
        if !missing.is_empty() {
            warnings.push(format!(
                "skipping snippet #{}: missing required field(s): {}",
                idx + 1,
                missing.join(", ")
            ));
            continue;
        }
        snippets.push(Snippet {
            key: raw.key.unwrap(),
            title: raw.title.unwrap(),
            value: raw.value.unwrap(),
            tags: raw.tags,
        });
    }
    Ok(ParseOutcome { snippets, warnings })
}

/// Load the snippets vault from a notebook root (`<root>/snippets.toml`).
/// A missing file is an empty vault, not an error.
pub fn load_snippets(notebook_root: &Path) -> Result<ParseOutcome, String> {
    let path = notebook_root.join("snippets.toml");
    match std::fs::read_to_string(&path) {
        Ok(content) => parse_snippets_toml(&content),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ParseOutcome {
            snippets: Vec::new(),
            warnings: Vec::new(),
        }),
        Err(e) => Err(format!("reading {}: {e}", path.display())),
    }
}

/// A snippet extracted from a Markdown page (later joint format).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageSnippet {
    pub page: String,
    pub title: String,
    pub value: String,
}

/// Parse one Markdown page into section snippets: each `## Heading`
/// is a title, the text up to the next heading is the value.
pub fn parse_snippets_page(page_title: &str, source: &str) -> Vec<PageSnippet> {
    let mut out = Vec::new();
    let mut current: Option<(String, Vec<&str>)> = None;
    for line in source.lines() {
        if let Some(t) = line.strip_prefix("## ") {
            if let Some((title, body)) = current.take() {
                push_page_snippet(&mut out, page_title, title, &body);
            }
            current = Some((t.trim().to_string(), Vec::new()));
        } else if let Some((_, body)) = current.as_mut() {
            body.push(line);
        }
    }
    if let Some((title, body)) = current.take() {
        push_page_snippet(&mut out, page_title, title, &body);
    }
    out
}

fn push_page_snippet(out: &mut Vec<PageSnippet>, page: &str, title: String, body: &[&str]) {
    let value = body.join("\n").trim().to_string();
    if !value.is_empty() {
        out.push(PageSnippet {
            page: page.to_string(),
            title,
            value,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOML: &str = r#"
[[snippet]]
key = "work-email"
title = "Work email"
value = "person@example.com"
tags = ["email", "work"]

[[snippet]]
key = "mobile-phone"
title = "Mobile phone"
value = "+1-555-0100"
"#;

    #[test]
    fn parses_af_helper_format() {
        let out = parse_snippets_toml(TOML).unwrap();
        assert!(out.warnings.is_empty());
        assert_eq!(out.snippets.len(), 2);
        assert_eq!(out.snippets[0].key, "work-email");
        assert_eq!(out.snippets[0].tags, vec!["email", "work"]);
        assert!(out.snippets[1].tags.is_empty());
    }

    #[test]
    fn missing_field_skipped_with_warning() {
        let out = parse_snippets_toml("[[snippet]]\nkey = \"x\"\ntitle = \"X\"\n").unwrap();
        assert!(out.snippets.is_empty());
        assert_eq!(out.warnings.len(), 1);
        assert!(out.warnings[0].contains("value"));
    }

    #[test]
    fn malformed_toml_is_error() {
        assert!(parse_snippets_toml("this is = = not [[[ toml").is_err());
    }

    #[test]
    fn parses_markdown_sections() {
        let src = "# Email\n\n## Personal\nme@example.com\n\n## Work\nMulti\nline\n\n## Empty\n";
        let snips = parse_snippets_page("Email", src);
        assert_eq!(snips.len(), 2);
        assert_eq!(snips[0].title, "Personal");
        assert_eq!(snips[1].value, "Multi\nline");
    }
}
