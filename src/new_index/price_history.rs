//! Bitcoin price history in RocksDB. Not PostgreSQL.
//!
//! Wired via `pub mod price_history;` in `src/new_index/mod.rs`.
//! `Store::open` opens sibling dir `path.join("prices")` (indexer [`IndexDb`]).
//! REST `prices::handle` reads that store through [`PriceKv`].
//! Do not add a prices table to the postgres schema module.

use std::path::Path;

use rocksdb::{Direction, IteratorMode, Options};

use super::db::DB as IndexDb;

/// Key prefix so price rows sort together and do not collide with chain keys
/// if they share a DB. Big-endian time follows the prefix.
pub const KEY_PREFIX: &[u8] = b"price/";

/// Prefix-scan rows: `(key, value)` byte pairs.
pub type PriceRows = Vec<(Vec<u8>, Vec<u8>)>;

/// Byte store used by price history. Indexer [`IndexDb`] and a dedicated
/// `rocksdb::DB` both implement this.
pub trait PriceKv {
    fn put_kv(&self, key: &[u8], value: &[u8]) -> Result<(), String>;
    fn get_kv(&self, key: &[u8]) -> Result<Option<Vec<u8>>, String>;
    fn scan_prefix(&self, prefix: &[u8]) -> Result<PriceRows, String>;
}

impl PriceKv for IndexDb {
    fn put_kv(&self, key: &[u8], value: &[u8]) -> Result<(), String> {
        self.put(key, value);
        Ok(())
    }

    fn get_kv(&self, key: &[u8]) -> Result<Option<Vec<u8>>, String> {
        Ok(self.get(key))
    }

    fn scan_prefix(&self, prefix: &[u8]) -> Result<PriceRows, String> {
        Ok(self
            .iter_scan(prefix)
            .map(|row| (row.key, row.value))
            .collect())
    }
}

impl PriceKv for rocksdb::DB {
    fn put_kv(&self, key: &[u8], value: &[u8]) -> Result<(), String> {
        self.put(key, value).map_err(|e| e.to_string())
    }

    fn get_kv(&self, key: &[u8]) -> Result<Option<Vec<u8>>, String> {
        self.get(key)
            .map(|v| v.map(|b| b.to_vec()))
            .map_err(|e| e.to_string())
    }

    fn scan_prefix(&self, prefix: &[u8]) -> Result<PriceRows, String> {
        let iter = self.iterator(IteratorMode::From(prefix, Direction::Forward));
        let mut out = Vec::new();
        for item in iter {
            let (key, value) = item.map_err(|e| e.to_string())?;
            if !key.starts_with(prefix) {
                break;
            }
            out.push((key.to_vec(), value.to_vec()));
        }
        Ok(out)
    }
}

/// Owned RocksDB directory for prices (`db_path/prices`).
pub struct RocksPriceHistory {
    db: rocksdb::DB,
}

impl RocksPriceHistory {
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut opts = Options::default();
        opts.create_if_missing(true);
        let db = rocksdb::DB::open(&opts, path).map_err(|e| e.to_string())?;
        Ok(Self { db })
    }

    pub fn as_kv(&self) -> &rocksdb::DB {
        &self.db
    }
}

pub fn encode_key(time: u64) -> Vec<u8> {
    let mut key = Vec::with_capacity(KEY_PREFIX.len() + 8);
    key.extend_from_slice(KEY_PREFIX);
    key.extend_from_slice(&time.to_be_bytes());
    key
}

pub fn decode_key(key: &[u8]) -> Option<u64> {
    if !key.starts_with(KEY_PREFIX) {
        return None;
    }
    let rest = &key[KEY_PREFIX.len()..];
    if rest.len() != 8 {
        return None;
    }
    let mut buf = [0u8; 8];
    buf.copy_from_slice(rest);
    Some(u64::from_be_bytes(buf))
}

pub fn put_price(db: &impl PriceKv, time: u64, json: &[u8]) -> Result<(), String> {
    db.put_kv(&encode_key(time), json)
}

pub fn get_price(db: &impl PriceKv, time: u64) -> Result<Option<Vec<u8>>, String> {
    db.get_kv(&encode_key(time))
}

pub fn latest_price(db: &impl PriceKv) -> Result<Option<(u64, Vec<u8>)>, String> {
    let mut best: Option<(u64, Vec<u8>)> = None;
    for (key, value) in db.scan_prefix(KEY_PREFIX)? {
        if let Some(time) = decode_key(&key)
            && best.as_ref().map(|(t, _)| time >= *t).unwrap_or(true)
        {
            best = Some((time, value));
        }
    }
    Ok(best)
}

