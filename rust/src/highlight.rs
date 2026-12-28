//! Syntax colouring for the viewer and the editor: a small hand-written lexer per kind of
//! file (code, markup, INI/TOML, YAML, Markdown), good enough to tell comments, strings,
//! numbers and keywords apart without pulling in a large grammar library.
//!
//! A line is coloured from the [`State`] the previous line ended in, so block comments,
//! multi-line strings and Markdown code blocks carry over.

use std::path::Path;

use ratatui::style::{Color, Modifier, Style};

use crate::skin::Skin;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Normal,
    Comment,
    String,
    Number,
    Keyword,
    Type,
    Function,
    Variable,
    /// Attributes, decorators, keys, preprocessor lines.
    Attr,
    Tag,
    Heading,
    /// Code in Markdown (inline or a block without a known language).
    Code,
    /// Frames of Markdown code blocks and tables.
    Border,
    Quote,
    ListMark,
    Link,
    Emphasis,
}

/// Characters `start..end` of a line are drawn as `kind`.
pub type Span = (usize, usize, Kind);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Code,
    Markup,
    Ini,
    Yaml,
    Markdown,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Lang {
    pub name: &'static str,
    pub mode: Mode,
    pub line_comments: &'static [&'static str],
    pub block_comment: Option<(&'static str, &'static str)>,
    pub quotes: &'static [char],
    /// Quotes whose strings may run over several lines.
    pub multiline_quotes: &'static [char],
    /// Python / TOML style """ and ''' strings.
    pub triple_quotes: bool,
    pub escape: char,
    pub keywords: &'static [&'static str],
    pub types: &'static [&'static str],
    pub ignore_case: bool,
    /// Capitalised names are types (Rust, C#, Java, TypeScript...).
    pub cap_types: bool,
    /// `$name` (shell, PowerShell) or `%name%` (batch) variables.
    pub variables: Option<char>,
    /// `#include` and friends at the start of a line.
    pub preprocessor: bool,
    /// A string followed by `:` is a key (JSON).
    pub keys: bool,
}

/// Where a line starts: inside nothing, a block comment, a string, a tag, a code block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lex {
    #[default]
    Normal,
    Block,
    Str(char),
    Triple(char),
    Tag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Normal,
    Code(Lex),
    /// Inside a Markdown code block, with the language named after the fence (if known).
    Fence(Option<&'static Lang>, Lex, char),
}

const fn lang(name: &'static str, mode: Mode) -> Lang {
    Lang {
        name,
        mode,
        line_comments: &[],
        block_comment: None,
        quotes: &['"', '\''],
        multiline_quotes: &[],
        triple_quotes: false,
        escape: '\\',
        keywords: &[],
        types: &[],
        ignore_case: false,
        cap_types: false,
        variables: None,
        preprocessor: false,
        keys: false,
    }
}

const C_TYPES: &[&str] = &[
    "bool", "byte", "char", "double", "float", "int", "long", "short", "void", "string", "object", "decimal", "uint",
    "ulong", "ushort", "sbyte", "size_t", "unsigned", "signed", "boolean", "var", "dynamic", "nint", "nuint",
];

pub static RUST: Lang = Lang {
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    multiline_quotes: &['"'],
    keywords: &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn",
        "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self",
        "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "yield",
    ],
    types: &[
        "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32", "f64", "bool",
        "char", "str",
    ],
    cap_types: true,
    ..lang("Rust", Mode::Code)
};

pub static C_LIKE: Lang = Lang {
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    multiline_quotes: &['`'],
    quotes: &['"', '\'', '`'],
    keywords: &[
        "abstract",
        "async",
        "await",
        "base",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "default",
        "delegate",
        "delete",
        "do",
        "else",
        "enum",
        "event",
        "export",
        "extends",
        "extern",
        "false",
        "final",
        "finally",
        "for",
        "foreach",
        "from",
        "func",
        "function",
        "get",
        "go",
        "goto",
        "if",
        "implements",
        "import",
        "in",
        "interface",
        "internal",
        "is",
        "let",
        "namespace",
        "new",
        "null",
        "nil",
        "operator",
        "out",
        "override",
        "package",
        "private",
        "protected",
        "public",
        "readonly",
        "record",
        "ref",
        "return",
        "sealed",
        "set",
        "static",
        "struct",
        "super",
        "switch",
        "this",
        "throw",
        "throws",
        "true",
        "try",
        "typedef",
        "typeof",
        "undefined",
        "using",
        "virtual",
        "volatile",
        "when",
        "where",
        "while",
        "with",
        "yield",
        "defer",
        "select",
        "chan",
        "map",
        "range",
        "type",
        "fun",
        "val",
        "template",
        "typename",
        "auto",
        "sizeof",
        "inline",
        "constexpr",
        "noexcept",
        "nullptr",
        "of",
        "instanceof",
        "void",
    ],
    types: C_TYPES,
    cap_types: true,
    preprocessor: true,
    ..lang("C-like", Mode::Code)
};

pub static PYTHON: Lang = Lang {
    line_comments: &["#"],
    triple_quotes: true,
    keywords: &[
        "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except",
        "False", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "None", "nonlocal", "not",
        "or", "pass", "raise", "return", "self", "True", "try", "while", "with", "yield", "match", "case",
    ],
    types: &["int", "str", "float", "bool", "list", "dict", "set", "tuple", "bytes", "object"],
    cap_types: true,
    ..lang("Python", Mode::Code)
};

