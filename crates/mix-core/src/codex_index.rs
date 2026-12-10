//! Reversible, row-level updates to Codex's native thread index.
use crate::fs::safe_child;
use crate::{Error, ErrorCode, Result};
use rusqlite::{params, Connection, OpenFlags, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use uuid::Uuid;

pub(crate) const DATABASES: [&str; 2] = ["state_5.sqlite", "sqlite/state_5.sqlite"];

fn sqlite_error(context: &str, error: rusqlite::Error) -> Error {
    Error::new(ErrorCode::MixLocalFailure, format!("{context}: {error}"))
}

fn is_unusable_history_database(error: &rusqlite::Error) -> bool {
    matches!(
        error,
        rusqlite::Error::SqliteFailure(sqlite_error, _)
            if matches!(
                sqlite_error.code,
                rusqlite::ffi::ErrorCode::DatabaseCorrupt
                    | rusqlite::ffi::ErrorCode::NotADatabase
            )
    )
}

pub(super) fn open_codex_history_database(
    path: &Path,
    context: &str,
) -> Result<Option<Connection>> {
    // SQLite's NOFOLLOW flag applies to every path component on macOS. Resolve
    // the trusted parent first, while keeping the final database component
    // protected by NOFOLLOW.
    let open_path = path
        .file_name()
        .and_then(|name| {
            path.parent()
                .and_then(|parent| parent.canonicalize().ok())
                .map(|parent| parent.join(name))
        })
        .unwrap_or_else(|| path.to_path_buf());
    // WAL databases can outlive their -wal/-shm files after the client exits.
    // SQLite may need to recreate sidecars for a SELECT. When a WAL exists,
    // use a read-only connection to preserve its uncheckpointed contents.
    let wal = open_path.with_file_name(format!(
        "{}-wal",
        open_path.file_name().unwrap_or_default().to_string_lossy()
    ));
    let flags = match fs::symlink_metadata(wal) {
        Ok(_) => OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW
        }
        Err(error) => return Err(Error::io("cannot inspect Codex state journal", error)),
    };
    match Connection::open_with_flags(open_path, flags) {
        Ok(connection) => {
            connection
                .pragma_update(None, "query_only", true)
                .map_err(|error| sqlite_error(context, error))?;
            Ok(Some(connection))
        }
        Err(error) if is_unusable_history_database(&error) => Ok(None),
        Err(error) => Err(sqlite_error(context, error)),
    }
}

fn codex_history_columns(connection: &Connection) -> Result<Option<BTreeSet<String>>> {
    let has_threads: bool = match connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'threads')",
        [],
        |row| row.get(0),
    ) {
        Ok(value) => value,
        Err(error) if is_unusable_history_database(&error) => return Ok(None),
        Err(error) => {
            return Err(sqlite_error(
                "cannot inspect Codex state database schema",
                error,
            ));
        }
    };
    if !has_threads {
        return Ok(None);
    }
    let columns =
        match connection
            .prepare("PRAGMA table_info(threads)")
            .and_then(|mut statement| {
                statement
                    .query_map([], |row| row.get::<_, String>(1))?
                    .collect::<rusqlite::Result<BTreeSet<_>>>()
            }) {
            Ok(columns) => columns,
            Err(error) if is_unusable_history_database(&error) => return Ok(None),
            Err(error) => return Err(sqlite_error("cannot inspect Codex thread schema", error)),
        };
    if !columns.contains("model_provider") {
        return Ok(None);
    }
    Ok(Some(columns))
}

fn inspect_indexes(
    home: &Path,
    mut inspect: impl FnMut(&str, &Connection, &BTreeSet<String>) -> Result<()>,
) -> Result<()> {
    for relative in DATABASES {
        let path = safe_child(home, relative)?;
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => return Err(Error::invalid("Codex thread index is not a regular file")),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(Error::io("cannot inspect Codex thread index", error)),
        }
        let Some(db) = open_codex_history_database(&path, "cannot open Codex thread index")? else {
            continue;
        };
        if let Some(columns) = codex_history_columns(&db)? {
            inspect(relative, &db, &columns)?;
        }
    }
    Ok(())
}

