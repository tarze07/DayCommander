//! Colour sets. Built-in skins match the C# version; user skins are *.json files in the
//! shared skins directory: { "name": "...", "base": "dark", "colors": { "panel": "white on blue" } }.

use std::fs;
use std::path::Path;

use ratatui::style::{Color, Style};
use serde_json::Value;

/// Every colour slot, in the same order and with the same names as the skin files.
pub const SLOTS: [&str; 25] = [
    "panel",
    "panelFrame",
    "panelHeader",
    "directory",
    "executable",
    "hidden",
    "selected",
    "cursor",
    "cursorSelected",
    "activePath",
    "error",
    "keyNumber",
    "keyLabel",
    "commandLine",
    "viewer",
    "viewerStatus",
    "dialog",
    "dialogFocus",
    "dialogHotKey",
    "dialogInput",
    "menu",
    "menuFocus",
    "menuHotKey",
    "errorDialog",
    "errorDialogFocus",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skin {
    /// Key in the settings: "classic", or a skin file name without ".json".
    pub id: String,
    pub name: String,
    /// Colours by slot, in [`SLOTS`] order.
    styles: [Style; SLOTS.len()],
}

/// The 16 console colours by the names used in skin files.
fn named(name: &str) -> Option<Color> {
    let key: String = name.chars().filter(|c| !matches!(c, ' ' | '-' | '_')).collect::<String>().to_lowercase();
    Some(match key.as_str() {
        "black" => Color::Black,
        "blue" => Color::Blue,
        "green" => Color::Green,
        "cyan" => Color::Cyan,
        "red" => Color::Red,
        "magenta" => Color::Magenta,
        "yellow" | "brown" => Color::Yellow,
        "gray" | "grey" => Color::Gray,
        "darkgray" | "darkgrey" => Color::DarkGray,
        "brightblue" | "lightblue" => Color::LightBlue,
        "brightgreen" | "lightgreen" => Color::LightGreen,
        "brightcyan" | "lightcyan" => Color::LightCyan,
        "brightred" | "lightred" => Color::LightRed,
        "brightmagenta" | "lightmagenta" => Color::LightMagenta,
        "brightyellow" | "lightyellow" => Color::LightYellow,
        "white" => Color::White,
        _ => return None,
    })
}

fn parse_color(text: &str) -> Option<Color> {
    let t = text.trim();
    if let Some(hex) = t.strip_prefix('#') {
        if hex.len() == 6 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            let v = u32::from_str_radix(hex, 16).ok()?;
            return Some(Color::Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8));
        }
        return None;
    }
    named(t)
}

/// "white on blue" / "black on #FFD700" to a style.
pub fn parse_style(text: &str) -> Result<Style, String> {
    let Some((fg, bg)) = text.split_once(" on ") else {
        return Err(format!("\"{text}\" must look like \"white on blue\""));
    };
    let fg_c = parse_color(fg).ok_or_else(|| format!("unknown colour \"{}\"", fg.trim()))?;
    let bg_c = parse_color(bg).ok_or_else(|| format!("unknown colour \"{}\"", bg.trim()))?;
    Ok(Style::new().fg(fg_c).bg(bg_c))
}

fn s(fg: Color, bg: Color) -> Style {
    Style::new().fg(fg).bg(bg)
}

fn hex(fg: &str, bg: &str) -> Style {
    s(parse_color(fg).unwrap(), parse_color(bg).unwrap())
}

impl Skin {
    pub fn get(&self, slot: &str) -> Style {
        let i = SLOTS.iter().position(|s| s.eq_ignore_ascii_case(slot)).expect("known slot");
        self.styles[i]
    }

    fn set(&mut self, slot: &str, style: Style) -> Result<(), String> {
        let i = SLOTS
            .iter()
            .position(|s| s.eq_ignore_ascii_case(slot))
            .ok_or_else(|| format!("unknown colour slot \"{slot}\""))?;
        self.styles[i] = style;
        Ok(())
    }

