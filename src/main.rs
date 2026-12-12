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
    let list = gtk4::ListBox::new();
    list.set_selection_mode(gtk4::SelectionMode::Single);
    for page in notebook.pages() {
        let label = gtk4::Label::new(Some(&format!("{}{}", "  ".repeat(page.depth), page.title)));
        label.set_xalign(0.0);
        let row = gtk4::ListBoxRow::new();
        row.set_child(Some(&label));
        row.set_widget_name(&page.path.to_string_lossy());
        list.append(&row);
    }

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
        .child(&list)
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

    // Open the first page, if any.
    if let Some(first) = list.row_at_index(0) {
        list.select_row(Some(&first));
    }

    window.present();
    // Keep the theme watcher alive for the app's lifetime.
    std::mem::forget(_theme);
}

/// First run: create a tiny sample notebook so the app opens on
/// something real (and the Snippets vault shape is visible).
fn ensure_sample_notebook(dir: &Path) {
    if dir.exists() {
        return;
    }
    let _ = std::fs::create_dir_all(dir.join(branding::CONFIG_DIR));
    let _ = std::fs::write(
        dir.join(branding::CONFIG_DIR).join("notebook.toml"),
        "name = \"Notes\"\n",
    );
    let _ = std::fs::write(
        dir.join("Home.md"),
        "# Home\n\nWelcome to **Dykem**. Type Markdown and watch it *convert* as you write.\n\n- plain files on disk\n- `git` sync\n- the snippets vault is `snippets.toml` at the notebook root\n",
    );
    let _ = std::fs::write(
        dir.join("snippets.toml"),
        "[[snippet]]\nkey = \"personal-email\"\ntitle = \"Personal email\"\nvalue = \"you@example.com\"\ntags = [\"email\"]\n",
    );
}
