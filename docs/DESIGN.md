# Dykem — Design

Dykem is a desktop notes app in the spirit of Zim Wiki, written in Rust with
GTK4/libadwaita. Notes are plain Markdown files on disk, arranged as
hierarchical notebooks, and sync automatically with a private GitHub repo.
It runs on any Linux distribution; on Niello it additionally follows
Noctalia's theme dynamically.

Name: *Dykem* — layout fluid is what a metalworker coats metal with
so scribed measurement lines show up against the surface; this app is
where the lines get scribed. Settled by Gabriel on Dec 12, 2026, after
two same-day renames (Ingot → Scribe, taken → Scriber, tentative).
Name clearance: no notes app and no software product uses it; an
industrial trademark exists in layout fluids/markers, which is fine
for this project — a formal trademark check is only needed before any
commercial release. The name is kept in exactly one place in the code
(`package.name` in Cargo.toml, surfaced through `src/branding.rs`) so
any future rename stays cheap. Never "Crucible" — that name is
reserved.

## Principles

1. **Files are the database.** A notebook is a directory; a page is a
   `.md` file; the page hierarchy is the directory hierarchy. No database,
   no proprietary format. Any tool (grep, git, another editor) can read
   the notes.
2. **Markdown on disk, rendered in the editor.** The defining feature is
   live in-editor conversion ("active conversions", the Zim behaviour
   Gabriel asked for by name): you type Markdown, and when a construct is
   completed — space, Enter, or moving off the line — the raw markup
   converts in place to its visual form. No split source/preview pane.
3. **Sync is git, and git is boring.** The notes repo is an ordinary git
   repository. Dykem commits, pulls, and pushes in the background and is
   conflict-safe: it never force-pushes, never discards local work, and
   surfaces conflicts as pages rather than dialogs that eat text.
4. **Portable first, Niello-flavoured second.** No Niello-only dependency
   in the core. Theming hooks are additive (see Theming).
5. **Rust as much as possible.** App, sync engine, and parser are Rust.
   (The companion Noctalia AF plugin is Luau because Noctalia plugins are;
   it is a separate project that only *reads* Dykem's files.)

## Layout of a notebook

```
<notes-repo>/                 # a git working tree
  Home.md                     # root page
  Projects/
    Projects.md               # namespace page (optional; Zim convention)
    Niello.md
  Snippets/                   # designated notebook-within-the-repo (below)
    Email.md
    Phone.md
  .dykem/
    notebook.toml             # name, snippets designation, sync settings
```

- Page title = first `# Heading` if present, else the file stem.
- Wiki links use Zim-flavoured syntax in the Markdown source:
  `[[Projects:Niello]]` (absolute, colon path) and `[[Niello]]` (relative /
  unique-name resolution). Links render as links in the editor; a link to a
  missing page renders distinctly and clicking creates the page (Zim
  behaviour).
- Attachments live beside pages in a `<Page>/` directory of the same stem,
  Zim-style, and are just files in git.

## The Snippets vault

The snippets vault is **`snippets.toml` at the notebook root**, in
exactly the format the Noctalia AF plugin's Rust `af-helper` already
parses (the AF tranche landed first; Dykem adopts its format so the
two stay compatible):

```toml
[[snippet]]
key = "work-email"
title = "Work email"
value = "person@example.com"
tags = ["email", "work"]
```

`key` / `title` / `value` are required, `tags` optional; an entry
missing a field is skipped with a warning, unparseable TOML is an
error. `src/snippets.rs` mirrors af-helper's semantics. The vault
holds non-secret, at-my-fingertips items (email addresses, phone
numbers, boilerplate).

**Lint:** af-helper has a `lint` command (duplicate keys,
password/secret-looking keys, high-entropy values).
`scripts/lint-snippets.sh` runs it against a vault file when an
af-helper build is available, and Dykem's CI invokes the script (it
skips cleanly until af-helper is published somewhere CI can fetch).

**Later joint step:** per-page Markdown snippet extraction — a
`Snippets/` notebook whose pages carry snippets as `## Heading`
sections — comes after Dykem's notebook format settles. The seed
parser is `parse_snippets_page` in `src/snippets.rs`. When it lands,
the TOML file remains the interchange format the AF plugin reads.

Boundary (Gabriel, Dec 12 2026): **no secrets in the notes repo, ever.**
Passwords live in 1Password only; the AF plugin fetches those at pick
time. The lint exists to keep it that way.

## Editor: live conversion

Implementation strategy (v1 skeleton in `src/convert.rs` + `src/editor.rs`):

- The `gtk::TextBuffer` always holds the *raw Markdown source*. Rendering
  is done with `TextTag`s, never by rewriting the user's text.
- A pure, GTK-free conversion engine (`convert::analyze_line`,
  `convert::analyze_inline`) classifies each line (heading, list item,
  quote, code fence, paragraph) and returns styled spans plus the ranges
  of the markup characters themselves (`#`, `**`, backticks, brackets).
