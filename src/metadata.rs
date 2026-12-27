//! Living allowlist and import queue when `metadataBackend` is postgresql.
//!
//! File CSV paths are migration inputs only. Approve is the only path from a
//! queue row onto the allowlist, in one transaction.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, BufRead, BufReader};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// PostgreSQL table for authorized npubs.
pub const ALLOWED_NPUBS_TABLE: &str = "splora.allowed_npubs";
/// PostgreSQL table for the import queue.
pub const IMPORT_QUEUE_TABLE: &str = "splora.import_queue";

const FRESHNESS: Duration = Duration::from_secs(5);

/// One queued import row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QueueRow {
    pub id: u64,
    pub npub: String,
}

/// Snapshot applied atomically so a crash between allowlist insert and queue
/// resolve is not representable in MemoryMetadata.
#[derive(Clone, Debug, Default)]
struct StoreSnapshot {
    allowlist: HashSet<String>,
    queue: HashMap<u64, QueueRow>,
    next_queue_id: u64,
    auth_version: u64,
}

/// Living metadata store. File CSV is migration input only.
pub trait MetadataStore {
    fn migrate_from_files(&self, allow_npubs_path: &Path, queue_path: &Path) -> io::Result<()>;
    fn is_authorized(&self, npub: &str) -> io::Result<bool>;
    /// Insert allowlist and resolve the queue row in one transaction.
    fn approve(&self, queue_id: u64) -> io::Result<()>;
    fn enqueue(&self, npub: &str) -> io::Result<u64>;
    fn queue_len(&self) -> io::Result<usize>;
    fn allowlist_snapshot(&self) -> io::Result<Vec<String>>;
    fn auth_version(&self) -> io::Result<u64>;
    fn queue_contains(&self, npub: &str) -> io::Result<bool>;
}

/// In-memory store used by tests so dest cargo does not need libpq.
pub struct MemoryMetadata {
    inner: Mutex<StoreSnapshot>,
    fetched_at: Mutex<Instant>,
    /// When true, `approve` clones a snapshot, mutates it, then drops it.
    fail_next_commit: Mutex<bool>,
}

impl Default for MemoryMetadata {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryMetadata {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(StoreSnapshot::default()),
            fetched_at: Mutex::new(Instant::now()),
            fail_next_commit: Mutex::new(false),
        }
    }

    pub fn fail_next_commit(&self) {
        *self.fail_next_commit.lock().expect("fail_next_commit lock") = true;
    }

    fn freshness_ok(&self) -> io::Result<()> {
        let fetched = *self
            .fetched_at
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "fetched_at lock poisoned"))?;
        if fetched.elapsed() > FRESHNESS {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "metadata snapshot stale (>5s)",
            ));
        }
        Ok(())
    }

    fn commit(&self, next: StoreSnapshot) -> io::Result<()> {
        let mut fail = self
            .fail_next_commit
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "fail_next_commit lock poisoned"))?;
        if *fail {
            *fail = false;
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "injected commit failure",
            ));
        }
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "store lock poisoned"))?;
        *inner = next;
        *self
            .fetched_at
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "fetched_at lock poisoned"))? =
            Instant::now();
        Ok(())
    }
}

impl MetadataStore for MemoryMetadata {
    fn migrate_from_files(&self, allow_npubs_path: &Path, queue_path: &Path) -> io::Result<()> {
        let mut next = self
            .inner
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "store lock poisoned"))?
            .clone();
        for npub in parse_npub_lines(allow_npubs_path)? {
            next.allowlist.insert(npub);
        }
        if queue_path.exists() {
            for npub in parse_npub_lines(queue_path)? {
                let id = next.next_queue_id;
                next.next_queue_id += 1;
                next.queue.insert(id, QueueRow { id, npub });
            }
        }
        next.auth_version = next.auth_version.saturating_add(1);
        self.commit(next)
    }

    fn is_authorized(&self, npub: &str) -> io::Result<bool> {
        self.freshness_ok()?;
        let inner = self
            .inner
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "store lock poisoned"))?;
        if inner.allowlist.is_empty() {
            return Ok(false);
        }
        Ok(inner.allowlist.contains(npub))
    }

    fn approve(&self, queue_id: u64) -> io::Result<()> {
        self.freshness_ok()?;
        let mut next = self
            .inner
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "store lock poisoned"))?
            .clone();
        let row = next
            .queue
            .remove(&queue_id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "queue row not found"))?;
        next.allowlist.insert(row.npub);
        next.auth_version = next.auth_version.saturating_add(1);
        self.commit(next)
    }

    fn enqueue(&self, npub: &str) -> io::Result<u64> {
        self.freshness_ok()?;
        let mut next = self
            .inner
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "store lock poisoned"))?
            .clone();
        let id = next.next_queue_id;
        next.next_queue_id += 1;
        next.queue.insert(
            id,
            QueueRow {
                id,
                npub: npub.to_string(),
            },
        );
        self.commit(next)?;
        Ok(id)
    }

    fn queue_len(&self) -> io::Result<usize> {
        self.freshness_ok()?;
        let inner = self
            .inner
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "store lock poisoned"))?;
        Ok(inner.queue.len())
    }

    fn allowlist_snapshot(&self) -> io::Result<Vec<String>> {
        self.freshness_ok()?;
        let inner = self
            .inner
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "store lock poisoned"))?;
        let mut v: Vec<String> = inner.allowlist.iter().cloned().collect();
        v.sort();
        Ok(v)
    }

    fn auth_version(&self) -> io::Result<u64> {
        self.freshness_ok()?;
        let inner = self
            .inner
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "store lock poisoned"))?;
        Ok(inner.auth_version)
    }

    fn queue_contains(&self, npub: &str) -> io::Result<bool> {
        self.freshness_ok()?;
        let inner = self
            .inner
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "store lock poisoned"))?;
        Ok(inner.queue.values().any(|r| r.npub == npub))
    }
}

