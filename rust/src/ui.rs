//! Drawing. Everything is painted straight into the frame buffer, like mc does.

use std::time::SystemTime;

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::{Position, Rect};
use ratatui::style::{Modifier, Style};

use crate::app::{App, CONFLICT_BUTTONS, FIND_CHECKS, Modal, menus};
use crate::format::{center, fit, format_bytes, format_size, full_time, panel_time, right, take_cols, width};
use crate::text_input::TextInput;

const SIZE_W: usize = 7;
const TIME_W: usize = 12;

/// Box characters: (top-left, top-right, bottom-left, bottom-right, horizontal, vertical).
const SINGLE: [&str; 6] = ["┌", "┐", "└", "┘", "─", "│"];
const DOUBLE: [&str; 6] = ["╔", "╗", "╚", "╝", "═", "║"];

fn put(buf: &mut Buffer, x: u16, y: u16, text: &str, style: Style) {
    let area = buf.area;
    if y >= area.y + area.height || x >= area.x + area.width {
        return;
    }
    let max = (area.x + area.width - x) as usize;
    buf.set_stringn(x, y, text, max, style);
}

fn fill(buf: &mut Buffer, r: Rect, style: Style) {
    let r = r.intersection(buf.area);
    for y in r.y..r.y + r.height {
        put(buf, r.x, y, &" ".repeat(r.width as usize), style);
    }
}

fn frame_box(buf: &mut Buffer, r: Rect, style: Style, chars: [&str; 6]) {
    if r.width < 2 || r.height < 2 {
        return;
    }
    let inner = (r.width - 2) as usize;
    put(buf, r.x, r.y, &format!("{}{}{}", chars[0], chars[4].repeat(inner), chars[1]), style);
    for y in r.y + 1..r.y + r.height - 1 {
        put(buf, r.x, y, chars[5], style);
        put(buf, r.x + r.width - 1, y, chars[5], style);
    }
    put(buf, r.x, r.y + r.height - 1, &format!("{}{}{}", chars[2], chars[4].repeat(inner), chars[3]), style);
}

/// Text with a "&" hot key: the letter after "&" in `hot`, the rest in `normal`.
fn put_hot(buf: &mut Buffer, x: u16, y: u16, label: &str, normal: Style, hot: Style) -> u16 {
    let mut col = x;
    let mut next_hot = false;
    for c in label.chars() {
        if c == '&' && !next_hot {
            next_hot = true;
            continue;
        }
        let s = c.to_string();
        put(buf, col, y, &s, if next_hot { hot } else { normal });
        next_hot = false;
        col += width(&s) as u16;
    }
    col - x
}

