//! Dykem — a Zim Wiki-like notes app.
//!
//! Markdown files on disk, a live-rendering editor, git sync.
//! Design: docs/DESIGN.md.
//!
//! v1 skeleton note: the modules (`notebook`, `convert`, `sync`,
//! `snippets`) are the app's API surface for the coming tranches;
//! parts of them are not wired into the UI yet, hence the crate-level
//! dead-code allowance. It should shrink as tranches land.
#![allow(dead_code)]

mod branding;
mod convert;
mod editor;
mod notebook;
mod snippets;
mod sync;
mod theme;

use editor::Editor;
use gtk4::{gio, glib, prelude::*};
use libadwaita as adw;
use libadwaita::prelude::{AlertDialogExt, AlertDialogExtManual};
use notebook::{Notebook, Page};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use sync::{StubSync, SyncEngine};

fn main() -> glib::ExitCode {
    let app = adw::Application::builder()
        .application_id(branding::APP_ID)
        .build();
    app.connect_activate(build_ui);
    // Empty args: Dykem parses its own CLI (notebook dir) from
    // env::args; handing argv to GTK makes it treat the directory
    // as a file to open.
    app.run_with_args::<&str>(&[])
}

/// Notebook directory: first CLI arg, else $DYKEM_NOTEBOOK,
/// else ~/Notes.
fn notebook_dir(app: &adw::Application) -> PathBuf {
    let args: Vec<String> = std::env::args().collect();
    if let Some(dir) = args.get(1) {
        return PathBuf::from(dir);
    }
    if let Ok(dir) = std::env::var("DYKEM_NOTEBOOK") {
        return PathBuf::from(dir);
    }
    let _ = app;
    glib::home_dir().join("Notes")
}

fn build_ui(app: &adw::Application) {
    let _theme = theme::watch();
    let dir = notebook_dir(app);
    ensure_sample_notebook(&dir);
    let notebook = Rc::new(Notebook::open(&dir).expect("open notebook"));
    let sync: Rc<dyn SyncEngine> = Rc::new(StubSync);
    let current: Rc<RefCell<Option<Page>>> = Rc::new(RefCell::new(None));

    let editor = Rc::new(Editor::new());

    // Sidebar: page tree as an indented list (v1 skeleton; a real
    // TreeListModel lands with the navigation tranche).
    let list = Rc::new(gtk4::ListBox::new());
    list.set_selection_mode(gtk4::SelectionMode::Single);
    populate_page_list(&list, &notebook);

    let sync_label = gtk4::Label::new(Some(&format!("sync: {:?}", sync.status())));
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new(
        &notebook.name,
        branding::DISPLAY_NAME,
    )));
    let save_button = gtk4::Button::with_label("Save");
    header.pack_end(&save_button);
    header.pack_end(&sync_label);

    let sidebar_scroll = gtk4::ScrolledWindow::builder()
        .child(list.as_ref())
        .width_request(240)
        .build();
    let editor_scroll = gtk4::ScrolledWindow::builder()
        .child(&editor.view)
        .vexpand(true)
        .hexpand(true)
        .build();
    let panes = gtk4::Paned::new(gtk4::Orientation::Horizontal);
    panes.set_start_child(Some(&sidebar_scroll));
    panes.set_end_child(Some(&editor_scroll));
    panes.set_position(240);

    let root_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    root_box.append(&header);
    root_box.append(&panes);

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title(branding::DISPLAY_NAME)
        .default_width(1100)
        .default_height(700)
        .content(&root_box)
        .build();

    // Page selection loads the page.
    list.connect_row_selected({
        let editor = editor.clone();
        let notebook = notebook.clone();
        let current = current.clone();
        move |_, row| {
            let Some(row) = row else { return };
            let path = PathBuf::from(row.widget_name().as_str());
            if let Some(page) = notebook.pages().into_iter().find(|p| p.path == path) {
                if let Ok(text) = notebook.read_page(&page) {
                    editor.set_text(&text);
                    *current.borrow_mut() = Some(page);
                }
            }
        }
    });

    // Save: write the buffer (raw Markdown) back to the page file,
    // then hand off to the sync engine.
    let do_save = {
        let editor = editor.clone();
        let notebook = notebook.clone();
        let current = current.clone();
        let sync = sync.clone();
        let sync_label = sync_label.clone();
        move || {
            if let Some(page) = current.borrow().as_ref() {
                if notebook.write_page(page, &editor.text()).is_ok() {
                    let _ = sync.push();
                    sync_label.set_text(&format!("sync: {:?}", sync.status()));
                }
            }
        }
    };
    save_button.connect_clicked({
        let do_save = do_save.clone();
        move |_| do_save()
    });
    let save_action = gio::SimpleAction::new("save", None);
    save_action.connect_activate(move |_, _| do_save());
    app.add_action(&save_action);
    app.set_accels_for_action("app.save", &["<Control>s"]);

    // New Page: prompt for a title, create the page, and open it.
    let new_page_button = gtk4::Button::with_label("New Page");
    header.pack_start(&new_page_button);
    new_page_button.connect_clicked({
        let notebook = notebook.clone();
        let list = list.clone();
        let window = window.clone();
        move |_| show_new_page_dialog(&window, &notebook, &list)
    });

    // Open the first page, if any.
    if let Some(first) = list.row_at_index(0) {
        list.select_row(Some(&first));
    }

    window.present();
    // Keep the theme watcher alive for the app's lifetime.
    std::mem::forget(_theme);
}

