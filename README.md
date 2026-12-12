# Dykem (name tentative)

A Zim Wiki-like notes app, written in Rust with GTK4/libadwaita.

- Notes are **plain Markdown files** in a folder hierarchy — the files
  are the database.
- The editor **renders Markdown live as you type** ("active
  conversions"): finish a construct and it converts in place to its
  visual form, while the file on disk stays plain Markdown.
- Notebooks **sync with a private GitHub repo** via git, in the
  background, conflict-safe.
- Runs on any Linux distro. On Niello it follows Noctalia's theme
  dynamically; no colours are baked in.
- The autofill snippets vault is **`snippets.toml` at the notebook
  root**, in exactly the format the Noctalia AF plugin's `af-helper`
  parses (`[[snippet]]` key/title/value/tags). Passwords never live
  here — those stay in 1Password.

A *dykem* is the metalworker's tool for marking lines and
measurements on metal — what this app does for project notes.

Design: [docs/DESIGN.md](docs/DESIGN.md).

## Status

v0.1 skeleton: notebook tree + page editor with basic live conversion
(headings, bold, italic, code, lists), sync behind a trait (stub
implementation), snippets vault in the shared af-helper TOML format.
Git sync, wiki-link following, search, and tags are later tranches —
see the design doc's feature inventory.

## Run

```sh
cargo run -- ~/Notes        # or set DYKEM_NOTEBOOK
```

## Test

```sh
cargo test                  # unit tests are GTK-free and headless
```