    fn build(id: &str, name: &str, pairs: [(&str, Style); SLOTS.len()]) -> Skin {
        let mut skin = Skin { id: id.into(), name: name.into(), styles: [Style::new(); SLOTS.len()] };
        for (slot, style) in pairs {
            skin.set(slot, style).expect("built-in slot names are valid");
        }
        skin
    }

    pub fn classic() -> Skin {
        use Color::*;
        Skin::build(
            "classic",
            "Classic (blue)",
            [
                ("panel", s(Gray, Blue)),
                ("panelFrame", s(Gray, Blue)),
                ("panelHeader", s(LightYellow, Blue)),
                ("directory", s(White, Blue)),
                ("executable", s(LightGreen, Blue)),
                ("hidden", s(DarkGray, Blue)),
                ("selected", s(LightYellow, Blue)),
                ("cursor", s(Black, Cyan)),
                ("cursorSelected", s(LightYellow, Cyan)),
                ("activePath", s(Black, Cyan)),
                ("error", s(LightRed, Blue)),
                ("keyNumber", s(White, Black)),
                ("keyLabel", s(Black, Cyan)),
                ("commandLine", s(Gray, Black)),
                ("viewer", s(Gray, Blue)),
                ("viewerStatus", s(Black, Cyan)),
                ("dialog", s(Black, Gray)),
                ("dialogFocus", s(Black, Cyan)),
                ("dialogHotKey", s(Blue, Gray)),
                ("dialogInput", s(Black, Cyan)),
                ("menu", s(White, Cyan)),
                ("menuFocus", s(White, Black)),
                ("menuHotKey", s(LightYellow, Cyan)),
                ("errorDialog", s(White, Red)),
                ("errorDialogFocus", s(Black, Gray)),
            ],
        )
    }

    pub fn retro() -> Skin {
        use Color::*;
        let mut skin = Skin::classic();
        skin.id = "retro".into();
        skin.name = "Retro (cyan on blue)".into();
        for (slot, style) in [
            ("panel", s(LightCyan, Blue)),
            ("panelFrame", s(LightCyan, Blue)),
            ("panelHeader", s(LightYellow, Blue)),
            ("directory", s(White, Blue)),
            ("hidden", s(Cyan, Blue)),
            ("selected", s(LightYellow, Blue)),
            ("cursor", s(Black, Cyan)),
            ("cursorSelected", s(LightYellow, Cyan)),
            ("viewer", s(LightCyan, Blue)),
        ] {
            skin.set(slot, style).unwrap();
        }
        skin
    }

    pub fn dark() -> Skin {
        use Color::*;
        Skin::build(
            "dark",
            "Dark",
            [
                ("panel", s(Gray, Black)),
                ("panelFrame", s(DarkGray, Black)),
                ("panelHeader", s(LightYellow, Black)),
                ("directory", s(White, Black)),
                ("executable", s(LightGreen, Black)),
                ("hidden", s(DarkGray, Black)),
                ("selected", s(LightYellow, Black)),
                ("cursor", s(Black, Gray)),
                ("cursorSelected", s(Red, Gray)),
                ("activePath", s(Black, Gray)),
                ("error", s(LightRed, Black)),
                ("keyNumber", s(Gray, Black)),
                ("keyLabel", s(White, DarkGray)),
                ("commandLine", s(Gray, Black)),
                ("viewer", s(Gray, Black)),
                ("viewerStatus", s(Black, Gray)),
                ("dialog", s(White, DarkGray)),
                ("dialogFocus", s(Black, Gray)),
                ("dialogHotKey", s(LightYellow, DarkGray)),
                ("dialogInput", s(White, Black)),
                ("menu", s(Gray, DarkGray)),
                ("menuFocus", s(Black, Gray)),
                ("menuHotKey", s(LightYellow, DarkGray)),
                ("errorDialog", s(White, Red)),
                ("errorDialogFocus", s(Black, Gray)),
            ],
        )
    }