pub static SHELL: Lang = Lang {
    line_comments: &["#"],
    multiline_quotes: &['"', '\''],
    keywords: &[
        "if", "then", "else", "elif", "fi", "for", "in", "do", "done", "while", "until", "case", "esac", "function",
        "return", "local", "export", "readonly", "echo", "exit", "set", "unset", "source", "shift", "cd", "true",
        "false",
    ],
    variables: Some('$'),
    ..lang("Shell", Mode::Code)
};

pub static POWERSHELL: Lang = Lang {
    line_comments: &["#"],
    block_comment: Some(("<#", "#>")),
    multiline_quotes: &['"', '\''],
    escape: '`',
    keywords: &[
        "begin",
        "break",
        "catch",
        "class",
        "continue",
        "data",
        "do",
        "dynamicparam",
        "else",
        "elseif",
        "end",
        "enum",
        "exit",
        "filter",
        "finally",
        "for",
        "foreach",
        "function",
        "if",
        "in",
        "param",
        "process",
        "return",
        "switch",
        "throw",
        "trap",
        "try",
        "until",
        "using",
        "while",
        "-eq",
        "-ne",
        "-gt",
        "-ge",
        "-lt",
        "-le",
        "-like",
        "-notlike",
        "-match",
        "-notmatch",
        "-and",
        "-or",
        "-not",
        "-contains",
        "-in",
    ],
    ignore_case: true,
    variables: Some('$'),
    ..lang("PowerShell", Mode::Code)
};

pub static BATCH: Lang = Lang {
    line_comments: &["::", "rem ", "@rem "],
    quotes: &['"'],
    escape: '^',
    keywords: &[
        "echo",
        "set",
        "if",
        "else",
        "goto",
        "call",
        "for",
        "in",
        "do",
        "exist",
        "not",
        "defined",
        "setlocal",
        "endlocal",
        "errorlevel",
        "exit",
        "shift",
        "pushd",
        "popd",
        "cd",
        "chcp",
        "del",
        "copy",
        "move",
        "mkdir",
        "md",
        "rd",
        "start",
        "equ",
        "neq",
        "lss",
        "leq",
        "gtr",
        "geq",
        "off",
        "on",
        "nul",
    ],
    ignore_case: true,
    variables: Some('%'),
    ..lang("Batch", Mode::Code)
};

pub static SQL: Lang = Lang {
    line_comments: &["--"],
    block_comment: Some(("/*", "*/")),
    keywords: &[
        "select",
        "from",
        "where",
        "and",
        "or",
        "not",
        "insert",
        "into",
        "values",
        "update",
        "set",
        "delete",
        "create",
        "table",
        "drop",
        "alter",
        "add",
        "index",
        "view",
        "join",
        "left",
        "right",
        "inner",
        "outer",
        "on",
        "as",
        "group",
        "by",
        "order",
        "having",
        "limit",
        "distinct",
        "null",
        "is",
        "in",
        "like",
        "between",
        "union",
        "all",
        "primary",
        "key",
        "foreign",
        "references",
        "default",
        "case",
        "when",
        "then",
        "else",
        "end",
        "exists",
        "desc",
        "asc",
        "begin",
        "commit",
        "rollback",
        "with",
        "true",
        "false",
    ],
    types: &["int", "integer", "varchar", "char", "text", "date", "datetime", "bigint", "decimal", "boolean", "float"],
    ignore_case: true,
    ..lang("SQL", Mode::Code)
};

pub static JSON: Lang = Lang {
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    quotes: &['"'],
    keywords: &["true", "false", "null"],
    keys: true,
    ..lang("JSON", Mode::Code)
};

pub static CSS: Lang = Lang {
    block_comment: Some(("/*", "*/")),
    keywords: &["important", "inherit", "initial", "none", "auto"],
    ..lang("CSS", Mode::Code)
};

pub static MAKE: Lang = Lang {
    line_comments: &["#"],
    keywords: &[
        "from",
        "run",
        "cmd",
        "copy",
        "add",
        "workdir",
        "env",
        "arg",
        "expose",
        "entrypoint",
        "volume",
        "user",
        "label",
        "ifeq",
        "ifneq",
        "ifdef",
        "ifndef",
        "else",
        "endif",
        "include",
        "define",
        "endef",
        "export",
    ],
    ignore_case: true,
    variables: Some('$'),
    ..lang("Makefile", Mode::Code)
};

pub static INI: Lang = Lang { line_comments: &[";", "#"], triple_quotes: true, ..lang("INI / TOML", Mode::Ini) };

pub static YAML: Lang = Lang { line_comments: &["#"], ..lang("YAML", Mode::Yaml) };

pub static MARKUP: Lang = Lang { block_comment: Some(("<!--", "-->")), ..lang("XML / HTML", Mode::Markup) };

pub static MARKDOWN: Lang = lang("Markdown", Mode::Markdown);

/// The language of a file, from its name; None for plain text.
pub fn detect(path: &Path) -> Option<&'static Lang> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    match name.as_str() {
        "makefile" | "gnumakefile" | "dockerfile" | "containerfile" => return Some(&MAKE),
        ".bashrc" | ".bash_profile" | ".profile" | ".zshrc" => return Some(&SHELL),
        ".gitconfig" | ".editorconfig" | ".gitattributes" | ".gitignore" => return Some(&INI),
        _ => {}
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e)?;
    by_name(ext)
}

