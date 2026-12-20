//! Finds the OpenCode Go API key.
//!
//! OpenCode stores provider credentials in `opencode.db` (table `credential`) since v2, and in
//! `auth.json` in older versions. The key may live in the Windows profile or in a WSL home, so
//! both are searched, newest readable database first.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

const INTEGRATION: &str = "opencode-go";

pub struct FoundKey {
    pub key: String,
    pub source: String,
}

/// Returns the key stored for this user, or `None` when nothing was found.
pub fn find_key() -> Option<FoundKey> {
    let mut candidates = database_candidates();
    // Newest file wins, so a recent re-login in either environment is picked up.
    candidates.sort_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok());
    candidates.reverse();

    for db in &candidates {
        if let Some(key) = key_from_db(db) {
            return Some(FoundKey { key, source: db.display().to_string() });
        }
        let auth = db.with_file_name("auth.json");
        if let Some(key) = key_from_auth_json(&auth) {
            return Some(FoundKey { key, source: auth.display().to_string() });
        }
    }
    None
}

fn data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("USERPROFILE") {
        dirs.push(PathBuf::from(home).join(".local").join("share").join("opencode"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        let p = PathBuf::from(home).join(".local").join("share").join("opencode");
        if !dirs.contains(&p) {
            dirs.push(p);
        }
    }
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        dirs.push(PathBuf::from(xdg).join("opencode"));
    }
    // WSL distributions exposed to Windows as a UNC share.
    if let Ok(entries) = fs::read_dir(r"\\wsl.localhost") {
        for distro in entries.flatten() {
            let root = distro.path();
            if let Ok(homes) = fs::read_dir(root.join("home")) {
                for home in homes.flatten() {
                    dirs.push(home.path().join(".local").join("share").join("opencode"));
                }
            }
            dirs.push(root.join("root").join(".local").join("share").join("opencode"));
        }
    }
    dirs
}

fn database_candidates() -> Vec<PathBuf> {
    data_dirs().into_iter().map(|d| d.join("opencode.db")).filter(|p| p.is_file()).collect()
}

fn key_from_db(path: &Path) -> Option<String> {
    // Read-only; SQLite may still need the WAL/SHM files next to the database.
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags).ok()?;
    let mut stmt = conn
        .prepare("SELECT value FROM credential WHERE integration_id = ?1 ORDER BY active DESC, time_updated DESC LIMIT 1")
        .ok()?;
    let value: String = stmt.query_row([INTEGRATION], |row| row.get(0)).ok()?;
    parse_credential_value(&value)
}

fn key_from_auth_json(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let entry = json.get(INTEGRATION)?;
    entry.get("key").and_then(|v| v.as_str()).map(str::to_owned)
}

fn parse_credential_value(value: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(value).ok()?;
    let kind = json.get("type").and_then(|v| v.as_str()).unwrap_or("key");
    let field = if kind == "oauth" { "access" } else { "key" };
    json.get(field).and_then(|v| v.as_str()).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_key_and_oauth_values() {
        assert_eq!(
            parse_credential_value(r#"{"type":"key","key":"oc_sk_abc"}"#),
            Some("oc_sk_abc".to_string())
        );
        assert_eq!(
            parse_credential_value(r#"{"type":"oauth","access":"tok"}"#),
            Some("tok".to_string())
        );
        assert_eq!(parse_credential_value("not json"), None);
    }

    #[test]
    fn reads_legacy_auth_json() {
        let path = std::env::temp_dir().join("opencode-go-quota-auth-test.json");
        fs::write(&path, r#"{"opencode-go":{"type":"api","key":"oc_sk_legacy"}}"#).unwrap();
        assert_eq!(key_from_auth_json(&path), Some("oc_sk_legacy".to_string()));
        let _ = fs::remove_file(path);
    }
}