/// (Re)build the sidebar rows from the notebook's current pages.
fn populate_page_list(list: &gtk4::ListBox, notebook: &Notebook) {
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    for page in notebook.pages() {
        let label = gtk4::Label::new(Some(&format!("{}{}", "  ".repeat(page.depth), page.title)));
        label.set_xalign(0.0);
        let row = gtk4::ListBoxRow::new();
        row.set_child(Some(&label));
        row.set_widget_name(&page.path.to_string_lossy());
        list.append(&row);
    }
}

/// Select the sidebar row for `path`, if present. Fires the list's
/// selection handler, which loads the page into the editor.
fn select_page_row(list: &gtk4::ListBox, path: &Path) {
    let target = path.to_string_lossy().into_owned();
    let mut index = 0;
    while let Some(row) = list.row_at_index(index) {
        if row.widget_name().as_str() == target {
            list.select_row(Some(&row));
            return;
        }
        index += 1;
    }
}

/// Ask for a page title and create the page, then rebuild the
/// sidebar and open the new page in the editor.
fn show_new_page_dialog(
    window: &adw::ApplicationWindow,
    notebook: &Rc<Notebook>,
    list: &Rc<gtk4::ListBox>,
) {
    let entry = gtk4::Entry::builder()
        .placeholder_text("Page title")
        .activates_default(true)
        .build();
    let dialog = adw::AlertDialog::builder()
        .heading("New Page")
        .body("Use : or / for subfolders, e.g. Projects:Ideas.")
        .extra_child(&entry)
        .build();
    dialog.add_response("cancel", "Cancel");
    dialog.add_response("create", "Create");
    dialog.set_response_appearance("create", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("create"));
    dialog.set_close_response("cancel");

    let notebook = notebook.clone();
    let list = list.clone();
    let parent = window.clone();
    let window = window.clone();
    dialog.choose(Some(&parent), None::<&gio::Cancellable>, move |response| {
        if response != "create" {
            return;
        }
        match notebook.create_page(&entry.text()) {
            Ok(page) => {
                populate_page_list(&list, &notebook);
                select_page_row(&list, &page.path);
            }
            Err(e) => show_error_dialog(&window, &format!("Could not create the page: {e}")),
        }
    });
}

/// Show a simple error message.
fn show_error_dialog(window: &adw::ApplicationWindow, message: &str) {
    let dialog = adw::AlertDialog::builder()
        .heading("Something went wrong")
        .body(message)
        .build();
    dialog.add_response("ok", "OK");
    dialog.set_default_response(Some("ok"));
    dialog.set_close_response("ok");
    dialog.choose(Some(window), None::<&gio::Cancellable>, |_| {});
}

/// Sample content for the seeded home page.
const SAMPLE_HOME: &str = "# Home\n\nWelcome to **Dykem**. Type Markdown and watch it *convert* as you write.\n\n- plain files on disk\n- `git` sync\n- the snippets vault lives in the `Snippets` folder\n";

/// What seeding still needs to write for a notebook, decided purely
/// from two facts about it so the decision is unit-testable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SeedPlan {
    write_config: bool,
    write_home: bool,
}

/// A notebook is uninitialized when it has no config file yet; it
/// needs a starter page when it contains no pages at all. A notebook
/// directory that already exists (for example because another tool
/// created it) is seeded exactly like a fresh one; existing files
/// are never overwritten.
fn seed_plan(config_exists: bool, has_pages: bool) -> SeedPlan {
    SeedPlan {
        write_config: !config_exists,
        write_home: !has_pages,
    }
}

