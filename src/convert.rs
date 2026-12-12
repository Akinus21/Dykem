//! Pure, GTK-free live-conversion analysis.
//!
//! The editor keeps the raw Markdown source in the text buffer at all
//! times. This module classifies a line and returns the spans that should
//! be *styled*, plus the ranges of the markup characters themselves,
//! which the editor hides except on the cursor line (Typora behaviour).
//! Because this module never touches GTK, it is fully unit-testable.

use std::ops::Range;

/// What a line is, structurally.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Heading(u8), // 1..=6
    ListItem,
    BlockQuote,
    CodeFence,
    Paragraph,
}

/// Inline style to apply to a span of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanKind {
    Bold,
    Italic,
    Code,
    LinkText,
}

/// Analysis of one line of Markdown source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineAnalysis {
    pub kind: LineKind,
    /// Styled content spans (byte ranges within the line).
    pub spans: Vec<(Range<usize>, SpanKind)>,
    /// Byte ranges of markup characters (`#`, `**`, backticks, the
    /// marker of a list item, link destinations…). The editor hides
    /// these off the cursor line.
    pub markup: Vec<Range<usize>>,
}

/// Classify a line and find its block-level markup.
pub fn analyze_line(line: &str) -> LineAnalysis {
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();

    // Code fence: ``` or ~~~
    if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
        let mut a = LineAnalysis {
            kind: LineKind::CodeFence,
            spans: Vec::new(),
            markup: Vec::new(),
        };
        a.markup.push(indent..indent + 3);
        return a;
    }

    // ATX heading: 1-6 '#' followed by space.
    let hashes = trimmed.chars().take_while(|&c| c == '#').count();
    if (1..=6).contains(&hashes) && trimmed.as_bytes().get(hashes) == Some(&b' ') {
        let mut a = LineAnalysis {
            kind: LineKind::Heading(hashes as u8),
            spans: Vec::new(),
            markup: Vec::new(),
        };
        a.markup.push(indent..indent + hashes + 1);
        a.spans = analyze_inline(line, indent + hashes + 1, &mut a.markup);
        return a;
    }

    // Block quote.
    if trimmed.starts_with("> ") {
        let mut a = LineAnalysis {
            kind: LineKind::BlockQuote,
            spans: Vec::new(),
            markup: Vec::new(),
        };
        a.markup.push(indent..indent + 2);
        a.spans = analyze_inline(line, indent + 2, &mut a.markup);
        return a;
    }

    // List item: "- ", "* ", "+ ", or "1. " / "1) ".
    if let Some(marker_len) = list_marker_len(trimmed) {
        let mut a = LineAnalysis {
            kind: LineKind::ListItem,
            spans: Vec::new(),
            markup: Vec::new(),
        };
        a.markup.push(indent..indent + marker_len);
        a.spans = analyze_inline(line, indent + marker_len, &mut a.markup);
        return a;
    }

    let mut markup = Vec::new();
    let spans = analyze_inline(line, 0, &mut markup);
    LineAnalysis {
        kind: LineKind::Paragraph,
        spans,
        markup,
    }
}

