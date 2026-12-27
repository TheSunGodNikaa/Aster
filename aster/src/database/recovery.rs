use super::*;

const ACTIVE: &str = ".restore-active";

pub(super) fn lock(root: &Path) -> Result<fs::File, String> {
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(root.join(".aster.lock"))
        .map_err(|e| format!("Open data folder lock: {e}"))?;
    file.try_lock().map_err(|e| match e {
        std::fs::TryLockError::WouldBlock => {
            "This data folder is already open in ASTER. Close the other instance and reopen ASTER."
                .to_string()
        }
        std::fs::TryLockError::Error(e) => format!("Lock data folder: {e}"),
    })?;
    Ok(file)
}

fn copy_synced(source: &Path, target: &Path) -> Result<(), String> {
    let mut input =
        fs::File::open(source).map_err(|e| format!("Read {}: {e}", source.display()))?;
    let mut out =
        fs::File::create_new(target).map_err(|e| format!("Prepare {}: {e}", target.display()))?;
    std::io::copy(&mut input, &mut out)
        .and_then(|_| out.sync_all())
        .map_err(|e| format!("Save {}: {e}", target.display()))
}

fn check_idle(target: &Path) -> Result<(), String> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut side = target.as_os_str().to_owned();
        side.push(suffix);
        if Path::new(&side).try_exists().map_err(|e| e.to_string())? {
            return Err(format!(
                "Database still in use or awaiting recovery: {}",
                target.display()
            ));
        }
    }
    Ok(())
}

impl Database {
    fn journal(&self) -> PathBuf {
        self.path.with_file_name(ACTIVE)
    }

    pub(crate) fn recovery_pending(&self) -> bool {
        self.journal().try_exists().unwrap_or(true)
    }

    // Only accept known database identifiers. No filesystem paths come from the journal.
    fn target(&self, key: &str) -> Result<PathBuf, String> {
        if key == "global" {
            return Ok(self.path.clone());
        }
        let year = key.parse::<i32>().map_err(|_| "Invalid restore year.")?;
        validate_financial_year(year)?;
        if year.to_string() != key {
            return Err("Invalid restore year.".into());
        }
        Ok(self.year_database_path(year))
    }

    fn prepare_restore(&self, staged: &[(String, PathBuf)]) -> Result<(), String> {
        if self.recovery_pending() {
            return Err("Reopen ASTER to finish recovery first.".into());
        }
        let work = backup_temp_dir(self.path.parent().unwrap())?;
        let result = (|| {
            let mut plan = String::from("ASTER_RESTORE_V1\n");
            for (key, source) in staged {
                let target = self.target(key)?;
                fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
                check_idle(&target)?;
                copy_synced(source, &work.join(format!("{key}.new")))?;
                if target.try_exists().map_err(|e| e.to_string())? {
                    copy_synced(&target, &work.join(format!("{key}.old")))?;
                    plan.push_str(&format!("{key} old\n"));
                } else {
                    plan.push_str(&format!("{key} new\n"));
                }
            }
            plan.push_str("END\n");
            let mut f = fs::File::create_new(work.join("plan")).map_err(|e| e.to_string())?;
            f.write_all(plan.as_bytes())
                .and_then(|_| f.sync_all())
                .map_err(|e| e.to_string())?;
            drop(f);
            // Publish the complete rollback set before changing any live file.
            fs::rename(&work, self.journal()).map_err(|e| format!("Start restore: {e}"))
        })();
        if result.is_err() {
            let _ = fs::remove_dir_all(work);
        }
        result
    }

    fn finish_restore(&self) -> Result<(), String> {
        // A single rename commits the entire set. Cleanup can safely be interrupted.
        let done = self.path.with_file_name(format!(
            ".restore-done-{}-{}",
            std::process::id(),
            unique_stamp()
        ));
        fs::rename(self.journal(), &done).map_err(|e| format!("Finish restore: {e}"))?;
        let _ = fs::remove_dir_all(done);
        Ok(())
    }

    fn install_one(&self, key: &str) -> Result<(), String> {
        let target = self.target(key)?;
        check_idle(&target)?;
        fs::rename(self.journal().join(format!("{key}.new")), &target)
            .map_err(|e| format!("Install {}: {e}", target.display()))
    }

