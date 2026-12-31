//! Rebuildable local SQLite + FTS5 index for sessions and events.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Component, Path};

use rusqlite::{params, Connection, OpenFlags, OptionalExtension, Row, Transaction};
use serde_json::Value;

use crate::discovery::open_confined_regular_file;
use crate::error::{safe_path_display, CoreError};
use crate::model::{
    AppDiagnostics, CanonicalEvent, CompatibilityStatus, EventStatus, ModelUsageStat, SearchHit,
    SessionDetailPage, SessionStatus, SessionSummary, SourceDiagnostics, SourceLocation,
    StatsOverview, SubagentLink, ToolUsageStat,
};
use crate::redact::Redactor;

const SCHEMA_VERSION: &str = "6";

/// Persistent byte-offset state for one source rollout file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexedFileState {
    pub file_key: String,
    pub relative_path: String,
    pub size_bytes: u64,
    pub mtime_ns: u64,
    pub byte_offset: u64,
    pub last_line: u64,
    pub parser_version: String,
    pub status: String,
}

/// Local rebuildable SQLite index. The source rollout files remain the source of truth.
pub struct IndexStore {
    conn: Connection,
    parser_version: String,
}

#[derive(Debug)]
struct StoredEvent {
    id: String,
    session_id: String,
    turn_id: Option<String>,
    ordinal: u64,
    timestamp: Option<String>,
    kind: String,
    record_type: Option<String>,
    payload_type: Option<String>,
    actor: String,
    status: String,
    tool_name: Option<String>,
    summary: String,
    line: u64,
    byte_offset: u64,
    source_file: String,
    compatibility: String,
    compatibility_reason: Option<String>,
    data_json: String,
    extensions_json: String,
    raw_json: String,
}

impl IndexStore {
    /// Open an on-disk index, configure SQLite, and create or migrate the schema.
    pub fn open(db_path: &Path, expected_parser_version: &str) -> Result<Self, CoreError> {
        let conn = Connection::open(db_path).map_err(|error| {
            CoreError::io(
                "open index",
                db_path,
                std::io::Error::other(error.to_string()),
            )
        })?;
        let mut store = Self {
            conn,
            parser_version: expected_parser_version.to_owned(),
        };
        store.configure()?;
        store.ensure_schema()?;
        Ok(store)
    }

    /// Open an on-disk index in strict SQLite read-only mode (`query_only = ON`)
    /// without running DDL or destructive schema resets.
    pub fn open_read_only(
        db_path: &Path,
        expected_parser_version: &str,
    ) -> Result<Self, CoreError> {
        let conn = Connection::open_with_flags(
            db_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|error| {
            CoreError::io(
                "open read-only index",
                db_path,
                std::io::Error::other(error.to_string()),
            )
        })?;
        conn.execute_batch(
            "PRAGMA query_only = ON;
             PRAGMA temp_store = MEMORY;
             PRAGMA cache_size = -16384;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(db_error)?;
        let store = Self {
            conn,
            parser_version: expected_parser_version.to_owned(),
        };
        let schema: Option<String> = store
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'schema_version'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        let parser: Option<String> = store
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'parser_version'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if schema.as_deref() != Some(SCHEMA_VERSION)
            || parser.as_deref() != Some(store.parser_version.as_str())
        {
            return Err(CoreError::database(
                "read-only index schema or parser version does not match writer",
            ));
        }
        Ok(store)
    }

    /// Open an isolated in-memory index, useful for tests and ephemeral clients.
    pub fn open_in_memory(expected_parser_version: &str) -> Result<Self, CoreError> {
        let conn =
            Connection::open_in_memory().map_err(|error| CoreError::database(error.to_string()))?;
        let mut store = Self {
            conn,
            parser_version: expected_parser_version.to_owned(),
        };
        store.configure()?;
        store.ensure_schema()?;
        Ok(store)
    }

    fn configure(&self) -> Result<(), CoreError> {
        self.conn
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA synchronous = NORMAL;
                 PRAGMA foreign_keys = ON;
                 PRAGMA temp_store = MEMORY;
                 PRAGMA cache_size = -16384;
                 PRAGMA wal_autocheckpoint = 2000;
                 PRAGMA busy_timeout = 5000;",
            )
            .map_err(db_error)
    }