pub fn nearest_at_or_before(
    db: &impl PriceKv,
    timestamp: u64,
) -> Result<Option<(u64, Vec<u8>)>, String> {
    let mut best: Option<(u64, Vec<u8>)> = None;
    for (key, value) in db.scan_prefix(KEY_PREFIX)? {
        if let Some(time) = decode_key(&key)
            && time <= timestamp
            && best.as_ref().map(|(t, _)| time >= *t).unwrap_or(true)
        {
            best = Some((time, value));
        }
    }
    Ok(best)
}

pub fn all_prices(db: &impl PriceKv) -> Result<Vec<(u64, Vec<u8>)>, String> {
    let mut rows = Vec::new();
    for (key, value) in db.scan_prefix(KEY_PREFIX)? {
        if let Some(time) = decode_key(&key) {
            rows.push((time, value));
        }
    }
    rows.sort_by_key(|row| std::cmp::Reverse(row.0));
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    struct Mem(Mutex<BTreeMap<Vec<u8>, Vec<u8>>>);

    impl PriceKv for Mem {
        fn put_kv(&self, key: &[u8], value: &[u8]) -> Result<(), String> {
            self.0.lock().unwrap().insert(key.to_vec(), value.to_vec());
            Ok(())
        }

        fn get_kv(&self, key: &[u8]) -> Result<Option<Vec<u8>>, String> {
            Ok(self.0.lock().unwrap().get(key).cloned())
        }

        fn scan_prefix(&self, prefix: &[u8]) -> Result<PriceRows, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|(k, _)| k.starts_with(prefix))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect())
        }
    }

    #[test]
    fn encode_decode_roundtrip() {
        let key = encode_key(1_500_000_000);
        assert!(key.starts_with(KEY_PREFIX));
        assert_eq!(decode_key(&key), Some(1_500_000_000));
    }

    #[test]
    fn nearest_at_or_before_picks_floor() {
        let mem = Mem(Mutex::new(BTreeMap::new()));
        put_price(&mem, 100, b"{\"USD\":1}").unwrap();
        put_price(&mem, 200, b"{\"USD\":2}").unwrap();
        let (time, json) = nearest_at_or_before(&mem, 150).unwrap().expect("floor");
        assert_eq!(time, 100);
        assert_eq!(json, b"{\"USD\":1}");
        let (time, _) = nearest_at_or_before(&mem, 200).unwrap().expect("exact");
        assert_eq!(time, 200);
        assert!(nearest_at_or_before(&mem, 50).unwrap().is_none());
    }

    #[test]
    fn latest_and_all_newest_first() {
        let mem = Mem(Mutex::new(BTreeMap::new()));
        put_price(&mem, 1, b"a").unwrap();
        put_price(&mem, 3, b"c").unwrap();
        put_price(&mem, 2, b"b").unwrap();
        let (time, json) = latest_price(&mem).unwrap().expect("latest");
        assert_eq!(time, 3);
        assert_eq!(json, b"c");
        let times: Vec<u64> = all_prices(&mem)
            .unwrap()
            .into_iter()
            .map(|(t, _)| t)
            .collect();
        assert_eq!(times, vec![3, 2, 1]);
    }

    #[test]
    fn rocksdb_put_get_roundtrip() {
        let dir = tempfile::tempdir().expect("tempdir");
        let hist = RocksPriceHistory::open(dir.path()).expect("open");
        put_price(hist.as_kv(), 1_499_904_000, br#"{"USD":2254.9,"EUR":1964}"#).expect("put");
        let got = get_price(hist.as_kv(), 1_499_904_000)
            .unwrap()
            .expect("get");
        assert!(got.windows(6).any(|w| w == b"2254.9"));
        let (time, _) = nearest_at_or_before(hist.as_kv(), 1_500_000_000)
            .unwrap()
            .expect("nearest");
        assert_eq!(time, 1_499_904_000);
    }

    #[test]
    fn source_does_not_use_postgres() {
        let src = include_str!("price_history.rs");
        let product = src
            .split_once("#[cfg(test)]")
            .map(|(head, _)| head)
            .unwrap_or(src);
        let needles = [
            format!("{}_{}", "postgres", "metadata"),
            format!("{} {}", "CREATE", "TABLE"),
            format!("{}.{}", "splora", "prices"),
        ];
        for needle in needles {
            assert!(!product.contains(&needle), "{needle}");
        }
    }
}