/// The language for a file extension or a Markdown fence's info string ("rust", "py", "json"...).
pub fn by_name(name: &str) -> Option<&'static Lang> {
    Some(match name.to_lowercase().as_str() {
        "rs" | "rust" => &RUST,
        "c" | "h" | "cpp" | "hpp" | "cc" | "cxx" | "hh" | "cs" | "csharp" | "c#" | "c++" | "java" | "kt" | "kts"
        | "kotlin" | "go" | "golang" | "swift" | "js" | "mjs" | "cjs" | "jsx" | "javascript" | "ts" | "tsx"
        | "typescript" | "scala" | "dart" | "php" | "groovy" | "gradle" => &C_LIKE,
        "py" | "pyw" | "python" => &PYTHON,
        "sh" | "bash" | "zsh" | "ksh" | "shell" | "console" => &SHELL,
        "ps1" | "psm1" | "psd1" | "powershell" | "pwsh" => &POWERSHELL,
        "bat" | "cmd" | "batch" => &BATCH,
        "sql" => &SQL,
        "json" | "jsonc" | "json5" => &JSON,
        "css" | "scss" | "less" => &CSS,
        "toml" | "ini" | "cfg" | "conf" | "properties" | "inf" | "reg" => &INI,
        "yml" | "yaml" => &YAML,
        "xml" | "html" | "htm" | "xhtml" | "xaml" | "csproj" | "fsproj" | "vbproj" | "props" | "targets" | "svg"
        | "resx" | "config" | "manifest" | "plist" | "vue" => &MARKUP,
        "md" | "markdown" | "mdown" | "mkd" => &MARKDOWN,
        "mk" | "make" | "dockerfile" => &MAKE,
        _ => return None,
    })
}

/// Colours one line; returns its spans and the state the next line starts in.
pub fn line(lang: &'static Lang, text: &str, state: State) -> (Vec<Span>, State) {
    let chars: Vec<char> = text.chars().collect();
    let mut spans = Vec::new();
    let next = match lang.mode {
        Mode::Code => {
            let lex = match state {
                State::Code(l) => l,
                _ => Lex::Normal,
            };
            State::Code(code(lang, &chars, 0, lex, &mut spans))
        }
        Mode::Markup => {
            let lex = match state {
                State::Code(l) => l,
                _ => Lex::Normal,
            };
            State::Code(markup(lang, &chars, lex, &mut spans))
        }
        Mode::Ini => {
            let lex = match state {
                State::Code(l) => l,
                _ => Lex::Normal,
            };
            State::Code(ini(&chars, lex, &mut spans))
        }
        Mode::Yaml => {
            yaml(&chars, &mut spans);
            State::Normal
        }
        Mode::Markdown => markdown(&chars, state, &mut spans),
    };
    (spans, next)
}

fn starts(chars: &[char], i: usize, s: &str) -> bool {
    let n = s.chars().count();
    i + n <= chars.len() && chars[i..i + n].iter().zip(s.chars()).all(|(a, b)| *a == b)
}

fn starts_ignore_case(chars: &[char], i: usize, s: &str) -> bool {
    let n = s.chars().count();
    i + n <= chars.len() && chars[i..i + n].iter().zip(s.chars()).all(|(a, b)| a.eq_ignore_ascii_case(&b))
}

fn find(chars: &[char], from: usize, s: &str) -> Option<usize> {
    (from..chars.len()).find(|&i| starts(chars, i, s))
}