/// "1:05" or "1:02:05", like the C# progress dialog.
fn duration(d: std::time::Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn plain(label: &str) -> String {
    label.replacen('&', "", 1)
}

/// A dialog box centred on the screen; returns its inner area.
fn dialog(buf: &mut Buffer, screen: Rect, w: u16, h: u16, title: &str, style: Style) -> Rect {
    let w = w.min(screen.width.saturating_sub(2)).max(10);
    let h = h.min(screen.height.saturating_sub(2)).max(4);
    let r = Rect::new(screen.x + (screen.width - w) / 2, screen.y + (screen.height - h) / 3, w, h);
    // Shadow, then the box itself.
    let shadow = Rect::new(r.x + 2, r.y + 1, w, h).intersection(screen);
    // Like mc: what is under the shadow stays readable, only dimmed.
    buf.set_style(shadow, Style::new().bg(ratatui::style::Color::Black).fg(ratatui::style::Color::DarkGray));
    fill(buf, r, style);
    frame_box(buf, Rect::new(r.x + 1, r.y, w - 2, h), style, DOUBLE);
    if !title.is_empty() {
        let t = format!(" {title} ");
        put(buf, r.x + (w - width(&t) as u16) / 2, r.y, &t, style);
    }
    Rect::new(r.x + 3, r.y + 1, w - 6, h - 2)
}

/// A row of buttons, right-aligned at `y`, the focused one highlighted. Returns nothing.
fn buttons(buf: &mut Buffer, inner: Rect, y: u16, labels: &[&str], focus: Option<usize>, app: &App) {
    let normal = app.skin.get("dialog");
    let hot = app.skin.get("dialogHotKey");
    let focused = app.skin.get("dialogFocus");
    let total: usize = labels.iter().map(|l| width(&plain(l)) + 5).sum::<usize>();
    let mut x = inner.x + (inner.width as usize).saturating_sub(total) as u16 / 2;
    for (i, l) in labels.iter().enumerate() {
        let is_focus = focus == Some(i);
        let (st, hs) = if is_focus { (focused, focused.fg(hot.fg.unwrap_or_default())) } else { (normal, hot) };
        let open = if is_focus { "[>" } else { "[ " };
        let close = if is_focus { "<]" } else { " ]" };
        put(buf, x, y, open, st);
        let w = put_hot(buf, x + 2, y, l, st, hs);
        put(buf, x + 2 + w, y, close, st);
        x += w + 5;
    }
}

fn input_field(f: &mut Frame, x: u16, y: u16, w: u16, input: &TextInput, style: Style, focused: bool) {
    let (shown, col) = input.view(w as usize);
    let st = if input.is_fresh() { style.add_modifier(Modifier::REVERSED) } else { style };
    put(f.buffer_mut(), x, y, &fit(&shown, w as usize), style);
    if input.is_fresh() {
        put(f.buffer_mut(), x, y, &shown, st);
    }
    if focused {
        f.set_cursor_position(Position::new(x + col as u16, y));
    }
}

impl App {
    pub fn draw(&mut self, f: &mut Frame) {
        let screen = f.area();
        if screen.width < 30 || screen.height < 10 {
            put(f.buffer_mut(), 0, 0, "Terminal too small", Style::new());
            return;
        }

        // A full-screen viewer or editor hides the panels; dialogs opened from it show on top.
        let full = self.modals.iter().rposition(|m| matches!(m, Modal::Viewer(_) | Modal::Editor(_)));
        if let Some(i) = full {
            let top = i + 1 == self.modals.len();
            if matches!(self.modals[i], Modal::Viewer(_)) {
                self.draw_viewer(f, screen, i, top);
            } else {
                self.draw_editor(f, screen, i, top);
            }
            let count = self.modals.len();
            for j in i + 1..count {
                self.draw_modal(f, screen, j, j + 1 == count);
            }
            return;
        }

        let panel_h = screen.height - 3;
        let half = screen.width / 2;
        self.panel_rects = [Rect::new(0, 1, half, panel_h), Rect::new(half, 1, screen.width - half, panel_h)];
        self.key_bar = Rect::new(0, screen.height - 1, screen.width, 1);

        let now = SystemTime::now();
        for p in 0..2 {
            self.draw_panel(f.buffer_mut(), p, now);
        }
        self.draw_command_line(f, screen);
        self.draw_key_bar(f.buffer_mut(), screen);
        self.draw_menu_bar(f.buffer_mut(), screen);

        let count = self.modals.len();
        for i in 0..count {
            self.draw_modal(f, screen, i, i + 1 == count);
        }
        if self.menu.is_some() {
            self.draw_menu(f.buffer_mut(), screen);
        }
    }

    fn draw_menu_bar(&mut self, buf: &mut Buffer, screen: Rect) {
        let normal = self.skin.get("menu");
        let hot = self.skin.get("menuHotKey");
        let focus = self.skin.get("menuFocus");
        fill(buf, Rect::new(0, 0, screen.width, 1), normal);
        self.menu_titles.clear();
        let mut x = 2u16;
        for (i, m) in menus().iter().enumerate() {
            let selected = self.menu.is_some_and(|s| s.menu == i);
            let (st, hs) = if selected { (focus, focus) } else { (normal, hot) };
            put(buf, x - 1, 0, " ", st);
            let w = put_hot(buf, x, 0, m.title, st, hs);
            put(buf, x + w, 0, " ", st);
            self.menu_titles.push((x - 1, w + 2));
            x += w + 3;
        }
    }

    fn draw_menu(&self, buf: &mut Buffer, screen: Rect) {
        let Some(state) = self.menu else { return };
        let all = menus();
        let m = &all[state.menu];
        let normal = self.skin.get("menu");
        let hot = self.skin.get("menuHotKey");
        let focus = self.skin.get("menuFocus");
        let label_w = m.items.iter().map(|i| width(&plain(i.label))).max().unwrap_or(0);
        let hint_w = m.items.iter().map(|i| width(i.hint)).max().unwrap_or(0);
        let inner_w = (label_w + hint_w + 4) as u16;
        let (x0, _) = self.menu_titles.get(state.menu).copied().unwrap_or((0, 0));
        let x = x0.min(screen.width.saturating_sub(inner_w + 2));
        let r = Rect::new(x, 1, inner_w + 2, m.items.len() as u16 + 2);
        fill(buf, r, normal);
        frame_box(buf, r, normal, SINGLE);
        for (i, item) in m.items.iter().enumerate() {
            let y = r.y + 1 + i as u16;
            if item.action.is_none() {
                put(buf, r.x, y, &format!("├{}┤", "─".repeat(inner_w as usize)), normal);
                continue;
            }
            let selected = i == state.item;
            let (st, hs) = if selected { (focus, focus) } else { (normal, hot) };
            put(buf, r.x + 1, y, &" ".repeat(inner_w as usize), st);
            put_hot(buf, r.x + 2, y, item.label, st, hs);
            put(buf, r.x + 2 + (label_w + 2) as u16, y, &right(item.hint, hint_w), st);
        }
    }

    fn draw_panel(&mut self, buf: &mut Buffer, p: usize, now: SystemTime) {
        let r = self.panel_rects[p];
        let rows = (r.height as usize).saturating_sub(5);
        let is_active = p == self.active;
        let skin = &self.skin;
        let base = skin.get("panel");
        let frame = skin.get("panelFrame");
        let header = skin.get("panelHeader");

        // Keep the cursor visible.
        let panel = &mut self.panels[p];
        let cursor = panel.cursor();
        if cursor < panel.top {
            panel.top = cursor;
        } else if rows > 0 && cursor >= panel.top + rows {
            panel.top = cursor + 1 - rows;
        }
        let panel = &self.panels[p];

        fill(buf, r, base);
        frame_box(buf, r, frame, SINGLE);
        let inner = (r.width as usize).saturating_sub(2);
        // A narrow panel (like the C# version) shows names only.
        let narrow = inner < 30;
        let name_w = if narrow { inner } else { inner.saturating_sub(SIZE_W + TIME_W + 2).max(4) };
        let x_size = r.x + 1 + name_w as u16;
        let x_time = x_size + 1 + SIZE_W as u16;

        // Title: the path, highlighted in the active panel.
        let path = panel.path().display().to_string();
        let max_title = inner.saturating_sub(4);
        let title = if width(&path) > max_title {
            format!(
                " ...{} ",
                take_cols(&path.chars().rev().collect::<String>(), max_title.saturating_sub(3))
                    .chars()
                    .rev()
                    .collect::<String>()
            )
        } else {
            format!(" {path} ")
        };
        let tx = r.x + (r.width - width(&title) as u16) / 2;
        put(buf, tx, r.y, &title, if is_active { skin.get("activePath") } else { frame });
        if let Some(filter) = &panel.filter {
            put(buf, r.x + 1, r.y, &format!("[{filter}]"), header);
        }

        // Column headers and separators.
        put(buf, r.x + 1, r.y + 1, &center("Name", name_w), header);
        if !narrow {
            put(buf, x_size + 1, r.y + 1, &center("Size", SIZE_W), header);
            put(buf, x_time + 1, r.y + 1, &center("Modify time", TIME_W), header);
            for y in r.y + 1..r.y + 2 + rows as u16 {
                put(buf, x_size, y, "│", frame);
                put(buf, x_time, y, "│", frame);
            }
        }

        for (row, entry) in panel.entries().iter().skip(panel.top).take(rows).enumerate() {
            let y = r.y + 2 + row as u16;
            let selected = panel.is_selected(entry);
            let at_cursor = is_active && panel.top + row == cursor;
            let style = if at_cursor {
                if selected { skin.get("cursorSelected") } else { skin.get("cursor") }
            } else if selected {
                skin.get("selected")
            } else if entry.hidden {
                skin.get("hidden")
            } else if entry.is_dir {
                skin.get("directory")
            } else if entry.executable {
                skin.get("executable")
            } else {
                base
            };
            let mark = if selected {
                "*"
            } else if entry.is_parent {
                ""
            } else if entry.is_link && entry.is_dir {
                "~"
            } else if entry.is_link {
                "@"
            } else if entry.is_dir {
                "/"
            } else if entry.executable {
                "*"
            } else {
                " "
            };
            let name = if entry.is_parent { "..".to_string() } else { format!("{mark}{}", entry.name) };
            let size = if entry.is_parent {
                "UP--DIR".to_string()
            } else if entry.is_dir {
                panel.dir_size(entry).map(format_size).unwrap_or_else(|| "<DIR>".into())
            } else {
                format_size(entry.size)
            };
            put(buf, r.x + 1, y, &fit(&name, name_w), style);
            if narrow {
                continue;
            }
            put(buf, x_size, y, if at_cursor { " " } else { "│" }, if at_cursor { style } else { frame });
            put(buf, x_size + 1, y, &right(&size, SIZE_W), style);
            put(buf, x_time, y, if at_cursor { " " } else { "│" }, if at_cursor { style } else { frame });
            put(buf, x_time + 1, y, &fit(&panel_time(entry.modified, now), TIME_W), style);
        }

        // Separator, mini status and footer.
        let sep_y = r.y + r.height - 3;
        put(buf, r.x, sep_y, &format!("├{}┤", "─".repeat(inner)), frame);
        let status = match (&panel.last_error, panel.current()) {
            (Some(e), _) => (e.clone(), skin.get("error")),
            (None, Some(e)) if e.is_parent => ("UP--DIR".to_string(), base),
            (None, Some(e)) => {
                let size = if e.is_dir {
                    panel.dir_size(e).map(format_bytes).unwrap_or_else(|| "<DIR>".into())
                } else {
                    format!("{} B", crate::format::group_digits(e.size))
                };
                (format!("{}  {size}  {}", e.name, full_time(e.modified)), base)
            }
            (None, None) => (String::new(), base),
        };
        put(buf, r.x + 1, sep_y + 1, &fit(&status.0, inner), status.1);

        let footer = if panel.selected_count() > 0 {
            format!(" {} in {} file(s) ", format_bytes(panel.selected_bytes()), panel.selected_count())
        } else {
            match crate::platform::free_space(panel.path()) {
                Some(free) => format!(" {} free ", format_size(free)),
                None => String::new(),
            }
        };
        if !footer.is_empty() {
            let fx = r.x + (r.width.saturating_sub(width(&footer) as u16)) / 2;
            put(
                buf,
                fx,
                r.y + r.height - 1,
                &footer,
                if panel.selected_count() > 0 { skin.get("selected") } else { header },
            );
        }
    }

    fn draw_command_line(&self, f: &mut Frame, screen: Rect) {
        let y = screen.height - 2;
        let style = self.skin.get("commandLine");
        let prompt = format!("{}> ", self.active_panel().path().display());
        let prompt = if width(&prompt) > screen.width as usize / 2 {
            format!(
                "...{}",
                take_cols(&prompt.chars().rev().collect::<String>(), screen.width as usize / 2)
                    .chars()
                    .rev()
                    .collect::<String>()
            )
        } else {
            prompt
        };
        let pw = width(&prompt) as u16;
        let buf = f.buffer_mut();
        fill(buf, Rect::new(0, y, screen.width, 1), style);
        put(buf, 0, y, &prompt, style);
        let (shown, col) = self.command.view((screen.width - pw - 1) as usize);
        put(buf, pw, y, &shown, style);
        if self.modals.is_empty() && self.menu.is_none() {
            f.set_cursor_position(Position::new(pw + col as u16, y));
        }
    }

    fn draw_key_bar(&self, buf: &mut Buffer, screen: Rect) {
        const LABELS: [&str; 10] =
            ["Help", "Menu", "View", "Edit", "Copy", "RenMov", "Mkdir", "Delete", "PullDn", "Quit"];
        self.draw_keys(buf, screen, &LABELS);
    }

    fn draw_keys(&self, buf: &mut Buffer, screen: Rect, labels: &[&str; 10]) {
        let y = screen.height - 1;
        let slot = screen.width as usize / 10;
        for (i, label) in labels.iter().enumerate() {
            let x = (i * slot) as u16;
            let num = (i + 1).to_string();
            put(buf, x, y, &num, self.skin.get("keyNumber"));
            let w = if i == 9 { screen.width as usize - i * slot } else { slot };
            put(buf, x + num.len() as u16, y, &fit(label, w.saturating_sub(num.len())), self.skin.get("keyLabel"));
        }
    }

    fn draw_modal(&mut self, f: &mut Frame, screen: Rect, index: usize, top: bool) {
        let dialog_style = self.skin.get("dialog");
        let input_style = self.skin.get("dialogInput");
        let focus_style = self.skin.get("dialogFocus");
        let hot = self.skin.get("dialogHotKey");

        // Take the modal out for drawing, so `self` stays usable.
        let modal = std::mem::replace(&mut self.modals[index], Modal::Progress);
        match &modal {
            Modal::Message { title, text, error } => {
                let style = if *error { self.skin.get("errorDialog") } else { dialog_style };
                let lines: Vec<&str> = text.lines().collect();
                let w = lines.iter().map(|l| width(l)).max().unwrap_or(10).max(20) as u16 + 6;
                let inner = dialog(f.buffer_mut(), screen, w, lines.len() as u16 + 4, title, style);
                for (i, l) in lines.iter().enumerate() {
                    put(f.buffer_mut(), inner.x, inner.y + i as u16, &take_cols(l, inner.width as usize), style);
                }
                let fs = if *error { self.skin.get("errorDialogFocus") } else { focus_style };
                let ok = "[> OK <]";
                put(f.buffer_mut(), inner.x + (inner.width - 8) / 2, inner.y + inner.height - 1, ok, fs);
            }
            Modal::Confirm { title, text, yes, .. } => {
                let w = width(text).max(24) as u16 + 6;
                let inner = dialog(f.buffer_mut(), screen, w, 5, title, dialog_style);
                put(f.buffer_mut(), inner.x, inner.y, text, dialog_style);
                buttons(f.buffer_mut(), inner, inner.y + 2, &["&Yes", "&No"], Some(if *yes { 0 } else { 1 }), self);
            }
            Modal::Input { title, prompt, input, .. } => {
                let w = (screen.width - 4).min(width(prompt).max(width(&input.text())).max(40) as u16 + 8);
                let inner = dialog(f.buffer_mut(), screen, w, 6, title, dialog_style);
                put(f.buffer_mut(), inner.x, inner.y, prompt, dialog_style);
                input_field(f, inner.x, inner.y + 1, inner.width, input, input_style, top);
                buttons(f.buffer_mut(), inner, inner.y + 3, &["&OK", "&Cancel"], Some(0), self);
            }
            Modal::Choose { title, items, selected, .. } => {
                let w = items.iter().map(|i| width(i)).max().unwrap_or(10).max(24) as u16 + 8;
                let h = (items.len() as u16 + 2).min(screen.height - 4);
                let inner = dialog(f.buffer_mut(), screen, w, h, title, dialog_style);
                let rows = inner.height as usize;
                let first = selected.saturating_sub(rows.saturating_sub(1));
                for (row, (i, text)) in items.iter().enumerate().skip(first).take(rows).enumerate() {
                    let st = if i == *selected { focus_style } else { dialog_style };
                    put(f.buffer_mut(), inner.x, inner.y + row as u16, &fit(text, inner.width as usize), st);
                }
            }
            Modal::Checks { title, items, selected, .. } => {
                let w = items.iter().map(|i| width(&i.0)).max().unwrap_or(10).max(30) as u16 + 12;
                let inner = dialog(f.buffer_mut(), screen, w, items.len() as u16 + 5, title, dialog_style);
                for (i, (label, on)) in items.iter().enumerate() {
                    let st = if i == *selected { focus_style } else { dialog_style };
                    put(
                        f.buffer_mut(),
                        inner.x,
                        inner.y + i as u16,
                        &format!("[{}] {label}", if *on { "x" } else { " " }),
                        st,
                    );
                }
                put(
                    f.buffer_mut(),
                    inner.x,
                    inner.y + items.len() as u16 + 1,
                    "Space toggles, Enter saves, Esc cancels",
                    hot,
                );
            }
            Modal::Progress => self.draw_progress(f.buffer_mut(), screen),
            Modal::Conflict { conflict, focus, .. } => {
                let inner = dialog(f.buffer_mut(), screen, 74, 11, "File exists", self.skin.get("errorDialog"));
                let es = self.skin.get("errorDialog");
                let name = conflict.target.file_name().unwrap_or_default().to_string_lossy();
                let buf = f.buffer_mut();
                put(buf, inner.x, inner.y, &format!("Target file \"{}\" already exists!", take_cols(&name, 40)), es);
                put(
                    buf,
                    inner.x,
                    inner.y + 2,
                    &format!("New:      {}", App::describe(conflict.source_size, conflict.source_time)),
                    es,
                );
                put(
                    buf,
                    inner.x,
                    inner.y + 3,
                    &format!("Existing: {}", App::describe(conflict.target_size, conflict.target_time)),
                    es,
                );
                let verdict = match conflict.source_time.cmp(&conflict.target_time) {
                    std::cmp::Ordering::Greater => "the new file is newer",
                    std::cmp::Ordering::Less => "the existing file is newer",
                    std::cmp::Ordering::Equal => "same time",
                };
                put(buf, inner.x, inner.y + 4, &format!("          ({verdict})"), es);
                put(
                    buf,
                    inner.x,
                    inner.y + 6,
                    if conflict.is_move { "Overwrite it with the moved file?" } else { "Overwrite it?" },
                    es,
                );
                let labels: Vec<&str> = CONFLICT_BUTTONS.iter().map(|b| b.0).collect();
                let mut x = inner.x;
                for (i, l) in labels.iter().enumerate() {
                    let st = if i == *focus { self.skin.get("errorDialogFocus") } else { es };
                    let hs = if i == *focus { st } else { es.add_modifier(Modifier::UNDERLINED | Modifier::BOLD) };
                    put(buf, x, inner.y + 8, if i == *focus { "[>" } else { "[ " }, st);
                    let w = put_hot(buf, x + 2, inner.y + 8, l, st, hs);
                    put(buf, x + 2 + w, inner.y + 8, if i == *focus { "<]" } else { " ]" }, st);
                    x += w + 6;
                }
            }
            Modal::Find(form) => {
                let inner = dialog(f.buffer_mut(), screen, 70, 15, "Find file", dialog_style);
                let fields = [
                    ("Start at:", &form.start),
                    ("File name (e.g. *.txt;*.cs):", &form.masks),
                    ("Content (empty = names only):", &form.content),
                ];
                for (i, (label, input)) in fields.iter().enumerate() {
                    let y = inner.y + i as u16 * 2;
                    put(f.buffer_mut(), inner.x, y, label, dialog_style);
                    input_field(f, inner.x, y + 1, inner.width, input, input_style, top && form.focus == i);
                }
                for (i, label) in FIND_CHECKS.iter().enumerate() {
                    let x = inner.x + if i % 2 == 0 { 0 } else { 30 };
                    let y = inner.y + 7 + (i / 2) as u16;
                    let st = if form.focus == 3 + i { focus_style } else { dialog_style };
                    put(f.buffer_mut(), x, y, &format!("[{}] ", if form.checks[i] { "x" } else { " " }), st);
                    put_hot(f.buffer_mut(), x + 4, y, label, st, if form.focus == 3 + i { st } else { hot });
                }
                put(f.buffer_mut(), inner.x, inner.y + 10, "Tab moves, Space ticks, Enter searches, Esc cancels", hot);
                buttons(f.buffer_mut(), inner, inner.y + 12, &["&OK", "&Cancel"], None, self);
            }
            Modal::Results(r) => self.draw_results(f.buffer_mut(), screen, r),
            Modal::Skins { skins, selected, errors, .. } => {
                let dir = self.store.skins_dir().display().to_string();
                let w = (width(&dir) as u16 + 8).max(50);
                let extra = if errors.is_empty() { 0 } else { errors.len().min(3) as u16 + 2 };
                let h = skins.len() as u16 + 5 + extra;
                let inner = dialog(f.buffer_mut(), screen, w, h, "Skin", dialog_style);
                for (i, s) in skins.iter().enumerate() {
                    let st = if i == *selected { focus_style } else { dialog_style };
                    put(f.buffer_mut(), inner.x, inner.y + i as u16, &fit(&s.name, inner.width as usize), st);
                }
                let y = inner.y + skins.len() as u16 + 1;
                put(f.buffer_mut(), inner.x, y, "Your own skins: *.json in", dialog_style);
                put(f.buffer_mut(), inner.x, y + 1, &dir, dialog_style);
                if !errors.is_empty() {
                    put(f.buffer_mut(), inner.x, y + 3, "Skipped:", hot);
                    for (i, e) in errors.iter().take(3).enumerate() {
                        put(
                            f.buffer_mut(),
                            inner.x,
                            y + 4 + i as u16,
                            &take_cols(e, inner.width as usize),
                            dialog_style,
                        );
                    }
                }
            }
            Modal::Viewer(_) | Modal::Editor(_) => {}
        }
        self.modals[index] = modal;
    }

    fn draw_progress(&self, buf: &mut Buffer, screen: Rect) {
        let Some(running) = &self.job else { return };
        let snap = running.job.progress.snapshot();
        let style = self.skin.get("dialog");
        let bar = self.skin.get("dialogFocus");
        let inner = dialog(buf, screen, 64, 10, &running.job.title, style);
        let w = inner.width as usize;
        let current = if snap.current.is_empty() { "Preparing..." } else { snap.current.as_str() };
        put(buf, inner.x, inner.y, &fit(current, w), style);
        let draw_bar = |buf: &mut Buffer, y: u16, fraction: f64| {
            let bw = w.saturating_sub(6);
            let filled = ((bw as f64) * fraction).round() as usize;
            put(buf, inner.x, y, &" ".repeat(filled.min(bw)), bar);
            put(buf, inner.x + filled.min(bw) as u16, y, &"░".repeat(bw - filled.min(bw)), style);
            put(buf, inner.x + bw as u16 + 1, y, &format!("{:>3}%", (fraction * 100.0).round() as u32), style);
        };
        draw_bar(buf, inner.y + 1, snap.file_fraction);
        draw_bar(buf, inner.y + 3, snap.total_fraction);
        let percent = (snap.total_fraction * 100.0).round() as u32;
        // Jobs without bytes (directory sizes, delete) show only the file count.
        let counts = if snap.total_bytes > 0 {
            format!(
                "Files {}/{}   {} of {}   {percent}%",
                snap.done_files,
                snap.total_files,
                format_bytes(snap.done_bytes),
                format_bytes(snap.total_bytes)
            )
        } else {
            format!("Files {}/{}   {percent}%", snap.done_files, snap.total_files)
        };
        put(buf, inner.x, inner.y + 4, &fit(&counts, w), style);
        let elapsed = duration(snap.elapsed);
        let timing = if snap.bytes_per_second > 0.0 {
            let left = snap.remaining.map(duration).unwrap_or_else(|| "-".into());
            format!("{}/s   elapsed {elapsed}   left {left}", format_bytes(snap.bytes_per_second as u64))
        } else {
            format!("elapsed {elapsed}")
        };
        put(buf, inner.x, inner.y + 5, &fit(&timing, w), style);
        let stopping = running.job.cancel.load(std::sync::atomic::Ordering::Relaxed);
        buttons(buf, inner, inner.y + 7, &[if stopping { "Stopping..." } else { "&Cancel" }], Some(0), self);
    }

    fn draw_results(&self, buf: &mut Buffer, screen: Rect, r: &crate::app::FindResults) {
        let style = self.skin.get("dialog");
        let focus = self.skin.get("dialogFocus");
        let w = screen.width.saturating_sub(6).min(100);
        let h = screen.height.saturating_sub(4);
        let inner = dialog(buf, screen, w, h, "Find file", style);
        let rows = inner.height.saturating_sub(4) as usize;
        let first = r.selected.saturating_sub(rows.saturating_sub(1));
        for (row, (i, hit)) in r.hits.iter().enumerate().skip(first).take(rows).enumerate() {
            // Paths relative to the start directory, as in the C# version.
            let shown = hit.path.strip_prefix(&r.options.start).ok().filter(|p| !p.as_os_str().is_empty());
            let mut text = shown.unwrap_or(&hit.path).display().to_string();
            if hit.is_dir {
                text.push(std::path::MAIN_SEPARATOR);
            }
            if let (Some(line), Some(t)) = (hit.line, &hit.line_text) {
                text = format!("{text}:{line}: {t}");
            }
            let st = if i == r.selected { focus } else { style };
            put(buf, inner.x, inner.y + row as u16, &fit(&text, inner.width as usize), st);
        }
        let status_y = inner.y + inner.height - 3;
        let dir = if r.finished { String::new() } else { format!("  {}", r.current_dir) };
        put(buf, inner.x, status_y, &fit(&format!("{}{dir}", r.status()), inner.width as usize), style);
        buttons(
            buf,
            inner,
            inner.y + inner.height - 1,
            &["&Chdir", "&View F3", "&Again", "&Stop", "&Quit"],
            Some(0),
            self,
        );
    }

    fn draw_viewer(&mut self, f: &mut Frame, screen: Rect, index: usize, top: bool) {
        let style = self.skin.get("viewer");
        let status = self.skin.get("viewerStatus");
        let mark = self.skin.get("cursor");
        let Modal::Viewer(v) = &mut self.modals[index] else { return };
        let rows = screen.height.saturating_sub(1) as usize;
        let cols = screen.width as usize;
        v.page = rows;
        v.cols = cols;
        let total = v.line_count();
        let pct = ((v.top + rows).min(total) * 100).checked_div(total).unwrap_or(100) as u32;
        let mode = if v.hex {
            "HEX "
        } else if v.formatted {
            "MD  "
        } else {
            "TEXT"
        };
        let md =
            if v.is_markdown() && !v.hex { if v.formatted { "  F8 source" } else { "  F8 formatted" } } else { "" };
        let info = format!(
            "  {mode}  line {}/{}  {pct}%{}   F4 hex/text{md}  F7 search  Esc close",
            v.top + 1,
            total,
            if v.truncated { "  (first 32 MB)" } else { "" }
        );
        // A long path gives way (from the left) so the mode and position stay visible.
        let room = cols.saturating_sub(width(&info) + 1);
        let title = if width(&v.title) <= room {
            v.title.clone()
        } else {
            let tail: String = v.title.chars().rev().collect();
            format!("...{}", take_cols(&tail, room.saturating_sub(3)).chars().rev().collect::<String>())
        };
        let header = format!(" {title}{info}");
        let mut cursor = None;
        let skin = self.skin.clone();
        {
            let buf = f.buffer_mut();
            fill(buf, screen, style);
            if let Some(input) = &v.prompt {
                let label = " Search for: ";
                let (shown, col) = input.view(cols.saturating_sub(width(label) + 1));
                put(buf, 0, 0, &fit(&format!("{label}{shown}"), cols), status);
                cursor = Some(Position::new((width(label) + col) as u16, 0));
            } else if let Some(note) = &v.note {
                let hint = if v.last_search.is_some() && (note.starts_with("Not found") || note.starts_with("Search")) {
                    "   (n next, N previous, F7 new search)"
                } else {
                    ""
                };
                put(buf, 0, 0, &fit(&format!(" {note}{hint}"), cols), status);
            } else if let Some(((sl, _), (el, ec))) = v.selection {
                let lines = el - sl + usize::from(ec > 0);
                let text = format!(" Selected: {lines} line(s)   Ctrl+C copy   Esc cancel");
                put(buf, 0, 0, &fit(&text, cols), status);
            } else {
                put(buf, 0, 0, &fit(&header, cols), status);
            }
            for row in 0..rows.min(total.saturating_sub(v.top)) {
                let index = v.top + row;
                let y = 1 + row as u16;
                let line = if v.hex { v.hex_row(index) } else { v.lines()[index].clone() };
                if v.hex {
                    put(buf, 0, y, &take_cols(&line, cols), style);
                } else {
                    // Syntax colours, character by character (wide characters take two columns).
                    let spans = v.line_spans(index);
                    let mut x = 0usize;
                    for (i, c) in line.chars().enumerate().skip(v.left) {
                        let w = width(c.encode_utf8(&mut [0; 4])).max(1);
                        if x + w > cols {
                            break;
                        }
                        let selected = v.selection.is_some_and(|(a, b)| (index, i) >= a && (index, i) < b);
                        let st = if selected {
                            mark
                        } else {
                            crate::highlight::style(&skin, crate::highlight::kind_at(&spans, i))
                        };
                        put(buf, x as u16, y, &c.to_string(), st);
                        x += w;
                    }
                }
                // The match, in reverse colours.
                let Some((at, first, len)) = v.found else { continue };
                if v.hex {
                    for k in at.max(index * 16)..(at + len).min(index * 16 + 16) {
                        let b = k - index * 16;
                        let hex_x = 10 + b * 3 + usize::from(b >= 8);
                        let text_x = 10 + 49 + 1 + b;
                        for (x, w) in [(hex_x, 2), (text_x, 1)] {
                            if x + w <= cols {
                                let cell: String = line.chars().skip(x).take(w).collect();
                                put(buf, x as u16, y, &cell, mark);
                            }
                        }
                    }
                } else if at == index && first + len > v.left {
                    let chars: Vec<char> = line.chars().collect();
                    let start = first.max(v.left);
                    let x = width(&chars[v.left.min(chars.len())..start.min(chars.len())].iter().collect::<String>());
                    let text: String = chars[start.min(chars.len())..(first + len).min(chars.len())].iter().collect();
                    if x < cols {
                        put(buf, x as u16, y, &take_cols(&text, cols - x), mark);
                    }
                }
            }
        }
        if let Some(c) = cursor.filter(|_| top) {
            f.set_cursor_position(c);
        }
    }
}

impl App {
    fn draw_editor(&mut self, f: &mut Frame, screen: Rect, index: usize, top: bool) {
        use crate::editor::{QUIT_BUTTONS, char_cols};
        const KEYS: [&str; 10] = ["Help", "Save", "", "Replac", "", "", "Search", "DelLn", "", "Quit"];
        let style = self.skin.get("viewer");
        let status = self.skin.get("viewerStatus");
        let mark = self.skin.get("cursor");
        let rows = screen.height.saturating_sub(2) as usize;
        let cols = screen.width as usize;
        self.draw_keys(f.buffer_mut(), screen, &KEYS);
        let Modal::Editor(e) = &mut self.modals[index] else { return };
        e.page = rows;
        e.cols = cols;
        e.scroll_to_cursor();
        let selection = e.selection();
        let colours = e.spans(e.top, rows);
        let skin = self.skin.clone();
        let mut cursor = None;
        let buf = f.buffer_mut();
        fill(buf, Rect::new(0, 0, screen.width, screen.height - 1), style);

        // Status line: the prompt, a note, or where the cursor is.
        if let Some(p) = &e.prompt {
            let label = format!(" {}", p.label());
            let (shown, col) = p.input.view(cols.saturating_sub(width(&label) + 1));
            put(buf, 0, 0, &fit(&format!("{label}{shown}"), cols), status);
            cursor = Some(Position::new((width(&label) + col) as u16, 0));
        } else {
            let name = e.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let place = format!("Ln {}/{}  Col {}", e.row + 1, e.lines().len(), e.x_of(e.row, e.col) + 1);
            let left = match &e.note {
                Some(note) => format!(" {name}{}  {note}", if e.modified { " *" } else { "" }),
                None => format!(" {}{}", e.path.display(), if e.modified { " *" } else { "" }),
            };
            let room = cols.saturating_sub(width(&place) + 2);
            put(buf, 0, 0, &fit(&format!("{}  {place}", fit(&left, room)), cols), status);
        }

        // The text, tabs expanded, the selection in reverse colours.
        for (row, spans) in colours.iter().enumerate().take(rows) {
            let index = e.top + row;
            if index >= e.lines().len() {
                break;
            }
            let y = 1 + row as u16;
            let mut x = 0usize;
            for (i, c) in e.lines()[index].chars().enumerate() {
                let w = char_cols(c, x);
                if x + w > e.left + cols {
                    break;
                }
                if x >= e.left {
                    let selected = selection.is_some_and(|(a, b)| (index, i) >= a && (index, i) < b);
                    let shown = if c == '\t' {
                        " ".repeat(w)
                    } else if c.is_control() {
                        "?".into()
                    } else {
                        c.to_string()
                    };
                    let st = if selected {
                        mark
                    } else {
                        crate::highlight::style(&skin, crate::highlight::kind_at(spans, i))
                    };
                    put(buf, (x - e.left) as u16, y, &shown, st);
                }
                x += w;
            }
            // A selected line break shows as one marked cell after the text.
            let len = e.line_len(index);
            if selection.is_some_and(|(a, b)| (index, len) >= a && (index, len) < b) && x >= e.left && x < e.left + cols
            {
                put(buf, (x - e.left) as u16, y, " ", mark);
            }
        }
        if cursor.is_none() && e.ask_quit.is_none() {
            let x = e.x_of(e.row, e.col).saturating_sub(e.left);
            cursor = Some(Position::new(x as u16, (1 + e.row - e.top) as u16));
        }
        let ask = e.ask_quit;
        let name = e.path.display().to_string();
        if let Some(focus) = ask {
            let dialog_style = self.skin.get("dialog");
            let inner = dialog(f.buffer_mut(), screen, 50, 6, "Edit", dialog_style);
            put(f.buffer_mut(), inner.x, inner.y, &fit("Save the changes to", inner.width as usize), dialog_style);
            put(f.buffer_mut(), inner.x, inner.y + 1, &fit(&name, inner.width as usize), dialog_style);
            buttons(f.buffer_mut(), inner, inner.y + 3, &QUIT_BUTTONS, Some(focus), self);
        }
        if let Some(c) = cursor.filter(|_| top) {
            f.set_cursor_position(c);
        }
    }
}

/// The plain text of a buffer, one line per row (for tests and previews).
pub fn buffer_text(buf: &Buffer) -> String {
    let mut out = String::new();
    for y in 0..buf.area.height {
        let mut skip = 0;
        for x in 0..buf.area.width {
            if skip > 0 {
                skip -= 1;
                continue;
            }
            let sym = buf[(x, y)].symbol();
            out.push_str(sym);
            skip = width(sym).saturating_sub(1);
        }
        out.push('\n');
    }
    out
}
