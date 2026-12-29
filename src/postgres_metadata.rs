// SPDX-License-Identifier: Unlicense
//! Executable PostgreSQL metadata store.
//!
//! Schema `splora` in database `surmount`. Least-privilege role is
//! `splora_meta`. Unix-socket peer auth. Conninfo must not carry a password.
//! File CSV paths are migration inputs only.

use postgres::{Client, NoTls, Transaction};
use std::io;
use std::path::Path;
use std::sync::Mutex;

use crate::metadata::{ALLOWED_NPUBS_TABLE, IMPORT_QUEUE_TABLE, MetadataStore};

/// Version table so `auth_version` is not `xmin` guesswork.
pub const AUTH_META_TABLE: &str = "splora.auth_meta";

const SCHEMA_SQL: &str = r#"
CREATE SCHEMA IF NOT EXISTS splora;

CREATE TABLE IF NOT EXISTS splora.allowed_npubs (
    npub TEXT PRIMARY KEY
);

CREATE TABLE IF NOT EXISTS splora.import_queue (
    id BIGSERIAL PRIMARY KEY,
    npub TEXT NOT NULL UNIQUE,
    email TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS splora.auth_meta (
    k TEXT PRIMARY KEY,
    v BIGINT NOT NULL
);

INSERT INTO splora.auth_meta (k, v) VALUES ('version', 0)
    ON CONFLICT (k) DO NOTHING;
"#;

/// Living allowlist and import queue in PostgreSQL.
pub struct PostgresMetadata {
    connection_url: String,
    client: Mutex<Client>,
}

impl std::fmt::Debug for PostgresMetadata {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PostgresMetadata")
            .field("connection_url", &self.connection_url)
            .finish()
    }
}

fn pg_err(err: postgres::Error) -> io::Error {
    io::Error::other(err.to_string())
}

fn lock_err() -> io::Error {
    io::Error::other("postgres client lock poisoned")
}

fn parse_allow_lines(path: &Path) -> io::Result<Vec<String>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(path)?;
    let mut out = Vec::new();
    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let npub = trimmed.split(',').next().unwrap_or(trimmed).trim();
        if !npub.is_empty() {
            out.push(npub.to_string());
        }
    }
    Ok(out)
}

fn parse_queue_lines(path: &Path) -> io::Result<Vec<(String, String)>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(path)?;
    let mut out = Vec::new();
    for raw in text.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        match trimmed.split_once(',') {
            Some((npub, email)) => {
                let npub = npub.trim();
                let email = email.trim();
                if !npub.is_empty() {
                    out.push((npub.to_string(), email.to_string()));
                }
            }
            None => {
                let npub = trimmed.trim();
                if !npub.is_empty() {
                    out.push((npub.to_string(), String::new()));
                }
            }
        }
    }
    Ok(out)
}

fn bump_version(tx: &mut Transaction<'_>) -> io::Result<()> {
    tx.execute(
        &format!("UPDATE {AUTH_META_TABLE} SET v = v + 1 WHERE k = 'version'"),
        &[],
    )
    .map_err(pg_err)?;
    Ok(())
}

