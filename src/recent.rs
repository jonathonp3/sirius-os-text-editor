use std::path::{Path, PathBuf};

use gtk4 as gtk;
use gtk4::prelude::*;

/// Application name stored in the standard GTK recent-files list.
///
/// This is deliberately not localized: it identifies Sagitta in
/// `recently-used.xbel` and is used to filter the shared recent list down to
/// documents that Sagitta itself opened or saved.
pub const APP_NAME: &str = "Sagitta";
const APP_EXEC: &str = "sagitta %U";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentDocument {
    pub path: PathBuf,
    pub display_name: String,
    pub location: String,
    pub uri: String,
    pub visited: i64,
}

/// Standard GTK recent documents registered by Sagitta.
///
/// Only local files that still exist are returned. Stale entries are skipped
/// rather than reported as errors, and the list is ordered newest first.
pub fn documents() -> Vec<RecentDocument> {
    let mut documents = gtk::RecentManager::default()
        .items()
        .into_iter()
        .filter(|info| info.has_application(APP_NAME))
        .filter_map(|info| {
            let uri = info.uri().to_string();
            let path = gtk::gio::File::for_uri(&uri).path()?;
            document_for_path(
                path,
                uri,
                Some(info.display_name().to_string()),
                info.visited().to_unix(),
            )
        })
        .collect::<Vec<_>>();
    sort_documents(&mut documents);
    documents
}

/// Records a successful open or save in the standard GTK recent list.
pub fn add(path: &Path) {
    let Some(file_name) = path.file_name() else {
        return;
    };
    let (mime_type, _) = gtk::gio::content_type_guess(Some(path), None);
    let data = gtk::RecentData::new(
        Some(&file_name.to_string_lossy()),
        None,
        &mime_type,
        APP_NAME,
        APP_EXEC,
        &[],
        false,
    );
    let uri = gtk::gio::File::for_path(path).uri();
    gtk::RecentManager::default().add_full(&uri, &data);
}

pub fn remove(path: &Path) {
    let uri = gtk::gio::File::for_path(path).uri();
    let _ = gtk::RecentManager::default().remove_item(&uri);
}

pub fn filter<'a>(documents: &'a [RecentDocument], query: &str) -> Vec<&'a RecentDocument> {
    let query = query.to_lowercase();
    if query.is_empty() {
        return documents.iter().collect();
    }
    documents
        .iter()
        .filter(|document| {
            document.display_name.to_lowercase().contains(&query)
                || document.location.to_lowercase().contains(&query)
                || document
                    .path
                    .to_string_lossy()
                    .to_lowercase()
                    .contains(&query)
        })
        .collect()
}

fn document_for_path(
    path: PathBuf,
    uri: String,
    display_name: Option<String>,
    visited: i64,
) -> Option<RecentDocument> {
    if !path.is_file() {
        return None;
    }
    let display_name = display_name.filter(|name| !name.is_empty()).or_else(|| {
        path.file_name()
            .map(|name| name.to_string_lossy().into_owned())
    })?;
    Some(RecentDocument {
        location: path
            .parent()
            .map(|parent| parent.display().to_string())
            .unwrap_or_default(),
        display_name,
        path,
        uri,
        visited,
    })
}

fn sort_documents(documents: &mut [RecentDocument]) {
    documents.sort_by(|left, right| {
        right
            .visited
            .cmp(&left.visited)
            .then_with(|| {
                left.display_name
                    .to_lowercase()
                    .cmp(&right.display_name.to_lowercase())
            })
            .then_with(|| left.path.cmp(&right.path))
    });
}

