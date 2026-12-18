use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::themes;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Session {
    pub documents: Vec<SessionDocument>,
    pub active: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SessionDocument {
    pub path: Option<PathBuf>,
    pub draft: Option<String>,
    pub cursor: i32,
}

fn session_path() -> PathBuf {
    themes::app_data_dir().join("session.json")
}

pub fn load() -> Option<Session> {
    let text = fs::read_to_string(session_path()).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn save(session: &Session) {
    let path = session_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(session) {
        let _ = fs::write(path, text + "\n");
    }
}

pub fn clear() {
    let _ = fs::remove_file(session_path());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        let session = Session {
            documents: vec![
                SessionDocument {
                    path: Some(PathBuf::from("/tmp/example.rs")),
                    draft: Some("fn main() {}".to_string()),
                    cursor: 4,
                },
                SessionDocument {
                    path: None,
                    draft: Some("notes".to_string()),
                    cursor: 0,
                },
            ],
            active: 1,
        };
        let text = serde_json::to_string(&session).unwrap();
        let parsed: Session = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.documents.len(), 2);
        assert_eq!(parsed.active, 1);
        assert_eq!(parsed.documents[0].cursor, 4);
        assert_eq!(parsed.documents[1].draft.as_deref(), Some("notes"));
    }
}