    fn ensure_schema(&mut self) -> Result<(), CoreError> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS meta (
                    key TEXT PRIMARY KEY NOT NULL,
                    value TEXT NOT NULL,
                    schema_version TEXT,
                    parser_version TEXT
                );",
            )
            .map_err(db_error)?;
        let schema: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'schema_version'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        let parser: Option<String> = self
            .conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'parser_version'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(db_error)?;
        if schema.as_deref() != Some(SCHEMA_VERSION)
            || parser.as_deref() != Some(self.parser_version.as_str())
        {
            self.rebuild_reset()?;
        }
        Ok(())
    }

    fn create_schema(tx: &Transaction<'_>, parser_version: &str) -> Result<(), CoreError> {
        tx.execute_batch(
            "CREATE TABLE meta (
                key TEXT PRIMARY KEY NOT NULL,
                value TEXT NOT NULL,
                schema_version TEXT,
                parser_version TEXT
            );
            CREATE TABLE file_state (
                file_key TEXT PRIMARY KEY NOT NULL,
                relative_path TEXT NOT NULL,
                size_bytes INTEGER NOT NULL,
                mtime_ns INTEGER NOT NULL,
                byte_offset INTEGER NOT NULL,
                last_line INTEGER NOT NULL,
                parser_version TEXT NOT NULL,
                status TEXT NOT NULL,
                head_sig TEXT NOT NULL DEFAULT ''
            );
            CREATE TABLE sessions (
                id TEXT PRIMARY KEY NOT NULL,
                title TEXT NOT NULL,
                cwd_display TEXT NOT NULL,
                model TEXT,
                status TEXT NOT NULL,
                started_at TEXT,
                updated_at TEXT,
                event_count INTEGER NOT NULL,
                tool_calls INTEGER NOT NULL,
                errors INTEGER NOT NULL,
                token_total INTEGER,
                token_input INTEGER,
                token_output INTEGER,
                source_file TEXT NOT NULL,
                compatibility TEXT NOT NULL
            );
            CREATE TABLE events (
                rowid INTEGER PRIMARY KEY,
                id TEXT UNIQUE NOT NULL,
                session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
                ordinal INTEGER NOT NULL,
                turn_id TEXT,
                timestamp TEXT,
                kind TEXT NOT NULL,
                record_type TEXT,
                payload_type TEXT,
                actor TEXT NOT NULL,
                status TEXT NOT NULL,
                tool_name TEXT,
                summary TEXT NOT NULL,
                line INTEGER NOT NULL,
                byte_offset INTEGER NOT NULL,
                compatibility TEXT NOT NULL,
                compatibility_reason TEXT,
                data_json TEXT NOT NULL,
                extensions_json TEXT NOT NULL,
                raw_json TEXT NOT NULL
            );
            CREATE INDEX events_session_ordinal ON events(session_id, ordinal);
            CREATE INDEX events_tool_status ON events(tool_name, status, compatibility);
            CREATE INDEX sessions_source_file ON sessions(source_file);
            CREATE TABLE subagents (
                session_id TEXT NOT NULL,
                parent_session_id TEXT NOT NULL,
                spawn_event_id TEXT,
                title TEXT,
                status TEXT NOT NULL,
                owner_source_file TEXT NOT NULL DEFAULT '',
                PRIMARY KEY(session_id, parent_session_id, owner_source_file)
            );
            CREATE INDEX subagents_owner_source ON subagents(owner_source_file);
            CREATE VIRTUAL TABLE events_fts USING fts5(
                event_id UNINDEXED,
                terms,
                content='',
                detail='none',
                contentless_delete=1
            );",
        )
        .map_err(db_error)?;
        tx.execute(
            "INSERT INTO meta(key, value, schema_version, parser_version) VALUES ('schema_version', ?1, ?1, ?2)",
            params![SCHEMA_VERSION, parser_version],
        )
        .map_err(db_error)?;
        tx.execute(
            "INSERT INTO meta(key, value, schema_version, parser_version) VALUES ('parser_version', ?1, ?2, ?1)",
            params![parser_version, SCHEMA_VERSION],
        )
        .map_err(db_error)?;
        Ok(())
    }

    /// Drop all derived tables and recreate an empty schema using the current parser version.
    pub fn rebuild_reset(&mut self) -> Result<(), CoreError> {
        let tx = self.conn.transaction().map_err(db_error)?;
        tx.execute_batch(
            "DROP TABLE IF EXISTS events_fts;
             DROP TABLE IF EXISTS subagents;
             DROP TABLE IF EXISTS events;
             DROP TABLE IF EXISTS sessions;
             DROP TABLE IF EXISTS file_state;
             DROP TABLE IF EXISTS meta;",
        )
        .map_err(db_error)?;
        Self::create_schema(&tx, &self.parser_version)?;
        tx.commit().map_err(db_error)
    }

    /// Return persisted progress for a source file, if it has been indexed.
    pub fn get_file_state(&self, file_key: &str) -> Result<Option<IndexedFileState>, CoreError> {
        Ok(self
            .get_file_state_with_sig(file_key)?
            .map(|(state, _)| state))
    }

    /// Return persisted progress and head signature for a source file, if indexed.
    pub fn get_file_state_with_sig(
        &self,
        file_key: &str,
    ) -> Result<Option<(IndexedFileState, String)>, CoreError> {
        self.conn
            .query_row(
                "SELECT file_key, relative_path, size_bytes, mtime_ns, byte_offset, last_line, parser_version, status, head_sig
                 FROM file_state WHERE file_key = ?1",
                params![file_key],
                |row| {
                    Ok((
                        IndexedFileState {
                            file_key: row.get(0)?,
                            relative_path: row.get(1)?,
                            size_bytes: row.get::<_, i64>(2)? as u64,
                            mtime_ns: row.get::<_, i64>(3)? as u64,
                            byte_offset: row.get::<_, i64>(4)? as u64,
                            last_line: row.get::<_, i64>(5)? as u64,
                            parser_version: row.get(6)?,
                            status: row.get(7)?,
                        },
                        row.get::<_, String>(8)?,
                    ))
                },
            )
            .optional()
            .map_err(db_error)
    }

    /// Persist a lightweight file prefix signature used to detect in-place overwrites across appends.
    pub fn set_file_head_sig(&mut self, file_key: &str, head_sig: &str) -> Result<(), CoreError> {
        self.conn
            .execute(
                "UPDATE file_state SET head_sig = ?2 WHERE file_key = ?1",
                params![file_key, head_sig],
            )
            .map_err(db_error)?;
        Ok(())
    }

    /// Insert one parsed file batch atomically, replacing stale data after truncation or parser changes.
    pub fn upsert_file_batch(
        &mut self,
        state: &IndexedFileState,
        summary: &SessionSummary,
        events: &[CanonicalEvent],
        subagents: &[SubagentLink],
        fts_terms: &[(String, String)],
    ) -> Result<(), CoreError> {
        self.upsert_file_batch_with_mode(state, summary, events, subagents, fts_terms, None)
    }

    /// Insert one parsed file batch atomically with an optional override for replacing prior rows.
    pub fn upsert_file_batch_with_mode(
        &mut self,
        state: &IndexedFileState,
        summary: &SessionSummary,
        events: &[CanonicalEvent],
        subagents: &[SubagentLink],
        fts_terms: &[(String, String)],
        replace_existing: Option<bool>,
    ) -> Result<(), CoreError> {
        self.upsert_file_batch_with_head_sig(
            state,
            summary,
            events,
            subagents,
            fts_terms,
            replace_existing,
            None,
        )
    }

    /// Insert one parsed file batch and optional prefix identity signature in one transaction.
    #[allow(clippy::too_many_arguments)]
    pub fn upsert_file_batch_with_head_sig(
        &mut self,
        state: &IndexedFileState,
        summary: &SessionSummary,
        events: &[CanonicalEvent],
        subagents: &[SubagentLink],
        fts_terms: &[(String, String)],
        replace_existing: Option<bool>,
        head_sig: Option<&str>,
    ) -> Result<(), CoreError> {
        let replace = match replace_existing {
            Some(flag) => flag,
            None => {
                let old = self.get_file_state(&state.file_key)?;
                old.as_ref().is_some_and(|previous| {
                    state.byte_offset < previous.byte_offset
                        || state.size_bytes < previous.size_bytes
                        || state.parser_version != previous.parser_version
                })
            }
        };
        let tx = self.conn.transaction().map_err(db_error)?;
        if replace {
            tx.execute(
                "DELETE FROM events_fts WHERE rowid IN (SELECT rowid FROM events WHERE session_id IN (SELECT id FROM sessions WHERE source_file = ?1))",
                params![state.relative_path],
            )
            .map_err(db_error)?;
            tx.execute(
                "DELETE FROM subagents WHERE owner_source_file = ?1",
                params![state.relative_path],
            )
            .map_err(db_error)?;
            tx.execute(
                "DELETE FROM sessions WHERE source_file = ?1",
                params![state.relative_path],
            )
            .map_err(db_error)?;
        }
        tx.execute(
            "INSERT INTO sessions(id,title,cwd_display,model,status,started_at,updated_at,event_count,tool_calls,errors,token_total,token_input,token_output,source_file,compatibility)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)
             ON CONFLICT(id) DO UPDATE SET title=excluded.title,cwd_display=excluded.cwd_display,model=excluded.model,status=excluded.status,started_at=excluded.started_at,updated_at=excluded.updated_at,event_count=excluded.event_count,tool_calls=excluded.tool_calls,errors=excluded.errors,token_total=excluded.token_total,token_input=excluded.token_input,token_output=excluded.token_output,source_file=excluded.source_file,compatibility=excluded.compatibility",
            params![
                summary.id,
                summary.title,
                summary.cwd_display,
                summary.model,
                session_status_text(summary.status),
                summary.started_at,
                summary.updated_at,
                to_i64(summary.event_count)?,
                to_i64(summary.tool_calls)?,
                to_i64(summary.errors)?,
                optional_i64(summary.token_total)?,
                optional_i64(summary.token_input)?,
                optional_i64(summary.token_output)?,
                summary.source_file,
                compatibility_text(summary.compatibility),
            ],
        )
        .map_err(db_error)?;
        let mut custom = HashMap::new();
        for (event_id, terms) in fts_terms {
            custom.insert(event_id.as_str(), terms.as_str());
        }
        {
            let mut find_rowid_stmt = tx
                .prepare_cached("SELECT rowid FROM events WHERE id = ?1")
                .map_err(db_error)?;
            let mut delete_fts_stmt = tx
                .prepare_cached("DELETE FROM events_fts WHERE rowid = ?1")
                .map_err(db_error)?;
            let mut insert_event_stmt = tx
                .prepare_cached(
                    "INSERT INTO events(id,session_id,ordinal,turn_id,timestamp,kind,record_type,payload_type,actor,status,tool_name,summary,line,byte_offset,compatibility,compatibility_reason,data_json,extensions_json,raw_json)
                     VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)
                     ON CONFLICT(id) DO UPDATE SET session_id=excluded.session_id,ordinal=excluded.ordinal,turn_id=excluded.turn_id,timestamp=excluded.timestamp,kind=excluded.kind,record_type=excluded.record_type,payload_type=excluded.payload_type,actor=excluded.actor,status=excluded.status,tool_name=excluded.tool_name,summary=excluded.summary,line=excluded.line,byte_offset=excluded.byte_offset,compatibility=excluded.compatibility,compatibility_reason=excluded.compatibility_reason,data_json=excluded.data_json,extensions_json=excluded.extensions_json,raw_json=excluded.raw_json
                     RETURNING rowid",
                )
                .map_err(db_error)?;
            let mut insert_fts_stmt = tx
                .prepare_cached("INSERT INTO events_fts(rowid,event_id,terms) VALUES(?1,?2,?3)")
                .map_err(db_error)?;
            for event in events {
                let existing_rowid: Option<i64> = find_rowid_stmt
                    .query_row(params![event.id], |row| row.get(0))
                    .optional()
                    .map_err(db_error)?;
                if let Some(rowid) = existing_rowid {
                    delete_fts_stmt.execute(params![rowid]).map_err(db_error)?;
                }
                let data_json = serde_json::to_string(&event.data).map_err(CoreError::json)?;
                let extensions_json =
                    serde_json::to_string(&event.extensions).map_err(CoreError::json)?;
                let raw_json = serde_json::to_string(&event.raw).map_err(CoreError::json)?;
                let rowid: i64 = insert_event_stmt
                    .query_row(
                        params![
                            event.id,
                            event.session_id,
                            to_i64(event.ordinal)?,
                            event.turn_id,
                            event.timestamp,
                            event.kind,
                            event.record_type,
                            event.payload_type,
                            event.actor,
                            event_status_text(event.status),
                            event.tool_name,
                            event.summary,
                            to_i64(event.source.line)?,
                            to_i64(event.source.byte_offset)?,
                            compatibility_text(event.compatibility),
                            event.compatibility_reason,
                            data_json,
                            extensions_json,
                            raw_json,
                        ],
                        |row| row.get(0),
                    )
                    .map_err(db_error)?;
                let supplied = custom.remove(event.id.as_str()).unwrap_or_default();
                let text = format!(
                    "{} {} {} {} {supplied}",
                    event.kind,
                    event.tool_name.as_deref().unwrap_or_default(),
                    event.actor,
                    event.summary
                );
                let terms = tokenize_for_fts(&text);
                insert_fts_stmt
                    .execute(params![rowid, event.id, terms])
                    .map_err(db_error)?;
            }
        }
        for (event_id, supplied) in custom {
            if let Some((rowid, kind, tool_name, actor, summary)) = tx
                .query_row(
                    "SELECT rowid,kind,tool_name,actor,summary FROM events WHERE id = ?1",
                    params![event_id],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, String>(4)?,
                        ))
                    },
                )
                .optional()
                .map_err(db_error)?
            {
                tx.execute("DELETE FROM events_fts WHERE rowid = ?1", params![rowid])
                    .map_err(db_error)?;
                let text = format!(
                    "{kind} {} {actor} {summary} {supplied}",
                    tool_name.unwrap_or_default()
                );
                let terms = tokenize_for_fts(&text);
                tx.execute(
                    "INSERT INTO events_fts(rowid,event_id,terms) VALUES(?1,?2,?3)",
                    params![rowid, event_id, terms],
                )
                .map_err(db_error)?;
            }
        }
        for link in subagents {
            tx.execute(
                "INSERT INTO subagents(session_id,parent_session_id,spawn_event_id,title,status,owner_source_file) VALUES(?1,?2,?3,?4,?5,?6)
                 ON CONFLICT(session_id,parent_session_id,owner_source_file) DO UPDATE SET
                   spawn_event_id=COALESCE(excluded.spawn_event_id, spawn_event_id),
                   title=COALESCE(excluded.title, title),
                   status=CASE WHEN excluded.status != 'unknown' THEN excluded.status ELSE status END",
                params![
                    link.session_id,
                    link.parent_session_id,
                    link.spawn_event_id,
                    link.title,
                    session_status_text(link.status),
                    state.relative_path
                ],
            )
            .map_err(db_error)?;
        }
        tx.execute(
            "INSERT INTO file_state(file_key,relative_path,size_bytes,mtime_ns,byte_offset,last_line,parser_version,status,head_sig)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,COALESCE(?9, ''))
             ON CONFLICT(file_key) DO UPDATE SET
               relative_path=excluded.relative_path,
               size_bytes=excluded.size_bytes,
               mtime_ns=excluded.mtime_ns,
               byte_offset=excluded.byte_offset,
               last_line=excluded.last_line,
               parser_version=excluded.parser_version,
               status=excluded.status,
               head_sig=COALESCE(?9, head_sig)",
            params![
                state.file_key,
                state.relative_path,
                to_i64(state.size_bytes)?,
                to_i64(state.mtime_ns)?,
                to_i64(state.byte_offset)?,
                to_i64(state.last_line)?,
                state.parser_version,
                state.status,
                head_sig,
            ],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)
    }

    /// Count matching sessions directly in SQLite without deserializing summaries.
    pub fn count_sessions(
        &self,
        query: Option<&str>,
        filter_status: Option<SessionStatus>,
    ) -> Result<u64, CoreError> {
        count_sessions_with_conn(&self.conn, query, filter_status)
    }

    /// List session summaries with optional text and status filters.
    pub fn list_sessions(
        &self,
        query: Option<&str>,
        filter_status: Option<SessionStatus>,
        limit: u32,
        offset: u64,
    ) -> Result<Vec<SessionSummary>, CoreError> {
        list_sessions_with_conn(&self.conn, query, filter_status, limit, offset)
    }

    /// List session summaries and total count inside one consistent WAL read transaction.
    pub fn list_sessions_paged(
        &self,
        query: Option<&str>,
        filter_status: Option<SessionStatus>,
        limit: u32,
        offset: u64,
    ) -> Result<(Vec<SessionSummary>, u64), CoreError> {
        let tx = self.conn.unchecked_transaction().map_err(db_error)?;
        let total = count_sessions_with_conn(&tx, query, filter_status)?;
        let sessions = list_sessions_with_conn(&tx, query, filter_status, limit, offset)?;
        tx.commit().map_err(db_error)?;
        Ok((sessions, total))
    }

    /// Fetch one session summary and a bounded page of events and sub-agent links atomically.
    pub fn get_session_detail(
        &self,
        session_id: &str,
        offset: u64,
        limit: u64,
    ) -> Result<Option<SessionDetailPage>, CoreError> {
        let tx = self.conn.unchecked_transaction().map_err(db_error)?;
        let summary = tx
            .query_row(
                "SELECT id,title,cwd_display,model,status,started_at,updated_at,event_count,tool_calls,errors,token_total,token_input,token_output,source_file,compatibility FROM sessions WHERE id = ?1",
                params![session_id],
                summary_from_row,
            )
            .optional()
            .map_err(db_error)?;
        let Some(summary) = summary else {
            return Ok(None);
        };
        let total_events = tx
            .query_row(
                "SELECT COUNT(*) FROM events WHERE session_id = ?1",
                params![session_id],
                |row| row.get::<_, i64>(0),
            )
            .map_err(db_error)? as u64;
        let events = {
            let mut stmt = tx
                .prepare(
                    "SELECT e.id,e.session_id,e.ordinal,e.turn_id,e.timestamp,e.kind,e.record_type,e.payload_type,e.actor,e.status,e.tool_name,e.summary,e.line,e.byte_offset,e.compatibility,e.compatibility_reason,e.data_json,e.extensions_json,s.source_file
                     FROM events e JOIN sessions s ON s.id = e.session_id WHERE e.session_id = ?1 ORDER BY e.ordinal,e.rowid LIMIT ?2 OFFSET ?3",
                )
                .map_err(db_error)?;
            let rows = stmt
                .query_map(
                    params![session_id, to_i64(limit)?, to_i64(offset)?],
                    stored_event_from_row,
                )
                .map_err(db_error)?;
            decode_events(rows)?
        };
        let subagents = fetch_session_subagents(&tx, session_id)?;
        tx.commit().map_err(db_error)?;
        let fetched = events.len() as u64;
        Ok(Some(SessionDetailPage {
            summary,
            events,
            total_events,
            offset,
            has_more: offset.saturating_add(fetched) < total_events,
            subagents,
        }))
    }

    /// Fetch an entire session snapshot including `raw` JSON inside one read transaction for export.
    pub fn get_session_detail_for_export(
        &mut self,
        session_id: &str,
    ) -> Result<Option<SessionDetailPage>, CoreError> {
        let tx = self.conn.transaction().map_err(db_error)?;
        let summary = tx
            .query_row(
                "SELECT id,title,cwd_display,model,status,started_at,updated_at,event_count,tool_calls,errors,token_total,token_input,token_output,source_file,compatibility FROM sessions WHERE id = ?1",
                params![session_id],
                summary_from_row,
            )
            .optional()
            .map_err(db_error)?;
        let Some(summary) = summary else {
            return Ok(None);
        };
        let total_events = tx
            .query_row(
                "SELECT COUNT(*) FROM events WHERE session_id = ?1",
                params![session_id],
                |row| row.get::<_, i64>(0),
            )
            .map_err(db_error)? as u64;
        let events = {
            let mut stmt = tx
                .prepare(
                    "SELECT e.id,e.session_id,e.ordinal,e.turn_id,e.timestamp,e.kind,e.record_type,e.payload_type,e.actor,e.status,e.tool_name,e.summary,e.line,e.byte_offset,e.compatibility,e.compatibility_reason,e.data_json,e.extensions_json,s.source_file,e.raw_json
                     FROM events e JOIN sessions s ON s.id = e.session_id WHERE e.session_id = ?1 ORDER BY e.ordinal,e.rowid",
                )
                .map_err(db_error)?;
            let rows = stmt
                .query_map(params![session_id], stored_event_with_raw_from_row)
                .map_err(db_error)?;
            decode_events(rows)?
        };
        if events.len() as u64 != total_events {
            return Err(CoreError::database(
                "inconsistent session snapshot while preparing export",
            ));
        }
        let subagents = fetch_session_subagents(&tx, session_id)?;
        tx.commit().map_err(db_error)?;
        Ok(Some(SessionDetailPage {
            summary,
            events,
            total_events,
            offset: 0,
            has_more: false,
            subagents,
        }))
    }

    /// Fetch one session's summary and sub-agent links without loading event payloads.
    pub fn get_session_summary_by_source(
        &self,
        relative_path: &str,
    ) -> Result<Option<(SessionSummary, Vec<SubagentLink>)>, CoreError> {
        let summary = self
            .conn
            .query_row(
                "SELECT id,title,cwd_display,model,status,started_at,updated_at,event_count,tool_calls,errors,token_total,token_input,token_output,source_file,compatibility FROM sessions WHERE source_file = ?1",
                params![relative_path],
                summary_from_row,
            )
            .optional()
            .map_err(db_error)?;
        let Some(summary) = summary else {
            return Ok(None);
        };
        let subagents = self.get_session_subagents(&summary.id)?;
        Ok(Some((summary, subagents)))
    }

    fn get_session_subagents(&self, session_id: &str) -> Result<Vec<SubagentLink>, CoreError> {
        fetch_session_subagents(&self.conn, session_id)
    }

    /// Fetch only the sub-agent links owned by the given source rollout file.
    pub fn get_session_owner_subagents(
        &self,
        owner_source_file: &str,
    ) -> Result<Vec<SubagentLink>, CoreError> {
        let mut stmt = self
            .conn
            .prepare_cached(
                "SELECT session_id,parent_session_id,spawn_event_id,title,status
                 FROM subagents
                 WHERE owner_source_file = ?1
                 ORDER BY parent_session_id, session_id",
            )
            .map_err(db_error)?;
        let links = stmt
            .query_map(params![owner_source_file], |row| {
                Ok(SubagentLink {
                    session_id: row.get(0)?,
                    parent_session_id: row.get(1)?,
                    spawn_event_id: row.get(2)?,
                    title: row.get(3)?,
                    status: parse_session_status(&row.get::<_, String>(4)?)
                        .map_err(to_sql_conversion)?,
                })
            })
            .map_err(db_error)?;
        links.collect::<Result<Vec<_>, _>>().map_err(db_error)
    }

    /// Check whether an event id belongs to the specified session without loading event payloads.
    pub fn event_belongs_to_session(
        &self,
        session_id: &str,
        event_id: &str,
    ) -> Result<bool, CoreError> {
        let exists: i64 = self
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM events WHERE session_id = ?1 AND id = ?2)",
                params![session_id, event_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        Ok(exists == 1)
    }

    /// Lazily decode only one event's raw JSON payload without enforcing session ownership.
    pub fn get_event_raw(&self, event_id: &str) -> Result<Option<Value>, CoreError> {
        let raw = self
            .conn
            .query_row(
                "SELECT raw_json FROM events WHERE id = ?1",
                params![event_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        raw.map(|value| serde_json::from_str(&value).map_err(CoreError::json))
            .transpose()
    }

    /// Atomically verify session membership and decode one event's raw JSON in a single query.
    pub fn get_event_raw_for_session(
        &self,
        session_id: &str,
        event_id: &str,
    ) -> Result<Option<Value>, CoreError> {
        let raw = self
            .conn
            .query_row(
                "SELECT raw_json FROM events WHERE session_id = ?1 AND id = ?2",
                params![session_id, event_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(db_error)?;
        raw.map(|value| serde_json::from_str(&value).map_err(CoreError::json))
            .transpose()
    }

    /// Search the inverted index and return redacted hits.
    pub fn search_events(
        &self,
        query: &str,
        session_id: Option<&str>,
        codex_home: Option<&Path>,
        limit: u32,
    ) -> Result<Vec<SearchHit>, CoreError> {
        self.search_events_paged(query, session_id, codex_home, limit, 0)
            .map(|(hits, _)| hits)
    }

    /// Search the inverted index inside one consistent snapshot transaction and return redacted hits.
    pub fn search_events_paged(
        &self,
        query: &str,
        session_id: Option<&str>,
        codex_home: Option<&Path>,
        limit: u32,
        offset: u64,
    ) -> Result<(Vec<SearchHit>, u64), CoreError> {
        let terms = build_fts_match_query(query);
        if terms.is_empty() {
            return Ok((Vec::new(), 0));
        }
        let tx = self.conn.unchecked_transaction().map_err(db_error)?;
        let total: i64 = tx
            .query_row(
                "SELECT COUNT(*)
                 FROM events_fts f JOIN events e ON e.rowid = f.rowid
                 WHERE events_fts MATCH ?1 AND (?2 IS NULL OR e.session_id = ?2)",
                params![terms, session_id],
                |row| row.get(0),
            )
            .map_err(db_error)?;
        let raw_rows = {
            let mut stmt = tx
                .prepare(
                    "SELECT e.session_id,e.id,e.ordinal,e.timestamp,e.actor,e.kind,e.summary,s.source_file,e.line,e.byte_offset,e.compatibility
                     FROM events_fts f JOIN events e ON e.rowid = f.rowid JOIN sessions s ON s.id = e.session_id
                     WHERE events_fts MATCH ?1 AND (?2 IS NULL OR e.session_id = ?2)
                     ORDER BY e.timestamp DESC, e.rowid LIMIT ?3 OFFSET ?4",
                )
                .map_err(db_error)?;
            let mapped = stmt
                .query_map(
                    params![
                        terms,
                        session_id,
                        i64::from(limit.min(200)),
                        to_i64(offset)?
                    ],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, i64>(2)?,
                            row.get::<_, Option<String>>(3)?,
                            row.get::<_, String>(4)?,
                            row.get::<_, String>(5)?,
                            row.get::<_, String>(6)?,
                            row.get::<_, String>(7)?,
                            row.get::<_, i64>(8)?,
                            row.get::<_, i64>(9)?,
                            row.get::<_, String>(10)?,
                        ))
                    },
                )
                .map_err(db_error)?;
            mapped.collect::<Result<Vec<_>, _>>().map_err(db_error)?
        };
        tx.commit().map_err(db_error)?;
        let redactor = Redactor::shared()?;
        let mut hits = Vec::with_capacity(raw_rows.len());
        for (
            sid,
            eid,
            ordinal,
            timestamp,
            actor,
            kind,
            summary,
            source_file,
            line,
            byte_offset,
            compatibility,
        ) in raw_rows
        {
            let raw_snippet = match codex_home {
                Some(home) => match read_source_snippet(home, &source_file, byte_offset) {
                    Ok(line) => line,
                    Err(error) => {
                        let redacted_source = redactor.redact_path_display(&source_file).0;
                        let redacted_error = redactor.redact_str(&error.to_string()).0;
                        tracing::warn!(
                            source_file = %redacted_source,
                            error = %redacted_error,
                            "search snippet source read failed; falling back to indexed summary"
                        );
                        summary
                    }
                },
                None => summary,
            };
            let raw_hit = SearchHit {
                session_id: sid,
                event_id: eid,
                ordinal: ordinal as u64,
                timestamp,
                actor,
                kind,
                snippet: raw_snippet,
                source: SourceLocation {
                    file: source_file,
                    line: line as u64,
                    byte_offset: byte_offset as u64,
                },
                compatibility: parse_compatibility(&compatibility).map_err(CoreError::database)?,
            };
            hits.push(redactor.redact_search_hit(&raw_hit));
        }
        Ok((hits, total as u64))
    }

    /// Return every session summary in deterministic order.
    pub fn all_session_summaries(&self) -> Result<Vec<SessionSummary>, CoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id,title,cwd_display,model,status,started_at,updated_at,event_count,tool_calls,errors,token_total,token_input,token_output,source_file,compatibility FROM sessions ORDER BY id")
            .map_err(db_error)?;
        let rows = stmt.query_map([], summary_from_row).map_err(db_error)?;
        collect_summaries(rows)
    }

    /// Aggregate archive-wide statistics directly inside SQLite without loading events into memory.
    pub fn compute_stats_overview(&self) -> Result<StatsOverview, CoreError> {
        let (total_sessions, token_input, token_output, token_total, unknown_token_sessions) = self
            .conn
            .query_row(
                "SELECT COUNT(*), SUM(token_input), SUM(token_output), SUM(token_total),
                        COALESCE(SUM(CASE WHEN token_total IS NULL THEN 1 ELSE 0 END), 0)
                 FROM sessions",
                [],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)? as u64,
                        row.get::<_, Option<i64>>(1)?.map(|value| value as u64),
                        row.get::<_, Option<i64>>(2)?.map(|value| value as u64),
                        row.get::<_, Option<i64>>(3)?.map(|value| value as u64),
                        row.get::<_, i64>(4)? as u64,
                    ))
                },
            )
            .map_err(db_error)?;

        let mut model_stmt = self
            .conn
            .prepare_cached(
                "SELECT CASE WHEN model IS NOT NULL AND TRIM(model) != '' THEN model ELSE 'unknown' END AS model_label,
                        COUNT(*) AS sessions_count,
                        SUM(token_input),
                        SUM(token_output),
                        SUM(token_total)
                 FROM sessions
                 GROUP BY model_label
                 ORDER BY sessions_count DESC, model_label ASC",
            )
            .map_err(db_error)?;
        let model_rows = model_stmt
            .query_map([], |row| {
                Ok(ModelUsageStat {
                    model: row.get(0)?,
                    sessions: row.get::<_, i64>(1)? as u64,
                    token_input: row.get::<_, Option<i64>>(2)?.map(|value| value as u64),
                    token_output: row.get::<_, Option<i64>>(3)?.map(|value| value as u64),
                    token_total: row.get::<_, Option<i64>>(4)?.map(|value| value as u64),
                })
            })
            .map_err(db_error)?;
        let models = model_rows
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;

        let total_events = self
            .conn
            .query_row("SELECT COUNT(*) FROM events", [], |row| {
                row.get::<_, i64>(0)
            })
            .map_err(db_error)? as u64;

        let mut tool_stmt = self
            .conn
            .prepare_cached(
                "SELECT tool_name,
                        COUNT(*) AS calls,
                        COALESCE(SUM(CASE WHEN status = 'error' OR compatibility = 'parse-error' THEN 1 ELSE 0 END), 0) AS errors
                 FROM events
                 WHERE tool_name IS NOT NULL
                 GROUP BY tool_name
                 ORDER BY calls DESC, tool_name ASC",
            )
            .map_err(db_error)?;
        let tool_rows = tool_stmt
            .query_map([], |row| {
                Ok(ToolUsageStat {
                    tool_name: row.get(0)?,
                    calls: row.get::<_, i64>(1)? as u64,
                    errors: row.get::<_, i64>(2)? as u64,
                })
            })
            .map_err(db_error)?;
        let tools = tool_rows.collect::<Result<Vec<_>, _>>().map_err(db_error)?;

        let total_errors = self
            .conn
            .query_row(
                "SELECT COALESCE(SUM(MAX(
                    COALESCE(e.err_count, 0),
                    CASE WHEN s.status = 'error' AND s.errors < 1 THEN 1 ELSE s.errors END
                )), 0)
                 FROM sessions s
                 LEFT JOIN (
                    SELECT session_id, COUNT(*) AS err_count
                    FROM events
                    WHERE status = 'error' OR compatibility = 'parse-error'
                    GROUP BY session_id
                 ) e ON e.session_id = s.id",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map_err(db_error)? as u64;

        Ok(StatsOverview {
            total_sessions,
            total_events,
            total_errors,
            token_input,
            token_output,
            token_total,
            unknown_token_sessions,
            models,
            tools,
        })
    }

    /// Return lightweight index health counters without scanning source files.
    pub fn diagnostics(
        &self,
        codex_home_display: Option<String>,
        last_error: Option<String>,
    ) -> Result<AppDiagnostics, CoreError> {
        let indexed_sessions = self
            .conn
            .query_row("SELECT COUNT(*) FROM sessions", [], |row| {
                row.get::<_, i64>(0)
            })
            .map_err(db_error)? as u64;
        let indexed_events = self
            .conn
            .query_row("SELECT COUNT(*) FROM events", [], |row| {
                row.get::<_, i64>(0)
            })
            .map_err(db_error)? as u64;
        let parse_errors = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM events WHERE compatibility = 'parse-error'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map_err(db_error)? as u64;
        let unknown_events = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM events WHERE compatibility = 'unknown'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map_err(db_error)? as u64;
        Ok(AppDiagnostics {
            codex_home_display: codex_home_display.map(safe_path_display),
            index_db_ready: true,
            indexed_sessions,
            indexed_events,
            parse_errors,
            unknown_events,
            last_error,
            parser_version: self.parser_version.clone(),
            source: SourceDiagnostics::default(),
        })
    }
}