    pub fn light() -> Skin {
        use Color::*;
        Skin::build(
            "light",
            "Light",
            [
                ("panel", s(Black, White)),
                ("panelFrame", s(DarkGray, White)),
                ("panelHeader", s(Blue, White)),
                ("directory", s(Blue, White)),
                ("executable", s(Green, White)),
                ("hidden", s(DarkGray, White)),
                ("selected", s(Red, White)),
                ("cursor", s(White, Blue)),
                ("cursorSelected", s(LightYellow, Blue)),
                ("activePath", s(White, Blue)),
                ("error", s(Red, White)),
                ("keyNumber", s(Black, White)),
                ("keyLabel", s(Black, Gray)),
                ("commandLine", s(Black, White)),
                ("viewer", s(Black, White)),
                ("viewerStatus", s(White, Blue)),
                ("dialog", s(Black, Gray)),
                ("dialogFocus", s(White, Blue)),
                ("dialogHotKey", s(Red, Gray)),
                ("dialogInput", s(Black, White)),
                ("menu", s(Black, Gray)),
                ("menuFocus", s(White, Blue)),
                ("menuHotKey", s(Red, Gray)),
                ("errorDialog", s(White, Red)),
                ("errorDialogFocus", s(Black, White)),
            ],
        )
    }

    pub fn high_contrast() -> Skin {
        use Color::*;
        Skin::build(
            "contrast",
            "High contrast",
            [
                ("panel", s(White, Black)),
                ("panelFrame", s(White, Black)),
                ("panelHeader", s(LightYellow, Black)),
                ("directory", s(LightCyan, Black)),
                ("executable", s(LightGreen, Black)),
                ("hidden", s(Gray, Black)),
                ("selected", s(LightYellow, Black)),
                ("cursor", s(Black, White)),
                ("cursorSelected", s(Red, White)),
                ("activePath", s(Black, LightYellow)),
                ("error", s(LightRed, Black)),
                ("keyNumber", s(White, Black)),
                ("keyLabel", s(Black, White)),
                ("commandLine", s(White, Black)),
                ("viewer", s(White, Black)),
                ("viewerStatus", s(Black, White)),
                ("dialog", s(White, Black)),
                ("dialogFocus", s(Black, LightYellow)),
                ("dialogHotKey", s(LightYellow, Black)),
                ("dialogInput", s(Black, White)),
                ("menu", s(White, Black)),
                ("menuFocus", s(Black, LightYellow)),
                ("menuHotKey", s(LightYellow, Black)),
                ("errorDialog", s(White, Red)),
                ("errorDialogFocus", s(Black, White)),
            ],
        )
    }

    fn monochrome(id: &str, name: &str, dim: Color, bright: Color) -> Skin {
        use Color::*;
        Skin::build(
            id,
            name,
            [
                ("panel", s(dim, Black)),
                ("panelFrame", s(dim, Black)),
                ("panelHeader", s(bright, Black)),
                ("directory", s(bright, Black)),
                ("executable", s(bright, Black)),
                ("hidden", s(DarkGray, Black)),
                ("selected", s(White, Black)),
                ("cursor", s(Black, dim)),
                ("cursorSelected", s(White, dim)),
                ("activePath", s(Black, bright)),
                ("error", s(LightRed, Black)),
                ("keyNumber", s(dim, Black)),
                ("keyLabel", s(Black, dim)),
                ("commandLine", s(bright, Black)),
                ("viewer", s(dim, Black)),
                ("viewerStatus", s(Black, dim)),
                ("dialog", s(bright, Black)),
                ("dialogFocus", s(Black, bright)),
                ("dialogHotKey", s(White, Black)),
                ("dialogInput", s(Black, dim)),
                ("menu", s(bright, Black)),
                ("menuFocus", s(Black, bright)),
                ("menuHotKey", s(White, Black)),
                ("errorDialog", s(White, Red)),
                ("errorDialogFocus", s(Black, bright)),
            ],
        )
    }

    pub fn green() -> Skin {
        Skin::monochrome("green", "Green phosphor", Color::Green, Color::LightGreen)
    }

