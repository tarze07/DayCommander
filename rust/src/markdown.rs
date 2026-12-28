//! Markdown for the viewer (F3): tables are drawn with frame lines and aligned columns,
//! code blocks get a frame with their language and syntax colours, headings are underlined,
//! and inline `code`, **bold** and links are shown without their markers.
//!
//! Lines are not wrapped: the viewer scrolls sideways, and its search works on what is shown.

use crate::format::width;
use crate::highlight::{self, Kind, Lex, Span, State};

/// The text as shown, line by line, with the colours of each line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rendered {
    pub lines: Vec<String>,
    pub spans: Vec<Vec<Span>>,
}

impl Rendered {
    fn push(&mut self, text: String, spans: Vec<Span>) {
        self.lines.push(text);
        self.spans.push(spans);
    }
}

/// A line being built from pieces, keeping the spans in character positions.
#[derive(Default)]
struct Line {
    text: String,
    len: usize,
    spans: Vec<Span>,
}

impl Line {
    fn add(&mut self, text: &str, kind: Kind) {
        let n = text.chars().count();
        if kind != Kind::Normal && n > 0 {
            self.spans.push((self.len, self.len + n, kind));
        }
        self.text.push_str(text);
        self.len += n;
    }

    /// Text with its own spans (from [`inline`] or the highlighter).
    fn add_spanned(&mut self, text: &str, spans: &[Span]) {
        for &(s, e, k) in spans {
            self.spans.push((self.len + s, self.len + e, k));
        }
        self.text.push_str(text);
        self.len += text.chars().count();
    }

    fn pad(&mut self, cols: usize) {
        self.add(&" ".repeat(cols), Kind::Normal);
    }

    fn done(self, out: &mut Rendered) {
        out.push(self.text, self.spans);
    }
}

pub fn render(source: &[String]) -> Rendered {
    let mut out = Rendered::default();
    let mut i = 0;
    while i < source.len() {
        let line = &source[i];
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();

        // Code blocks: ``` or ~~~ (up to three spaces in).
        if indent <= 3 && (trimmed.starts_with("```") || trimmed.starts_with("~~~")) {
            let mark = trimmed.chars().next().unwrap_or('`');
            let info = trimmed.trim_start_matches(mark).trim();
            let name = info.split(|c: char| c.is_whitespace() || c == ',' || c == '{').next().unwrap_or("");
            let mut end = i + 1;
            while end < source.len() && !source[end].trim_start().starts_with(&mark.to_string().repeat(3)) {
                end += 1;
            }
            code_block(&mut out, name, &source[i + 1..end]);
            i = end + 1;
            continue;
        }

        // Tables: a row with pipes followed by a |---|:---:| line.
        if line.contains('|') && i + 1 < source.len() && is_separator(&source[i + 1]) {
            let mut end = i + 2;
            while end < source.len() && source[end].contains('|') && !source[end].trim().is_empty() {
                end += 1;
            }
            table(&mut out, &source[i], &source[i + 1], &source[i + 2..end]);
            i = end;
            continue;
        }

        // Headings: "# Title" and the underlined (setext) kind.
        if let Some(level) = heading_level(trimmed) {
            let text = trimmed[level..].trim().trim_end_matches('#').trim_end();
            heading(&mut out, text, level);
            i += 1;
            continue;
        }
        if !trimmed.is_empty() && i + 1 < source.len() && !is_list_item(trimmed) {
            let next = source[i + 1].trim();
            if next.len() >= 2 && (next.chars().all(|c| c == '=') || next.chars().all(|c| c == '-')) {
                heading(&mut out, trimmed.trim_end(), if next.starts_with('=') { 1 } else { 2 });
                i += 2;
                continue;
            }
        }

        // A rule: ---, ***, ___.
        let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
        if compact.len() >= 3 && ["-", "*", "_"].iter().any(|m| compact.chars().all(|c| c.to_string() == *m)) {
            let mut l = Line::default();
            l.add(&"─".repeat(60), Kind::Border);
            l.done(&mut out);
            i += 1;
            continue;
        }

        // Quotes, lists, plain text.
        let mut l = Line::default();
        l.pad(indent);
        if let Some(rest) = trimmed.strip_prefix('>') {
            let mut rest = rest;
            let mut depth = 1;
            while let Some(r) = rest.trim_start().strip_prefix('>') {
                rest = r;
                depth += 1;
            }
            l.add(&"│ ".repeat(depth), Kind::Border);
            let (text, spans) = inline(rest.trim_start(), true);
            let start = l.len;
            l.add_spanned(&text, &spans);
            l.spans.insert(0, (start, l.len, Kind::Quote));
        } else if let Some((marker, rest)) = list_item(trimmed) {
            l.add(&marker, Kind::ListMark);
            let (text, spans) = inline(rest, true);
            l.add_spanned(&text, &spans);
        } else {
            let (text, spans) = inline(trimmed, true);
            l.add_spanned(&text, &spans);
        }
        l.done(&mut out);
        i += 1;
    }
    out
}