fn summary_from_row(row: &Row<'_>) -> rusqlite::Result<SessionSummary> {
    Ok(SessionSummary {
        id: row.get(0)?,
        title: row.get(1)?,
        cwd_display: row.get(2)?,
        model: row.get(3)?,
        status: parse_session_status(&row.get::<_, String>(4)?).map_err(to_sql_conversion)?,
        started_at: row.get(5)?,
        updated_at: row.get(6)?,
        event_count: row.get::<_, i64>(7)? as u64,
        tool_calls: row.get::<_, i64>(8)? as u64,
        errors: row.get::<_, i64>(9)? as u64,
        token_total: row.get::<_, Option<i64>>(10)?.map(|value| value as u64),
        token_input: row.get::<_, Option<i64>>(11)?.map(|value| value as u64),
        token_output: row.get::<_, Option<i64>>(12)?.map(|value| value as u64),
        source_file: row.get(13)?,
        compatibility: parse_compatibility(&row.get::<_, String>(14)?)
            .map_err(to_sql_conversion)?,
    })
}

fn stored_event_from_row(row: &Row<'_>) -> rusqlite::Result<StoredEvent> {
    Ok(StoredEvent {
        id: row.get(0)?,
        session_id: row.get(1)?,
        ordinal: row.get::<_, i64>(2)? as u64,
        turn_id: row.get(3)?,
        timestamp: row.get(4)?,
        kind: row.get(5)?,
        record_type: row.get(6)?,
        payload_type: row.get(7)?,
        actor: row.get(8)?,
        status: row.get(9)?,
        tool_name: row.get(10)?,
        summary: row.get(11)?,
        line: row.get::<_, i64>(12)? as u64,
        byte_offset: row.get::<_, i64>(13)? as u64,
        source_file: row.get(18)?,
        compatibility: row.get(14)?,
        compatibility_reason: row.get(15)?,
        data_json: row.get(16)?,
        extensions_json: row.get(17)?,
        raw_json: String::new(),
    })
}

