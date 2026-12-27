use super::*;

pub(super) const MIGRATION: &str = "BEGIN IMMEDIATE;
ALTER TABLE users ADD COLUMN failed_attempts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE users ADD COLUMN locked_until INTEGER NOT NULL DEFAULT 0;
CREATE TABLE access_events (
    id INTEGER PRIMARY KEY,
    user_id INTEGER NOT NULL REFERENCES users(id),
    event TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX access_events_by_user ON access_events(user_id, id DESC);
INSERT INTO schema_migrations(version) VALUES(4);
PRAGMA user_version=4;
COMMIT;";

fn err(e: rusqlite::Error) -> String {
    format!("Account database: {e}")
}

#[derive(Clone)]
pub(crate) struct AccountApproval {
    pub(super) path: PathBuf,
    pub(super) admin: i64,
    pub(super) event: i64,
    issued: std::time::Instant,
}
impl AccountApproval {
    pub(crate) fn expired(&self) -> bool {
        self.issued.elapsed().as_secs() >= 300
    }
}

impl Database {
    pub(crate) fn approve_account(
        &self,
        username: &str,
        password: &str,
    ) -> Result<Option<AccountApproval>, String> {
        self.authenticate(username, password, None, true)
    }
    pub(crate) fn verify_user(&self, username: &str, password: &str) -> Result<bool, String> {
        self.authenticate(username, password, None, false)
            .map(|a| a.is_some())
    }
    pub(crate) fn change_password(
        &self,
        username: &str,
        current: &str,
        new: &str,
    ) -> Result<(), String> {
        if new.chars().count() < 10 {
            return Err("Use at least 10 characters.".into());
        }
        if !self
            .authenticate(username, current, Some(new), false)?
            .is_some()
        {
            return Err("Your current password is incorrect.".into());
        }
        Ok(())
    }
    fn authenticate(
        &self,
        username: &str,
        password: &str,
        replacement: Option<&str>,
        approval: bool,
    ) -> Result<Option<AccountApproval>, String> {
        let mut c = self.connection()?;
        let tx = c
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        let row: Option<(i64, String, i64, i64)> = tx
            .query_row(
                "SELECT id, password_hash, failed_attempts, locked_until - unixepoch()
             FROM users WHERE username=?1 AND active=1 AND role='admin'",
                [username],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(err)?;
        let Some((id, hash, attempts, wait)) = row else {
            return Ok(None);
        };
        if wait > 0 {
            return Err(format!("Too many attempts. Try again in {} seconds.", wait));
        }
        let parsed = PasswordHash::new(&hash).map_err(|_| "Invalid stored password hash.")?;
        let valid = Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok();
        let event = if valid {
            tx.execute(
                "UPDATE users SET failed_attempts=0,locked_until=0 WHERE id=?1",
                [id],
            )
            .map_err(err)?;
            if let Some(new) = replacement {
                let salt = SaltString::generate(&mut OsRng);
                let next = Argon2::default()
                    .hash_password(new.as_bytes(), &salt)
                    .map_err(|e| format!("Hash password: {e}"))?
                    .to_string();
                tx.execute(
                    "UPDATE users SET password_hash=?1 WHERE id=?2",
                    params![next, id],
                )
                .map_err(err)?;
                "Password changed"
            } else if approval {
                "Account creation approved"
            } else {
                "Signed in"
            }
        } else if attempts >= 4 {
            tx.execute(
                "UPDATE users SET failed_attempts=0,locked_until=unixepoch()+60 WHERE id=?1",
                [id],
            )
            .map_err(err)?;
            "Locked for 60 seconds"
        } else {
            tx.execute(
                "UPDATE users SET failed_attempts=failed_attempts+1 WHERE id=?1",
                [id],
            )
            .map_err(err)?;
            if replacement.is_some() {
                "Password change rejected"
            } else {
                "Sign-in failed"
            }
        };
        tx.execute(
            "INSERT INTO access_events(user_id,event) VALUES(?1,?2)",
            params![id, event],
        )
        .map_err(err)?;
        let event = tx.last_insert_rowid();
        tx.commit().map_err(err)?;
        if !valid && attempts >= 4 {
            return Err("Too many attempts. Try again in 60 seconds.".into());
        }
        Ok(valid.then(|| AccountApproval {
            path: self.path.clone(),
            admin: id,
            event,
            issued: std::time::Instant::now(),
        }))
    }
    pub(crate) fn access_history(&self, actor: &str) -> Result<Vec<(String, String)>, String> {
        let c = self.connection()?;
        let mut stmt = c
            .prepare(
                "SELECT datetime(e.created_at,'localtime'), e.event
             FROM access_events e JOIN users u ON u.id=e.user_id
             WHERE u.username=?1 AND u.active=1 ORDER BY e.id DESC LIMIT 50",
            )
            .map_err(err)?;
        let rows = stmt
            .query_map([actor], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(err)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_account_requires_single_use_approval_and_survives_restart() {
        let dir = std::env::temp_dir().join(format!(
            "aster-approval-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db = Database::open_at(dir.clone()).unwrap();
        let pass = "admin test password";
        let other = "another test password";
        db.create_admin("Owner", pass).unwrap();
        assert!(db.approve_account("Owner", "wrong").unwrap().is_none());
        let mut a = db.approve_account("Owner", pass).unwrap().unwrap();
        a.issued -= std::time::Duration::from_secs(301);
        assert!(db.create_approved_admin("Other", other, &a).is_err());
        let a = db.approve_account("Owner", pass).unwrap().unwrap();
        assert!(db.create_approved_admin("Owner", other, &a).is_err());
        db.create_approved_admin("Other", other, &a).unwrap();
        assert!(db.create_approved_admin("Third", other, &a).is_err());
        assert_eq!(
            db.access_history("Owner").unwrap()[0].1,
            "Created administrator Other"
        );
        drop(db);
        let db = Database::open_at(dir.clone()).unwrap();
        assert!(db.verify_user("Other", other).unwrap());
        assert!(db.verify_user("Owner", pass).unwrap());
        drop(db);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn lockout_survives_restart_and_password_changes_are_audited() {
        let dir = std::env::temp_dir().join(format!(
            "aster-auth-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let db = Database::open_at(dir.clone()).unwrap();
        let pass = "fixture account password";
        db.create_admin("Demo", pass).unwrap();
        assert!(db.create_admin("Other", pass).is_err());
        assert!(!db.verify_user("Unknown", pass).unwrap());
        for _ in 0..4 {
            assert!(!db.verify_user("Demo", "wrong").unwrap());
        }
        assert!(
            db.verify_user("demo", "wrong")
                .unwrap_err()
                .contains("60 seconds")
        );
        drop(db);
        let db = Database::open_at(dir.clone()).unwrap();
        assert!(db.verify_user("Demo", pass).is_err());
        let c = db.connection().unwrap();
        c.execute("UPDATE users SET locked_until=unixepoch()-1", [])
            .unwrap();
        drop(c);
        assert!(db.verify_user("Demo", pass).unwrap());
        db.change_password("Demo", pass, "replacement password")
            .unwrap();
        assert!(db.verify_user("Demo", "replacement password").unwrap());
        let events = db.access_history("Demo").unwrap();
        assert_eq!(events[1].1, "Password changed");
        assert_eq!(events[3].1, "Locked for 60 seconds");
        assert!(db.access_history("Other").unwrap().is_empty());
        assert_eq!(events.last().unwrap().1, "Administrator created");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn restored_v3_account_can_sign_in_without_restarting() {
        let dir = std::env::temp_dir().join(format!("aster-restore-auth-{}", unique_stamp()));
        let db = Database::open_at(dir.clone()).unwrap();
        db.create_admin("Demo", "fixture account password").unwrap();
        db.connection()
            .unwrap()
            .execute_batch(
                "DROP TABLE access_events;
             ALTER TABLE users DROP COLUMN failed_attempts;
             ALTER TABLE users DROP COLUMN locked_until;
             DELETE FROM schema_migrations WHERE version=4;
             PRAGMA user_version=3;",
            )
            .unwrap();
        let archive = dir.join("old.asterbackup");
        db.backup_to_path(&archive).unwrap();
        drop(db);
        let db = Database::open_at(dir.clone()).unwrap();
        db.restore_from_path(&archive).unwrap();
        assert!(db.verify_user("Demo", "fixture account password").unwrap());
        assert_eq!(db.access_history("Demo").unwrap()[0].1, "Signed in");
        fs::remove_dir_all(dir).unwrap();
    }
}
