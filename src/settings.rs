use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::themes::DEFAULT_THEME;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub source_theme: String,
    pub font: String,
    pub font_size: u32,
    pub wrap: bool,
    pub line_numbers: bool,
    pub tab_width: u32,
    pub indent_width: u32,
    pub indent_style: String,
    pub auto_indent: bool,
    pub show_right_margin: bool,
    pub right_margin_position: u32,
    pub spellcheck: bool,
    pub show_overview: bool,
    pub recolor_window: bool,
    pub recolor_headerbar: bool,
    pub restore_session: bool,
    pub save_unsaved_on_close: bool,
    pub unsaved_location: String,
    pub last_save_directory: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            source_theme: DEFAULT_THEME.to_string(),
            font: "Monospace".to_string(),
            font_size: 14,
            wrap: true,
            line_numbers: true,
            tab_width: 8,
            indent_width: 8,
            indent_style: "tabs".to_string(),
            auto_indent: true,
            show_right_margin: false,
            right_margin_position: 80,
            spellcheck: true,
            show_overview: true,
            recolor_window: true,
            recolor_headerbar: true,
            restore_session: true,
            save_unsaved_on_close: false,
            unsaved_location: String::new(),
            last_save_directory: String::new(),
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = config_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, text + "\n");
        }
    }
}

fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("sagitta").join("settings.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_sensible() {
        let settings = Settings::default();
        assert_eq!(settings.theme, "system");
        assert_eq!(settings.source_theme, DEFAULT_THEME);
        assert_eq!(settings.font, "Monospace");
        assert_eq!(settings.font_size, 14);
        assert!(settings.wrap);
        assert!(settings.line_numbers);
        assert_eq!(settings.tab_width, 8);
        assert_eq!(settings.indent_width, 8);
        assert_eq!(settings.indent_style, "tabs");
        assert!(settings.auto_indent);
        assert!(!settings.show_right_margin);
        assert_eq!(settings.right_margin_position, 80);
        assert!(settings.spellcheck);
        assert!(settings.show_overview);
        assert!(settings.recolor_window);
        assert!(settings.recolor_headerbar);
        assert!(settings.restore_session);
        assert!(!settings.save_unsaved_on_close);
        assert!(settings.unsaved_location.is_empty());
        assert!(settings.last_save_directory.is_empty());
    }

    #[test]
    fn round_trips() {
        let settings = Settings {
            theme: "dark".to_string(),
            source_theme: "amber-night".to_string(),
            font: "Iosevka".to_string(),
            font_size: 16,
            wrap: false,
            line_numbers: false,
            tab_width: 2,
            indent_width: 6,
            indent_style: "spaces".to_string(),
            auto_indent: false,
            show_right_margin: true,
            right_margin_position: 100,
            spellcheck: false,
            show_overview: false,
            recolor_window: false,
            recolor_headerbar: false,
            restore_session: false,
            save_unsaved_on_close: true,
            unsaved_location: "/tmp/recovery".to_string(),
            last_save_directory: "/tmp/saves".to_string(),
        };
        let text = serde_json::to_string(&settings).unwrap();
        let parsed: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.theme, settings.theme);
        assert_eq!(parsed.source_theme, settings.source_theme);
        assert_eq!(parsed.font, settings.font);
        assert_eq!(parsed.font_size, settings.font_size);
        assert_eq!(parsed.wrap, settings.wrap);
        assert_eq!(parsed.line_numbers, settings.line_numbers);
        assert_eq!(parsed.tab_width, settings.tab_width);
        assert_eq!(parsed.indent_width, settings.indent_width);
        assert_eq!(parsed.indent_style, settings.indent_style);
        assert_eq!(parsed.auto_indent, settings.auto_indent);
        assert_eq!(parsed.show_right_margin, settings.show_right_margin);
        assert_eq!(parsed.right_margin_position, settings.right_margin_position);
        assert_eq!(parsed.spellcheck, settings.spellcheck);
        assert_eq!(parsed.show_overview, settings.show_overview);
        assert_eq!(parsed.recolor_window, settings.recolor_window);
        assert_eq!(parsed.recolor_headerbar, settings.recolor_headerbar);
        assert_eq!(parsed.restore_session, settings.restore_session);
        assert_eq!(parsed.save_unsaved_on_close, settings.save_unsaved_on_close);
        assert_eq!(parsed.unsaved_location, settings.unsaved_location);
        assert_eq!(parsed.last_save_directory, settings.last_save_directory);
    }

    #[test]
    fn missing_fields_fall_back_to_defaults() {
        let parsed: Settings = serde_json::from_str(r#"{"theme":"light"}"#).unwrap();
        assert_eq!(parsed.theme, "light");
        assert_eq!(parsed.source_theme, DEFAULT_THEME);
        assert_eq!(parsed.font_size, Settings::default().font_size);
        assert_eq!(parsed.tab_width, Settings::default().tab_width);
        assert!(parsed.restore_session);
        assert!(!parsed.save_unsaved_on_close);
        assert!(parsed.last_save_directory.is_empty());
    }
}