fn stored_event_with_raw_from_row(row: &Row<'_>) -> rusqlite::Result<StoredEvent> {
    Ok(StoredEvent {
        id: row.get(0)?,
        session_id: row.get(1)?,
        ordinal: row.get::<_, i64>(2)? as u64,
        turn_id: row.get(3)?,
        timestamp: row.get(4)?,
        kind: row.get(5)?,
        record_type: row.get(6)?,
        payload_type: row.get(7)?,
        actor: row.get(8)?,
        status: row.get(9)?,
        tool_name: row.get(10)?,
        summary: row.get(11)?,
        line: row.get::<_, i64>(12)? as u64,
        byte_offset: row.get::<_, i64>(13)? as u64,
        source_file: row.get(18)?,
        compatibility: row.get(14)?,
        compatibility_reason: row.get(15)?,
        data_json: row.get(16)?,
        extensions_json: row.get(17)?,
        raw_json: row.get(19)?,
    })
}

fn decode_events<I>(rows: I) -> Result<Vec<CanonicalEvent>, CoreError>
where
    I: Iterator<Item = rusqlite::Result<StoredEvent>>,
{
    rows.map(|row| {
        let event = row.map_err(db_error)?;
        Ok(CanonicalEvent {
            id: event.id,
            session_id: event.session_id,
            turn_id: event.turn_id,
            ordinal: event.ordinal,
            timestamp: event.timestamp,
            kind: event.kind,
            record_type: event.record_type,
            payload_type: event.payload_type,
            actor: event.actor,
            status: parse_event_status(&event.status).map_err(CoreError::database)?,
            tool_name: event.tool_name,
            summary: event.summary,
            source: SourceLocation {
                file: event.source_file,
                line: event.line,
                byte_offset: event.byte_offset,
            },
            compatibility: parse_compatibility(&event.compatibility)
                .map_err(CoreError::database)?,
            compatibility_reason: event.compatibility_reason,
            data: serde_json::from_str(&event.data_json).map_err(CoreError::json)?,
            extensions: serde_json::from_str(&event.extensions_json).map_err(CoreError::json)?,
            raw: if event.raw_json.is_empty() {
                Value::Null
            } else {
                serde_json::from_str(&event.raw_json).map_err(CoreError::json)?
            },
        })
    })
    .collect()
}