/// Length of a list marker including the trailing space, if the
/// (left-trimmed) line starts with one.
fn list_marker_len(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    match b.first()? {
        b'-' | b'*' | b'+' if b.get(1) == Some(&b' ') => Some(2),
        c if c.is_ascii_digit() => {
            let digits = s.chars().take_while(|c| c.is_ascii_digit()).count();
            match b.get(digits) {
                Some(b'.') | Some(b')') if b.get(digits + 1) == Some(&b' ') => Some(digits + 2),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Find inline spans (`**bold**`, `*italic*`, `` `code` ``,
/// `[[Wiki Link]]`, `[text](url)`) in `line` starting at byte `from`.
/// Appends the markup ranges to `markup` and returns the content spans.
pub fn analyze_inline(
    line: &str,
    from: usize,
    markup: &mut Vec<Range<usize>>,
) -> Vec<(Range<usize>, SpanKind)> {
    let mut spans = Vec::new();
    let bytes = line.as_bytes();
    let mut i = from;
    while i < bytes.len() {
        match bytes[i] {
            b'`' => {
                if let Some(end) = find_byte(bytes, i + 1, b'`') {
                    markup.push(i..i + 1);
                    markup.push(end..end + 1);
                    spans.push((i + 1..end, SpanKind::Code));
                    i = end + 1;
                } else {
                    i += 1;
                }
            }
            b'*' if bytes.get(i + 1) == Some(&b'*') => {
                if let Some(end) = find_seq(bytes, i + 2, b"**") {
                    markup.push(i..i + 2);
                    markup.push(end..end + 2);
                    spans.push((i + 2..end, SpanKind::Bold));
                    i = end + 2;
                } else {
                    i += 1;
                }
            }
            b'*' | b'_' => {
                let delim = bytes[i];
                if let Some(end) = find_byte(bytes, i + 1, delim) {
                    if end > i + 1 {
                        markup.push(i..i + 1);
                        markup.push(end..end + 1);
                        spans.push((i + 1..end, SpanKind::Italic));
                        i = end + 1;
                        continue;
                    }
                }
                i += 1;
            }
            b'[' if bytes.get(i + 1) == Some(&b'[') => {
                // Wiki link [[Page]] — the whole thing is link text.
                if let Some(end) = find_seq(bytes, i + 2, b"]]") {
                    markup.push(i..i + 2);
                    markup.push(end..end + 2);
                    spans.push((i + 2..end, SpanKind::LinkText));
                    i = end + 2;
                } else {
                    i += 1;
                }
            }
            b'[' => {
                // Markdown link [text](dest): text styled, dest is markup.
                if let Some(close) = find_byte(bytes, i + 1, b']') {
                    if bytes.get(close + 1) == Some(&b'(') {
                        if let Some(paren) = find_byte(bytes, close + 2, b')') {
                            markup.push(i..i + 1);
                            markup.push(close..paren + 1);
                            spans.push((i + 1..close, SpanKind::LinkText));
                            i = paren + 1;
                            continue;
                        }
                    }
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    spans
}

fn find_byte(bytes: &[u8], from: usize, needle: u8) -> Option<usize> {
    bytes[from..]
        .iter()
        .position(|&b| b == needle)
        .map(|p| p + from)
}

fn find_seq(bytes: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    if bytes.len() < needle.len() || from > bytes.len() - needle.len() {
        return None;
    }
    (from..=bytes.len() - needle.len()).find(|&i| &bytes[i..i + needle.len()] == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heading() {
        let a = analyze_line("## Hello **world**");
        assert_eq!(a.kind, LineKind::Heading(2));
        assert_eq!(a.markup[0], 0..3);
        assert!(a.spans.contains(&(11..16, SpanKind::Bold)));
    }

    #[test]
    fn not_a_heading_without_space() {
        assert_eq!(analyze_line("#tag").kind, LineKind::Paragraph);
    }

    #[test]
    fn unordered_and_ordered_lists() {
        assert_eq!(analyze_line("- item").kind, LineKind::ListItem);
        assert_eq!(analyze_line("3. item").kind, LineKind::ListItem);
        assert_eq!(analyze_line("3) item").kind, LineKind::ListItem);
        assert_eq!(analyze_line("-item").kind, LineKind::Paragraph);
    }

    #[test]
    fn inline_code_and_italic() {
        let mut m = Vec::new();
        let spans = analyze_inline("run `make` *now*", 0, &mut m);
        assert!(spans.contains(&(5..9, SpanKind::Code)));
        assert!(spans.contains(&(12..15, SpanKind::Italic)));
    }

    #[test]
    fn wiki_link() {
        let mut m = Vec::new();
        let spans = analyze_inline("see [[Projects:Niello]] end", 0, &mut m);
        assert!(spans.contains(&(6..21, SpanKind::LinkText)));
        assert_eq!(m, vec![4..6, 21..23]);
    }

    #[test]
    fn unclosed_markup_is_plain() {
        let mut m = Vec::new();
        let spans = analyze_inline("a **bold claim", 0, &mut m);
        assert!(spans.is_empty());
        assert!(m.is_empty());
    }
}