- Markup characters carry a `markup` tag with `invisible = true` — except
  on the line the cursor is currently on, where they are revealed
  (Typora's behaviour: you see markup while editing that line, rendered
  form everywhere else). Block constructs convert when the line is
  completed (Enter / cursor leaves the line); inline constructs convert
  when their closing delimiter is followed by space or punctuation, or
  when the cursor leaves the line.
- Because rendering is tags over untouched source, saving is trivial (the
  buffer *is* the file), undo is GTK's, and a rendering bug can never
  corrupt a note.

v1 skeleton converts: headings (H1–H3), bold, italic, inline code, and
unordered/ordered list markers. Everything else is later scope (below).

## Sync engine

`src/sync.rs` defines the interface; implementations hide behind it:

```rust
pub trait SyncEngine {
    fn status(&self) -> SyncStatus;
    fn pull(&self) -> Result<SyncOutcome, SyncError>;
    fn push(&self) -> Result<SyncOutcome, SyncError>;
}
```

- `GitSync` (later tranche; v1 ships `StubSync` + the trait): drives the
  system `git` binary against the notes repo. Debounced auto-commit on
  save, pull on start and on a timer, push after commit. Offline is a
  normal state, not an error: work queues and syncs when the network
  returns.
- Conflict policy: pull with rebase of local commits; on a true content
  conflict, keep both versions — the conflicting page is duplicated as
  `<Page> (conflict <host> <date>)` and the original takes the remote
  version. Text is never silently dropped. (Same rule the Parents Portal
  product sync uses.)
- Auth: whatever the user's git is already configured with (SSH key /
  credential helper). Dykem stores no tokens.

## Theming

- Default: stock libadwaita look — correct on any distro.
- Niello: watch `~/.config/gtk-4.0/gtk.css` (the Apprentice pattern). If
  present, load it as an additional `CssProvider` and reload on change via
  `gio::FileMonitor`, so Noctalia palette changes recolour Dykem live. No
  colours are baked into Dykem. Implemented in `src/theme.rs`; the watcher
  is inert where the file does not exist.

## Zim feature inventory — v1 scope vs later

Zim (zim-wiki.org, GTK/Python, weakly maintained — the reason Dykem
exists) feature set, mapped:

| Zim feature | Dykem v1 | Later | Notes |
|---|---|---|---|
| Hierarchical notebook tree | ✅ | | Directory = namespace |
| Wiki links, backlinks | links ✅ | backlinks panel | v1: follow + create-on-click |
| Live auto-format ("active conversions") | ✅ basic | full set | Headings/bold/italic/code/lists in v1 |
| Plain-text files on disk | ✅ (Markdown) | | Zim uses its own wiki syntax; Dykem is Markdown-native per Gabriel |
| Full-text search across notebook | | ✅ | v2; tantivy or ripgrep-backed |
| Tags + tag index | | ✅ | `#tag` parsing |
| Backlink / link map | | ✅ | |
| Tasks (checkbox lists, TODO aggregation) | render only | ✅ task list | `- [ ]` renders in v1 editor pass 2 |
| Calendar / journal pages | | ✅ | Daily-page shortcut |
| Attachments & image embedding | | ✅ | Files work from day 1 (they're just files); inline image render later |
| Tables (editable grid) | | ✅ | Hard in a text buffer; needs a table widget overlay |
| Export (HTML/PDF/LaTeX) | | ✅ | pandoc-style via pulldown-cmark |
| Print | | ✅ | GTK print |
| Plugins (Zim: dozens) | | maybe | Only if a real need appears; AF integration is file-based, not a plugin API |
| Spell check | | ✅ | Via system spellchecker (gspell/hunspell) |
| Version control integration | ✅ (as sync) | history UI | Zim has a bazaar/git plugin; Dykem makes git the sync itself |
| Multiple notebooks, notebook switcher | ✅ | | Open folder = open notebook |
| Custom tools / templates | | ✅ | Page templates for journal etc. |
| Encryption | ❌ | ❌ | Out of scope by design: secrets don't belong in notes (1Password rule) |
| Server / web UI mode | ❌ | ❌ | Zim's web server is out of scope |

## v1 skeleton (this tranche)

- Cargo project, GTK4/libadwaita window: notebook tree (left), editor
  (right), header bar with notebook name + sync status.
- `notebook.rs`: scan a directory into a page tree; read/write pages;
  wiki-link extraction + resolution. Unit-tested.
- `convert.rs`: pure conversion analysis. Unit-tested.
- `editor.rs`: TextView wired to the conversion engine — heading, bold,
  italic, code, list styling with markup reveal on the cursor line.
- `sync.rs`: `SyncEngine` trait + `StubSync` (reports `Stub`, does
  nothing) so the UI and save path are built against the real interface.
- `snippets.rs`: reference parser for the Snippets vault format.
  Unit-tested.
- `theme.rs`: GTK CSS watch (Apprentice pattern).
- CI: fmt, clippy, test (unit tests are GTK-free and run headless).

## Later tranches

1. `GitSync` real implementation + auto-commit/pull/push + conflict pages.
2. Wiki-link following/creation in the editor; backlinks.
3. Search, tags, tasks aggregation.
4. Tables, images, export.
5. Homebrew formula + Niello integration (ships in the tap like Flux/Iron).