fn collect_summaries<I>(rows: I) -> Result<Vec<SessionSummary>, CoreError>
where
    I: Iterator<Item = rusqlite::Result<SessionSummary>>,
{
    rows.map(|row| row.map_err(db_error)).collect()
}

fn fold_subagent_links(rows: Vec<SubagentLink>) -> Vec<SubagentLink> {
    let mut folded: Vec<SubagentLink> = Vec::with_capacity(rows.len());
    for link in rows {
        if let Some(existing) = folded.iter_mut().find(|item| {
            item.session_id == link.session_id && item.parent_session_id == link.parent_session_id
        }) {
            if existing.spawn_event_id.is_none() {
                existing.spawn_event_id = link.spawn_event_id;
            }
            if existing.title.is_none() {
                existing.title = link.title;
            }
            if existing.status == SessionStatus::Unknown && link.status != SessionStatus::Unknown {
                existing.status = link.status;
            }
        } else {
            folded.push(link);
        }
    }
    folded
}

/// Verify `candidate` is strictly confined under `canonical_home`.
pub fn is_confined_source_path(canonical_home: &Path, canonical_candidate: &Path) -> bool {
    canonical_candidate.starts_with(canonical_home)
}

fn read_source_snippet(
    codex_home: &Path,
    source_file: &str,
    byte_offset: i64,
) -> Result<String, CoreError> {
    let relative = Path::new(source_file);
    if relative.is_empty()
        || relative.is_absolute()
        || !relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
    {
        return Err(CoreError::invalid_argument(
            "search snippet source path must stay inside CODEX_HOME",
        ));
    }
    let offset = u64::try_from(byte_offset).map_err(|_| {
        CoreError::invalid_argument("search snippet byte_offset cannot be negative")
    })?;
    let file = open_confined_regular_file(&codex_home.join(relative), Some(codex_home))?;
    let mut reader = BufReader::new(file);
    reader
        .seek(SeekFrom::Start(offset))
        .map_err(|error| CoreError::io("seek source snippet", source_file, error))?;
    let mut bytes = Vec::new();
    let mut limited = reader.take(64 * 1024);
    limited
        .read_until(b'\n', &mut bytes)
        .map_err(|error| CoreError::io("read source snippet", source_file, error))?;
    while bytes
        .last()
        .is_some_and(|value| *value == b'\n' || *value == b'\r')
    {
        bytes.pop();
    }
    String::from_utf8(bytes).map_err(|error| {
        CoreError::io(
            "decode source snippet UTF-8",
            source_file,
            std::io::Error::new(std::io::ErrorKind::InvalidData, error),
        )
    })
}

