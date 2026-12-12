//! Notebook model: a directory of Markdown files is the database.
//!
//! A page is a `.md` file; the page hierarchy is the directory
//! hierarchy. This module is GTK-free and unit-tested.

use std::fs;
use std::path::{Path, PathBuf};

/// One page in a notebook.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Path of the `.md` file on disk.
    pub path: PathBuf,
    /// Display title: first `# Heading`, else the file stem.
    pub title: String,
    /// Depth in the tree (0 = notebook root).
    pub depth: usize,
}

/// A notebook rooted at a directory (normally a git working tree).
#[derive(Debug, Clone)]
pub struct Notebook {
    pub root: PathBuf,
    pub name: String,
}

impl Notebook {
    /// Open the notebook at `root`. Reads the notebook config file for
    /// the display name if present; falls back to the directory name.
    pub fn open(root: impl AsRef<Path>) -> std::io::Result<Notebook> {
        let root = root.as_ref().to_path_buf();
        if !root.is_dir() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("notebook root {} is not a directory", root.display()),
            ));
        }
        let name = read_notebook_name(&root).unwrap_or_else(|| {
            root.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Notebook".to_string())
        });
        Ok(Notebook { root, name })
    }

    /// All pages, sorted by path (which is also tree order).
    pub fn pages(&self) -> Vec<Page> {
        let mut pages = Vec::new();
        collect_pages(&self.root, &self.root, 0, &mut pages);
        pages.sort_by(|a, b| a.path.cmp(&b.path));
        pages
    }

    /// Read a page's raw Markdown source.
    pub fn read_page(&self, page: &Page) -> std::io::Result<String> {
        fs::read_to_string(&page.path)
    }

    /// Write a page's raw Markdown source (creating parent dirs).
    pub fn write_page(&self, page: &Page, source: &str) -> std::io::Result<()> {
        if let Some(parent) = page.path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&page.path, source)
    }

    /// Path for a page given by a colon path (`Projects:Niello`),
    /// Zim-style. Does not create anything.
    pub fn page_path(&self, colon_path: &str) -> PathBuf {
        let mut p = self.root.clone();
        for part in colon_path.split(':').filter(|s| !s.is_empty()) {
            p.push(part);
        }
        p.set_extension("md");
        p
    }

    /// Resolve a wiki-link target to an existing page, if any.
    /// Absolute colon paths resolve from the root; bare names resolve
    /// by unique file-stem match anywhere in the notebook.
    pub fn resolve_link(&self, target: &str) -> Option<Page> {
        let pages = self.pages();
        if target.contains(':') {
            let path = self.page_path(target);
            return pages.into_iter().find(|p| p.path == path);
        }
        let mut matches = pages
            .into_iter()
            .filter(|p| p.path.file_stem().is_some_and(|s| s == target));
        match (matches.next(), matches.next()) {
            (Some(only), None) => Some(only),
            _ => None, // missing or ambiguous
        }
    }
}

fn collect_pages(root: &Path, dir: &Path, depth: usize, out: &mut Vec<Page>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue; // .git, config dir, …
        }
        if path.is_dir() {
            collect_pages(root, &path, depth + 1, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            let title = page_title(&path);
            let _ = root;
            out.push(Page { path, title, depth });
        }
    }
}

/// Title of a page: first `# ` heading in the file, else the file stem.
pub fn page_title(path: &Path) -> String {
    if let Ok(text) = fs::read_to_string(path) {
        for line in text.lines() {
            if let Some(t) = line.strip_prefix("# ") {
                return t.trim().to_string();
            }
        }
    }
    path.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "Untitled".to_string())
}

fn read_notebook_name(root: &Path) -> Option<String> {
    let text =
        fs::read_to_string(root.join(crate::branding::CONFIG_DIR).join("notebook.toml")).ok()?;
    for line in text.lines() {
        if let Some(v) = line.trim().strip_prefix("name") {
            if let Some(v) = v.trim().strip_prefix('=') {
                return Some(v.trim().trim_matches('"').to_string());
            }
        }
    }
    None
}

/// Extract wiki-link targets (`[[...]]`) from Markdown source, in order.
pub fn extract_wiki_links(source: &str) -> Vec<String> {
    let mut links = Vec::new();
    let mut rest = source;
    while let Some(start) = rest.find("[[") {
        let after = &rest[start + 2..];
        match after.find("]]") {
            Some(end) => {
                let target = &after[..end];
                // Zim links may carry a |label suffix; keep the target.
                let target = target.split('|').next().unwrap_or(target).trim();
                if !target.is_empty() {
                    links.push(target.to_string());
                }
                rest = &after[end + 2..];
            }
            None => break,
        }
    }
    links
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_notebook() -> Notebook {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("dykem-test-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("Projects")).unwrap();
        fs::write(dir.join("Home.md"), "# Home\n\nSee [[Projects:Niello]].\n").unwrap();
        fs::write(dir.join("Projects").join("Niello.md"), "# Niello\n").unwrap();
        fs::write(
            dir.join(crate::branding::CONFIG_DIR).join("notebook.toml"),
            "",
        )
        .unwrap_or(());
        Notebook::open(&dir).unwrap()
    }

    #[test]
    fn pages_and_titles() {
        let nb = temp_notebook();
        let pages = nb.pages();
        assert_eq!(pages.len(), 2);
        assert!(pages.iter().any(|p| p.title == "Home" && p.depth == 0));
        assert!(pages.iter().any(|p| p.title == "Niello" && p.depth == 1));
    }

    #[test]
    fn link_resolution() {
        let nb = temp_notebook();
        assert!(nb.resolve_link("Projects:Niello").is_some());
        assert!(nb.resolve_link("Niello").is_some());
        assert!(nb.resolve_link("Missing").is_none());
    }

    #[test]
    fn extract_links() {
        assert_eq!(
            extract_wiki_links("a [[One]] b [[Two|label]] c [[unclosed"),
            vec!["One".to_string(), "Two".to_string()]
        );
    }
}