/// Holds the connection URL and the SQL. Tests use MemoryMetadata so dest
/// cargo does not need libpq.
pub struct PostgresMetadata {
    pub connection_url: String,
    pub allowed_npubs_sql: String,
    pub import_queue_sql: String,
}

impl PostgresMetadata {
    pub fn new(connection_url: impl Into<String>) -> Self {
        Self {
            connection_url: connection_url.into(),
            allowed_npubs_sql: format!(
                "CREATE TABLE IF NOT EXISTS {ALLOWED_NPUBS_TABLE} (npub TEXT PRIMARY KEY)"
            ),
            import_queue_sql: format!(
                "CREATE TABLE IF NOT EXISTS {IMPORT_QUEUE_TABLE} (id BIGSERIAL PRIMARY KEY, npub TEXT NOT NULL)"
            ),
        }
    }

    pub fn migrate_sql(&self) -> String {
        format!("{}; {};", self.allowed_npubs_sql, self.import_queue_sql)
    }

    pub fn is_authorized_sql(&self) -> String {
        format!(
            "SELECT EXISTS (SELECT 1 FROM {ALLOWED_NPUBS_TABLE} WHERE npub = $1) \
             AND EXISTS (SELECT 1 FROM {ALLOWED_NPUBS_TABLE} LIMIT 1)"
        )
    }

    /// Insert allowlist and resolve the queue row in one transaction.
    pub fn approve_sql(&self, queue_id: u64) -> String {
        format!(
            "BEGIN; \
             INSERT INTO {ALLOWED_NPUBS_TABLE} (npub) \
             SELECT npub FROM {IMPORT_QUEUE_TABLE} WHERE id = {queue_id}; \
             DELETE FROM {IMPORT_QUEUE_TABLE} WHERE id = {queue_id}; \
             COMMIT;"
        )
    }

    pub fn enqueue_sql(&self) -> String {
        format!("INSERT INTO {IMPORT_QUEUE_TABLE} (npub) VALUES ($1) RETURNING id")
    }

    pub fn queue_len_sql(&self) -> String {
        format!("SELECT COUNT(*) FROM {IMPORT_QUEUE_TABLE}")
    }

    pub fn allowlist_snapshot_sql(&self) -> String {
        format!("SELECT npub FROM {ALLOWED_NPUBS_TABLE} ORDER BY npub")
    }

    pub fn auth_version_sql(&self) -> String {
        format!("SELECT COALESCE(MAX(xmin::text::bigint), 0) FROM {ALLOWED_NPUBS_TABLE}")
    }
}

fn parse_npub_lines(path: &Path) -> io::Result<Vec<String>> {
    let file = fs::File::open(path)?;
    let reader = BufReader::new(file);
    let mut out = Vec::new();
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::PathBuf;

    fn temp_path(name: &str) -> PathBuf {
        let mut p = std::env::temp_dir();
        p.push(format!(
            "splora-meta-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos(),
            name
        ));
        p
    }

    #[test]
    fn splora_allowlist_pg_migration() {
        let allow = temp_path("allow-npubs");
        {
            let mut f = fs::File::create(&allow).expect("create allow");
            writeln!(f, "npub1aaa").expect("write");
            writeln!(f, "npub1bbb").expect("write");
        }
        let queue = temp_path("import-queue");
        let store = MemoryMetadata::new();
        store.migrate_from_files(&allow, &queue).expect("migrate");
        assert!(store.is_authorized("npub1aaa").expect("auth a"));
        assert!(store.is_authorized("npub1bbb").expect("auth b"));
        assert!(!store.is_authorized("npub1unknown").expect("unknown"));
        let empty = MemoryMetadata::new();
        assert!(!empty.is_authorized("npub1aaa").expect("empty denies"));
        let _ = fs::remove_file(&allow);
        let _ = fs::remove_file(&queue);
    }

    #[test]
    fn splora_queue_approval_atomic() {
        let store = MemoryMetadata::new();
        let id = store.enqueue("npub1ccc").expect("enqueue");
        assert!(store.queue_contains("npub1ccc").expect("queued"));
        assert!(!store.is_authorized("npub1ccc").expect("not yet"));
        store.approve(id).expect("approve");
        assert!(store.is_authorized("npub1ccc").expect("authorized"));
        assert!(!store.queue_contains("npub1ccc").expect("resolved"));
        assert_eq!(store.queue_len().expect("len"), 0);

        let failing = MemoryMetadata::new();
        let fail_id = failing.enqueue("npub1ddd").expect("enqueue fail path");
        failing.fail_next_commit();
        assert!(failing.approve(fail_id).is_err());
        assert!(!failing.is_authorized("npub1ddd").expect("unchanged allow"));
        assert!(failing.queue_contains("npub1ddd").expect("unchanged queue"));
    }
}
