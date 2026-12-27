//! Independent host indexers and public ingress that never publishes chain RPC.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// One host indexer bound to its own chain daemon RPC.
#[derive(Clone, Debug)]
pub struct HostIndexer {
    pub name: String,
    pub daemon_rpc_addr: String,
    pub running: Arc<AtomicBool>,
}

impl HostIndexer {
    pub fn new(name: impl Into<String>, daemon_rpc_addr: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            daemon_rpc_addr: daemon_rpc_addr.into(),
            running: Arc::new(AtomicBool::new(true)),
        }
    }

    pub fn stop_chain_source(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

/// Addresses that may appear on onion or public ingress.
#[derive(Clone, Debug, Default)]
pub struct PublishedIngress {
    pub targets: Vec<String>,
}

impl PublishedIngress {
    pub fn publishes_chain_rpc(&self) -> bool {
        self.targets.iter().any(|t| {
            t.contains(":8332")
                || t.contains(":18332")
                || t.contains(":18443")
                || t.contains(":7041")
                || t.contains("cookie")
                || t.contains("queue.sock")
                || t.contains("/var/lib/bitcoind")
                || t.contains("/var/lib/elementsd")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn splora_hosts_independent() {
        let host1 = HostIndexer::new("btc-test", "127.0.0.1:18332");
        let host2 = HostIndexer::new("liquid-test", "127.0.0.1:7041");
        assert_ne!(host1.daemon_rpc_addr, host2.daemon_rpc_addr);
        assert!(host1.is_running());
        assert!(host2.is_running());
        host1.stop_chain_source();
        assert!(!host1.is_running());
        assert!(host2.is_running());
    }

    #[test]
    fn splora_rpc_never_published() {
        let public = PublishedIngress {
            targets: vec![
                "http://127.0.0.1:3000/blocks".into(),
                "http://127.0.0.1:3000/address".into(),
            ],
        };
        assert!(!public.publishes_chain_rpc());

        let mut forbidden: HashSet<&str> = HashSet::new();
        forbidden.insert("127.0.0.1:18332");
        forbidden.insert("/var/lib/bitcoind/.cookie");
        forbidden.insert("queue.sock");

        let leak_rpc = PublishedIngress {
            targets: vec!["http://127.0.0.1:18332".into()],
        };
        assert!(leak_rpc.publishes_chain_rpc());

        let leak_cookie = PublishedIngress {
            targets: vec!["/var/lib/bitcoind/.cookie".into()],
        };
        assert!(leak_cookie.publishes_chain_rpc());

        let leak_queue = PublishedIngress {
            targets: vec!["/run/splora/queue.sock".into()],
        };
        assert!(leak_queue.publishes_chain_rpc());

        for t in &public.targets {
            for f in &forbidden {
                assert!(!t.contains(f), "public target leaked {f}");
            }
        }
    }
}