fn heading_level(trimmed: &str) -> Option<usize> {
    let level = trimmed.chars().take_while(|&c| c == '#').count();
    let after = trimmed.chars().nth(level);
    ((1..=6).contains(&level) && (after.is_none() || after == Some(' '))).then_some(level)
}

fn heading(out: &mut Rendered, text: &str, level: usize) {
    let (text, mut spans) = inline(text, true);
    let n = text.chars().count();
    spans.insert(0, (0, n, Kind::Heading));
    let w = width(&text).max(3);
    out.push(text, spans);
    match level {
        1 => out.push("═".repeat(w), vec![(0, w, Kind::Heading)]),
        2 => out.push("─".repeat(w), vec![(0, w, Kind::Heading)]),
        _ => {}
    }
}

fn is_list_item(trimmed: &str) -> bool {
    list_item(trimmed).is_some()
}

/// "- x" → ("• ", "x"); "- [x] y" → ("[x] ", "y"); "2. z" → ("2. ", "z").
fn list_item(trimmed: &str) -> Option<(String, &str)> {
    for bullet in ["- ", "* ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(bullet) {
            for (task, shown) in [("[ ] ", "[ ] "), ("[x] ", "[x] "), ("[X] ", "[x] ")] {
                if let Some(r) = rest.strip_prefix(task) {
                    return Some((format!("• {shown}"), r));
                }
            }
            return Some(("• ".into(), rest));
        }
    }
    let digits = trimmed.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && digits < 10 {
        let rest = &trimmed[digits..];
        if rest.starts_with(". ") || rest.starts_with(") ") {
            return Some((format!("{} ", &trimmed[..digits + 1]), &rest[2..]));
        }
    }
    None
}

/// Inline markup: `code`, **bold** / __bold__, [links](url), ![images](src), <urls>, \escapes.
/// With `urls`, a link's address follows its text in brackets.
pub fn inline(text: &str, urls: bool) -> (String, Vec<Span>) {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut l = Line::default();
    let find = |from: usize, pat: &[char]| (from..n).find(|&k| chars[k..].starts_with(pat));
    let mut i = 0;
    while i < n {
        let c = chars[i];
        if c == '\\' && i + 1 < n && chars[i + 1].is_ascii_punctuation() {
            l.add(&chars[i + 1].to_string(), Kind::Normal);
            i += 2;
            continue;
        }
        if c == '`' {
            let ticks = chars[i..].iter().take_while(|&&t| t == '`').count();
            let fence: Vec<char> = vec!['`'; ticks];
            if let Some(k) = find(i + ticks, &fence) {
                let code: String = chars[i + ticks..k].iter().collect();
                l.add(code.trim(), Kind::Code);
                i = k + ticks;
                continue;
            }
        }
        if (c == '*' || c == '_')
            && i + 1 < n
            && chars[i + 1] == c
            && let Some(k) = find(i + 2, &[c, c]).filter(|&k| k > i + 2)
        {
            let inner: String = chars[i + 2..k].iter().collect();
            let (t, s) = inline(&inner, urls);
            let start = l.len;
            l.add_spanned(&t, &s);
            l.spans.insert(0, (start, l.len, Kind::Emphasis));
            i = k + 2;
            continue;
        }
        let image = c == '!' && i + 1 < n && chars[i + 1] == '[';
        if c == '[' || image {
            let open = if image { i + 1 } else { i };
            if let Some(close) = find(open + 1, &[']'])
                && close + 1 < n
                && chars[close + 1] == '('
                && let Some(end) = find(close + 2, &[')'])
            {
                let label: String = chars[open + 1..close].iter().collect();
                let url: String = chars[close + 2..end].iter().collect();
                let url = url.split_whitespace().next().unwrap_or("").to_string();
                if image {
                    l.add(&format!("[image: {label}]"), Kind::Link);
                } else {
                    let (t, _) = inline(&label, false);
                    l.add(&t, Kind::Link);
                    if urls && !url.is_empty() && url != t {
                        l.add(&format!(" ({url})"), Kind::Comment);
                    }
                }
                i = end + 1;
                continue;
            }
        }
        if c == '<'
            && let Some(end) = find(i + 1, &['>'])
        {
            let inside: String = chars[i + 1..end].iter().collect();
            if inside.starts_with("http://") || inside.starts_with("https://") || inside.starts_with("mailto:") {
                l.add(&inside, Kind::Link);
                i = end + 1;
                continue;
            }
        }
        l.add(&c.to_string(), Kind::Normal);
        i += 1;
    }
    (l.text, l.spans)
}