    pub(super) fn install_restore(&self, staged: &[(String, PathBuf)]) -> Result<(), String> {
        self.prepare_restore(staged)?;
        let result = staged
            .iter()
            .try_for_each(|(key, _)| self.install_one(key))
            .and_then(|_| self.finish_restore());
        if let Err(error) = result {
            self.recover_restore()
                .map_err(|e| format!("{error} Rollback pending. Close ASTER and reopen it. {e}"))?;
            return Err(error);
        }
        Ok(())
    }

    pub(super) fn recover_restore(&self) -> Result<(), String> {
        let journal = self.journal();
        if !journal.try_exists().map_err(|e| e.to_string())? {
            return Ok(());
        }
        let plan = fs::read_to_string(journal.join("plan"))
            .map_err(|e| format!("Read recovery plan: {e}"))?;
        let entries = plan
            .strip_prefix("ASTER_RESTORE_V1\n")
            .and_then(|s| s.strip_suffix("END\n"))
            .filter(|s| s.starts_with("global old\n"))
            .ok_or("Incomplete restore recovery plan.")?;
        let mut files = Vec::new();
        for line in entries.lines() {
            let (key, kind) = line.split_once(' ').ok_or("Invalid restore record.")?;
            let target = self.target(key)?;
            check_idle(&target)?;
            let old = journal.join(format!("{key}.old"));
            match kind {
                "old" if old.is_file() => {
                    let conn = Connection::open_with_flags(
                        &old,
                        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
                    )
                    .map_err(|e| e.to_string())?;
                    let ok: String = conn
                        .query_row("PRAGMA quick_check", [], |row| row.get(0))
                        .map_err(|e| e.to_string())?;
                    let tables: i64 = conn
                        .query_row(
                            "SELECT COUNT(*) FROM sqlite_master WHERE type='table'",
                            [],
                            |row| row.get(0),
                        )
                        .map_err(|e| e.to_string())?;
                    if ok != "ok" || tables == 0 {
                        return Err(format!("Invalid original database for {key}."));
                    }
                    files.push((target, Some(old)));
                }
                "new" if key != "global" && !old.try_exists().map_err(|e| e.to_string())? => {
                    files.push((target, None))
                }
                _ => return Err(format!("Missing or invalid recovery data for {key}.")),
            }
        }
        // Keep the originals intact until the entire rollback commits. A second crash
        // during recovery can therefore repeat the same steps from the beginning.
        for (target, old) in files.into_iter().rev() {
            if let Some(old) = old {
                let tmp = journal.join("rollback.tmp");
                if tmp.try_exists().map_err(|e| e.to_string())? {
                    fs::remove_file(&tmp).map_err(|e| e.to_string())?;
                }
                copy_synced(&old, &tmp)?;
                fs::rename(tmp, &target)
                    .map_err(|e| format!("Recover {}: {e}", target.display()))?;
            } else if target.try_exists().map_err(|e| e.to_string())? {
                fs::remove_file(&target).map_err(|e| format!("Undo {}: {e}", target.display()))?;
            }
        }
        self.finish_restore()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn root() -> PathBuf {
        std::env::temp_dir().join(format!(
            "aster-recovery-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }
    #[test]
    fn exclusive_until_owner_exits() {
        let root = root();
        let db = Database::open_at(root.clone()).unwrap();
        assert!(
            Database::open_at(root.clone())
                .err()
                .unwrap()
                .contains("already open")
        );
        drop(db);
        drop(Database::open_at(root.clone()).unwrap());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn restore_rolls_back_existing_and_new_files_on_late_failure() {
        let root = root();
        let db = Database::open_at(root.clone()).unwrap();
        let year = db.financial_years().unwrap()[0];
        let existing = db.year_database_path(year);
        let added = db.year_database_path(year + 1);
        let old = fs::read(&db.path).unwrap();
        let source = root.join("sample");
        fs::write(&source, b"replacement").unwrap();
        let staged = vec![
            ("global".to_string(), source.clone()),
            ((year + 1).to_string(), source.clone()),
            (year.to_string(), source),
        ];
        let wal = existing.with_file_name("aster.sqlite3-wal");
        fs::write(&wal, b"busy").unwrap();
        assert!(db.install_restore(&staged).unwrap_err().contains("in use"));
        fs::remove_file(wal).unwrap();
        db.prepare_restore(&staged).unwrap();
        db.install_one("global").unwrap();
        db.install_one(&(year + 1).to_string()).unwrap();
        fs::remove_file(db.journal().join(format!("{year}.new"))).unwrap();
        assert!(db.install_one(&year.to_string()).is_err());
        db.recover_restore().unwrap();
        assert_eq!(fs::read(&db.path).unwrap(), old);
        assert!(!added.exists() && !db.recovery_pending());
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn interrupted_restore_recovers_before_opening_sqlite() {
        let root = root();
        let db = Database::open_at(root.clone()).unwrap();
        let year = db.financial_years().unwrap()[0];
        db.year_connection(year)
            .unwrap()
            .execute("INSERT INTO customers(name) VALUES('Original')", [])
            .unwrap();
        let source = root.join("sample");
        fs::write(&source, b"replacement").unwrap();
        db.prepare_restore(&[
            ("global".into(), source.clone()),
            (year.to_string(), source.clone()),
            ((year + 1).to_string(), source),
        ])
        .unwrap();
        for key in ["global".into(), year.to_string(), (year + 1).to_string()] {
            db.install_one(&key).unwrap();
        }
        let journal = db.journal();
        drop(db);
        let old = journal.join(format!("{year}.old"));
        fs::rename(&old, journal.join("hidden")).unwrap();
        assert!(Database::open_at(root.clone()).is_err());
        assert!(journal.exists());
        fs::rename(journal.join("hidden"), old).unwrap();
        fs::write(journal.join("rollback.tmp"), b"partial").unwrap();
        let db = Database::open_at(root.clone()).unwrap();
        assert_eq!(
            db.year_connection(year)
                .unwrap()
                .query_row("SELECT name FROM customers", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "Original"
        );
        assert!(!db.year_database_path(year + 1).exists());
        assert!(!journal.exists());
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn process_exit_during_restore() {
        const KEY: &str = "ASTER_TEST_RESTORE_CHILD";
        let child = std::env::var(KEY).ok().map(|s| s.parse::<u128>().unwrap());
        let token = child.unwrap_or_else(|| {
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        });
        let path = std::env::temp_dir().join(format!("aster-exit-test-{token}"));
        if child.is_some() {
            if std::env::var_os("ASTER_TEST_LOCK_PROBE").is_some() {
                assert!(
                    Database::open_at(path)
                        .err()
                        .unwrap()
                        .contains("already open")
                );
                return;
            }
            let db = Database::open_at(path.clone()).unwrap();
            let year = db.financial_years().unwrap()[0];
            let source = path.join("sample");
            fs::write(&source, b"partial restore").unwrap();
            db.prepare_restore(&[
                ("global".into(), source.clone()),
                (year.to_string(), source),
            ])
            .unwrap();
            db.install_one("global").unwrap();
            std::process::exit(71);
        }
        let db = Database::open_at(path.clone()).unwrap();
        let year = db.financial_years().unwrap()[0];
        let mut worker = std::process::Command::new(std::env::current_exe().unwrap());
        worker
            .args([
                "--exact",
                "database::recovery::tests::process_exit_during_restore",
            ])
            .env(KEY, token.to_string());
        assert!(
            worker
                .env("ASTER_TEST_LOCK_PROBE", "1")
                .status()
                .unwrap()
                .success()
        );
        drop(db);
        assert_eq!(
            worker
                .env_remove("ASTER_TEST_LOCK_PROBE")
                .status()
                .unwrap()
                .code(),
            Some(71)
        );
        assert_eq!(
            fs::read(path.join("aster.sqlite3")).unwrap(),
            b"partial restore"
        );
        let db = Database::open_at(path.clone()).unwrap();
        assert_eq!(db.financial_years().unwrap(), vec![year]);
        assert!(!db.recovery_pending());
        drop(db);
        fs::remove_dir_all(path).unwrap();
    }
}