fn tokenize_tokens(input: &str) -> Vec<String> {
    let chars: Vec<char> = input.chars().collect();
    let mut output = Vec::new();
    let mut word = String::new();
    for (index, character) in chars.iter().copied().enumerate() {
        if character.is_ascii_alphanumeric() {
            word.push(character.to_ascii_lowercase());
            continue;
        }
        if !word.is_empty() {
            output.push(std::mem::take(&mut word));
        }
        if is_cjk(character) {
            if let Some(next) = chars.get(index + 1).copied() {
                if is_cjk(next) {
                    output.push(format!("{character}{next}"));
                }
            }
        }
    }
    if !word.is_empty() {
        output.push(word);
    }
    output
}

fn tokenize_for_fts(input: &str) -> String {
    tokenize_tokens(input).join(" ")
}

fn build_fts_match_query(input: &str) -> String {
    tokenize_tokens(input)
        .into_iter()
        .map(|token| format!("\"{token}\""))
        .collect::<Vec<_>>()
        .join(" AND ")
}

fn is_cjk(character: char) -> bool {
    matches!(character as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF)
}

fn parse_session_status(value: &str) -> Result<SessionStatus, String> {
    match value {
        "active" => Ok(SessionStatus::Active),
        "completed" => Ok(SessionStatus::Completed),
        "error" => Ok(SessionStatus::Error),
        "unknown" => Ok(SessionStatus::Unknown),
        _ => Err(format!("unknown session status {value}")),
    }
}
fn parse_event_status(value: &str) -> Result<EventStatus, String> {
    match value {
        "neutral" => Ok(EventStatus::Neutral),
        "running" => Ok(EventStatus::Running),
        "success" => Ok(EventStatus::Success),
        "retry" => Ok(EventStatus::Retry),
        "error" => Ok(EventStatus::Error),
        _ => Err(format!("unknown event status {value}")),
    }
}
fn parse_compatibility(value: &str) -> Result<CompatibilityStatus, String> {
    match value {
        "supported" => Ok(CompatibilityStatus::Supported),
        "partial" => Ok(CompatibilityStatus::Partial),
        "unknown" => Ok(CompatibilityStatus::Unknown),
        "parse-error" => Ok(CompatibilityStatus::ParseError),
        "unsupported" => Ok(CompatibilityStatus::Unsupported),
        _ => Err(format!("unknown compatibility status {value}")),
    }
}
fn session_status_text(value: SessionStatus) -> &'static str {
    match value {
        SessionStatus::Active => "active",
        SessionStatus::Completed => "completed",
        SessionStatus::Error => "error",
        SessionStatus::Unknown => "unknown",
    }
}
fn event_status_text(value: EventStatus) -> &'static str {
    match value {
        EventStatus::Neutral => "neutral",
        EventStatus::Running => "running",
        EventStatus::Success => "success",
        EventStatus::Retry => "retry",
        EventStatus::Error => "error",
    }
}
fn compatibility_text(value: CompatibilityStatus) -> &'static str {
    match value {
        CompatibilityStatus::Supported => "supported",
        CompatibilityStatus::Partial => "partial",
        CompatibilityStatus::Unknown => "unknown",
        CompatibilityStatus::ParseError => "parse-error",
        CompatibilityStatus::Unsupported => "unsupported",
    }
}
fn to_i64(value: u64) -> Result<i64, CoreError> {
    i64::try_from(value)
        .map_err(|_| CoreError::invalid_argument("integer value exceeds SQLite range"))
}
fn optional_i64(value: Option<u64>) -> Result<Option<i64>, CoreError> {
    value.map(to_i64).transpose()
}
fn to_sql_conversion(error: String) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        0,
        rusqlite::types::Type::Text,
        Box::new(std::io::Error::other(error)),
    )
}
fn db_error(error: rusqlite::Error) -> CoreError {
    CoreError::database(error.to_string())
}