impl PostgresMetadata {
    /// Connect, apply schema `splora`, and return a live store.
    pub fn connect(connection_url: impl Into<String>) -> io::Result<Self> {
        let connection_url = connection_url.into();
        if connection_url.to_ascii_lowercase().contains("password=") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "postgres conninfo must not contain password=",
            ));
        }
        let mut client = Client::connect(&connection_url, NoTls).map_err(pg_err)?;
        client
            .batch_execute("SET synchronous_commit = on;")
            .map_err(pg_err)?;
        client.batch_execute(SCHEMA_SQL).map_err(pg_err)?;
        Ok(Self {
            connection_url,
            client: Mutex::new(client),
        })
    }

    /// libpq conninfo used at connect (no password).
    pub fn connection_url(&self) -> &str {
        &self.connection_url
    }

    pub fn create_schema_sql(&self) -> &'static str {
        "CREATE SCHEMA IF NOT EXISTS splora"
    }

    pub fn create_allowed_npubs_sql(&self) -> String {
        format!("CREATE TABLE IF NOT EXISTS {ALLOWED_NPUBS_TABLE} (npub TEXT PRIMARY KEY)")
    }

    pub fn create_import_queue_sql(&self) -> String {
        format!(
            "CREATE TABLE IF NOT EXISTS {IMPORT_QUEUE_TABLE} (id BIGSERIAL PRIMARY KEY, npub TEXT NOT NULL UNIQUE, email TEXT NOT NULL DEFAULT '')"
        )
    }

    pub fn is_authorized_sql(&self) -> String {
        format!("SELECT EXISTS (SELECT 1 FROM {ALLOWED_NPUBS_TABLE} WHERE npub = $1)")
    }

    pub fn approve_sql(&self) -> String {
        format!(
            "INSERT INTO {ALLOWED_NPUBS_TABLE} (npub) SELECT npub FROM {IMPORT_QUEUE_TABLE} WHERE id = $1 ON CONFLICT (npub) DO NOTHING; DELETE FROM {IMPORT_QUEUE_TABLE} WHERE id = $1"
        )
    }

    pub fn enqueue_sql(&self) -> String {
        format!("INSERT INTO {IMPORT_QUEUE_TABLE} (npub, email) VALUES ($1, $2) RETURNING id")
    }

    pub fn queue_len_sql(&self) -> String {
        format!("SELECT COUNT(*) FROM {IMPORT_QUEUE_TABLE}")
    }

    pub fn allowlist_snapshot_sql(&self) -> String {
        format!("SELECT npub FROM {ALLOWED_NPUBS_TABLE} ORDER BY npub")
    }

    pub fn auth_version_sql(&self) -> String {
        format!("SELECT v FROM {AUTH_META_TABLE} WHERE k = 'version'")
    }

    fn with_client<T>(&self, f: impl FnOnce(&mut Client) -> io::Result<T>) -> io::Result<T> {
        let mut client = self.client.lock().map_err(|_| lock_err())?;
        f(&mut client)
    }

    /// Enqueue or update email for `npub`. Returns the queue id.
    pub fn enqueue_email(&self, npub: &str, email: &str) -> io::Result<u64> {
        if email.contains(',') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "email must not contain a comma",
            ));
        }
        self.with_client(|client| {
            let row = client
                .query_one(
                    &format!(
                        "INSERT INTO {IMPORT_QUEUE_TABLE} (npub, email) VALUES ($1, $2) \
                         ON CONFLICT (npub) DO UPDATE SET email = EXCLUDED.email \
                         RETURNING id"
                    ),
                    &[&npub, &email],
                )
                .map_err(pg_err)?;
            let id: i64 = row.get(0);
            u64::try_from(id).map_err(|e| io::Error::other(e.to_string()))
        })
    }

    /// Pending queue rows as `(id, npub, email)`.
    pub fn queue_rows(&self) -> io::Result<Vec<(u64, String, String)>> {
        self.with_client(|client| {
            let rows = client
                .query(
                    &format!("SELECT id, npub, email FROM {IMPORT_QUEUE_TABLE} ORDER BY id"),
                    &[],
                )
                .map_err(pg_err)?;
            let mut out = Vec::with_capacity(rows.len());
            for row in rows {
                let id: i64 = row.get(0);
                let id = u64::try_from(id).map_err(|e| io::Error::other(e.to_string()))?;
                let npub: String = row.get(1);
                let email: String = row.get(2);
                out.push((id, npub, email));
            }
            Ok(out)
        })
    }

    /// Insert allowlist and delete the queue row for `npub` in one transaction.
    /// Allowlist upsert happens even when the npub was not queued.
    pub fn approve_npub(&self, npub: &str) -> io::Result<()> {
        self.with_client(|client| {
            let mut tx = client.transaction().map_err(pg_err)?;
            tx.execute(
                &format!(
                    "INSERT INTO {ALLOWED_NPUBS_TABLE} (npub) VALUES ($1) ON CONFLICT (npub) DO NOTHING"
                ),
                &[&npub],
            )
            .map_err(pg_err)?;
            tx.execute(
                &format!("DELETE FROM {IMPORT_QUEUE_TABLE} WHERE npub = $1"),
                &[&npub],
            )
            .map_err(pg_err)?;
            bump_version(&mut tx)?;
            tx.commit().map_err(pg_err)
        })
    }

    /// Delete the pending queue row. Do not write the allowlist.
    pub fn reject_npub(&self, npub: &str) -> io::Result<()> {
        self.with_client(|client| {
            let n = client
                .execute(
                    &format!("DELETE FROM {IMPORT_QUEUE_TABLE} WHERE npub = $1"),
                    &[&npub],
                )
                .map_err(pg_err)?;
            if n == 0 {
                return Err(io::Error::new(io::ErrorKind::NotFound, "npub not in queue"));
            }
            Ok(())
        })
    }

    /// Delete npub from the allowlist.
    pub fn remove_allowlist_npub(&self, npub: &str) -> io::Result<()> {
        self.with_client(|client| {
            let mut tx = client.transaction().map_err(pg_err)?;
            tx.execute(
                &format!("DELETE FROM {ALLOWED_NPUBS_TABLE} WHERE npub = $1"),
                &[&npub],
            )
            .map_err(pg_err)?;
            bump_version(&mut tx)?;
            tx.commit().map_err(pg_err)
        })
    }
}

