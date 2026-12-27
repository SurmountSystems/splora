//! Tip checkpoint in Carbonado namespace `splora`.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Carbonado namespace used for Splora blobs.
pub const SPLORA_NAMESPACE: &str = "splora";
pub const CHECKPOINT_KEY: &str = "checkpoint";
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Checkpoint {
    pub network: String,
    pub tip_height: u64,
    pub tip_hash: String,
    pub schema_version: u32,
}

impl Checkpoint {
    pub fn encode(&self) -> String {
        format!(
            "{}\n{}\n{}\n{}\n",
            self.network, self.tip_height, self.tip_hash, self.schema_version
        )
    }

    pub fn decode(bytes: &[u8]) -> io::Result<Self> {
        let text = std::str::from_utf8(bytes)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let mut lines = text.lines();
        let network = lines
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing network"))?
            .to_string();
        let tip_height: u64 = lines
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing height"))?
            .parse()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let tip_hash = lines
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing hash"))?
            .to_string();
        let schema_version: u32 = lines
            .next()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing schema"))?
            .parse()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if network.is_empty() || tip_hash.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "empty checkpoint field",
            ));
        }
        Ok(Self {
            network,
            tip_height,
            tip_hash,
            schema_version,
        })
    }
}

/// Blobs keyed by namespace. Default impl is directory-backed.
pub trait CarbonadoNamespace {
    fn put(&self, namespace: &str, key: &str, value: &[u8]) -> io::Result<()>;
    fn get(&self, namespace: &str, key: &str) -> io::Result<Option<Vec<u8>>>;
}

/// Directory-backed Carbonado namespace store.
pub struct DirCarbonado {
    root: PathBuf,
}

impl DirCarbonado {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn blob_path(&self, namespace: &str, key: &str) -> PathBuf {
        self.root.join(namespace).join(key)
    }
}

impl CarbonadoNamespace for DirCarbonado {
    fn put(&self, namespace: &str, key: &str, value: &[u8]) -> io::Result<()> {
        let dir = self.root.join(namespace);
        fs::create_dir_all(&dir)?;
        let path = dir.join(key);
        let tmp = dir.join(format!(".{key}.tmp"));
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(value)?;
            f.sync_all()?;
        }
        fs::rename(tmp, path)
    }

    fn get(&self, namespace: &str, key: &str) -> io::Result<Option<Vec<u8>>> {
        let path = self.blob_path(namespace, key);
        match fs::read(path) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
}

/// In-memory namespace used by restore tests.
pub struct MemoryCarbonado {
    inner: Mutex<HashMap<(String, String), Vec<u8>>>,
}

impl MemoryCarbonado {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }
}

impl Default for MemoryCarbonado {
    fn default() -> Self {
        Self::new()
    }
}

impl CarbonadoNamespace for MemoryCarbonado {
    fn put(&self, namespace: &str, key: &str, value: &[u8]) -> io::Result<()> {
        self.inner
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "carbonado lock poisoned"))?
            .insert((namespace.to_string(), key.to_string()), value.to_vec());
        Ok(())
    }

    fn get(&self, namespace: &str, key: &str) -> io::Result<Option<Vec<u8>>> {
        Ok(self
            .inner
            .lock()
            .map_err(|_| io::Error::new(io::ErrorKind::Other, "carbonado lock poisoned"))?
            .get(&(namespace.to_string(), key.to_string()))
            .cloned())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RestoreOutcome {
    pub checkpoint: Option<Checkpoint>,
    pub rebuild: bool,
}

/// Persist a checkpoint under namespace `splora`.
pub fn save_checkpoint<S: CarbonadoNamespace>(
    store: &S,
    checkpoint: &Checkpoint,
) -> io::Result<()> {
    store.put(
        SPLORA_NAMESPACE,
        CHECKPOINT_KEY,
        checkpoint.encode().as_bytes(),
    )
}

/// Restore verifies the recorded tip. Corrupt or incompatible schema sets rebuild.
pub fn restore_checkpoint<S: CarbonadoNamespace>(
    store: &S,
    expected_network: &str,
    recorded_tip_hash: Option<&str>,
) -> io::Result<RestoreOutcome> {
    let Some(bytes) = store.get(SPLORA_NAMESPACE, CHECKPOINT_KEY)? else {
        return Ok(RestoreOutcome {
            checkpoint: None,
            rebuild: true,
        });
    };
    let parsed = match Checkpoint::decode(&bytes) {
        Ok(c) => c,
        Err(_) => {
            return Ok(RestoreOutcome {
                checkpoint: None,
                rebuild: true,
            });
        }
    };
    if parsed.schema_version != SCHEMA_VERSION || parsed.network != expected_network {
        return Ok(RestoreOutcome {
            checkpoint: Some(parsed),
            rebuild: true,
        });
    }
    if let Some(tip) = recorded_tip_hash {
        if parsed.tip_hash != tip {
            return Ok(RestoreOutcome {
                checkpoint: Some(parsed),
                rebuild: true,
            });
        }
    }
    Ok(RestoreOutcome {
        checkpoint: Some(parsed),
        rebuild: false,
    })
}

/// Small hook for `new_index::db` callers that already have a data dir.
pub fn dir_store(data_dir: &Path) -> DirCarbonado {
    DirCarbonado::new(data_dir.join("carbonado"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splora_checkpoint_restore() {
        let store = MemoryCarbonado::new();
        let cp = Checkpoint {
            network: "bitcoin-test".into(),
            tip_height: 42,
            tip_hash: "deadbeef".into(),
            schema_version: SCHEMA_VERSION,
        };
        save_checkpoint(&store, &cp).expect("save");
        let ok = restore_checkpoint(&store, "bitcoin-test", Some("deadbeef")).expect("restore");
        assert!(!ok.rebuild);
        assert_eq!(ok.checkpoint.as_ref().map(|c| c.tip_height), Some(42));

        store
            .put(SPLORA_NAMESPACE, CHECKPOINT_KEY, b"not-a-checkpoint")
            .expect("corrupt");
        let corrupt =
            restore_checkpoint(&store, "bitcoin-test", Some("deadbeef")).expect("corrupt");
        assert!(corrupt.rebuild);

        save_checkpoint(&store, &cp).expect("save again");
        let incompatible =
            restore_checkpoint(&store, "liquid-test", Some("deadbeef")).expect("net");
        assert!(incompatible.rebuild);

        save_checkpoint(&store, &cp).expect("save tip");
        let mismatch = restore_checkpoint(&store, "bitcoin-test", Some("cafebabe")).expect("hash");
        assert!(mismatch.rebuild);
    }
}