    pub fn amber() -> Skin {
        Skin::monochrome("amber", "Amber phosphor", Color::Rgb(0xB0, 0x78, 0x00), Color::Rgb(0xFF, 0xB0, 0x00))
    }

    pub fn nord() -> Skin {
        Skin::build(
            "nord",
            "Nord (24-bit colour)",
            [
                ("panel", hex("#D8DEE9", "#2E3440")),
                ("panelFrame", hex("#4C566A", "#2E3440")),
                ("panelHeader", hex("#88C0D0", "#2E3440")),
                ("directory", hex("#81A1C1", "#2E3440")),
                ("executable", hex("#A3BE8C", "#2E3440")),
                ("hidden", hex("#4C566A", "#2E3440")),
                ("selected", hex("#EBCB8B", "#2E3440")),
                ("cursor", hex("#2E3440", "#88C0D0")),
                ("cursorSelected", hex("#BF616A", "#88C0D0")),
                ("activePath", hex("#2E3440", "#88C0D0")),
                ("error", hex("#BF616A", "#2E3440")),
                ("keyNumber", hex("#D8DEE9", "#2E3440")),
                ("keyLabel", hex("#2E3440", "#81A1C1")),
                ("commandLine", hex("#D8DEE9", "#2E3440")),
                ("viewer", hex("#D8DEE9", "#2E3440")),
                ("viewerStatus", hex("#2E3440", "#88C0D0")),
                ("dialog", hex("#ECEFF4", "#3B4252")),
                ("dialogFocus", hex("#2E3440", "#88C0D0")),
                ("dialogHotKey", hex("#EBCB8B", "#3B4252")),
                ("dialogInput", hex("#ECEFF4", "#434C5E")),
                ("menu", hex("#ECEFF4", "#3B4252")),
                ("menuFocus", hex("#2E3440", "#88C0D0")),
                ("menuHotKey", hex("#EBCB8B", "#3B4252")),
                ("errorDialog", hex("#ECEFF4", "#BF616A")),
                ("errorDialogFocus", hex("#2E3440", "#ECEFF4")),
            ],
        )
    }

    pub fn built_in() -> Vec<Skin> {
        vec![
            Skin::classic(),
            Skin::retro(),
            Skin::dark(),
            Skin::light(),
            Skin::high_contrast(),
            Skin::green(),
            Skin::amber(),
            Skin::nord(),
        ]
    }

    /// Reads a skin file. Slots it does not list come from its base skin (classic by default).
    pub fn parse(id: &str, json: &str) -> Result<Skin, String> {
        let root: Value = serde_json::from_str(&strip_json_comments(json)).map_err(|e| e.to_string())?;
        let Value::Object(map) = root else {
            return Err("the file must contain a JSON object".into());
        };
        let field = |name: &str| map.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v);

        let base_id = field("base").and_then(Value::as_str).unwrap_or("classic");
        let mut skin = Skin::built_in().into_iter().find(|s| s.id.eq_ignore_ascii_case(base_id)).ok_or_else(|| {
            let ids: Vec<String> = Skin::built_in().into_iter().map(|s| s.id).collect();
            format!("unknown base skin \"{base_id}\" (use one of: {})", ids.join(", "))
        })?;
        skin.id = id.to_string();
        skin.name = field("name").and_then(Value::as_str).unwrap_or(id).to_string();

