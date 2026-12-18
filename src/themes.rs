use std::fs;
use std::path::{Path, PathBuf};

use sourceview5 as gsv;

pub const DEFAULT_THEME: &str = "solarized-light-golden-sand";
const DEFAULT_XML: &str = include_str!("../themes/solarized-light-golden-sand.xml");

pub fn app_data_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from(".local/share"));
    base.join("sagitta")
}

pub fn styles_dir() -> PathBuf {
    app_data_dir().join("styles")
}

pub fn manager() -> gsv::StyleSchemeManager {
    let dir = styles_dir();
    let _ = fs::create_dir_all(&dir);
    let _ = fs::write(dir.join(format!("{DEFAULT_THEME}.xml")), DEFAULT_XML);
    let manager = gsv::StyleSchemeManager::new();
    manager.prepend_search_path(&dir.to_string_lossy());
    manager.force_rescan();
    manager
}

pub fn options(manager: &gsv::StyleSchemeManager) -> Vec<(String, String)> {
    manager.force_rescan();
    let mut options: Vec<(String, String)> = manager
        .scheme_ids()
        .into_iter()
        .map(|id| {
            let id = id.to_string();
            let name = manager
                .scheme(&id)
                .map(|scheme| scheme.name().to_string())
                .unwrap_or_else(|| id.clone());
            (id, name)
        })
        .collect();
    options.sort_by(|left, right| {
        let left_default = left.0 == DEFAULT_THEME;
        let right_default = right.0 == DEFAULT_THEME;
        right_default
            .cmp(&left_default)
            .then_with(|| left.1.to_lowercase().cmp(&right.1.to_lowercase()))
            .then_with(|| left.0.cmp(&right.0))
    });
    if !options.iter().any(|(id, _)| id == DEFAULT_THEME) && manager.scheme(DEFAULT_THEME).is_some()
    {
        options.insert(0, (DEFAULT_THEME.to_string(), "Golden Sand".to_string()));
    }
    options
}

pub fn import_file(source: &Path) -> Result<String, String> {
    let xml = fs::read_to_string(source)
        .map_err(|error| format!("Could not read {}: {error}", source.display()))?;
    let id = parse_scheme_id(&xml).ok_or_else(|| {
        "The file does not contain a <style-scheme id=\"...\"> element.".to_string()
    })?;
    if id.is_empty()
        || !id.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        })
    {
        return Err("The theme id may only contain letters, digits, '.', '-' and '_'.".to_string());
    }
    if id == DEFAULT_THEME {
        return Err(format!(
            "The theme id {DEFAULT_THEME} is reserved for the built-in default theme."
        ));
    }
    let dir = styles_dir();
    fs::create_dir_all(&dir)
        .map_err(|error| format!("Could not create {}: {error}", dir.display()))?;
    fs::write(dir.join(format!("{id}.xml")), xml)
        .map_err(|error| format!("Could not import {}: {error}", source.display()))?;
    Ok(id)
}

pub fn remove_theme(id: &str) {
    let _ = fs::remove_file(styles_dir().join(format!("{id}.xml")));
}

fn parse_scheme_id(xml: &str) -> Option<String> {
    let start = xml.find("<style-scheme")?;
    let rest = &xml[start + "<style-scheme".len()..];
    let tag_end = rest.find('>')?;
    let tag = &rest[..tag_end];
    let id_pos = tag.find("id")?;
    let after_id = tag[id_pos + 2..].trim_start();
    let after_equals = after_id.strip_prefix('=')?.trim_start();
    let quote = after_equals.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let body = &after_equals[quote.len_utf8()..];
    let end = body.find(quote)?;
    Some(body[..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_default_theme_matches_its_id() {
        assert_eq!(parse_scheme_id(DEFAULT_XML).as_deref(), Some(DEFAULT_THEME));
    }

    #[test]
    fn parses_theme_id_with_single_quotes() {
        let xml = "<style-scheme id='amber-night' name='Amber Night'>";
        assert_eq!(parse_scheme_id(xml).as_deref(), Some("amber-night"));
    }

    #[test]
    fn rejects_a_non_theme_xml_document() {
        assert_eq!(parse_scheme_id("<interface><object/></interface>"), None);
    }
}
