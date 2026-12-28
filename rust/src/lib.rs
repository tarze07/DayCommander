//! DayCommander in Rust: a two-panel file manager in the style of Midnight Commander,
//! drawn with ratatui. The binary (`main.rs`) only sets up the terminal; everything else
//! lives here so the tests can drive the whole program.

pub mod app;
pub mod clipboard;
pub mod compare;
pub mod console;
pub mod editor;
pub mod entry;
pub mod format;
pub mod highlight;
pub mod history;
pub mod markdown;
pub mod ops;
pub mod panel;
pub mod platform;
pub mod search;
pub mod settings;
pub mod shell;
pub mod shell_cd;
pub mod skin;
pub mod text_input;
pub mod ui;
pub mod viewer;