/// A code block in a frame, with its language at the top and syntax colours inside.
fn code_block(out: &mut Rendered, name: &str, code: &[String]) {
    let lang = highlight::by_name(name);
    let label = if name.is_empty() { String::new() } else { format!(" {name} ") };
    let inner = code.iter().map(|l| width(l)).max().unwrap_or(0).max(width(&label) + 2).max(20);

    let mut top = Line::default();
    top.add("┌─", Kind::Border);
    top.add(&label, Kind::Heading);
    top.add(&"─".repeat(inner + 1 - width(&label)), Kind::Border);
    top.add("┐", Kind::Border);
    top.done(out);

    let mut state = State::Code(Lex::Normal);
    for text in code {
        let mut l = Line::default();
        l.add("│ ", Kind::Border);
        match lang {
            Some(lang) => {
                let (spans, next) = highlight::line(lang, text, state);
                state = next;
                l.add_spanned(text, &spans);
            }
            None => l.add(text, Kind::Code),
        }
        l.pad(inner - width(text));
        l.add(" │", Kind::Border);
        l.done(out);
    }

    let mut bottom = Line::default();
    bottom.add(&format!("└{}┘", "─".repeat(inner + 2)), Kind::Border);
    bottom.done(out);
}

/// True for a table's |---|:---:|---:| line.
fn is_separator(line: &str) -> bool {
    let t = line.trim();
    t.contains('-')
        && t.contains(['|', '-'])
        && (t.contains('|') || t.starts_with(':') || t.starts_with('-'))
        && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
        && cells(t).iter().all(|c| c.trim().trim_matches(':').chars().all(|x| x == '-') && c.contains('-'))
}

/// The cells of a table row: split at "|" outside `code` and not escaped; outer pipes dropped.
fn cells(row: &str) -> Vec<String> {
    let t = row.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = if t.ends_with('|') && !t.ends_with("\\|") { &t[..t.len() - 1] } else { t };
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut in_code = false;
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cell.push('|');
                chars.next();
            }
            '`' => {
                in_code = !in_code;
                cell.push(c);
            }
            '|' if !in_code => cells.push(std::mem::take(&mut cell)),
            _ => cell.push(c),
        }
    }
    cells.push(cell);
    cells
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Align {
    Left,
    Center,
    Right,
}