impl MetadataStore for PostgresMetadata {
    fn migrate_from_files(&self, allow_npubs_path: &Path, queue_path: &Path) -> io::Result<()> {
        let allow = parse_allow_lines(allow_npubs_path)?;
        let queue = parse_queue_lines(queue_path)?;
        self.with_client(|client| {
            let mut tx = client.transaction().map_err(pg_err)?;
            for npub in &allow {
                tx.execute(
                    &format!(
                        "INSERT INTO {ALLOWED_NPUBS_TABLE} (npub) VALUES ($1) ON CONFLICT (npub) DO NOTHING"
                    ),
                    &[npub],
                )
                .map_err(pg_err)?;
            }
            for (npub, email) in &queue {
                tx.execute(
                    &format!(
                        "INSERT INTO {IMPORT_QUEUE_TABLE} (npub, email) VALUES ($1, $2) \
                         ON CONFLICT (npub) DO UPDATE SET email = EXCLUDED.email"
                    ),
                    &[npub, email],
                )
                .map_err(pg_err)?;
            }
            if !allow.is_empty() {
                bump_version(&mut tx)?;
            }
            tx.commit().map_err(pg_err)
        })
    }

    fn is_authorized(&self, npub: &str) -> io::Result<bool> {
        self.with_client(|client| {
            let any: bool = client
                .query_one(
                    &format!("SELECT EXISTS (SELECT 1 FROM {ALLOWED_NPUBS_TABLE} LIMIT 1)"),
                    &[],
                )
                .map_err(pg_err)?
                .get(0);
            if !any {
                return Ok(false);
            }
            let hit: bool = client
                .query_one(
                    &format!("SELECT EXISTS (SELECT 1 FROM {ALLOWED_NPUBS_TABLE} WHERE npub = $1)"),
                    &[&npub],
                )
                .map_err(pg_err)?
                .get(0);
            Ok(hit)
        })
    }