fn count_sessions_with_conn(
    conn: &Connection,
    query: Option<&str>,
    filter_status: Option<SessionStatus>,
) -> Result<u64, CoreError> {
    let query_pattern = query.map(|value| format!("%{value}%"));
    let status = filter_status.map(session_status_text);
    let total: i64 = conn
        .query_row(
            "SELECT COUNT(*)
             FROM sessions
             WHERE (?1 IS NULL OR id LIKE ?2 OR title LIKE ?2 OR cwd_display LIKE ?2)
               AND (?3 IS NULL OR status = ?3)",
            params![query, query_pattern, status],
            |row| row.get(0),
        )
        .map_err(db_error)?;
    Ok(total as u64)
}

fn list_sessions_with_conn(
    conn: &Connection,
    query: Option<&str>,
    filter_status: Option<SessionStatus>,
    limit: u32,
    offset: u64,
) -> Result<Vec<SessionSummary>, CoreError> {
    let limit = limit.min(200);
    let query_pattern = query.map(|value| format!("%{value}%"));
    let status = filter_status.map(session_status_text);
    let mut stmt = conn
        .prepare(
            "SELECT id,title,cwd_display,model,status,started_at,updated_at,event_count,tool_calls,errors,token_total,token_input,token_output,source_file,compatibility
             FROM sessions
             WHERE (?1 IS NULL OR id LIKE ?2 OR title LIKE ?2 OR cwd_display LIKE ?2)
               AND (?3 IS NULL OR status = ?3)
             ORDER BY (COALESCE(updated_at, started_at) IS NOT NULL) DESC, COALESCE(updated_at, started_at) DESC, id ASC
             LIMIT ?4 OFFSET ?5",
        )
        .map_err(db_error)?;
    let rows = stmt
        .query_map(
            params![
                query,
                query_pattern,
                status,
                i64::from(limit),
                to_i64(offset)?
            ],
            summary_from_row,
        )
        .map_err(db_error)?;
    collect_summaries(rows)
}

fn fetch_session_subagents(
    conn: &Connection,
    session_id: &str,
) -> Result<Vec<SubagentLink>, CoreError> {
    let mut stmt = conn
        .prepare_cached(
            "SELECT session_id,parent_session_id,spawn_event_id,title,status
             FROM subagents
             WHERE parent_session_id = ?1
             ORDER BY session_id, (spawn_event_id IS NOT NULL) DESC, owner_source_file",
        )
        .map_err(db_error)?;
    let links = stmt
        .query_map(params![session_id], |row| {
            Ok(SubagentLink {
                session_id: row.get(0)?,
                parent_session_id: row.get(1)?,
                spawn_event_id: row.get(2)?,
                title: row.get(3)?,
                status: parse_session_status(&row.get::<_, String>(4)?)
                    .map_err(to_sql_conversion)?,
            })
        })
        .map_err(db_error)?;
    Ok(fold_subagent_links(
        links.collect::<Result<Vec<_>, _>>().map_err(db_error)?,
    ))
}