fn push(spans: &mut Vec<Span>, start: usize, end: usize, kind: Kind) {
    if end > start && kind != Kind::Normal {
        spans.push((start, end, kind));
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The end of a string that starts after `from`, or None when it runs past the line.
fn string_end(lang: &Lang, chars: &[char], from: usize, quote: char) -> Option<usize> {
    // Shell and PowerShell single quotes take everything literally.
    let escapes = !(quote == '\'' && lang.variables == Some('$'));
    let mut i = from;
    while i < chars.len() {
        if escapes && chars[i] == lang.escape && i + 1 < chars.len() {
            i += 2;
            continue;
        }
        if chars[i] == quote {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

/// The code lexer, from character `start` in state `lex`.
fn code(lang: &'static Lang, chars: &[char], start: usize, lex: Lex, spans: &mut Vec<Span>) -> Lex {
    let n = chars.len();
    let mut i = start;
    // Carry-over from the line before.
    match lex {
        Lex::Block => {
            let end = lang.block_comment.map(|(_, e)| e).unwrap_or("*/");
            match find(chars, i, end) {
                Some(k) => {
                    push(spans, i, k + end.chars().count(), Kind::Comment);
                    i = k + end.chars().count();
                }
                None => {
                    push(spans, i, n, Kind::Comment);
                    return Lex::Block;
                }
            }
        }
        Lex::Str(q) => match string_end(lang, chars, i, q) {
            Some(k) => {
                push(spans, i, k, Kind::String);
                i = k;
            }
            None => {
                push(spans, i, n, Kind::String);
                return Lex::Str(q);
            }
        },
        Lex::Triple(q) => {
            let end: String = [q, q, q].iter().collect();
            match find(chars, i, &end) {
                Some(k) => {
                    push(spans, i, k + 3, Kind::String);
                    i = k + 3;
                }
                None => {
                    push(spans, i, n, Kind::String);
                    return Lex::Triple(q);
                }
            }
        }
        Lex::Normal | Lex::Tag => {}
    }

    let first = chars.iter().position(|c| !c.is_whitespace()).unwrap_or(n);
    while i < n {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // Comments. "#" only starts one at the start or after a space (not in ${#x} or a URL).
        let comment =
            lang.line_comments.iter().any(|p| {
                let matches = if lang.ignore_case { starts_ignore_case(chars, i, p) } else { starts(chars, i, p) };
                if !matches {
                    false
                } else if p.starts_with('#') {
                    i == 0 || chars[i - 1].is_whitespace()
                } else if p.starts_with(|c: char| c.is_alphabetic() || c == '@') {
                    i == first // "rem " starts a statement
                } else {
                    true
                }
            }) || (lang.variables == Some('%') && i == first && starts_ignore_case(chars, i, "rem") && i + 3 == n);
        if comment {
            push(spans, i, n, Kind::Comment);
            return Lex::Normal;
        }
        if let Some((open, close)) = lang.block_comment
            && starts(chars, i, open)
        {
            let after = i + open.chars().count();
            match find(chars, after, close) {
                Some(k) => {
                    push(spans, i, k + close.chars().count(), Kind::Comment);
                    i = k + close.chars().count();
                    continue;
                }
                None => {
                    push(spans, i, n, Kind::Comment);
                    return Lex::Block;
                }
            }
        }
        if lang.preprocessor && c == '#' && i == first {
            let end = (i + 1..n).find(|&k| !chars[k].is_alphabetic()).unwrap_or(n);
            push(spans, i, end, Kind::Attr);
            i = end;
            continue;
        }
        // Strings.
        if lang.triple_quotes && (c == '"' || c == '\'') && i + 2 < n && chars[i + 1] == c && chars[i + 2] == c {
            let end: String = [c, c, c].iter().collect();
            match find(chars, i + 3, &end) {
                Some(k) => {
                    push(spans, i, k + 3, Kind::String);
                    i = k + 3;
                    continue;
                }
                None => {
                    push(spans, i, n, Kind::String);
                    return Lex::Triple(c);
                }
            }
        }
        if lang.quotes.contains(&c) {
            // Rust lifetimes ('a) are not character literals.
            if c == '\'' && std::ptr::eq(lang, &RUST) {
                let is_char = (i + 2 < n && chars[i + 2] == '\'') || (i + 1 < n && chars[i + 1] == '\\');
                if !is_char {
                    let end = (i + 1..n).find(|&k| !is_word(chars[k])).unwrap_or(n);
                    push(spans, i, end, Kind::Type);
                    i = end.max(i + 1);
                    continue;
                }
            }
            match string_end(lang, chars, i + 1, c) {
                Some(k) => {
                    let key = lang.keys && chars[k..].iter().find(|c| !c.is_whitespace()) == Some(&':');
                    push(spans, i, k, if key { Kind::Attr } else { Kind::String });
                    i = k;
                    continue;
                }
                None => {
                    push(spans, i, n, Kind::String);
                    return if lang.multiline_quotes.contains(&c) { Lex::Str(c) } else { Lex::Normal };
                }
            }
        }
        // Numbers (also 0x1F, 1_000, 3.14e-2, 10px).
        if c.is_ascii_digit() && (i == 0 || !is_word(chars[i - 1])) {
            let mut k = i + 1;
            while k < n && (is_word(chars[k]) || (chars[k] == '.' && k + 1 < n && chars[k + 1].is_ascii_digit())) {
                k += 1;
            }
            push(spans, i, k, Kind::Number);
            i = k;
            continue;
        }
        // Variables: $name, ${name}, %name%, %%i, %1.
        if Some(c) == lang.variables {
            let end = if c == '%' {
                if i + 1 < n && (chars[i + 1] == '%' || chars[i + 1].is_ascii_digit()) {
                    (i + 2..n).find(|&k| !is_word(chars[k])).unwrap_or(n).max(i + 2)
                } else {
                    find(chars, i + 1, "%").map(|k| k + 1).unwrap_or(i + 1)
                }
            } else if i + 1 < n && chars[i + 1] == '{' {
                find(chars, i + 2, "}").map(|k| k + 1).unwrap_or(n)
            } else {
                (i + 1..n).find(|&k| !(is_word(chars[k]) || chars[k] == ':')).unwrap_or(n)
            };
            if end > i + 1 {
                push(spans, i, end, Kind::Variable);
                i = end;
                continue;
            }
        }
        // Decorators and attributes: @Override, @property, #[derive].
        if c == '@' && i + 1 < n && chars[i + 1].is_alphabetic() {
            let end = (i + 1..n).find(|&k| !(is_word(chars[k]) || chars[k] == '.')).unwrap_or(n);
            push(spans, i, end, Kind::Attr);
            i = end;
            continue;
        }
        if c == '#' && std::ptr::eq(lang, &RUST) && i + 1 < n && (chars[i + 1] == '[' || chars[i + 1] == '!') {
            let end = find(chars, i, "]").map(|k| k + 1).unwrap_or(n);
            push(spans, i, end, Kind::Attr);
            i = end;
            continue;
        }
        // Words: keywords, types, function calls. PowerShell operators (-eq) count as words.
        let dash_word = c == '-' && lang.ignore_case && i + 1 < n && chars[i + 1].is_alphabetic();
        if is_word(c) || dash_word {
            let mut k = i + 1;
            while k < n
                && (is_word(chars[k])
                    || (lang.variables == Some('$') && chars[k] == '-' && k + 1 < n && is_word(chars[k + 1])))
            {
                k += 1;
            }
            let word: String = chars[i..k].iter().collect();
            let keyword = if lang.ignore_case {
                lang.keywords.iter().any(|w| w.eq_ignore_ascii_case(&word))
            } else {
                lang.keywords.contains(&word.as_str())
            };
            let next = chars[k..].iter().find(|c| !c.is_whitespace()).copied();
            let kind = if keyword {
                Kind::Keyword
            } else if lang.types.contains(&word.as_str()) {
                Kind::Type
            } else if next == Some('(') || (next == Some('!') && std::ptr::eq(lang, &RUST)) {
                Kind::Function
            } else if lang.cap_types && word.starts_with(|c: char| c.is_uppercase()) {
                Kind::Type
            } else if lang.variables == Some('%') && i == first && i > 0 && chars[i - 1] == ':' {
                Kind::Function
            } else {
                Kind::Normal
            };
            push(spans, i, k, kind);
            i = k;
            continue;
        }
        // Batch labels (":name" at the start of a line).
        if c == ':' && i == first && lang.variables == Some('%') {
            let end = (i + 1..n).find(|&k| chars[k].is_whitespace()).unwrap_or(n);
            push(spans, i, end, Kind::Function);
            i = end;
            continue;
        }
        i += 1;
    }
    Lex::Normal
}

/// XML / HTML: tags, attributes, strings, comments; tags may span lines.
fn markup(lang: &Lang, chars: &[char], lex: Lex, spans: &mut Vec<Span>) -> Lex {
    let n = chars.len();
    let mut i = 0;
    let mut in_tag = lex == Lex::Tag;
    if lex == Lex::Block {
        match find(chars, 0, "-->") {
            Some(k) => {
                push(spans, 0, k + 3, Kind::Comment);
                i = k + 3;
            }
            None => {
                push(spans, 0, n, Kind::Comment);
                return Lex::Block;
            }
        }
    }
    while i < n {
        let c = chars[i];
        if in_tag {
            if c == '>'
                || (c == '/' && i + 1 < n && chars[i + 1] == '>')
                || (c == '?' && i + 1 < n && chars[i + 1] == '>')
            {
                let end = if c == '>' { i + 1 } else { i + 2 };
                push(spans, i, end, Kind::Tag);
                i = end;
                in_tag = false;
            } else if c == '"' || c == '\'' {
                let end = (i + 1..n).find(|&k| chars[k] == c).map(|k| k + 1).unwrap_or(n);
                push(spans, i, end, Kind::String);
                i = end;
            } else if is_word(c) {
                let end = (i..n)
                    .find(|&k| !(is_word(chars[k]) || chars[k] == '-' || chars[k] == ':' || chars[k] == '.'))
                    .unwrap_or(n);
                push(spans, i, end, Kind::Attr);
                i = end;
            } else {
                i += 1;
            }
            continue;
        }
        if let Some((open, _)) = lang.block_comment
            && starts(chars, i, open)
        {
            match find(chars, i + 4, "-->") {
                Some(k) => {
                    push(spans, i, k + 3, Kind::Comment);
                    i = k + 3;
                    continue;
                }
                None => {
                    push(spans, i, n, Kind::Comment);
                    return Lex::Block;
                }
            }
        }
        if c == '<' && i + 1 < n && (chars[i + 1].is_alphabetic() || matches!(chars[i + 1], '/' | '?' | '!')) {
            let end = (i + 1..n)
                .find(|&k| chars[k].is_whitespace() || chars[k] == '>' || (chars[k] == '/' && k > i + 1))
                .unwrap_or(n);
            push(spans, i, end, Kind::Tag);
            i = end;
            in_tag = true;
            continue;
        }
        if c == '&'
            && let Some(end) = (i + 1..n.min(i + 10)).find(|&k| chars[k] == ';')
        {
            push(spans, i, end + 1, Kind::Number);
            i = end + 1;
            continue;
        }
        i += 1;
    }
    if in_tag { Lex::Tag } else { Lex::Normal }
}

/// INI / TOML: [sections], key = value, ; and # comments, """ strings.
fn ini(chars: &[char], lex: Lex, spans: &mut Vec<Span>) -> Lex {
    let n = chars.len();
    if let Lex::Triple(_) | Lex::Str(_) = lex {
        return code(&VALUE_INI, chars, 0, lex, spans);
    }
    let first = chars.iter().position(|c| !c.is_whitespace()).unwrap_or(n);
    if first == n {
        return Lex::Normal;
    }
    if chars[first] == ';' || chars[first] == '#' {
        push(spans, first, n, Kind::Comment);
        return Lex::Normal;
    }
    if chars[first] == '[' {
        let end = (first..n).rfind(|&k| chars[k] == ']').map(|k| k + 1).unwrap_or(n);
        push(spans, first, end, Kind::Heading);
        comment_after(chars, end, spans, &[';', '#']);
        return Lex::Normal;
    }
    match (first..n).find(|&k| chars[k] == '=' || chars[k] == ':') {
        Some(eq) => {
            push(spans, first, eq, Kind::Attr);
            code(&VALUE_INI, chars, eq + 1, Lex::Normal, spans)
        }
        None => Lex::Normal,
    }
}

/// Values in INI / TOML / YAML: strings, numbers, true / false.
static VALUE_INI: Lang = Lang { line_comments: &[";", "#"], ..VALUE_BASE };
const VALUE_BASE: Lang = Lang {
    triple_quotes: true,
    keywords: &["true", "false", "yes", "no", "on", "off", "null", "none"],
    ignore_case: true,
    ..lang("value", Mode::Code)
};
static VALUE_YAML: Lang = Lang { line_comments: &["#"], triple_quotes: false, ..VALUE_BASE };

fn comment_after(chars: &[char], from: usize, spans: &mut Vec<Span>, marks: &[char]) {
    if let Some(k) = (from..chars.len()).find(|&k| marks.contains(&chars[k])) {
        push(spans, k, chars.len(), Kind::Comment);
    }
}

/// YAML: key: value, - list items, # comments, --- document markers.
fn yaml(chars: &[char], spans: &mut Vec<Span>) {
    let n = chars.len();
    let mut i = chars.iter().position(|c| !c.is_whitespace()).unwrap_or(n);
    if i == n {
        return;
    }
    if chars[i] == '#' {
        push(spans, i, n, Kind::Comment);
        return;
    }
    if starts(chars, i, "---") || starts(chars, i, "...") {
        push(spans, i, n, Kind::Border);
        return;
    }
    while i + 1 < n && chars[i] == '-' && chars[i + 1] == ' ' {
        push(spans, i, i + 1, Kind::ListMark);
        i += 2;
        while i < n && chars[i] == ' ' {
            i += 1;
        }
    }
    // A key ends at ": " or at the end of the line; quoted keys too.
    let colon = (i..n).find(|&k| chars[k] == ':' && (k + 1 == n || chars[k + 1] == ' '));
    let starts_value = match colon {
        Some(k) if !chars[i..k].contains(&'"') || chars[i] == '"' => {
            push(spans, i, k, Kind::Attr);
            k + 1
        }
        _ => i,
    };
    code(&VALUE_YAML, chars, starts_value, Lex::Normal, spans);
}

/// Markdown source (the editor and the viewer's raw mode).
fn markdown(chars: &[char], state: State, spans: &mut Vec<Span>) -> State {
    let n = chars.len();
    let first = chars.iter().position(|c| !c.is_whitespace()).unwrap_or(n);
    let fence = |c: char| first + 2 < n && chars[first] == c && chars[first + 1] == c && chars[first + 2] == c;
    if let State::Fence(lang, lex, mark) = state {
        if fence(mark) {
            push(spans, 0, n, Kind::Border);
            return State::Normal;
        }
        return match lang {
            Some(l) => {
                let (inner, next) = line(l, &chars.iter().collect::<String>(), State::Code(lex));
                spans.extend(inner);
                let lex = match next {
                    State::Code(x) => x,
                    _ => Lex::Normal,
                };
                State::Fence(lang, lex, mark)
            }
            None => {
                push(spans, 0, n, Kind::Code);
                state
            }
        };
    }
    if first == n {
        return State::Normal;
    }
    if fence('`') || fence('~') {
        push(spans, 0, n, Kind::Border);
        let mark = chars[first];
        let info: String = chars[first..].iter().skip_while(|c| **c == mark).collect();
        let name = info.trim().split(|c: char| c.is_whitespace() || c == ',' || c == '{').next().unwrap_or("");
        return State::Fence(by_name(name), Lex::Normal, mark);
    }
    match chars[first] {
        '#' => {
            push(spans, first, n, Kind::Heading);
            return State::Normal;
        }
        '>' => {
            push(spans, first, n, Kind::Quote);
            return State::Normal;
        }
        _ => {}
    }
    let rule = chars[first..].iter().filter(|c| !c.is_whitespace()).collect::<String>();
    if rule.len() >= 3
        && (rule.chars().all(|c| c == '-') || rule.chars().all(|c| c == '*') || rule.chars().all(|c| c == '_'))
    {
        push(spans, first, n, Kind::Border);
        return State::Normal;
    }
    let mut i = first;
    // List markers: "- ", "* ", "+ ", "1. ", "1) ".
    if i + 1 < n && matches!(chars[i], '-' | '*' | '+') && chars[i + 1] == ' ' {
        push(spans, i, i + 1, Kind::ListMark);
        i += 2;
    } else if let Some(k) = (i..n).find(|&k| !chars[k].is_ascii_digit())
        && k > i
        && k + 1 < n
        && (chars[k] == '.' || chars[k] == ')')
        && chars[k + 1] == ' '
    {
        push(spans, i, k + 1, Kind::ListMark);
        i = k + 2;
    }
    inline_markdown(chars, i, spans);
    State::Normal
}

/// `code`, **bold**, [links](url) and table pipes inside a Markdown line.
pub fn inline_markdown(chars: &[char], from: usize, spans: &mut Vec<Span>) {
    let n = chars.len();
    let mut i = from;
    while i < n {
        let c = chars[i];
        if c == '\\' {
            i += 2;
            continue;
        }
        if c == '`'
            && let Some(k) = find(chars, i + 1, "`")
        {
            push(spans, i, k + 1, Kind::Code);
            i = k + 1;
            continue;
        }
        if (c == '*' || c == '_') && i + 1 < n && chars[i + 1] == c {
            let close: String = [c, c].iter().collect();
            if let Some(k) = find(chars, i + 2, &close) {
                push(spans, i, k + 2, Kind::Emphasis);
                i = k + 2;
                continue;
            }
        }
        if c == '[' || (c == '!' && i + 1 < n && chars[i + 1] == '[') {
            let open = if c == '!' { i + 1 } else { i };
            if let Some(close) = find(chars, open + 1, "]")
                && close + 1 < n
                && chars[close + 1] == '('
                && let Some(end) = find(chars, close + 2, ")")
            {
                push(spans, i, end + 1, Kind::Link);
                i = end + 1;
                continue;
            }
        }
        if c == '|' {
            push(spans, i, i + 1, Kind::Border);
        }
        i += 1;
    }
}

/// Spans for every line of a text, carrying the state from line to line.
pub fn all(lang: &'static Lang, lines: &[String]) -> Vec<Vec<Span>> {
    let mut state = State::Normal;
    lines
        .iter()
        .map(|l| {
            let (spans, next) = line(lang, l, state);
            state = next;
            spans
        })
        .collect()
}

/// The style of each kind, made to suit the viewer's colours in the skin: bright colours on
/// dark backgrounds, darker ones on light backgrounds, and only brightness and bold for the
/// one-colour phosphor skins.
pub fn style(skin: &Skin, kind: Kind) -> Style {
    use Color::*;
    let base = skin.get("viewer");
    if kind == Kind::Normal {
        return base;
    }
    let bg = base.bg.unwrap_or(Black);
    let fg = |c: Color| base.fg(c);
    let bold = |s: Style| s.add_modifier(Modifier::BOLD);
    if skin.id == "green" || skin.id == "amber" {
        let bright = skin.get("directory").fg.unwrap_or(White);
        return match kind {
            Kind::Comment => fg(DarkGray),
            Kind::Keyword | Kind::Heading | Kind::Tag => bold(fg(bright)),
            Kind::String | Kind::Number | Kind::Code | Kind::Link | Kind::Emphasis => fg(bright),
            Kind::Border | Kind::ListMark | Kind::Quote => fg(bright),
            _ => base,
        };
    }
    let light = match bg {
        White | Gray | LightYellow | LightCyan => true,
        Rgb(r, g, b) => (r as u32 * 299 + g as u32 * 587 + b as u32 * 114) / 1000 > 140,
        _ => false,
    };
    let blue = matches!(bg, Blue);
    if light {
        match kind {
            Kind::Comment => fg(DarkGray),
            Kind::String => fg(Green),
            Kind::Number => fg(Magenta),
            Kind::Keyword => bold(fg(Blue)),
            Kind::Type => fg(Cyan),
            Kind::Function => fg(Black),
            Kind::Variable => fg(Red),
            Kind::Attr => fg(Magenta),
            Kind::Tag => fg(Blue),
            Kind::Heading => bold(fg(Blue)),
            Kind::Code => fg(Red),
            Kind::Border => fg(DarkGray),
            Kind::Quote => fg(DarkGray).add_modifier(Modifier::ITALIC),
            Kind::ListMark => bold(fg(Red)),
            Kind::Link => fg(Blue).add_modifier(Modifier::UNDERLINED),
            Kind::Emphasis => bold(fg(Black)),
            Kind::Normal => base,
        }
    } else {
        match kind {
            // DarkGray is hard to read on blue.
            Kind::Comment => fg(if blue { Cyan } else { DarkGray }),
            Kind::String => fg(LightGreen),
            Kind::Number => fg(LightMagenta),
            Kind::Keyword => bold(fg(LightYellow)),
            Kind::Type => fg(LightCyan),
            Kind::Function => fg(White),
            Kind::Variable => fg(LightRed),
            Kind::Attr => fg(if blue { LightMagenta } else { LightBlue }),
            Kind::Tag => fg(if blue { LightCyan } else { LightBlue }),
            Kind::Heading => bold(fg(LightYellow)),
            Kind::Code => fg(LightGreen),
            Kind::Border => fg(Cyan),
            Kind::Quote => fg(Cyan).add_modifier(Modifier::ITALIC),
            Kind::ListMark => bold(fg(LightYellow)),
            Kind::Link => fg(LightCyan).add_modifier(Modifier::UNDERLINED),
            Kind::Emphasis => bold(fg(White)),
            Kind::Normal => base,
        }
    }
}

/// The kind of character `i`, given a line's spans (later spans win).
pub fn kind_at(spans: &[Span], i: usize) -> Kind {
    spans.iter().rev().find(|(s, e, _)| i >= *s && i < *e).map(|s| s.2).unwrap_or(Kind::Normal)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(lang: &'static Lang, text: &str) -> Vec<(String, Kind)> {
        let (spans, _) = line(lang, text, State::Normal);
        let chars: Vec<char> = text.chars().collect();
        spans.iter().map(|(s, e, k)| (chars[*s..*e].iter().collect(), *k)).collect()
    }

    fn has(lang: &'static Lang, text: &str, word: &str, kind: Kind) -> bool {
        kinds(lang, text).iter().any(|(w, k)| w == word && *k == kind)
    }

    #[test]
    fn languages_are_found_by_name() {
        assert_eq!(detect(Path::new("src/main.rs")).unwrap().name, "Rust");
        assert_eq!(detect(Path::new("Program.CS")).unwrap().name, "C-like");
        assert_eq!(detect(Path::new("dc.cmd")).unwrap().name, "Batch");
        assert_eq!(detect(Path::new("README.md")).unwrap().name, "Markdown");
        assert_eq!(detect(Path::new("Dockerfile")).unwrap().name, "Makefile");
        assert!(detect(Path::new("notes.txt")).is_none());
        assert!(detect(Path::new("noext")).is_none());
    }

    #[test]
    fn rust_keywords_strings_comments_numbers_types() {
        let t = r#"pub fn main() -> Vec<u8> { let s = "a \" b"; 0x1F; 'c'; x<'a> } // done"#;
        assert!(has(&RUST, t, "pub", Kind::Keyword));
        assert!(has(&RUST, t, "main", Kind::Function));
        assert!(has(&RUST, t, "Vec", Kind::Type));
        assert!(has(&RUST, t, "u8", Kind::Type));
        assert!(has(&RUST, t, r#""a \" b""#, Kind::String));
        assert!(has(&RUST, t, "0x1F", Kind::Number));
        assert!(has(&RUST, t, "'c'", Kind::String));
        assert!(has(&RUST, t, "'a", Kind::Type), "a lifetime, not a character");
        assert!(has(&RUST, t, "// done", Kind::Comment));
        assert!(has(&RUST, "#[derive(Debug)]", "#[derive(Debug)]", Kind::Attr));
        assert!(has(&RUST, "println!(\"x\")", "println", Kind::Function));
    }

    #[test]
    fn block_comments_and_strings_carry_over_lines() {
        let lines: Vec<String> =
            ["int a; /* start", "still comment", "end */ int b;"].iter().map(|s| s.to_string()).collect();
        let spans = all(&C_LIKE, &lines);
        assert_eq!(spans[1], vec![(0, 13, Kind::Comment)]);
        assert!(spans[2].contains(&(0, 6, Kind::Comment)));
        assert!(spans[2].iter().any(|s| s.2 == Kind::Type), "int after the comment");

        let py: Vec<String> = ["x = '''doc", "more", "''' + 1"].iter().map(|s| s.to_string()).collect();
        let spans = all(&PYTHON, &py);
        assert_eq!(spans[1], vec![(0, 4, Kind::String)]);
        assert!(spans[2].contains(&(6, 7, Kind::Number)));
    }

    #[test]
    fn shell_batch_and_powershell() {
        assert!(has(&SHELL, "echo $HOME # note", "$HOME", Kind::Variable));
        assert!(has(&SHELL, "echo $HOME # note", "# note", Kind::Comment));
        assert!(!kinds(&SHELL, "echo ${#arr}").iter().any(|(_, k)| *k == Kind::Comment));
        assert!(has(&BATCH, "rem a comment", "rem a comment", Kind::Comment));
        assert!(has(&BATCH, "set \"X=%TEMP%\\a\"", "set", Kind::Keyword));
        assert!(has(&BATCH, "echo %TEMP% %%c %1", "%TEMP%", Kind::Variable));
        assert!(has(&BATCH, "echo %TEMP% %%c %1", "%%c", Kind::Variable));
        assert!(has(&BATCH, ":loop", ":loop", Kind::Function));
        assert!(has(&POWERSHELL, "if ($x -eq 1) { Write-Host 'hi' }", "-eq", Kind::Keyword));
        assert!(has(&POWERSHELL, "if ($x -eq 1) { Write-Host 'hi' }", "$x", Kind::Variable));
        assert!(has(&POWERSHELL, "IF ($x) {}", "IF", Kind::Keyword));
    }

    #[test]
    fn json_keys_ini_yaml_and_markup() {
        assert!(has(&JSON, r#"{"name": "dc", "n": 1, "ok": true}"#, r#""name""#, Kind::Attr));
        assert!(has(&JSON, r#"{"name": "dc", "n": 1, "ok": true}"#, r#""dc""#, Kind::String));
        assert!(has(&JSON, r#"{"name": "dc", "n": 1, "ok": true}"#, "true", Kind::Keyword));
        assert!(has(&INI, "[package]", "[package]", Kind::Heading));
        assert!(has(&INI, "version = \"0.4.0\" # x", "version ", Kind::Attr));
        assert!(has(&INI, "version = \"0.4.0\" # x", "\"0.4.0\"", Kind::String));
        assert!(has(&INI, "; comment", "; comment", Kind::Comment));
        assert!(has(&YAML, "  - name: build # ci", "name", Kind::Attr));
        assert!(has(&YAML, "  - name: build # ci", "-", Kind::ListMark));
        assert!(has(&YAML, "  - name: build # ci", "# ci", Kind::Comment));
        let xml = r#"<Project Sdk="Microsoft.NET.Sdk"> <!-- c --> &amp;"#;
        assert!(has(&MARKUP, xml, "<Project", Kind::Tag));
        assert!(has(&MARKUP, xml, "Sdk", Kind::Attr));
        assert!(has(&MARKUP, xml, "\"Microsoft.NET.Sdk\"", Kind::String));
        assert!(has(&MARKUP, xml, "<!-- c -->", Kind::Comment));
        assert!(has(&MARKUP, xml, "&amp;", Kind::Number));
    }

    #[test]
    fn markdown_source_with_a_code_block() {
        let lines: Vec<String> = [
            "# Title",
            "Some `code` and **bold** [link](http://x)",
            "```rust",
            "let x = 1;",
            "```",
            "- item",
            "| a | b |",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let spans = all(&MARKDOWN, &lines);
        assert_eq!(spans[0], vec![(0, 7, Kind::Heading)]);
        assert!(spans[1].contains(&(5, 11, Kind::Code)));
        assert!(spans[1].contains(&(16, 24, Kind::Emphasis)));
        assert!(spans[1].iter().any(|s| s.2 == Kind::Link));
        assert_eq!(spans[2], vec![(0, 7, Kind::Border)]);
        assert!(spans[3].contains(&(0, 3, Kind::Keyword)), "the block is coloured as Rust");
        assert_eq!(spans[4], vec![(0, 3, Kind::Border)]);
        assert_eq!(spans[5], vec![(0, 1, Kind::ListMark)]);
        assert!(spans[6].contains(&(0, 1, Kind::Border)));
    }

    #[test]
    fn styles_suit_the_skin() {
        let classic = Skin::classic();
        assert_eq!(style(&classic, Kind::Normal), classic.get("viewer"));
        assert_eq!(style(&classic, Kind::Comment).fg, Some(Color::Cyan), "no dark grey on blue");
        assert_eq!(style(&Skin::light(), Kind::Keyword).fg, Some(Color::Blue));
        let green = Skin::green();
        assert_eq!(style(&green, Kind::String).bg, green.get("viewer").bg);
        assert_eq!(style(&green, Kind::String).fg, Some(Color::LightGreen));
    }
}
