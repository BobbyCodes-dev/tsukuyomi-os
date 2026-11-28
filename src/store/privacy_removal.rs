use anyhow::Result;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A tracked data-broker profile and its opt-out progress.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacyRemovalProfile {
    pub id: i64,
    pub user_id: i64,
    pub broker: String,
    pub check_url: String,
    pub optout_url: String,
    pub pricing: String,
    pub state: String,
    pub notes: String,
    pub created_at: String,
}

#[cfg(test)]
thread_local! {
    pub(crate) static TEST_DB_DIR: std::cell::RefCell<Option<PathBuf>> = std::cell::RefCell::new(None);
}

fn db_path() -> Result<PathBuf> {
    #[cfg(test)]
    {
        if let Some(dir) = TEST_DB_DIR.with(|d| d.borrow().clone()) {
            std::fs::create_dir_all(&dir)?;
            return Ok(dir.join("users.db"));
        }
    }
    Ok(super::ensure_data_dir()?.join("users.db"))
}

fn open_db() -> Result<Connection> {
    let conn = Connection::open(db_path()?)?;
    ensure_schema(&conn)?;
    Ok(conn)
}

fn ensure_schema(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS privacy_removal_profiles (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            user_id INTEGER NOT NULL,
            broker TEXT NOT NULL,
            check_url TEXT NOT NULL DEFAULT '',
            optout_url TEXT NOT NULL DEFAULT '',
            pricing TEXT NOT NULL DEFAULT 'Free',
            state TEXT NOT NULL DEFAULT 'not_checked',
            notes TEXT NOT NULL DEFAULT '',
            created_at TEXT NOT NULL DEFAULT ''
        );
        CREATE INDEX IF NOT EXISTS idx_pr_profile_user ON privacy_removal_profiles(user_id);",
    )?;
    Ok(())
}

pub fn create_profile(
    user_id: i64,
    broker: &str,
    check_url: &str,
    optout_url: &str,
    pricing: &str,
) -> Result<i64> {
    let conn = open_db()?;
    let now = now_string();
    conn.execute(
        "INSERT INTO privacy_removal_profiles (user_id, broker, check_url, optout_url, pricing, state, notes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'not_checked', '', ?6)",
        params![user_id, broker, check_url, optout_url, pricing, now],
    )?;
    Ok(conn.last_insert_rowid())
}

// Ordered by id (i.e. insertion/seed order) rather than name, so the
// most-important-to-least ranking of the seeded defaults is preserved.
pub fn list_profiles(user_id: i64) -> Result<Vec<PrivacyRemovalProfile>> {
    let conn = open_db()?;
    let mut stmt = conn.prepare(
        "SELECT id, user_id, broker, check_url, optout_url, pricing, state, notes, created_at
         FROM privacy_removal_profiles WHERE user_id = ?1 ORDER BY id",
    )?;
    let rows = stmt.query_map(params![user_id], |row| {
        Ok(PrivacyRemovalProfile {
            id: row.get(0)?,
            user_id: row.get(1)?,
            broker: row.get(2)?,
            check_url: row.get(3)?,
            optout_url: row.get(4)?,
            pricing: row.get(5)?,
            state: row.get(6)?,
            notes: row.get(7)?,
            created_at: row.get(8)?,
        })
    })?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(items)
}

pub fn update_state(user_id: i64, profile_id: i64, state: &str) -> Result<()> {
    let conn = open_db()?;
    conn.execute(
        "UPDATE privacy_removal_profiles SET state = ?1 WHERE id = ?2 AND user_id = ?3",
        params![state, profile_id, user_id],
    )?;
    Ok(())
}

pub fn delete_profile(user_id: i64, profile_id: i64) -> Result<()> {
    let conn = open_db()?;
    conn.execute(
        "DELETE FROM privacy_removal_profiles WHERE id = ?1 AND user_id = ?2",
        params![profile_id, user_id],
    )?;
    Ok(())
}

fn now_string() -> String {
    chrono::Utc::now().format("%Y-%m-%d %H:%M:%S UTC").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_env() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "tsukuyomi-privacy-removal-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.clone()));
        dir
    }

    #[test]
    fn privacy_removal_profile_roundtrip() {
        let dir = temp_env();
        let user_id = 1;
        let id = create_profile(user_id, "ThatsThem", "https://example.com/check", "https://example.com/optout", "Free").unwrap();
        let profiles = list_profiles(user_id).unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].broker, "ThatsThem");
        assert_eq!(profiles[0].pricing, "Free");
        assert_eq!(profiles[0].state, "not_checked");
        update_state(user_id, id, "found").unwrap();
        let profiles = list_profiles(user_id).unwrap();
        assert_eq!(profiles[0].state, "found");
        delete_profile(user_id, id).unwrap();
        assert!(list_profiles(user_id).unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
