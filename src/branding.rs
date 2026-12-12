//! The app's name lives in exactly one place: `package.name` in
//! Cargo.toml. Everything user-visible derives from here, so a rename
//! is a one-line change plus a directory/repo rename.
//!
//! Current name: "Dykem" (settled by Gabriel, Dec 12 2026 — Dykem is
//! the layout fluid used to coat metal so scribed measurement lines
//! show clearly; the app coats the page so the writing shows. Earlier
//! working names the same day: Ingot, Scribe, Scriber.)

/// Display name, title-cased from the crate name.
pub const DISPLAY_NAME: &str = "Dykem";

/// GTK application id.
pub const APP_ID: &str = "com.akinus21.dykem";

/// Per-notebook config directory inside a notebook root
/// (`.dykem/notebook.toml`).
pub const CONFIG_DIR: &str = ".dykem";
