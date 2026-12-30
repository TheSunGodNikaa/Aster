use super::*;

impl Database {
    // Credentials live in the installation database. Drafts stay in the local shop.
    pub(crate) fn setup_pending(&self, user: &str) -> Result<bool, String> {
        self.identity.as_deref().unwrap_or(self).connection()?.query_row(
            "SELECT EXISTS(SELECT 1 FROM pending_setup p JOIN users u ON u.id=p.user_id WHERE u.username=?1)",[user],|r|r.get(0)).map_err(|_|"Could not check setup status.".into())
    }
    pub(crate) fn setup_draft(&self, year: i32) -> Result<Option<String>, String> {
        self.connection()?
            .query_row(
                "SELECT payload FROM setup_drafts WHERE year=?1",
                [year],
                |r| r.get(0),
            )
            .optional()
            .map_err(|_| "Could not read setup progress.".into())
    }
    pub(crate) fn save_setup_draft(&self, year: i32, payload: &str) -> Result<(), String> {
        self.connection()?
            .execute(
                "INSERT OR REPLACE INTO setup_drafts(year,payload) VALUES(?1,?2)",
                params![year, payload],
            )
            .map_err(|_| "Could not save progress. Check available disk space.")?;
        Ok(())
    }
    pub(crate) fn complete_setup(&self, user: &str) -> Result<(), String> {
        self.connection()?
            .execute("DELETE FROM setup_drafts", [])
            .map_err(|_| "Could not clear the setup draft.")?;
        self.identity
            .as_deref()
            .unwrap_or(self)
            .connection()?
            .execute(
                "DELETE FROM pending_setup WHERE user_id=(SELECT id FROM users WHERE username=?1)",
                [user],
            )
            .map_err(|_| "Could not finish setup. Please retry.")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pending_only_for_new_accounts_and_drafts_follow_workspace() {
        let dir = std::env::temp_dir().join(format!("aster-setup-{}", unique_stamp()));
        let db = Database::open_at(dir.clone()).unwrap();
        let pass = "fixture password";
        db.create_admin("Owner", pass).unwrap();
        assert!(db.setup_pending("Owner").unwrap());
        db.connection().unwrap().execute_batch("DROP TABLE pending_setup; DROP TABLE setup_drafts; DELETE FROM schema_migrations WHERE version=6; PRAGMA user_version=5;").unwrap();
        drop(db);
        let db = Database::open_at(dir.clone()).unwrap();
        assert!(!db.setup_pending("Owner").unwrap());
        let a = db.approve_account("Owner", pass).unwrap().unwrap();
        db.create_approved_admin("Other", pass, &a).unwrap();
        drop(db);
        let mut db = Database::open_at(dir.clone()).unwrap();
        db.sign_in("Other", pass).unwrap().unwrap();
        assert!(db.setup_pending("other").unwrap());
        db.save_setup_draft(2040, "sample").unwrap();
        assert!(db.setup_draft(2041).unwrap().is_none());
        drop(db);
        let mut db = Database::open_at(dir.clone()).unwrap();
        assert!(db.setup_draft(2040).unwrap().is_none());
        db.sign_in("Other", pass).unwrap().unwrap();
        assert_eq!(db.setup_draft(2040).unwrap().as_deref(), Some("sample"));
        db.complete_setup("Other").unwrap();
        assert!(!db.setup_pending("Other").unwrap());
        assert!(db.setup_draft(2040).unwrap().is_none());
        drop(db);
        fs::remove_dir_all(dir).unwrap();
    }
}
