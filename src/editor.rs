//! The page editor: a GtkTextView whose buffer always holds raw
//! Markdown, styled live by the conversion engine (`convert.rs`).
//!
//! Rendering is tags only — the source text is never rewritten, so
//! saving is "write the buffer" and a styling bug cannot corrupt a
//! note. Markup characters are hidden by an `invisible` tag on every
//! line except the one the cursor is on, where they are revealed for
//! editing (Typora behaviour).

use crate::convert::{analyze_line, LineKind, SpanKind};
use gtk4::{glib, prelude::*, TextBuffer, TextTag, TextView};
use std::cell::Cell;
use std::rc::Rc;

pub struct Editor {
    pub view: TextView,
    pub buffer: TextBuffer,
    tags: Tags,
}

struct Tags {
    headings: Vec<TextTag>,
    bold: TextTag,
    italic: TextTag,
    code: TextTag,
    link: TextTag,
    markup: TextTag,
    quote: TextTag,
    all: Vec<TextTag>,
}

impl Editor {
    pub fn new() -> Editor {
        let buffer = TextBuffer::new(None);
        let tags = Tags::create(&buffer);
        let view = TextView::with_buffer(&buffer);
        view.set_wrap_mode(gtk4::WrapMode::WordChar);
        view.set_left_margin(12);
        view.set_right_margin(12);
        view.set_top_margin(12);
        view.set_bottom_margin(12);
        view.set_monospace(false);

        let editor_tags = tags.all.clone();
        let cursor_line = Rc::new(Cell::new(0i32));

        // Restyle the edited line as you type (markup revealed: the
        // cursor is on it).
        buffer.connect_changed({
            let tags = clone_tags(&editor_tags);
            move |buf| {
                let line = buf.cursor_position_line();
                style_line(buf, &tags, line, true);
            }
        });

        // When the cursor moves lines: hide markup on the line left
        // behind (the "conversion" moment), reveal it on the new line.
        buffer.connect_notify_local(Some("cursor-position"), {
            let tags = editor_tags.clone();
            let cursor_line = cursor_line.clone();
            move |buf, _| {
                let line = buf.cursor_position_line();
                let prev = cursor_line.replace(line);
                if prev != line {
                    style_line(buf, &tags, prev, false);
                    style_line(buf, &tags, line, true);
                }
            }
        });

        Editor {
            view,
            buffer,
            tags: Tags::create_empty(),
        }
        .with_tags(tags)
    }

    fn with_tags(mut self, tags: Tags) -> Editor {
        self.tags = tags;
        self
    }

    /// Load raw Markdown into the editor and style every line
    /// (markup hidden except on the cursor line).
    pub fn set_text(&self, text: &str) {
        self.buffer.set_text(text);
        let cursor = self.buffer.cursor_position_line();
        for line in 0..self.buffer.line_count() {
            style_line(&self.buffer, &self.tags.all, line, line == cursor);
        }
    }

    /// The current raw Markdown source.
    pub fn text(&self) -> String {
        let (start, end) = self.buffer.bounds();
        self.buffer.text(&start, &end, false).to_string()
    }
}

// The Tags struct doubles as its own handle list; `all` is what the
// styling pass actually uses. This constructor dance keeps `Editor`
// simple while tags are created against the buffer's tag table.
fn clone_tags(tags: &[TextTag]) -> Vec<TextTag> {
    tags.to_vec()
}

trait CursorLine {
    fn cursor_position_line(&self) -> i32;
}
impl CursorLine for TextBuffer {
    fn cursor_position_line(&self) -> i32 {
        self.iter_at_offset(self.cursor_position()).line()
    }
}

impl Tags {
    fn create(buffer: &TextBuffer) -> Tags {
        let table = buffer.tag_table();
        let mk = |name: &str| -> TextTag {
            let tag = TextTag::new(Some(name));
            table.add(&tag);
            tag
        };
        let mut headings = Vec::new();
        for (i, scale) in [1.9, 1.6, 1.35, 1.2, 1.1, 1.0].iter().enumerate() {
            let tag = mk(&format!("heading{}", i + 1));
            tag.set_weight(700);
            tag.set_scale(*scale);
            headings.push(tag);
        }
        let bold = mk("bold");
        bold.set_weight(700);
        let italic = mk("italic");
        italic.set_style(gtk4::pango::Style::Italic);
        let code = mk("code");
        code.set_family(Some("monospace"));
        let link = mk("link");
        link.set_underline(gtk4::pango::Underline::Single);
        let markup = mk("markup");
        markup.set_invisible(true);
        let quote = mk("quote");
        quote.set_style(gtk4::pango::Style::Italic);

        let mut all = headings.clone();
        all.extend([
            bold.clone(),
            italic.clone(),
            code.clone(),
            link.clone(),
            markup.clone(),
            quote.clone(),
        ]);
        Tags {
            headings,
            bold,
            italic,
            code,
            link,
            markup,
            quote,
            all,
        }
    }

    fn create_empty() -> Tags {
        // Placeholder replaced by `with_tags` immediately in `new`.
        Tags {
            headings: Vec::new(),
            bold: TextTag::new(Some("unused-bold")),
            italic: TextTag::new(Some("unused-italic")),
            code: TextTag::new(Some("unused-code")),
            link: TextTag::new(Some("unused-link")),
            markup: TextTag::new(Some("unused-markup")),
            quote: TextTag::new(Some("unused-quote")),
            all: Vec::new(),
        }
    }
}

/// Apply conversion styling to one line. `reveal_markup` shows the
/// markup characters (cursor line); otherwise they are hidden.
fn style_line(buffer: &TextBuffer, tags: &[TextTag], line: i32, reveal_markup: bool) {
    if line < 0 || line >= buffer.line_count() {
        return;
    }
    let start = match buffer.iter_at_line(line) {
        Some(it) => it,
        None => return,
    };
    let mut end = start;
    if !end.ends_line() {
        end.forward_to_line_end();
    }
    for tag in tags {
        buffer.remove_tag(tag, &start, &end);
    }
    let text = buffer.text(&start, &end, false).to_string();
    let analysis = analyze_line(&text);
    let base = start.offset();

    let apply = |buffer: &TextBuffer, tag_name: &str, from: i32, to: i32| {
        if to <= from {
            return;
        }
        if let Some(tag) = buffer.tag_table().lookup(tag_name) {
            let s = buffer.iter_at_offset(from);
            let e = buffer.iter_at_offset(to);
            buffer.apply_tag(&tag, &s, &e);
        }
    };

    match analysis.kind {
        LineKind::Heading(level) => {
            apply(
                buffer,
                &format!("heading{}", level),
                base,
                base + text.len() as i32,
            );
        }
        LineKind::BlockQuote => {
            apply(buffer, "quote", base, base + text.len() as i32);
        }
        _ => {}
    }
    for (range, kind) in &analysis.spans {
        let name = match kind {
            SpanKind::Bold => "bold",
            SpanKind::Italic => "italic",
            SpanKind::Code => "code",
            SpanKind::LinkText => "link",
        };
        apply(
            buffer,
            name,
            base + range.start as i32,
            base + range.end as i32,
        );
    }
    if !reveal_markup {
        for range in &analysis.markup {
            apply(
                buffer,
                "markup",
                base + range.start as i32,
                base + range.end as i32,
            );
        }
    }
    let _ = glib::Propagation::Proceed;
}