/// Does the notebook contain any `.md` pages? Mirrors the scan in
/// `notebook::Notebook::pages`: hidden files and directories are
/// skipped.
fn notebook_has_pages(dir: &Path) -> bool {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "md") {
                return true;
            }
        }
    }
    false
}

/// First run: seed an uninitialized notebook so the app opens on
/// something real. Creates the config file when it is missing and a
/// sample home page when the notebook has no pages; never overwrites
/// anything that is already there.
fn ensure_sample_notebook(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    let config_path = dir.join(branding::CONFIG_DIR).join("notebook.toml");
    let plan = seed_plan(config_path.exists(), notebook_has_pages(dir));
    if plan.write_config {
        let _ = std::fs::create_dir_all(dir.join(branding::CONFIG_DIR));
        if !config_path.exists() {
            let _ = std::fs::write(&config_path, "name = \"Notes\"\n");
        }
    }
    if plan.write_home {
        let home_path = dir.join("Home.md");
        if !home_path.exists() {
            let _ = std::fs::write(&home_path, SAMPLE_HOME);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!("dykem-seed-{tag}-{}-{n}", std::process::id()))
    }

    // --- the pure seeding decision ---

    #[test]
    fn seed_plan_missing_dir() {
        // A directory that does not exist yet has neither a config
        // file nor pages: seed both.
        assert_eq!(
            seed_plan(false, false),
            SeedPlan {
                write_config: true,
                write_home: true
            }
        );
    }

    #[test]
    fn seed_plan_existing_uninitialized_dir() {
        // The bug case: the directory already exists (created by
        // another tool) but holds no config and no pages. Same plan
        // as a missing directory.
        assert_eq!(
            seed_plan(false, false),
            SeedPlan {
                write_config: true,
                write_home: true
            }
        );
    }

    #[test]
    fn seed_plan_initialized_notebook() {
        assert_eq!(
            seed_plan(true, true),
            SeedPlan {
                write_config: false,
                write_home: false
            }
        );
    }

    #[test]
    fn seed_plan_pages_without_config() {
        assert_eq!(
            seed_plan(false, true),
            SeedPlan {
                write_config: true,
                write_home: false
            }
        );
    }

    // --- seeding on disk ---

    #[test]
    fn seed_missing_dir_creates_config_and_home() {
        let dir = temp_dir("missing");
        let _ = std::fs::remove_dir_all(&dir);
        ensure_sample_notebook(&dir);
        assert!(dir
            .join(branding::CONFIG_DIR)
            .join("notebook.toml")
            .exists());
        let home = std::fs::read_to_string(dir.join("Home.md")).unwrap();
        assert!(home.contains("Snippets"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn seed_existing_uninitialized_dir() {
        // The bug case on disk: the directory exists and holds an
        // unrelated folder, but no config and no pages.
        let dir = temp_dir("uninit");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Snippets")).unwrap();
        std::fs::write(dir.join("Snippets").join("snippets.toml"), "x = 1\n").unwrap();
        ensure_sample_notebook(&dir);
        assert!(dir
            .join(branding::CONFIG_DIR)
            .join("notebook.toml")
            .exists());
        assert!(dir.join("Home.md").exists());
        // The pre-existing content is untouched.
        assert_eq!(
            std::fs::read_to_string(dir.join("Snippets").join("snippets.toml")).unwrap(),
            "x = 1\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn seed_initialized_notebook_changes_nothing() {
        let dir = temp_dir("init");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(branding::CONFIG_DIR)).unwrap();
        std::fs::write(
            dir.join(branding::CONFIG_DIR).join("notebook.toml"),
            "name = \"Mine\"\n",
        )
        .unwrap();
        std::fs::write(dir.join("Home.md"), "# My own home\n").unwrap();
        ensure_sample_notebook(&dir);
        assert_eq!(
            std::fs::read_to_string(dir.join(branding::CONFIG_DIR).join("notebook.toml")).unwrap(),
            "name = \"Mine\"\n"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("Home.md")).unwrap(),
            "# My own home\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn seed_pages_without_config_adds_config_only() {
        let dir = temp_dir("pages");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Projects")).unwrap();
        std::fs::write(dir.join("Projects").join("Niello.md"), "# Niello\n").unwrap();
        ensure_sample_notebook(&dir);
        assert!(dir
            .join(branding::CONFIG_DIR)
            .join("notebook.toml")
            .exists());
        assert!(!dir.join("Home.md").exists());
        assert_eq!(
            std::fs::read_to_string(dir.join("Projects").join("Niello.md")).unwrap(),
            "# Niello\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