        if let Some(Value::Object(colors)) = field("colors") {
            for (slot, value) in colors {
                if !SLOTS.iter().any(|s| s.eq_ignore_ascii_case(slot)) {
                    return Err(format!("unknown colour slot \"{slot}\""));
                }
                let Some(text) = value.as_str() else {
                    return Err(format!("\"{slot}\": expected text like \"white on blue\""));
                };
                let style = parse_style(text).map_err(|e| format!("\"{slot}\": {e}"))?;
                skin.set(slot, style)?;
            }
        }
        Ok(skin)
    }

    /// Built-in skins followed by valid files from `dir`; problems go to `errors`.
    pub fn all(dir: &Path, errors: &mut Vec<String>) -> Vec<Skin> {
        let mut skins = Skin::built_in();
        let Ok(read) = fs::read_dir(dir) else {
            return skins;
        };
        let mut files: Vec<_> = read
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("json")))
            .collect();
        files.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
        for file in files {
            let id = file.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
            match fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| Skin::parse(&id, &t)) {
                Ok(skin) => {
                    skins.retain(|s| !s.id.eq_ignore_ascii_case(&skin.id));
                    skins.push(skin);
                }
                Err(e) => errors.push(format!("{name}: {e}")),
            }
        }
        skins
    }

    /// The skin with this id, or Classic.
    pub fn find(id: &str, dir: &Path) -> Skin {
        Skin::all(dir, &mut Vec::new())
            .into_iter()
            .find(|s| s.id.eq_ignore_ascii_case(id))
            .unwrap_or_else(Skin::classic)
    }
}

/// Removes // and /* */ comments and trailing commas, so hand-written JSON files load.
pub fn strip_json_comments(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut in_string = false;
    while i < chars.len() {
        let c = chars[i];
        if in_string {
            out.push(c);
            if c == '\\' && i + 1 < chars.len() {
                out.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
                i += 1;
            }
            '/' if chars.get(i + 1) == Some(&'/') => {
                while i < chars.len() && chars[i] != '\n' {
                    i += 1;
                }
            }
            '/' if chars.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            ',' => {
                // Drop a comma that is followed (after blanks) by } or ].
                let next = chars[i + 1..].iter().find(|c| !c.is_whitespace());
                if !matches!(next, Some('}') | Some(']')) {
                    out.push(c);
                }
                i += 1;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_named_and_hex_colours() {
        assert_eq!(parse_style("white on blue").unwrap(), s(Color::White, Color::Blue));
        assert_eq!(parse_style("bright yellow on dark-gray").unwrap(), s(Color::LightYellow, Color::DarkGray));
        assert_eq!(parse_style("#FFD700 on #000080").unwrap(), s(Color::Rgb(255, 215, 0), Color::Rgb(0, 0, 128)));
        for bad in ["white", "white on", "pink on blue", "white on #12"] {
            assert!(parse_style(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn skin_files_override_their_base() {
        let skin = Skin::parse(
            "mine",
            r#"{
                // comments and trailing commas are fine
                "name": "Mine",
                "base": "dark",
                "colors": { "panel": "green on black", "Cursor": "black on yellow", },
            }"#,
        )
        .unwrap();
        assert_eq!(skin.name, "Mine");
        assert_eq!(skin.get("panel"), s(Color::Green, Color::Black));
        assert_eq!(skin.get("cursor"), s(Color::Black, Color::Yellow));
        assert_eq!(skin.get("directory"), Skin::dark().get("directory"));
    }

    #[test]
    fn bad_skin_files_explain_the_problem() {
        for (json, expected) in [
            (r#"{ "base": "nope" }"#, "unknown base skin"),
            (r#"{ "colors": { "panels": "white on blue" } }"#, "unknown colour slot"),
            (r#"{ "colors": { "panel": "white over blue" } }"#, "\"panel\""),
            (r#"{ "colors": { "panel": 7 } }"#, "expected text"),
            ("[1, 2]", "JSON object"),
        ] {
            let err = Skin::parse("x", json).unwrap_err();
            assert!(err.contains(expected), "{json}: {err}");
        }
    }

    #[test]
    fn every_built_in_skin_is_readable_and_unique() {
        let skins = Skin::built_in();
        let mut ids: Vec<_> = skins.iter().map(|s| s.id.clone()).collect();
        ids.dedup();
        assert_eq!(ids.len(), 8);
        for skin in &skins {
            for slot in SLOTS {
                let st = skin.get(slot);
                assert_ne!(st.fg, st.bg, "{}.{slot}", skin.id);
            }
        }
    }

    #[test]
    fn comments_inside_strings_are_kept() {
        assert_eq!(strip_json_comments(r#"{"a": "http://x", } // c"#), r#"{"a": "http://x" } "#);
    }
}