fn table(out: &mut Rendered, header: &str, separator: &str, rows: &[String]) {
    let aligns: Vec<Align> = cells(separator)
        .iter()
        .map(|c| {
            let c = c.trim();
            match (c.starts_with(':'), c.ends_with(':')) {
                (true, true) => Align::Center,
                (false, true) => Align::Right,
                _ => Align::Left,
            }
        })
        .collect();
    let parse =
        |row: &str| -> Vec<(String, Vec<Span>)> { cells(row).iter().map(|c| inline(c.trim(), false)).collect() };
    let head = parse(header);
    let body: Vec<Vec<(String, Vec<Span>)>> = rows.iter().map(|r| parse(r)).collect();
    let columns =
        std::iter::once(&head).chain(body.iter()).map(Vec::len).max().unwrap_or(1).max(aligns.len().min(head.len()));
    let mut widths = vec![3usize; columns];
    for row in std::iter::once(&head).chain(body.iter()) {
        for (c, (text, _)) in row.iter().enumerate() {
            widths[c] = widths[c].max(width(text));
        }
    }

    let rule = |left: &str, mid: &str, right: &str| {
        let parts: Vec<String> = widths.iter().map(|w| "─".repeat(w + 2)).collect();
        format!("{left}{}{right}", parts.join(mid))
    };
    let border = |text: String, out: &mut Rendered| {
        let n = text.chars().count();
        out.push(text, vec![(0, n, Kind::Border)]);
    };
    let draw_row = |row: &[(String, Vec<Span>)], bold: bool, out: &mut Rendered| {
        let mut l = Line::default();
        l.add("│", Kind::Border);
        for (c, w) in widths.iter().enumerate() {
            let (text, spans) = row.get(c).cloned().unwrap_or_default();
            let free = w - width(&text);
            let (before, after) = match aligns.get(c).copied().unwrap_or(Align::Left) {
                Align::Left => (0, free),
                Align::Right => (free, 0),
                Align::Center => (free / 2, free - free / 2),
            };
            l.pad(1 + before);
            let start = l.len;
            l.add_spanned(&text, &spans);
            if bold {
                l.spans.insert(0, (start, l.len, Kind::Emphasis));
            }
            l.pad(after + 1);
            l.add("│", Kind::Border);
        }
        l.done(out);
    };

    border(rule("┌", "┬", "┐"), out);
    draw_row(&head, true, out);
    border(rule("├", "┼", "┤"), out);
    for row in &body {
        draw_row(row, false, out);
    }
    border(rule("└", "┴", "┘"), out);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    #[test]
    fn tables_get_frames_and_aligned_columns() {
        let r = render(&lines("| Key | Action |\n|:---|---:|\n| `F4` | edit **file** |\n| Shift+F4 | new |"));
        assert_eq!(
            r.lines,
            [
                "┌──────────┬───────────┐",
                "│ Key      │    Action │",
                "├──────────┼───────────┤",
                "│ F4       │ edit file │",
                "│ Shift+F4 │       new │",
                "└──────────┴───────────┘",
            ]
        );
        // `F4` is code, **file** is bold, frames are borders, the header is bold.
        assert!(r.spans[3].contains(&(2, 4, Kind::Code)));
        assert!(r.spans[3].iter().any(|s| s.2 == Kind::Emphasis && s.1 - s.0 == 4));
        assert!(r.spans[0].contains(&(0, 24, Kind::Border)));
        assert!(r.spans[1].iter().any(|s| s.2 == Kind::Emphasis));
    }

    #[test]
    fn table_cells_may_hold_escaped_pipes_and_code_with_pipes() {
        let r = render(&lines("a | b\n--|--\n`x|y` | c\\|d"));
        assert_eq!(r.lines[3], "│ x|y │ c|d │");
    }

    #[test]
    fn code_blocks_get_a_frame_with_the_language_and_colours() {
        let r = render(&lines("Text\n```rust\nfn main() {}\n```\n```\nplain\n```"));
        assert_eq!(r.lines[0], "Text");
        assert!(r.lines[1].starts_with("┌─ rust ─") && r.lines[1].ends_with('┐'));
        assert!(r.lines[2].starts_with("│ fn main() {}") && r.lines[2].ends_with(" │"));
        assert!(r.lines[3].starts_with('└'));
        assert_eq!(r.lines[1].chars().count(), r.lines[2].chars().count(), "the frame is closed on the right");
        assert!(r.spans[2].contains(&(2, 4, Kind::Keyword)), "fn is a Rust keyword");
        assert!(r.spans[5].contains(&(2, 7, Kind::Code)), "a block without a language");
    }

    #[test]
    fn headings_lists_quotes_rules_and_links() {
        let r = render(&lines(
            "# Title\nSub\n---\n- one\n- [x] done\n2. two\n> quoted\n***\nSee [docs](https://x.y) and <https://a.b>.",
        ));
        assert_eq!(r.lines[0], "Title");
        assert_eq!(r.lines[1], "═════");
        assert_eq!(r.lines[2], "Sub");
        assert_eq!(r.lines[3], "───");
        assert_eq!(r.lines[4], "• one");
        assert_eq!(r.lines[5], "• [x] done");
        assert_eq!(r.lines[6], "2. two");
        assert_eq!(r.lines[7], "│ quoted");
        assert!(r.lines[8].starts_with("────"));
        assert_eq!(r.lines[9], "See docs (https://x.y) and https://a.b.");
        assert!(r.spans[9].contains(&(4, 8, Kind::Link)));
        assert!(r.spans[0].contains(&(0, 5, Kind::Heading)));
    }

    #[test]
    fn an_unclosed_code_block_runs_to_the_end() {
        let r = render(&lines("```\na\nb"));
        assert_eq!(r.lines.len(), 4);
        assert!(r.lines[3].starts_with('└'));
    }
}