/// Human-friendly age for a recent document, after GNOME Text Editor's
/// wording. `now` and `visited` are Unix seconds.
pub fn relative_age(visited: i64, now: i64) -> String {
    const MINUTE: i64 = 60;
    const HOUR: i64 = 60 * MINUTE;
    const DAY: i64 = 24 * HOUR;

    if visited > now {
        return String::new();
    }
    let difference = now - visited;
    if difference < 45 * MINUTE {
        return "Just now".to_string();
    }
    if difference < 90 * MINUTE {
        return "An hour ago".to_string();
    }
    if difference < 2 * DAY {
        return "Yesterday".to_string();
    }
    let date = gtk::glib::DateTime::from_unix_local(visited).ok();
    if difference < 7 * DAY {
        if let Some(date) = date {
            if let Ok(text) = date.format("%A") {
                return text.to_string();
            }
        }
    } else if difference < 365 * DAY {
        if let Some(date) = date {
            if let Ok(text) = date.format("%OB") {
                return text.to_string();
            }
        }
    } else if difference < (365 * DAY * 3) / 2 {
        return "About a year ago".to_string();
    } else {
        let years = (difference / (365 * DAY)).max(2);
        return format!("About {years} years ago");
    }
    "Recently".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(name: &str, location: &str, visited: i64) -> RecentDocument {
        RecentDocument {
            path: PathBuf::from(location).join(name),
            display_name: name.to_string(),
            location: location.to_string(),
            uri: format!("file://{location}/{name}"),
            visited,
        }
    }

    #[test]
    fn skips_recent_entries_whose_file_is_gone() {
        let directory =
            std::env::temp_dir().join(format!("sagitta-recent-test-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let existing = directory.join("kept.txt");
        std::fs::write(&existing, "kept").unwrap();

        let kept = document_for_path(
            existing.clone(),
            "file:///kept.txt".to_string(),
            Some(String::new()),
            10,
        )
        .expect("existing files should be kept");
        assert_eq!(kept.display_name, "kept.txt");
        assert_eq!(kept.location, directory.display().to_string());

        assert!(
            document_for_path(
                directory.join("missing.txt"),
                "file:///missing.txt".to_string(),
                None,
                10,
            )
            .is_none(),
            "missing files should be skipped"
        );

        let _ = std::fs::remove_dir_all(&directory);
    }

    #[test]
    fn sorts_newest_documents_first() {
        let mut documents = vec![
            document("older.txt", "/tmp/a", 10),
            document("newer.txt", "/tmp/a", 30),
            document("same-time.txt", "/tmp/b", 10),
        ];
        sort_documents(&mut documents);
        assert_eq!(
            documents
                .iter()
                .map(|document| document.display_name.as_str())
                .collect::<Vec<_>>(),
            vec!["newer.txt", "older.txt", "same-time.txt"]
        );
    }

    #[test]
    fn filters_by_file_name_or_location_without_case_sensitivity() {
        let documents = vec![
            document("Notes.md", "/home/person/Documents", 30),
            document("main.rs", "/home/person/Source", 20),
        ];

        let by_name = filter(&documents, "NOTES");
        assert_eq!(by_name.len(), 1);
        assert_eq!(by_name[0].display_name, "Notes.md");

        let by_location = filter(&documents, "source");
        assert_eq!(by_location.len(), 1);
        assert_eq!(by_location[0].display_name, "main.rs");

        assert_eq!(filter(&documents, "").len(), 2);
        assert!(filter(&documents, "absent").is_empty());
    }

    #[test]
    fn formats_recent_ages_like_gnome_text_editor() {
        let now = 1_000_000_000;
        assert_eq!(relative_age(now, now), "Just now");
        assert_eq!(relative_age(now - 44 * 60, now), "Just now");
        assert_eq!(relative_age(now - 45 * 60, now), "An hour ago");
        assert_eq!(relative_age(now - 90 * 60, now), "Yesterday");
        assert_eq!(relative_age(now, now - 1), "");
        assert_eq!(
            relative_age(now - 366 * 24 * 60 * 60, now),
            "About a year ago"
        );
        assert_eq!(
            relative_age(now - 3 * 365 * 24 * 60 * 60, now),
            "About 3 years ago"
        );
    }
}