pub(crate) fn plan_updates(
    home: &Path,
    provider: &str,
    effort: Option<(&str, Option<&str>)>,
) -> Result<Vec<CodexIndexUpdate>> {
    let mut updates = Vec::new();
    inspect_indexes(home, |relative, db, columns| {
        let effort =
            effort.filter(|_| columns.contains("model") && columns.contains("reasoning_effort"));
        if let Some(update) = CodexIndexUpdate::plan(db, relative, provider, effort)
            .map_err(|error| sqlite_error("cannot inspect Codex thread rows", error))?
        {
            let stable_ids: bool = db
                .query_row(
                    "SELECT COUNT(*)=1 AND MAX(name='id' AND upper(type)='TEXT')
                 FROM pragma_table_info('threads') WHERE pk>0",
                    [],
                    |row| row.get(0),
                )
                .map_err(|error| sqlite_error("cannot identify native threads", error))?;
            if !stable_ids {
                return Err(Error::new(
                    ErrorCode::MixUnsupported,
                    "Codex thread index has no stable text primary key",
                ));
            }
            updates.push(update);
        }
        Ok(())
    })?;
    Ok(updates)
}

pub(crate) fn rollout_paths(home: &Path) -> Result<BTreeSet<PathBuf>> {
    let mut paths = BTreeSet::new();
    inspect_indexes(home, |_, db, columns| {
        if columns.contains("rollout_path") {
            let mut query = db
                .prepare("SELECT DISTINCT rollout_path FROM main.threads WHERE rollout_path != ''")
                .map_err(|error| sqlite_error("cannot read Codex rollout paths", error))?;
            let rows = query
                .query_map([], |row| row.get::<_, String>(0))
                .map_err(|error| sqlite_error("cannot enumerate Codex rollouts", error))?;
            for row in rows {
                let path =
                    row.map_err(|error| sqlite_error("cannot read Codex rollout path", error))?;
                paths.insert(home.join(path));
            }
        }
        Ok(())
    })?;
    Ok(paths)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CodexIndexUpdate {
    pub(crate) relative: String,
    provider: String,
    effort: Option<EffortRepair>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct EffortRepair {
    model: String,
    target: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum IndexAction {
    Apply,
    Restore,
    Forget,
}

impl CodexIndexUpdate {
    pub(crate) fn plan(
        db: &Connection,
        relative: &str,
        provider: &str,
        effort: Option<(&str, Option<&str>)>,
    ) -> rusqlite::Result<Option<Self>> {
        let update = Self {
            relative: relative.into(),
            provider: provider.into(),
            effort: effort.map(|(model, target)| EffortRepair {
                model: model.into(),
                target: target.map(str::to_owned),
            }),
        };
        let sql = format!(
            "SELECT EXISTS(SELECT 1 FROM main.threads WHERE model_provider IS NOT ?1 OR {})",
            update.effort_predicate()
        );
        let needed: bool =
            db.query_row(&sql, params![provider, update.model()], |row| row.get(0))?;
        Ok(needed.then_some(update))
    }

    fn model(&self) -> Option<&str> {
        self.effort.as_ref().map(|repair| repair.model.as_str())
    }

    fn effort_predicate(&self) -> &'static str {
        if self.effort.is_some() {
            "(model = ?2 AND reasoning_effort = 'none')"
        } else {
            // ?2 is NULL. Some native schemas have no effort column.
            "(?2 IS NOT NULL)"
        }
    }

    pub(crate) fn run(&self, home: &Path, switch_id: &str, action: IndexAction) -> Result<()> {
        if !DATABASES.contains(&self.relative.as_str()) {
            return Err(Error::invalid("unexpected Codex thread index location"));
        }
        let uuid = Uuid::parse_str(switch_id).map_err(|_| Error::invalid("invalid switch ID"))?;
        let receipt = format!("mix_switch_{}", uuid.simple());
        safe_child(home, &self.relative)?;
        // Resolve the trusted home prefix (macOS /var is an alias). SQLite
        // still rejects symlinks in the index path with SQLITE_OPEN_NOFOLLOW.
        let path = home
            .canonicalize()
            .map_err(|error| Error::io("cannot resolve native home", error))?
            .join(&self.relative);
        let operation = || -> rusqlite::Result<()> {
            let mut db = Connection::open_with_flags(
                path,
                OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
            )?;
            db.busy_timeout(Duration::from_secs(2))?;
            let exists = |db: &Connection| -> rusqlite::Result<bool> {
                db.query_row("SELECT EXISTS(SELECT 1 FROM main.sqlite_schema WHERE type='table' AND name=?1)", [&receipt], |row| row.get(0))
            };
            // A different writer may hold the write lock after a failed apply.
            // Recovery needs no write access when this database never committed.
            if action != IndexAction::Apply && !exists(&db)? {
                return Ok(());
            }
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            match (action, exists(&tx)?) {
                (IndexAction::Apply, false) => self.apply(&tx, &receipt)?,
                (IndexAction::Restore | IndexAction::Forget, true) => {
                    if action == IndexAction::Restore {
                        self.restore(&tx, &receipt)?;
                    }
                    tx.execute_batch(&format!("DROP TABLE main.{receipt}"))?;
                }
                _ => {}
            }
            tx.commit()
        };
        operation().map_err(|error| {
            Error::new(
                ErrorCode::MixLocalFailure,
                format!("cannot update Codex thread index: {error}"),
            )
        })
    }

    fn apply(&self, tx: &Transaction<'_>, receipt: &str) -> rusqlite::Result<()> {
        // A committed update always carries exactly its own inverse, including
        // when the process exits before Mix records the next journal phase.
        tx.execute_batch(&format!(
            "CREATE TABLE main.{receipt} (
            id TEXT PRIMARY KEY NOT NULL, previous_provider TEXT, repair_effort INTEGER
        ) WITHOUT ROWID"
        ))?;
        let repair = self.effort_predicate();
        tx.execute(
            &format!(
                "INSERT INTO main.{receipt}
                SELECT id, model_provider, {repair} FROM main.threads
                WHERE model_provider IS NOT ?1 OR {repair}"
            ),
            params![self.provider, self.model()],
        )?;
        tx.execute(
            &format!(
                "UPDATE main.threads SET model_provider=?1 WHERE id IN
                (SELECT id FROM main.{receipt} WHERE previous_provider IS NOT ?1)"
            ),
            [&self.provider],
        )?;
        if let Some(effort) = &self.effort {
            tx.execute(
                &format!(
                    "UPDATE main.threads SET reasoning_effort=?1 WHERE id IN
                    (SELECT id FROM main.{receipt} WHERE repair_effort)"
                ),
                [&effort.target],
            )?;
        }
        Ok(())
    }

    fn restore(&self, tx: &Transaction<'_>, receipt: &str) -> rusqlite::Result<()> {
        tx.execute(
            &format!(
                "UPDATE main.threads AS t SET model_provider=r.previous_provider
                FROM main.{receipt} AS r WHERE t.id=r.id AND t.model_provider IS ?1
                AND r.previous_provider IS NOT ?1"
            ),
            [&self.provider],
        )?;
        if let Some(effort) = &self.effort {
            tx.execute(
                &format!(
                    "UPDATE main.threads AS t SET reasoning_effort='none'
                    FROM main.{receipt} AS r WHERE t.id=r.id AND r.repair_effort
                    AND t.model=?1 AND t.reasoning_effort IS ?2"
                ),
                params![effort.model, effort.target],
            )?;
        }
        Ok(())
    }
}