    fn approve(&self, queue_id: u64) -> io::Result<()> {
        let id = i64::try_from(queue_id).map_err(|e| io::Error::other(e.to_string()))?;
        self.with_client(|client| {
            let mut tx = client.transaction().map_err(pg_err)?;
            let n = tx
                .execute(
                    &format!(
                        "INSERT INTO {ALLOWED_NPUBS_TABLE} (npub) \
                         SELECT npub FROM {IMPORT_QUEUE_TABLE} WHERE id = $1 \
                         ON CONFLICT (npub) DO NOTHING"
                    ),
                    &[&id],
                )
                .map_err(pg_err)?;
            let deleted = tx
                .execute(
                    &format!("DELETE FROM {IMPORT_QUEUE_TABLE} WHERE id = $1"),
                    &[&id],
                )
                .map_err(pg_err)?;
            if n == 0 && deleted == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    "queue id not found",
                ));
            }
            bump_version(&mut tx)?;
            tx.commit().map_err(pg_err)
        })
    }

    fn enqueue(&self, npub: &str) -> io::Result<u64> {
        self.enqueue_email(npub, "")
    }

    fn queue_len(&self) -> io::Result<usize> {
        self.with_client(|client| {
            let count: i64 = client
                .query_one(&format!("SELECT COUNT(*) FROM {IMPORT_QUEUE_TABLE}"), &[])
                .map_err(pg_err)?
                .get(0);
            usize::try_from(count).map_err(|e| io::Error::other(e.to_string()))
        })
    }

    fn allowlist_snapshot(&self) -> io::Result<Vec<String>> {
        self.with_client(|client| {
            let rows = client
                .query(
                    &format!("SELECT npub FROM {ALLOWED_NPUBS_TABLE} ORDER BY npub"),
                    &[],
                )
                .map_err(pg_err)?;
            Ok(rows.into_iter().map(|row| row.get(0)).collect())
        })
    }

    fn auth_version(&self) -> io::Result<u64> {
        self.with_client(|client| {
            let v: i64 = client
                .query_one(
                    &format!("SELECT v FROM {AUTH_META_TABLE} WHERE k = 'version'"),
                    &[],
                )
                .map_err(pg_err)?
                .get(0);
            u64::try_from(v).map_err(|e| io::Error::other(e.to_string()))
        })
    }

    fn queue_contains(&self, npub: &str) -> io::Result<bool> {
        self.with_client(|client| {
            let hit: bool = client
                .query_one(
                    &format!("SELECT EXISTS (SELECT 1 FROM {IMPORT_QUEUE_TABLE} WHERE npub = $1)"),
                    &[&npub],
                )
                .map_err(pg_err)?
                .get(0);
            Ok(hit)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::MetadataStore;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn stamp() -> String {
        format!(
            "{}{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        )
    }

    #[test]
    fn postgres_conninfo_refuses_password() {
        let err = PostgresMetadata::connect("host=/tmp user=u dbname=d password=secret")
            .expect_err("password refused");
        assert!(err.to_string().contains("password="));
    }

    #[test]
    fn live_postgres_metadata_migrate_enqueue_approve() {
        let Ok(url) = std::env::var("SPLORA_PG_TEST_URL") else {
            eprintln!("SKIP_LIVE_POSTGRES");
            return;
        };
        assert!(
            !url.to_ascii_lowercase().contains("password="),
            "test conninfo must not contain password="
        );
        let store = PostgresMetadata::connect(&url).expect("connect live postgres");
        let tag = stamp();
        let npub_a = format!("npub1a{tag}");
        let npub_b = format!("npub1b{tag}");
        let npub_c = format!("npub1c{tag}");
        let mut allow = std::env::temp_dir();
        allow.push(format!("splora-pg-allow-{tag}"));
        let mut queue = std::env::temp_dir();
        queue.push(format!("splora-pg-queue-{tag}"));
        {
            let mut f = std::fs::File::create(&allow).expect("create allow");
            writeln!(f, "{npub_a}").expect("write a");
            writeln!(f, "{npub_b}").expect("write b");
        }
        {
            let mut f = std::fs::File::create(&queue).expect("create queue");
            writeln!(f, "{npub_c},ops@example.com").expect("write c");
        }
        store
            .migrate_from_files(&allow, &queue)
            .expect("migrate files into postgres");
        assert!(store.is_authorized(&npub_a).expect("auth a"));
        assert!(store.is_authorized(&npub_b).expect("auth b"));
        assert!(!store.is_authorized(&npub_c).expect("c still queued"));
        assert!(store.queue_contains(&npub_c).expect("queued c"));
        store.approve_npub(&npub_c).expect("approve c");
        assert!(store.is_authorized(&npub_c).expect("c authorized"));
        assert!(!store.queue_contains(&npub_c).expect("c left queue"));
        let id = store
            .enqueue_email(&format!("npub1d{tag}"), "more@example.com")
            .expect("enqueue d");
        assert!(id > 0);
        store.approve(id).expect("approve d by id");
        assert!(
            store
                .is_authorized(&format!("npub1d{tag}"))
                .expect("d authorized")
        );
        let v = store.auth_version().expect("version");
        assert!(v > 0);
        let _ = std::fs::remove_file(&allow);
        let _ = std::fs::remove_file(&queue);
        eprintln!("LIVE_POSTGRES_OK schema=splora");
    }
}
