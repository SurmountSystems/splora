use crate::stderr_log;
use clap::{Arg, ArgAction, Command};
use dirs::home_dir;
use std::fmt;
use std::fs;
use std::net::SocketAddr;
use std::net::ToSocketAddrs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use crate::chain::Network;
use crate::daemon::CookieGetter;
use crate::errors::*;

#[cfg(feature = "liquid")]
use bitcoin::Network as BNetwork;

pub(crate) const APP_NAME: &str = "mempool-electrs";
pub(crate) const ELECTRS_VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const GIT_HASH: Option<&str> = option_env!("GIT_HASH");
// This will be set only once in the Daemon::new() constructor at startup
pub(crate) static BITCOIND_SUBVER: OnceLock<String> = OnceLock::new();

lazy_static! {
    pub(crate) static ref VERSION_STRING: String = {
        if let Some(hash) = GIT_HASH {
            format!("{} {}-{}", APP_NAME, ELECTRS_VERSION, hash)
        } else {
            format!("{} {}", APP_NAME, ELECTRS_VERSION)
        }
    };
}

/// Frozen Testnet5 appliance ports. P2P is bitcoind `-port`. RPC is
/// `-rpcport` and indexer `--daemon-rpc-addr`. HTTP is `--http-addr`.
/// Electrum is `--electrum-rpc-addr`. Monitoring is `--monitoring-addr`.
/// bitcoind `-testnet5` / `-chain=testnet5` uses datadir subdir `testnet5`.
#[cfg(not(feature = "liquid"))]
pub const TESTNET5_P2P_PORT: u16 = 18353;
#[cfg(not(feature = "liquid"))]
pub const TESTNET5_RPC_PORT: u16 = 18352;
#[cfg(not(feature = "liquid"))]
pub const TESTNET5_HTTP_PORT: u16 = 3005;
#[cfg(not(feature = "liquid"))]
pub const TESTNET5_ELECTRUM_PORT: u16 = 40005;
#[cfg(not(feature = "liquid"))]
pub const TESTNET5_MONITORING_PORT: u16 = 55224;

/// Frozen XBT appliance ports. P2P 28333, RPC 28332 (Core-style RPC =
/// P2P-1). HTTP 3006 and Electrum 50006 stay. Clear of 8332-8335 and
/// every other net's P2P+1. XBT is mainnet-like: no extra Core nested
/// datadir subdir.
#[cfg(not(feature = "liquid"))]
pub const XBT_P2P_PORT: u16 = 28333;
#[cfg(not(feature = "liquid"))]
pub const XBT_RPC_PORT: u16 = 28332;
#[cfg(not(feature = "liquid"))]
pub const XBT_HTTP_PORT: u16 = 3006;
#[cfg(not(feature = "liquid"))]
pub const XBT_ELECTRUM_PORT: u16 = 50006;
#[cfg(not(feature = "liquid"))]
pub const XBT_MONITORING_PORT: u16 = 6224;

#[derive(Clone)]
pub struct Config {
    // See below for the documentation of each field:
    pub log: stderr_log::StdErrLog,
    pub network_type: Network,
    pub magic: Option<u32>,
    pub db_path: PathBuf,
    pub daemon_dir: PathBuf,
    pub blocks_dir: PathBuf,
    pub daemon_rpc_addr: SocketAddr,
    pub cookie: Option<String>,
    /// Path to a bitcoind cookie file (`--cookie-file`). When set, read this
    /// path instead of `daemon_dir/.cookie`. Never a cookie value.
    pub cookie_file: Option<PathBuf>,
    pub electrum_rpc_addr: SocketAddr,
    pub http_addr: SocketAddr,
    pub http_socket_file: Option<PathBuf>,
    pub rpc_socket_file: Option<PathBuf>,
    pub monitoring_addr: SocketAddr,
    pub jsonrpc_import: bool,
    pub light_mode: bool,
    pub main_loop_delay: u64,
    pub address_search: bool,
    pub index_unspendables: bool,
    /// Enable GET /block-template (daemon getblocktemplate / Elements getnewblockhex).
    pub enable_mining_rest: bool,
    /// Current-price JSON URL. Default off. No API key.
    pub prices_url: Option<String>,
    /// LND REST base URL (`GET {url}/v1/graph`). Default off.
    pub lnd_rest_url: Option<String>,
    pub lnd_macaroon_path: Option<PathBuf>,
    pub lnd_tls_cert_path: Option<PathBuf>,
    /// RocksDB LRU block cache size in MiB for each of txstore, history, and cache.
    pub db_block_cache_mb: usize,
    /// RocksDB background compaction and flush thread count (increase_parallelism).
    pub db_parallelism: usize,
    pub cors: Option<String>,
    pub precache_scripts: Option<String>,
    pub precache_threads: usize,
    pub utxos_limit: usize,
    pub electrum_txs_limit: usize,
    pub electrum_banner: String,
    pub mempool_backlog_stats_ttl: u64,
    pub mempool_recent_txs_size: usize,
    pub rest_default_block_limit: usize,
    pub rest_default_chain_txs_per_page: usize,
    pub rest_default_max_mempool_txs: usize,
    pub rest_default_max_address_summary_txs: usize,
    pub rest_max_mempool_page_size: usize,
    pub rest_max_mempool_txid_page_size: usize,
    pub electrum_max_line_size: usize,
    pub electrum_max_subscriptions: usize,
    pub electrum_max_clients: usize,
    pub electrum_idle_timeout: u64,
    pub electrum_haproxy_depth: usize,
    pub electrum_connections_per_client: usize,
    pub electrum_public_hosts: Option<crate::electrum::ServerHosts>,
    /// Path to the read-only npub allowlist file. Missing this and --postgres-url refuses start.
    pub allow_npubs_file: Option<PathBuf>,
    /// libpq conninfo for living metadata (schema splora). Must not contain password=.
    pub postgres_url: Option<String>,
    /// CSV migration input into splora.allowed_npubs. Not the living store.
    pub migrate_allow_npubs: Option<PathBuf>,
    /// CSV migration input into splora.import_queue. Not the living store.
    pub migrate_queue_file: Option<PathBuf>,
    /// When true, health routes may be served without NIP-98.
    pub public_health: bool,

    #[cfg(feature = "liquid")]
    pub parent_network: BNetwork,
    #[cfg(feature = "liquid")]
    pub asset_db_path: Option<PathBuf>,

    #[cfg(feature = "electrum-discovery")]
    pub electrum_announce: bool,
    #[cfg(feature = "electrum-discovery")]
    pub tor_proxy: Option<std::net::SocketAddr>,
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut s = f.debug_struct("Config");
        s.field("log", &self.log)
            .field("network_type", &self.network_type)
            .field("magic", &self.magic)
            .field("db_path", &self.db_path)
            .field("daemon_dir", &self.daemon_dir)
            .field("blocks_dir", &self.blocks_dir)
            .field("daemon_rpc_addr", &self.daemon_rpc_addr)
            .field("cookie", &self.cookie.as_ref().map(|_| "<redacted>"))
            .field("cookie_file", &self.cookie_file)
            .field("electrum_rpc_addr", &self.electrum_rpc_addr)
            .field("http_addr", &self.http_addr)
            .field("http_socket_file", &self.http_socket_file)
            .field("rpc_socket_file", &self.rpc_socket_file)
            .field("monitoring_addr", &self.monitoring_addr)
            .field("jsonrpc_import", &self.jsonrpc_import)
            .field("light_mode", &self.light_mode)
            .field("main_loop_delay", &self.main_loop_delay)
            .field("address_search", &self.address_search)
            .field("index_unspendables", &self.index_unspendables)
            .field("enable_mining_rest", &self.enable_mining_rest)
            .field("prices_url", &self.prices_url)
            .field("lnd_rest_url", &self.lnd_rest_url)
            .field("lnd_macaroon_path", &self.lnd_macaroon_path)
            .field("lnd_tls_cert_path", &self.lnd_tls_cert_path)
            .field("db_block_cache_mb", &self.db_block_cache_mb)
            .field("db_parallelism", &self.db_parallelism)
            .field("cors", &self.cors)
            .field("precache_scripts", &self.precache_scripts)
            .field("precache_threads", &self.precache_threads)
            .field("utxos_limit", &self.utxos_limit)
            .field("electrum_txs_limit", &self.electrum_txs_limit)
            .field("electrum_banner", &self.electrum_banner)
            .field("mempool_backlog_stats_ttl", &self.mempool_backlog_stats_ttl)
            .field("mempool_recent_txs_size", &self.mempool_recent_txs_size)
            .field("rest_default_block_limit", &self.rest_default_block_limit)
            .field(
                "rest_default_chain_txs_per_page",
                &self.rest_default_chain_txs_per_page,
            )
            .field(
                "rest_default_max_mempool_txs",
                &self.rest_default_max_mempool_txs,
            )
            .field(
                "rest_default_max_address_summary_txs",
                &self.rest_default_max_address_summary_txs,
            )
            .field(
                "rest_max_mempool_page_size",
                &self.rest_max_mempool_page_size,
            )
            .field(
                "rest_max_mempool_txid_page_size",
                &self.rest_max_mempool_txid_page_size,
            )
            .field("electrum_max_line_size", &self.electrum_max_line_size)
            .field(
                "electrum_max_subscriptions",
                &self.electrum_max_subscriptions,
            )
            .field("electrum_max_clients", &self.electrum_max_clients)
            .field("electrum_idle_timeout", &self.electrum_idle_timeout)
            .field("electrum_haproxy_depth", &self.electrum_haproxy_depth)
            .field(
                "electrum_connections_per_client",
                &self.electrum_connections_per_client,
            )
            .field("electrum_public_hosts", &self.electrum_public_hosts)
            .field("allow_npubs_file", &self.allow_npubs_file)
            .field(
                "postgres_url",
                &self.postgres_url.as_ref().map(|_| "<redacted>"),
            )
            .field("migrate_allow_npubs", &self.migrate_allow_npubs)
            .field("migrate_queue_file", &self.migrate_queue_file)
            .field("public_health", &self.public_health);
        #[cfg(feature = "liquid")]
        s.field("parent_network", &self.parent_network)
            .field("asset_db_path", &self.asset_db_path);
        #[cfg(feature = "electrum-discovery")]
        s.field("electrum_announce", &self.electrum_announce)
            .field("tor_proxy", &self.tor_proxy);
        s.finish()
    }
}

fn clap_opt<'a>(m: &'a clap::ArgMatches, id: &str) -> Option<&'a str> {
    m.get_one::<String>(id).map(String::as_str)
}

fn clap_parse<T: std::str::FromStr>(m: &clap::ArgMatches, id: &str) -> T
where
    T::Err: std::fmt::Display,
{
    let s = clap_opt(m, id).unwrap_or_else(|| panic!("missing clap arg {}", id));
    s.parse()
        .unwrap_or_else(|e| panic!("invalid {}: {}", id, e))
}

fn str_to_socketaddr(address: &str, what: &str) -> SocketAddr {
    address
        .to_socket_addrs()
        .unwrap_or_else(|_| panic!("unable to resolve {} address", what))
        .collect::<Vec<_>>()
        .pop()
        .unwrap()
}

impl Config {
    /// Indexer clap app (`splora`). This is not `splora-queue` and has no
    /// `queue` subcommand.
    pub fn indexer_clap_app() -> Command {
        let network_help = format!("Select network type ({})", Network::names().join(", "));

        let args = Command::new("Mempool Electrum Rust Server")
            .version(clap::crate_version!())
            .disable_version_flag(true)
            .color(clap::ColorChoice::Never)
            .after_help(
                "Authenticated HTTP uses NIP-98. Routes include POST /electrum and POST /txs/package. \
Behind a TLS terminator, set X-Forwarded-Proto (https) so NIP-98 u matches. \
Electrum does not bind raw TCP; use --rpc-socket-file or POST /electrum.",
            )
            .arg(
                Arg::new("print_version")
                    .long("version")
                    .action(ArgAction::SetTrue)
                    .help("Print out the version of this app and quit immediately."),
            )
            .arg(
                Arg::new("verbosity")
                    .short('v')
                    .action(ArgAction::Count)
                    .help("Increase logging verbosity"),
            )
            .arg(
                Arg::new("timestamp")
                    .long("timestamp")
                    .action(ArgAction::SetTrue)
                    .help("Prepend log lines with a timestamp"),
            )
            .arg(
                Arg::new("db_dir")
                    .long("db-dir")
                    .help("Directory to store index database (default: ./db/)")
                    .num_args(1),
            )
            .arg(
                Arg::new("daemon_dir")
                    .long("daemon-dir")
                    .help("Data directory of Bitcoind (default: ~/.bitcoin/)")
                    .num_args(1),
            )
            .arg(
                Arg::new("blocks_dir")
                    .long("blocks-dir")
                    .help("Analogous to bitcoind's -blocksdir option, this specifies the directory containing the raw blocks files (blk*.dat) (default: ~/.bitcoin/blocks/)")
                    .num_args(1),
            )
            .arg(
                Arg::new("cookie")
                    .long("cookie")
                    .help("JSONRPC authentication cookie ('USER:PASSWORD', default: read from ~/.bitcoin/.cookie)")
                    .num_args(1)
                    .conflicts_with("cookie_file"),
            )
            .arg(
                Arg::new("cookie_file")
                    .long("cookie-file")
                    .help("Path to the bitcoind JSONRPC cookie file. Alias of reading daemon-dir/.cookie. Never pass cookie contents. Conflicts with --cookie.")
                    .num_args(1)
                    .conflicts_with("cookie"),
            )
            .arg(
                Arg::new("network")
                    .long("network")
                    .help(network_help)
                    .num_args(1),
            )
            .arg(
                Arg::new("magic")
                    .long("magic")
                    .default_value("")
                    .num_args(1),
            )
            .arg(
                Arg::new("electrum_rpc_addr")
                    .long("electrum-rpc-addr")
                    .help("Legacy Electrum TCP address. Production does not bind this port. Use --rpc-socket-file or POST /electrum after NIP-98.")
                    .num_args(1),
            )
            .arg(
                Arg::new("http_addr")
                    .long("http-addr")
                    .help("HTTP server 'addr:port' to listen on (default: '127.0.0.1:3000' for mainnet, '127.0.0.1:3001' for testnet and '127.0.0.1:3002' for regtest)")
                    .num_args(1),
            )
            .arg(
                Arg::new("daemon_rpc_addr")
                    .long("daemon-rpc-addr")
                    .help("Bitcoin daemon JSONRPC 'addr:port' to connect (default: 127.0.0.1:8332 for mainnet, 127.0.0.1:18332 for testnet and 127.0.0.1:18443 for regtest)")
                    .num_args(1),
            )
            .arg(
                Arg::new("monitoring_addr")
                    .long("monitoring-addr")
                    .help("Prometheus monitoring 'addr:port' to listen on (default: 127.0.0.1:4224 for mainnet, 127.0.0.1:14224 for testnet and 127.0.0.1:24224 for regtest)")
                    .num_args(1),
            )
            .arg(
                Arg::new("jsonrpc_import")
                    .long("jsonrpc-import")
                    .action(ArgAction::SetTrue)
                    .help("Use JSONRPC instead of directly importing blk*.dat files. Useful for remote full node or low memory system"),
            )
            .arg(
                Arg::new("light_mode")
                    .long("lightmode")
                    .action(ArgAction::SetTrue)
                    .help("Enable light mode for reduced storage")
            )
            .arg(
                Arg::new("main_loop_delay")
                    .long("main-loop-delay")
                    .help("The number of milliseconds the main loop will wait between loops. (Can be shortened with SIGUSR1)")
                    .default_value("500")
            )
            .arg(
                Arg::new("address_search")
                    .long("address-search")
                    .action(ArgAction::SetTrue)
                    .help("Enable prefix address search")
            )
            .arg(
                Arg::new("index_unspendables")
                    .long("index-unspendables")
                    .action(ArgAction::SetTrue)
                    .help("Enable indexing of provably unspendable outputs")
            )
            .arg(
                Arg::new("enable_mining_rest")
                    .long("enable-mining-rest")
                    .action(ArgAction::SetTrue)
                    .help("Enable GET /block-template (bitcoind getblocktemplate / Elements getnewblockhex)")
            )
            .arg(
                Arg::new("prices_url")
                    .long("prices-url")
                    .help("HTTP URL for GET /v1/prices JSON. Default off. No API key is added.")
                    .num_args(1)
            )
            .arg(
                Arg::new("lnd_rest_url")
                    .long("lnd-rest-url")
                    .help("LND REST base URL. Unset: Lightning routes return 503.")
                    .num_args(1)
            )
            .arg(
                Arg::new("lnd_macaroon_path")
                    .long("lnd-macaroon-path")
                    .help("Path to LND macaroon; sent as hex header Grpc-Metadata-macaroon.")
                    .num_args(1)
            )
            .arg(
                Arg::new("lnd_tls_cert_path")
                    .long("lnd-tls-cert-path")
                    .help("Path to LND REST TLS CA cert.")
                    .num_args(1)
            )
            .arg(
                Arg::new("db_block_cache_mb")
                    .long("db-block-cache-mb")
                    .help("RocksDB LRU block cache size in MiB per database (txstore, history, cache). CLI default 24.")
                    .num_args(1)
                    .default_value("24")
            )
            .arg(
                Arg::new("db_parallelism")
                    .long("db-parallelism")
                    .help("RocksDB compaction/flush parallelism. CLI default 2.")
                    .num_args(1)
                    .default_value("2")
            )
            .arg(
                Arg::new("cors")
                    .long("cors")
                    .help("Origins allowed to make cross-site requests")
                    .num_args(1)
            )
            .arg(
                Arg::new("precache_scripts")
                    .long("precache-scripts")
                    .help("Path to file with list of scripts to pre-cache")
                    .num_args(1)
            )
            .arg(
                Arg::new("precache_threads")
                    .long("precache-threads")
                    .help("Non-zero number of threads to use for precache threadpool. [default: 4 * CORE_COUNT]")
                    .num_args(1)
            )
            .arg(
                Arg::new("utxos_limit")
                    .long("utxos-limit")
                    .help("Maximum number of utxos to process per address. Lookups for addresses with more utxos will fail. Applies to the Electrum and HTTP APIs.")
                    .default_value("500")
            )
            .arg(
                Arg::new("mempool_backlog_stats_ttl")
                    .long("mempool-backlog-stats-ttl")
                    .help("The number of seconds that need to pass before Mempool::update will update the latency histogram again.")
                    .default_value("10")
            )
            .arg(
                Arg::new("mempool_recent_txs_size")
                    .long("mempool-recent-txs-size")
                    .help("The number of transactions that mempool will keep in its recents queue. This is returned by mempool/recent endpoint.")
                    .default_value("10")
            )
            .arg(
                Arg::new("rest_default_block_limit")
                    .long("rest-default-block-limit")
                    .help("The default number of blocks returned from the blocks/[start_height] endpoint.")
                    .default_value("10")
            )
            .arg(
                Arg::new("rest_default_chain_txs_per_page")
                    .long("rest-default-chain-txs-per-page")
                    .help("The default and maximum number of on-chain transactions returned by the txs endpoints.")
                    .default_value("25")
            )
            .arg(
                Arg::new("rest_default_max_mempool_txs")
                    .long("rest-default-max-mempool-txs")
                    .help("The default and maximum number of mempool transactions returned by the txs endpoints.")
                    .default_value("50")
            )
            .arg(
                Arg::new("rest_default_max_address_summary_txs")
                    .long("rest-default-max-address-summary-txs")
                    .help("The default and maximum number of transactions returned by the address summary endpoints.")
                    .default_value("5000")
            )
            .arg(
                Arg::new("rest_max_mempool_page_size")
                    .long("rest-max-mempool-page-size")
                    .help("The default and maximum number of transactions returned by the paginated /internal/mempool/txs endpoint.")
                    .default_value("1000")
            )
            .arg(
                Arg::new("rest_max_mempool_txid_page_size")
                    .long("rest-max-mempool-txid-page-size")
                    .help("The default and maximum number of transactions returned by the paginated /mempool/txids/page endpoint.")
                    .default_value("10000")
            )
            .arg(
                Arg::new("electrum_txs_limit")
                    .long("electrum-txs-limit")
                    .help("Maximum number of transactions returned by Electrum history queries. Lookups with more results will fail.")
                    .default_value("500")
            ).arg(
                Arg::new("electrum_banner")
                    .long("electrum-banner")
                    .help("Welcome banner for the Electrum server, shown in the console to clients.")
                    .num_args(1)
            ).arg(
                Arg::new("electrum_max_line_size")
                    .long("electrum-max-line-size")
                    .help("Maximum size of a single Electrum request line in bytes (default: 1 MiB).")
                    .default_value("1048576")
            ).arg(
                Arg::new("electrum_max_subscriptions")
                    .long("electrum-max-subscriptions")
                    .help("Maximum number of scripthash subscriptions per client connection.")
                    .default_value("100")
            ).arg(
                Arg::new("electrum_max_clients")
                    .long("electrum-max-clients")
                    .help("Maximum number of concurrent Electrum client connections.")
                    .default_value("10")
            ).arg(
                Arg::new("electrum_idle_timeout")
                    .long("electrum-idle-timeout")
                    .help("Maximum idle time in seconds since the last client request before disconnecting the Electrum connection.")
                    .default_value("600")
            ).arg(
                Arg::new("electrum_haproxy_depth")
                    .long("electrum-haproxy-depth")
                    .help("Which HAProxy PROXY-protocol header layer identifies the real client IP. 0 disables PROXY-protocol detection; 1 uses the first (outermost) address, 2 the second, and so on. If the requested layer or any PROXY header is absent, no client IP is associated with the connection.")
                    .default_value("0")
            ).arg(
                Arg::new("electrum_connections_per_client")
                    .long("electrum-connections-per-client")
                    .help("Maximum number of concurrent Electrum connections allowed per client (keyed by the HAProxy-reported address when available, otherwise the peer IP). 0 disables the per-client limit.")
                    .default_value("10")
            ).arg(
                Arg::new("allow_npubs_file")
                    .long("allow-npubs-file")
                    .help("Path to the read-only npub allowlist (one npub1... per line). Missing file refuses start. Empty file authorizes nobody. No --allow-npubs list.")
                    .num_args(1)
                    .required(false)
            ).arg(
                Arg::new("postgres_url")
                    .long("postgres-url")
                    .help("libpq conninfo for living metadata (schema splora). Unix peer auth. Must not contain password=.")
                    .num_args(1)
                    .required(false)
            ).arg(
                Arg::new("migrate_allow_npubs")
                    .long("migrate-allow-npubs")
                    .help("CSV migration input into splora.allowed_npubs. Not the living store.")
                    .num_args(1)
                    .required(false)
            ).arg(
                Arg::new("migrate_queue_file")
                    .long("migrate-queue-file")
                    .help("CSV migration input into splora.import_queue. Not the living store.")
                    .num_args(1)
                    .required(false)
            ).arg(
                Arg::new("public_health")
                    .long("public-health")
                    .action(ArgAction::SetTrue)
                    .help("Serve indexer health routes without NIP-98. Default off.")
            );

        #[cfg(unix)]
        let args = args.arg(
                Arg::new("http_socket_file")
                    .long("http-socket-file")
                    .help("HTTP server 'unix socket file' to listen on (default disabled, enabling this disables the http server)")
                    .num_args(1),
            );

        #[cfg(unix)]
        let args = args.arg(
                Arg::new("rpc_socket_file")
                    .long("rpc-socket-file")
                    .help("Electrum RPC unix socket to listen on. Required for the native Electrum listener. Omitting this does not bind TCP; use POST /electrum instead.")
                    .num_args(1),
            );

        #[cfg(feature = "liquid")]
        let args = args
            .arg(
                Arg::new("parent_network")
                    .long("parent-network")
                    .help("Select parent network type (mainnet, testnet, regtest)")
                    .num_args(1),
            )
            .arg(
                Arg::new("asset_db_path")
                    .long("asset-db-path")
                    .help("Directory for liquid/elements asset db")
                    .num_args(1),
            );

        #[cfg(feature = "electrum-discovery")]
        let args = args.arg(
                Arg::new("electrum_public_hosts")
                    .long("electrum-public-hosts")
                    .help("A dictionary of hosts where the Electrum server can be reached at. Required to enable server discovery. See https://electrumx.readthedocs.io/en/latest/protocol-methods.html#server-features")
                    .num_args(1)
            ).arg(
                Arg::new("electrum_announce")
                    .long("electrum-announce")
                    .action(ArgAction::SetTrue)
                    .help("Announce the Electrum server to other servers")
            ).arg(
            Arg::new("tor_proxy")
                .long("tor-proxy")
                .help("ip:addr of socks proxy for accessing onion hosts")
                .num_args(1),
        );

        args
    }

    pub fn from_args() -> Config {
        let m = Self::indexer_clap_app().get_matches();

        if m.get_flag("print_version") {
            eprintln!("{}", *VERSION_STRING);
            std::process::exit(0);
        }

        Self::from_matches(&m, true)
    }

    /// Parse indexer clap matches. `init_log` false skips log init and
    /// the config Debug print so unit tests can construct Config.
    pub fn from_matches(m: &clap::ArgMatches, init_log: bool) -> Config {
        let network_name = clap_opt(m, "network").unwrap_or("mainnet");
        let network_type = Network::from(network_name);
        let magic: Option<u32> = clap_opt(m, "magic")
            .filter(|s| !s.is_empty())
            .map(|s| u32::from_str_radix(s, 16).expect("invalid network magic"));
        let db_dir = Path::new(clap_opt(m, "db_dir").unwrap_or("./db"));
        let db_path = db_dir.join(network_name);

        #[cfg(feature = "liquid")]
        let parent_network = clap_opt(m, "parent_network")
            .map(|s| s.parse().expect("invalid parent network"))
            .unwrap_or_else(|| match network_type {
                Network::Liquid => BNetwork::Bitcoin,
                // XXX liquid testnet/regtest don't have a parent chain
                Network::LiquidTestnet | Network::LiquidRegtest => BNetwork::Regtest,
            });

        #[cfg(feature = "liquid")]
        let asset_db_path = clap_opt(m, "asset_db_path").map(PathBuf::from);

        let default_daemon_port = match network_type {
            #[cfg(not(feature = "liquid"))]
            Network::Bitcoin => 8332,
            #[cfg(not(feature = "liquid"))]
            Network::Testnet => 18332,
            #[cfg(not(feature = "liquid"))]
            Network::Regtest => 18443,
            #[cfg(not(feature = "liquid"))]
            Network::Signet => 38332,
            #[cfg(not(feature = "liquid"))]
            Network::Testnet4 => 48332,
            #[cfg(not(feature = "liquid"))]
            Network::Testnet5 => TESTNET5_RPC_PORT,
            #[cfg(not(feature = "liquid"))]
            Network::Xbt => XBT_RPC_PORT,

            #[cfg(feature = "liquid")]
            Network::Liquid => 7041,
            #[cfg(feature = "liquid")]
            Network::LiquidTestnet | Network::LiquidRegtest => 7040,
        };
        let default_electrum_port = match network_type {
            #[cfg(not(feature = "liquid"))]
            Network::Bitcoin => 50001,
            #[cfg(not(feature = "liquid"))]
            Network::Testnet => 60001,
            #[cfg(not(feature = "liquid"))]
            Network::Testnet4 => 40001,
            #[cfg(not(feature = "liquid"))]
            Network::Testnet5 => TESTNET5_ELECTRUM_PORT,
            #[cfg(not(feature = "liquid"))]
            Network::Regtest => 60401,
            #[cfg(not(feature = "liquid"))]
            Network::Signet => 60601,
            #[cfg(not(feature = "liquid"))]
            Network::Xbt => XBT_ELECTRUM_PORT,

            #[cfg(feature = "liquid")]
            Network::Liquid => 51000,
            #[cfg(feature = "liquid")]
            Network::LiquidTestnet => 51301,
            #[cfg(feature = "liquid")]
            Network::LiquidRegtest => 51401,
        };
        let default_http_port = match network_type {
            #[cfg(not(feature = "liquid"))]
            Network::Bitcoin => 3000,
            #[cfg(not(feature = "liquid"))]
            Network::Testnet => 3001,
            #[cfg(not(feature = "liquid"))]
            Network::Regtest => 3002,
            #[cfg(not(feature = "liquid"))]
            Network::Signet => 3003,
            #[cfg(not(feature = "liquid"))]
            Network::Testnet4 => 3004,
            #[cfg(not(feature = "liquid"))]
            Network::Testnet5 => TESTNET5_HTTP_PORT,
            #[cfg(not(feature = "liquid"))]
            Network::Xbt => XBT_HTTP_PORT,

            #[cfg(feature = "liquid")]
            Network::Liquid => 3000,
            #[cfg(feature = "liquid")]
            Network::LiquidTestnet => 3001,
            #[cfg(feature = "liquid")]
            Network::LiquidRegtest => 3002,
        };
        let default_monitoring_port = match network_type {
            #[cfg(not(feature = "liquid"))]
            Network::Bitcoin => 4224,
            #[cfg(not(feature = "liquid"))]
            Network::Testnet => 14224,
            #[cfg(not(feature = "liquid"))]
            Network::Regtest => 24224,
            #[cfg(not(feature = "liquid"))]
            Network::Testnet4 => 44224,
            #[cfg(not(feature = "liquid"))]
            Network::Signet => 54224,
            #[cfg(not(feature = "liquid"))]
            Network::Testnet5 => TESTNET5_MONITORING_PORT,
            #[cfg(not(feature = "liquid"))]
            Network::Xbt => XBT_MONITORING_PORT,

            #[cfg(feature = "liquid")]
            Network::Liquid => 34224,
            #[cfg(feature = "liquid")]
            Network::LiquidTestnet => 44324,
            #[cfg(feature = "liquid")]
            Network::LiquidRegtest => 44224,
        };

        let daemon_rpc_addr: SocketAddr = str_to_socketaddr(
            clap_opt(m, "daemon_rpc_addr").unwrap_or(&format!("127.0.0.1:{}", default_daemon_port)),
            "Bitcoin RPC",
        );
        let electrum_rpc_addr: SocketAddr = str_to_socketaddr(
            clap_opt(m, "electrum_rpc_addr")
                .unwrap_or(&format!("127.0.0.1:{}", default_electrum_port)),
            "Electrum RPC",
        );
        let http_addr: SocketAddr = str_to_socketaddr(
            clap_opt(m, "http_addr").unwrap_or(&format!("127.0.0.1:{}", default_http_port)),
            "HTTP Server",
        );

        let http_socket_file: Option<PathBuf> = clap_opt(m, "http_socket_file").map(PathBuf::from);
        let rpc_socket_file: Option<PathBuf> = clap_opt(m, "rpc_socket_file").map(PathBuf::from);
        let monitoring_addr: SocketAddr = str_to_socketaddr(
            clap_opt(m, "monitoring_addr")
                .unwrap_or(&format!("127.0.0.1:{}", default_monitoring_port)),
            "Prometheus monitoring",
        );

        let mut daemon_dir = clap_opt(m, "daemon_dir")
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let mut default_dir = home_dir().expect("no homedir");
                default_dir.push(".bitcoin");
                default_dir
            });
        match network_type {
            #[cfg(not(feature = "liquid"))]
            Network::Bitcoin => (),
            #[cfg(not(feature = "liquid"))]
            Network::Testnet => daemon_dir.push("testnet3"),
            #[cfg(not(feature = "liquid"))]
            Network::Testnet4 => daemon_dir.push("testnet4"),
            #[cfg(not(feature = "liquid"))]
            Network::Testnet5 => daemon_dir.push("testnet5"),
            #[cfg(not(feature = "liquid"))]
            Network::Regtest => daemon_dir.push("regtest"),
            #[cfg(not(feature = "liquid"))]
            Network::Signet => daemon_dir.push("signet"),
            #[cfg(not(feature = "liquid"))]
            Network::Xbt => (),

            #[cfg(feature = "liquid")]
            Network::Liquid => daemon_dir.push("liquidv1"),
            #[cfg(feature = "liquid")]
            Network::LiquidTestnet => daemon_dir.push("liquidtestnet"),
            #[cfg(feature = "liquid")]
            Network::LiquidRegtest => daemon_dir.push("liquidregtest"),
        }
        let blocks_dir = clap_opt(m, "blocks_dir")
            .map(PathBuf::from)
            .unwrap_or_else(|| daemon_dir.join("blocks"));
        let cookie = clap_opt(m, "cookie").map(|s| s.to_owned());

        let electrum_banner = clap_opt(m, "electrum_banner")
            .map_or_else(|| format!("Welcome to {}", *VERSION_STRING), |s| s.into());

        #[cfg(feature = "electrum-discovery")]
        let electrum_public_hosts = clap_opt(m, "electrum_public_hosts")
            .map(|s| serde_json::from_str(s).expect("invalid --electrum-public-hosts"));
        #[cfg(not(feature = "electrum-discovery"))]
        let electrum_public_hosts: Option<crate::electrum::ServerHosts> = None;

        let mut log = stderr_log::new();
        log.verbosity(usize::from(m.get_count("verbosity")));
        log.timestamp(if m.get_flag("timestamp") {
            stderr_log::Timestamp::Millisecond
        } else {
            stderr_log::Timestamp::Off
        });
        if init_log {
            log.init().expect("logging initialization failed");
        }
        let config = Config {
            log,
            network_type,
            magic,
            db_path,
            daemon_dir,
            blocks_dir,
            daemon_rpc_addr,
            cookie,
            cookie_file: clap_opt(m, "cookie_file").map(PathBuf::from),
            utxos_limit: clap_parse(m, "utxos_limit"),
            electrum_rpc_addr,
            electrum_txs_limit: clap_parse(m, "electrum_txs_limit"),
            electrum_banner,
            http_addr,
            http_socket_file,
            rpc_socket_file,
            monitoring_addr,
            mempool_backlog_stats_ttl: clap_parse(m, "mempool_backlog_stats_ttl"),
            mempool_recent_txs_size: clap_parse(m, "mempool_recent_txs_size"),
            rest_default_block_limit: clap_parse(m, "rest_default_block_limit"),
            rest_default_chain_txs_per_page: clap_parse(m, "rest_default_chain_txs_per_page"),
            rest_default_max_mempool_txs: clap_parse(m, "rest_default_max_mempool_txs"),
            rest_default_max_address_summary_txs: clap_parse(
                m,
                "rest_default_max_address_summary_txs",
            ),
            rest_max_mempool_page_size: clap_parse(m, "rest_max_mempool_page_size"),
            rest_max_mempool_txid_page_size: clap_parse(m, "rest_max_mempool_txid_page_size"),
            electrum_max_line_size: clap_parse(m, "electrum_max_line_size"),
            electrum_max_subscriptions: clap_parse(m, "electrum_max_subscriptions"),
            electrum_max_clients: clap_parse(m, "electrum_max_clients"),
            electrum_idle_timeout: clap_parse(m, "electrum_idle_timeout"),
            electrum_haproxy_depth: clap_parse(m, "electrum_haproxy_depth"),
            electrum_connections_per_client: clap_parse(m, "electrum_connections_per_client"),
            jsonrpc_import: m.get_flag("jsonrpc_import"),
            light_mode: m.get_flag("light_mode"),
            main_loop_delay: clap_parse(m, "main_loop_delay"),
            address_search: m.get_flag("address_search"),
            index_unspendables: m.get_flag("index_unspendables"),
            enable_mining_rest: m.get_flag("enable_mining_rest"),
            prices_url: clap_opt(m, "prices_url").map(|s| s.to_string()),
            lnd_rest_url: clap_opt(m, "lnd_rest_url").map(|s| s.to_string()),
            lnd_macaroon_path: clap_opt(m, "lnd_macaroon_path").map(PathBuf::from),
            lnd_tls_cert_path: clap_opt(m, "lnd_tls_cert_path").map(PathBuf::from),
            db_block_cache_mb: clap_parse(m, "db_block_cache_mb"),
            db_parallelism: clap_parse(m, "db_parallelism"),
            cors: clap_opt(m, "cors").map(|s| s.to_string()),
            precache_scripts: clap_opt(m, "precache_scripts").map(|s| s.to_string()),
            precache_threads: clap_opt(m, "precache_threads").map_or_else(
                || {
                    std::thread::available_parallelism()
                        .expect("Can't get core count")
                        .get()
                        * 4
                },
                |s| match s.parse::<usize>() {
                    Ok(v) if v > 0 => v,
                    _ => clap::Error::raw(
                        clap::error::ErrorKind::ValueValidation,
                        format!("The argument '{}' isn't a valid value", s),
                    )
                    .exit(),
                },
            ),

            #[cfg(feature = "liquid")]
            parent_network,
            #[cfg(feature = "liquid")]
            asset_db_path,

            electrum_public_hosts,
            allow_npubs_file: clap_opt(m, "allow_npubs_file").map(PathBuf::from),
            postgres_url: clap_opt(m, "postgres_url").map(str::to_owned),
            migrate_allow_npubs: clap_opt(m, "migrate_allow_npubs").map(PathBuf::from),
            migrate_queue_file: clap_opt(m, "migrate_queue_file").map(PathBuf::from),
            public_health: m.get_flag("public_health"),
            #[cfg(feature = "electrum-discovery")]
            electrum_announce: m.get_flag("electrum_announce"),
            #[cfg(feature = "electrum-discovery")]
            tor_proxy: clap_opt(m, "tor_proxy").map(|s| s.parse().unwrap()),
        };
        if init_log {
            eprintln!("{:?}", config);
        }
        config
    }

    pub fn cookie_getter(&self) -> Arc<dyn CookieGetter> {
        if let Some(ref value) = self.cookie {
            Arc::new(StaticCookie {
                value: value.as_bytes().to_vec(),
            })
        } else if let Some(ref path) = self.cookie_file {
            Arc::new(CookieFile { path: path.clone() })
        } else {
            Arc::new(CookieFile {
                path: self.daemon_dir.join(".cookie"),
            })
        }
    }
}

struct StaticCookie {
    value: Vec<u8>,
}

impl CookieGetter for StaticCookie {
    fn get(&self) -> Result<Vec<u8>> {
        Ok(self.value.clone())
    }
}

struct CookieFile {
    path: PathBuf,
}

impl CookieGetter for CookieFile {
    fn get(&self) -> Result<Vec<u8>> {
        let path = &self.path;
        let contents = fs::read(path).chain_err(|| {
            ErrorKind::Connection(format!("failed to read cookie from {:?}", path))
        })?;
        Ok(contents)
    }
}

#[cfg(test)]
mod tests {
    fn clap_long_help() -> String {
        let mut app = super::Config::indexer_clap_app();
        let mut buf = Vec::new();
        app.write_long_help(&mut buf).unwrap();
        String::from_utf8(buf).unwrap()
    }

    /// Clap prints each long option on its own definition line. Help prose that
    /// mentions `--allow-npubs` (for example under `--allow-npubs-file`) is not
    /// a list flag.
    fn clap_help_declares_long_flag(help: &str, flag: &str) -> bool {
        help.lines().any(|line| {
            let t = line.trim_start();
            // Clap option rows start with `-` / `--`. Help prose that mentions a
            // flag (for example "No --allow-npubs list.") does not.
            if !t.starts_with('-') {
                return false;
            }
            let rest = if t.starts_with("--") {
                t
            } else if let Some(i) = t.find(" --") {
                &t[i + 1..]
            } else {
                return false;
            };
            if !rest.starts_with(flag) {
                return false;
            }
            match rest.as_bytes().get(flag.len()) {
                None => true,
                Some(b' ') | Some(b'<') | Some(b'=') | Some(b',') => true,
                Some(_) => false,
            }
        })
    }

    /// Named contract: `splora --help` lists the HTTP-wire flags and has no
    /// `--allow-npubs` list flag.
    #[test]
    fn help_source_lists_http_wire_flags_not_allow_npubs_list() {
        let help = clap_long_help();
        assert!(help.contains("--allow-npubs-file"));
        assert!(help.contains("--postgres-url"));
        assert!(help.contains("--db-block-cache-mb"));
        assert!(
            help.contains("default 24"),
            "CLI help must name RocksDB cache default 24, got: {}",
            help
        );
        let parsed = super::Config::indexer_clap_app()
            .try_get_matches_from(vec!["splora"])
            .expect("indexer clap parses with no argv");
        assert_eq!(
            parsed
                .get_one::<String>("db_block_cache_mb")
                .map(String::as_str),
            Some("24")
        );
        assert!(help.contains("--db-parallelism"));
        assert!(help.contains("--enable-mining-rest"));
        assert!(help.contains("--cookie-file"));
        assert!(help.contains("POST /electrum"));
        assert!(help.contains("POST /txs/package"));
        assert!(
            clap_help_declares_long_flag(&help, "--allow-npubs-file"),
            "keep --allow-npubs-file"
        );
        assert!(
            !clap_help_declares_long_flag(&help, "--allow-npubs"),
            "do not add a --allow-npubs list flag"
        );
        assert!(
            super::Config::indexer_clap_app()
                .try_get_matches_from(vec!["splora", "queue"])
                .is_err()
        );
    }

    /// NixOS binds the allowlist parent directory (rename/inotify) and the
    /// queue directory (sibling `.tmp` writes).
    #[test]
    fn nixos_module_binds_allowlist_parent_and_queue_dir() {
        let src = include_str!("../nix/module.nix");
        assert!(src.contains("dirOf cfg.allowNpubsFile"));
        assert!(src.contains("dirOf cfg.queueFile"));
        assert!(src.contains("getExe' cfg.package \"splora-queue\""));
        assert!(src.contains("splora-import"));
        assert!(!src.contains("\"queue\"\n            \"--bind\""));
        assert!(src.contains("--postgres-url"));
        assert!(src.contains("user=splora_meta"));
        assert!(src.contains("dbname=surmount"));
        assert!(src.contains("host=/run/postgresql"));
    }

    /// Named contract: default queue file is not in the allowlist parent, so
    /// queue unit ReadWritePaths cannot write the allowlist.
    #[test]
    fn queue_unit_read_write_paths_exclude_allowlist_parent() {
        let src = include_str!("../nix/module.nix");
        assert!(src.contains("default = \"/var/lib/splora/allow-npubs\""));
        assert!(src.contains("default = \"/var/lib/splora/queue/import-queue\""));
        let allow_parent = std::path::Path::new("/var/lib/splora/allow-npubs")
            .parent()
            .unwrap();
        let queue_parent = std::path::Path::new("/var/lib/splora/queue/import-queue")
            .parent()
            .unwrap();
        assert_ne!(
            allow_parent, queue_parent,
            "queue ReadWritePaths must not be the allowlist parent"
        );
        assert_eq!(allow_parent, std::path::Path::new("/var/lib/splora"));
        assert_eq!(queue_parent, std::path::Path::new("/var/lib/splora/queue"));
        assert!(src.contains("ReadWritePaths = [ (dirOf cfg.queueFile) ]"));
        assert!(src.contains("dirOf cfg.queueFile != dirOf cfg.allowNpubsFile"));
        assert!(
            !src.contains("default = \"/var/lib/splora/import-queue\""),
            "do not put the queue file in the allowlist parent"
        );
    }

    /// Named contract: nixosFiveInstances eval matches the module default.
    /// Queue unit is `--socket-file` `/run/splora/queue.sock`, not TCP `--bind`.
    #[test]
    fn flake_nixos_five_instances_uses_queue_socket_file() {
        let src = include_str!("../flake.nix");
        let module = include_str!("../nix/module.nix");
        assert!(module.contains("default = \"/run/splora/queue.sock\""));
        assert!(module.contains("\"--socket-file\""));
        assert!(src.contains("lib.hasInfix \"--socket-file\" queueStart"));
        assert!(src.contains("lib.hasInfix \"/run/splora/queue.sock\" queueStart"));
        assert!(src.contains("!(lib.hasInfix \"--bind\" queueStart)"));
        assert!(src.contains("lib.hasInfix \"--postgres-url\" queueStart"));
        assert!(src.contains("!(lib.hasInfix \"--queue-file\" queueStart)"));
    }

    /// Named contract: rustc 1.101.0, edition 2024. System RocksDB is on
    /// (`useSystemRocksdb = true`). ELF NEEDED librocksdb. Not the bundled
    /// rocksdb stub. Not mold in `.comment`. CLI cache stays 24.
    #[test]
    fn packaging_pins_rust_1_101_0_edition_2024_and_system_rocksdb() {
        let toolchain = include_str!("../rust-toolchain.toml");
        let cargo = include_str!("../Cargo.toml");
        let flake = include_str!("../flake.nix");
        let justfile = include_str!("../justfile");
        assert!(
            toolchain.contains("channel = \"1.101.0\""),
            "rust-toolchain.toml must pin channel 1.101.0, got {:?}",
            toolchain
        );
        assert!(
            toolchain.contains("wasm32-unknown-unknown"),
            "rust-toolchain.toml must add wasm32-unknown-unknown for web clippy"
        );
        assert!(
            cargo.contains("edition = \"2024\""),
            "Cargo.toml must set edition 2024"
        );
        assert!(
            cargo.contains("rust-version = \"1.101.0\""),
            "Cargo.toml must set rust-version 1.101.0"
        );
        assert!(
            flake.contains("rust-bin.stable.\"1.101.0\""),
            "flake.nix must use rust-overlay stable 1.101.0"
        );
        assert!(
            flake.contains("wasm32-unknown-unknown"),
            "flake.nix rustToolchain must add wasm32-unknown-unknown"
        );
        assert!(
            flake.contains("useSystemRocksdb = true"),
            "flake.nix must set useSystemRocksdb = true"
        );
        assert!(
            flake.contains("Do not require mold in .comment"),
            "rocksdbMoldLink must not require mold in .comment"
        );
        assert!(
            flake.contains("isIncludeStrPackaging")
                && flake.contains("filterCargoSources")
                && flake.contains("base == \"rust-toolchain.toml\"")
                && flake.contains("base == \"justfile\"")
                && flake.contains("base == \"SECURITY.md\""),
            "crane src must keep include_str packaging files, justfile, and SECURITY.md"
        );
        assert!(
            !std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(".cargo/config.toml")
                .exists(),
            "repo-root .cargo/config.toml must not exist; fetch uses crates.io plus Cargo.lock plus cargo-deny and cargo-audit"
        );
        assert!(
            flake.contains("base == \"nextest.toml\""),
            "crane src must keep .config/nextest.toml"
        );
        assert!(
            !flake.lines().any(|line| {
                line.contains("base == \"rust-toolchain\"") && !line.contains("rust-toolchain.toml")
            }),
            "isIncludeStrPackaging must not require the deleted rust-toolchain basename"
        );
        assert!(
            flake.contains("craneToolchainVersions")
                && flake.contains("rustc --version | grep -F 'rustc 1.101.0'")
                && flake.contains("cargo --version | grep -F 'cargo 1.101.0'")
                && flake.contains("*rustc-wrapper*"),
            "flake checks must require crane rustc/cargo 1.101.0 and reject rustc-wrapper"
        );
        assert!(
            flake.contains("readelf -d \"$bin\"") && flake.contains("NEEDED.*librocksdb"),
            "rocksdbMoldLink must inspect ELF NEEDED librocksdb when system rocksdb is on"
        );
        assert!(flake.contains("check_bin ${built.splora}/bin/splora"));
        assert!(flake.contains("check_bin ${built.splora-liquid}/bin/splora"));
        assert!(
            justfile.contains("ssh-ng://") && justfile.contains("--eval-store auto"),
            "justfile check-remote must use an ssh-ng store URL and --eval-store auto"
        );
        let parsed = super::Config::indexer_clap_app()
            .try_get_matches_from(vec!["splora"])
            .expect("indexer clap parses with no argv");
        assert_eq!(
            parsed
                .get_one::<String>("db_block_cache_mb")
                .map(String::as_str),
            Some("24")
        );
    }

    /// Body of one just recipe. Header is a column-0 `name:` line.
    /// Stops at the next column-0 recipe header. Comments and indented
    /// lines stay in the body. `check-remote` must not pick up
    /// `check-remote-release`.
    fn just_recipe<'a>(justfile: &'a str, name: &str) -> &'a str {
        let header = format!("{name}:");
        let mut line_start = 0usize;
        let mut found = None;
        for line in justfile.split_inclusive('\n') {
            let trimmed = line.trim_end_matches(['\n', '\r']);
            if trimmed == header {
                found = Some(line_start);
                break;
            }
            line_start += line.len();
        }
        let start = found.unwrap_or_else(|| panic!("justfile must contain recipe {header}"));
        let mut scan = start
            + justfile[start..]
                .find('\n')
                .map(|i| i + 1)
                .unwrap_or(justfile[start..].len());
        let mut end = justfile.len();
        while scan < justfile.len() {
            let rest = &justfile[scan..];
            let line_len = rest.find('\n').map(|i| i + 1).unwrap_or(rest.len());
            let line = rest[..line_len].trim_end_matches(['\n', '\r']);
            if !line.is_empty()
                && !line.starts_with(' ')
                && !line.starts_with('\t')
                && !line.starts_with('#')
                && line.ends_with(':')
            {
                end = scan;
                break;
            }
            scan += line_len;
        }
        &justfile[start..end]
    }

    /// One shell command and its `\` continuations, starting at `needle`.
    fn continued_command<'a>(haystack: &'a str, needle: &str) -> &'a str {
        let start = haystack
            .find(needle)
            .unwrap_or_else(|| panic!("command must contain {needle}"));
        let from = &haystack[start..];
        let mut end = 0usize;
        for line in from.split_inclusive('\n') {
            end += line.len();
            if !line.trim_end_matches(['\n', '\r']).ends_with('\\') {
                break;
            }
        }
        &from[..end]
    }

    /// Every shell command that starts at `needle`, including `\`
    /// continuations. Walking `find` from 0 would re-hit the first match.
    fn continued_commands<'a>(haystack: &'a str, needle: &str) -> Vec<&'a str> {
        let mut cmds = Vec::new();
        let mut search_from = 0;
        while let Some(rel) = haystack[search_from..].find(needle) {
            let abs = search_from + rel;
            let cmd = continued_command(&haystack[abs..], needle);
            cmds.push(cmd);
            search_from = abs + cmd.len().max(needle.len());
        }
        cmds
    }

    /// Named contract: `just check-remote` must realize every flake check
    /// on the remote builder. Searching the whole justfile is not evidence:
    /// `check-remote-release` already has `nix build -L --option max-jobs 0
    /// --no-link`, and the check-remote copy list already names most
    /// checks. Assert the check-remote recipe's nix build command and
    /// its output verification. `nix flake check` with `--eval-store auto`
    /// can print "running 0 flake checks" and EXIT 0 while the seven Rust
    /// check outputs are absent on that host.
    #[test]
    fn check_remote_builds_every_flake_check() {
        let justfile = include_str!("../justfile");
        let recipe = just_recipe(justfile, "check-remote");
        assert!(
            recipe.lines().next() == Some("check-remote:"),
            "parser must start at the check-remote recipe"
        );
        assert!(
            !recipe.contains("check-remote-release:"),
            "parser must not include the check-remote-release recipe"
        );
        assert!(
            recipe.contains("nix build -L --option max-jobs 0 --no-link"),
            "check-remote must nix build every flake check on the remote builder; nix flake check alone is not enough"
        );
        let build = continued_command(recipe, "nix build -L --option max-jobs 0 --no-link");
        assert!(
            !build.contains("nix copy"),
            "check-remote nix build stanza must not be the copy list"
        );
        assert!(
            !build.contains("--print-out-paths"),
            "check-remote nix build stanza must be the realize build, not print-out-paths"
        );
        for check in [
            "nextest",
            "clippy",
            "fmt",
            "frontendShared",
            "frontendSploraApi",
            "frontendWeb",
            "frontendNative",
            "craneToolchainVersions",
            "nixosFiveInstances",
            "nixosTenUnits",
            "nixosQueueListenXorSocket",
            "nixosRemoteJsonrpcImport",
            "bitcoindCpuFlags",
            "nixosHddBlockStorage",
            "nixosTestnet5OptIn",
            "nixosXbtOptIn",
        ] {
            let attr = format!(".#checks.x86_64-linux.{check}");
            assert!(
                build.contains(&attr),
                "check-remote nix build must name {attr}"
            );
        }
        assert!(
            recipe.contains("test -e") || recipe.contains("test -d"),
            "check-remote must fail if a check output is missing on the remote builder"
        );
        let has_remote_nix_log = recipe.lines().any(|line| {
            let t = line.trim();
            t.contains("nix log") && !t.contains("ssh-ng") && !t.contains("--store")
        });
        assert!(
            has_remote_nix_log,
            "check-remote must read each check derivation's build log on the remote builder (not nix log over ssh-ng)"
        );
    }

    /// Named contract: `just check-remote-release` must verify bitcoind
    /// CPU-flag tags from that derivation's saved build log on the remote
    /// builder when the current captured log has no tagged lines (cached
    /// bitcoind). Searching the whole justfile is not evidence:
    /// `check-remote` already runs `nix log` on the remote builder. Assert
    /// the check-remote-release recipe. Keep failing when derivation flags
    /// are missing or unexpected (`-march=native`).
    #[test]
    fn check_remote_release_reads_cached_bitcoind_nix_log() {
        let justfile = include_str!("../justfile");
        let recipe = just_recipe(justfile, "check-remote-release");
        assert!(
            recipe.lines().next() == Some("check-remote-release:"),
            "parser must start at the check-remote-release recipe"
        );
        assert!(
            !recipe.contains("\ncheck-remote:\n") && !recipe.starts_with("check-remote:\n"),
            "parser must not include the check-remote recipe"
        );
        assert!(
            !recipe.contains("captured release log missing SPLORA_BITCOIND_NIX_CFLAGS_COMPILE"),
            "check-remote-release must not fail a cached bitcoind solely because the current captured log has no tagged prints"
        );
        let has_remote_nix_log = recipe.lines().any(|line| {
            let t = line.trim();
            t.contains("nix log") && !t.contains("ssh-ng") && !t.contains("--store")
        });
        assert!(
            has_remote_nix_log,
            "check-remote-release must read the bitcoind derivation build log with nix log on the remote builder (not nix log over ssh-ng)"
        );
        assert!(
            recipe.contains("bitcoind drv") && recipe.contains("is missing or empty"),
            "check-remote-release must still fail when bitcoind derivation flags are missing"
        );
        assert!(
            recipe.contains("-march=native"),
            "check-remote-release must still fail when bitcoind flags contain -march=native"
        );
        assert!(
            recipe.contains("SPLORA_BITCOIND_NIX_CFLAGS_COMPILE")
                && recipe.contains("SPLORA_BITCOIND_NIX_CXXFLAGS_COMPILE"),
            "check-remote-release must still verify tagged SPLORA_BITCOIND_NIX_CFLAGS_COMPILE and SPLORA_BITCOIND_NIX_CXXFLAGS_COMPILE lines"
        );
    }

    /// Named contract: `just check-remote-release` must realize and verify
    /// `.#bitcoind-knots` on the remote builder. Searching the whole
    /// justfile is not evidence. Version is v29.5.1.knots20260508. CPU
    /// flags match Core: drv env plus tagged prints, `-march=x86-64-v3`,
    /// no `-march=native`.
    #[test]
    fn check_remote_release_builds_and_verifies_bitcoind_knots() {
        let justfile = include_str!("../justfile");
        let recipe = just_recipe(justfile, "check-remote-release");
        let check_remote = just_recipe(justfile, "check-remote");
        assert!(
            recipe.lines().next() == Some("check-remote-release:"),
            "parser must start at the check-remote-release recipe"
        );
        assert!(
            !check_remote.contains("bitcoind-knots"),
            "parser must not pick up knots packages from check-remote"
        );
        let copy = continued_command(recipe, "nix copy --derivation");
        let realize = continued_command(recipe, "nix build -L --option max-jobs 0 --no-link");
        assert!(
            !realize.contains("nix copy"),
            "check-remote-release nix build stanza must not be the copy list"
        );
        assert!(
            !realize.contains("--print-out-paths"),
            "check-remote-release nix build stanza must be the realize build, not print-out-paths"
        );
        assert!(
            copy.contains(".#packages.x86_64-linux.bitcoind-knots"),
            "check-remote-release must copy bitcoind-knots to the remote builder"
        );
        assert!(
            realize.contains(".#packages.x86_64-linux.bitcoind-knots"),
            "check-remote-release must realize bitcoind-knots on the remote builder"
        );
        assert!(
            recipe.contains("v29.5.1.knots20260508"),
            "check-remote-release must verify bitcoind-knots version v29.5.1.knots20260508"
        );
        assert!(
            recipe.contains("-march=x86-64-v3"),
            "check-remote-release must verify bitcoind-knots -march=x86-64-v3"
        );
        assert!(
            recipe.contains("bitcoind-knots drv") && recipe.contains("is missing or empty"),
            "check-remote-release must fail when bitcoind-knots derivation flags are missing"
        );
        assert!(
            recipe.contains("-march=native"),
            "check-remote-release must fail when bitcoind-knots flags contain -march=native"
        );
        assert!(
            recipe.contains("SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE")
                && recipe.contains("SPLORA_BITCOIND_KNOTS_NIX_CXXFLAGS_COMPILE"),
            "check-remote-release must verify tagged SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE and SPLORA_BITCOIND_KNOTS_NIX_CXXFLAGS_COMPILE lines"
        );
        assert!(
            recipe.contains("BITCOIND_KNOTS_OUT") && recipe.contains("/bin/bitcoind"),
            "check-remote-release must run the knots bitcoind binary"
        );
    }

    /// Named contract: `just check-remote-release` must realize and verify
    /// `.#datum` on the remote builder. The `datum_gateway` binary must
    /// exist and its version output must be checked. Searching the whole
    /// justfile is not evidence.
    #[test]
    fn check_remote_release_builds_and_verifies_datum() {
        let justfile = include_str!("../justfile");
        let recipe = just_recipe(justfile, "check-remote-release");
        let check_remote = just_recipe(justfile, "check-remote");
        assert!(
            recipe.lines().next() == Some("check-remote-release:"),
            "parser must start at the check-remote-release recipe"
        );
        assert!(
            !check_remote.contains(".#packages.x86_64-linux.datum"),
            "parser must not pick up datum packages from check-remote"
        );
        let copy = continued_command(recipe, "nix copy --derivation");
        let realize = continued_command(recipe, "nix build -L --option max-jobs 0 --no-link");
        assert!(
            !realize.contains("nix copy"),
            "check-remote-release nix build stanza must not be the copy list"
        );
        assert!(
            copy.contains(".#packages.x86_64-linux.datum"),
            "check-remote-release must copy datum to the remote builder"
        );
        assert!(
            realize.contains(".#packages.x86_64-linux.datum"),
            "check-remote-release must realize datum on the remote builder"
        );
        assert!(
            recipe.contains("/bin/datum_gateway"),
            "check-remote-release must check that the datum_gateway binary exists"
        );
        assert!(
            recipe.contains("v0.5.0-beta") || recipe.contains("0.5.0beta"),
            "check-remote-release must check datum_gateway version output"
        );
    }

    /// Named contract: `just check-remote-release` must verify knots CPU-flag
    /// tags from that derivation's saved build log on the remote builder
    /// when the current captured log has no tagged lines (cached knots).
    /// Searching the whole justfile is not evidence: `check-remote` already
    /// runs `nix log`, and Core bitcoind already has a cached-log block.
    /// Assert the check-remote-release recipe. Keep failing when derivation
    /// flags are missing or unexpected (`-march=native`). Remote `nix log
    /// "${deriver}"` must not use ssh-ng or --store on that line.
    #[test]
    fn check_remote_release_reads_cached_bitcoind_knots_nix_log() {
        let justfile = include_str!("../justfile");
        let recipe = just_recipe(justfile, "check-remote-release");
        let check_remote = just_recipe(justfile, "check-remote");
        assert!(
            recipe.lines().next() == Some("check-remote-release:"),
            "parser must start at the check-remote-release recipe"
        );
        assert!(
            !check_remote.contains("SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE"),
            "parser must not pick up knots tagged-print verification from check-remote"
        );
        assert!(
            recipe.contains("BITCOIND_KNOTS_DERIVER"),
            "check-remote-release must capture the bitcoind-knots derivation for nix log"
        );
        assert!(
            !recipe
                .contains("captured release log missing SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE"),
            "check-remote-release must not fail a cached knots build solely because the current captured log has no tagged prints"
        );
        let has_remote_nix_log = recipe.lines().any(|line| {
            let t = line.trim();
            t.contains("nix log")
                && t.contains("deriver")
                && !t.contains("ssh-ng")
                && !t.contains("--store")
        });
        assert!(
            has_remote_nix_log,
            "check-remote-release must read the knots derivation build log with nix log on the remote builder (not nix log over ssh-ng)"
        );
        assert!(
            recipe.contains("bitcoind-knots drv") && recipe.contains("is missing or empty"),
            "check-remote-release must still fail when bitcoind-knots derivation flags are missing"
        );
        assert!(
            recipe.contains("-march=native"),
            "check-remote-release must still fail when knots flags contain -march=native"
        );
        assert!(
            recipe.contains("SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE")
                && recipe.contains("SPLORA_BITCOIND_KNOTS_NIX_CXXFLAGS_COMPILE"),
            "check-remote-release must still verify tagged SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE and SPLORA_BITCOIND_KNOTS_NIX_CXXFLAGS_COMPILE lines"
        );
    }

    /// Named contract: `just install` must build splora and splora-liquid
    /// on the remote builder (`--option max-jobs 0`), copy realized outputs
    /// onto the local store (`nix copy --from` the living ssh-ng URL), pin
    /// local GC-root out-links under
    /// `"${XDG_STATE_HOME:-$HOME/.local/state}/splora/"`, then verify
    /// `--version` on those local binaries. Local `--version` must not
    /// run against an `--out-link` created with `--store ssh-ng`.
    /// Searching the whole justfile is not evidence.
    #[test]
    fn install_builds_splora_remotely_and_pins_local_gc_root_out_links() {
        let justfile = include_str!("../justfile");
        let recipe = just_recipe(justfile, "install");
        assert!(
            recipe.lines().next() == Some("install:"),
            "parser must start at the install recipe"
        );
        assert!(
            !recipe.contains("check-remote-release:"),
            "parser must not include the check-remote-release recipe"
        );
        assert!(
            recipe.contains("--option max-jobs 0"),
            "just install must build remotely with --option max-jobs 0, not compile Rust on the operator laptop"
        );
        assert!(
            recipe.contains("ssh-ng://") && recipe.contains("--eval-store auto"),
            "just install must use an ssh-ng store URL and --eval-store auto"
        );
        assert!(
            recipe.contains("nix copy --derivation"),
            "just install must copy derivations to the remote builder before nix build"
        );
        assert!(
            recipe.contains("XDG_STATE_HOME"),
            "just install must pin local GC-root out-links under XDG_STATE_HOME"
        );
        assert!(
            recipe.contains(".local/state}/splora/") || recipe.contains(".local/state/splora/"),
            "just install must pin out-links under ~/.local/state/splora/"
        );
        assert!(
            recipe.contains("--out-link"),
            "just install must create local GC-root out-links"
        );
        assert!(
            recipe.contains("--version"),
            "just install must verify --version succeeds"
        );
        assert!(
            recipe.contains(".#splora-liquid"),
            "just install must build splora-liquid"
        );
        assert!(
            recipe.lines().any(|line| {
                let t = line.trim();
                t.contains(".#splora")
                    && !t.contains(".#splora-liquid")
                    && !t.contains(".#splora-http")
            }),
            "just install must build .#splora (not only splora-liquid)"
        );

        let nix_builds = continued_commands(recipe, "nix build");
        assert!(
            !nix_builds.is_empty(),
            "just install must nix build splora remotely"
        );
        for cmd in &nix_builds {
            assert!(
                !(cmd.contains("--out-link") && cmd.contains("--store")),
                "just install must not create --out-link with --store ssh-ng; local --version cannot run on a remote-store out-link"
            );
        }
        assert!(
            nix_builds.iter().any(|cmd| {
                cmd.contains("--option max-jobs 0")
                    && cmd.contains("--store")
                    && cmd.contains("--no-link")
                    && !cmd.contains("--out-link")
            }),
            "just install remote nix build must use --no-link, not --out-link with --store ssh-ng"
        );
        assert!(
            nix_builds
                .iter()
                .any(|cmd| { cmd.contains("--print-out-paths") && cmd.contains("--store") }),
            "just install must print remote out paths so nix copy --from can copy realized outputs"
        );

        assert!(
            recipe.contains("nix copy --from"),
            "just install must copy realized outputs from the remote store onto the local store with nix copy --from"
        );
        let copy_froms = continued_commands(recipe, "nix copy --from");
        assert!(
            copy_froms
                .iter()
                .any(|cmd| cmd.contains("${store}") || cmd.contains("ssh-ng://")),
            "just install nix copy --from must use the living ssh-ng store URL"
        );
        assert!(
            copy_froms.iter().all(|cmd| !cmd.contains("--derivation")),
            "just install nix copy --from copies realized outputs, not derivations"
        );

        let copy_from_pos = recipe
            .find("nix copy --from")
            .expect("just install must contain nix copy --from");
        let version_pos = recipe
            .find("--version")
            .expect("just install must verify --version");
        assert!(
            copy_from_pos < version_pos,
            "just install must nix copy --from before local --version"
        );

        let after_copy = &recipe[copy_from_pos..version_pos];
        let local_out_link = continued_commands(after_copy, "nix build")
            .iter()
            .any(|cmd| cmd.contains("--out-link") && !cmd.contains("--store"));
        let add_root = after_copy.contains("nix-store --add-root");
        assert!(
            local_out_link || add_root,
            "just install must pin local --out-link or nix-store --add-root after nix copy --from and before --version"
        );
        assert!(
            recipe.contains("${state_dir}splora/bin/splora")
                && recipe.contains("${state_dir}splora-liquid/bin/splora"),
            "just install must run --version on the local state_dir binaries"
        );
    }

    /// Quoted `RUSTSEC-YYYY-NNNN` strings on non-comment lines of audit and
    /// deny policy files. Comments that name an id without quotes are not
    /// ignore entries.
    fn quoted_rustsec_ignore_ids(text: &str) -> Vec<String> {
        let mut ids = Vec::new();
        for line in text.lines() {
            if line.trim_start().starts_with('#') {
                continue;
            }
            let bytes = line.as_bytes();
            let mut i = 0;
            while i < bytes.len() {
                if bytes[i] == b'"'
                    && let Some(end) = bytes[i + 1..].iter().position(|&b| b == b'"')
                {
                    let inner = &line[i + 1..i + 1 + end];
                    if is_rustsec_advisory_id(inner) {
                        ids.push(inner.to_string());
                    }
                    i += 1 + end + 1;
                    continue;
                }
                i += 1;
            }
        }
        ids
    }

    fn is_rustsec_advisory_id(s: &str) -> bool {
        let rest = match s.strip_prefix("RUSTSEC-") {
            Some(rest) => rest,
            None => return false,
        };
        let mut parts = rest.split('-');
        matches!(
            (parts.next(), parts.next(), parts.next()),
            (Some(year), Some(num), None)
                if year.len() == 4
                    && year.chars().all(|c| c.is_ascii_digit())
                    && !num.is_empty()
                    && num.chars().all(|c| c.is_ascii_digit())
        )
    }

    fn collect_audit_and_deny_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if path.is_dir() {
                if name == "target"
                    || name == ".git"
                    || name == "node_modules"
                    || name == "electrs_data"
                {
                    continue;
                }
                collect_audit_and_deny_files(&path, out);
            } else if name == "audit.toml" || name == "cargo-deny.toml" || name == "deny.toml" {
                out.push(path);
            }
        }
    }

    /// Named contract: non-paste `RUSTSEC-` ignores may live only in
    /// `frontend/native/.cargo/audit.toml` and
    /// `frontend/native/cargo-deny.toml`. The native deny file may be
    /// missing; if it exists, it is the only other allowed location.
    /// Root (and every other policy file) may ignore paste
    /// (`RUSTSEC-2024-0436`) only.
    #[test]
    fn non_paste_rustsec_ignores_only_in_native_audit_and_deny() {
        const PASTE: &str = "RUSTSEC-2024-0436";
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        collect_audit_and_deny_files(root, &mut files);
        assert!(
            !files.is_empty(),
            "expected audit.toml / cargo-deny.toml under the repo root"
        );
        let mut extra = Vec::new();
        for path in files {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(path.as_path())
                .to_string_lossy()
                .replace('\\', "/");
            let native_ok = rel == "frontend/native/.cargo/audit.toml"
                || rel == "frontend/native/cargo-deny.toml";
            if native_ok {
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
            for id in quoted_rustsec_ignore_ids(&text) {
                if id != PASTE {
                    extra.push(format!("{rel}: {id}"));
                }
            }
        }
        assert!(
            extra.is_empty(),
            "non-paste RUSTSEC- ignores must live only in frontend/native/.cargo/audit.toml and frontend/native/cargo-deny.toml; extra: {}",
            extra.join("; ")
        );
    }

    /// Named contract: CLI cache default stays 24. The module default
    /// matches that 24 unless the operator sets more. REST does not
    /// require 4096. Indexer argv still passes `--db-block-cache-mb`.
    #[test]
    fn cli_db_block_cache_default_24_module_24() {
        let help = clap_long_help();
        assert!(help.contains("CLI default 24"));
        let parsed = super::Config::indexer_clap_app()
            .try_get_matches_from(vec!["splora"])
            .expect("indexer clap parses with no argv");
        assert_eq!(
            parsed
                .get_one::<String>("db_block_cache_mb")
                .map(String::as_str),
            Some("24")
        );
        let module = include_str!("../nix/module.nix");
        assert!(module.contains("dbBlockCacheMb"));
        assert!(module.contains("default = 24"));
        assert!(!module.contains("default = 4096"));
        assert!(module.contains("\"--db-block-cache-mb\""));
        assert!(module.contains("(toString inst.dbBlockCacheMb)"));
    }

    /// Named contract: remote JSON-RPC omits --daemon-dir, passes
    /// --jsonrpc-import, cookie path only, never cookie bytes.
    #[test]
    fn nixos_remote_jsonrpc_import_omits_local_datadir() {
        let module = include_str!("../nix/module.nix");
        let flake = include_str!("../flake.nix");
        assert!(module.contains("jsonrpcImport"));
        assert!(module.contains("\"--jsonrpc-import\""));
        assert!(module.contains("publicHealth"));
        assert!(module.contains("\"--public-health\""));
        assert!(module.contains("types.nullOr types.str"));
        assert!(
            module.contains("remote mode (daemonDir = null) requires cookieFile and daemonRpcAddr")
        );
        assert!(module.contains("optionals (inst.daemonDir != null)"));
        assert!(module.contains("optional (inst.daemonDir != null) inst.daemonDir"));
        assert!(module.contains("--cookie-file"));
        assert!(!module.contains("USER:PASSWORD"));
        assert!(flake.contains("nixosRemoteJsonrpcImport"));
        assert!(flake.contains("jsonrpcImport = true"));
        assert!(flake.contains("daemonRpcAddr = \"10.0.0.1:8332\""));
        assert!(flake.contains("cookieFile = \"/run/bitcoind/.cookie\""));
        assert!(flake.contains("daemonDir = null"));
        assert!(flake.contains("!(lib.hasInfix \"--daemon-dir\" remoteStart)"));
        assert!(flake.contains("!(lib.any (p: p == \"/var/lib/bitcoind\") remoteReadOnly)"));
        assert!(flake.contains("!(lib.hasInfix \"USER:PASSWORD\" remoteStart)"));
    }

    /// Named contract: queue TCP plus the default unix socket must fail
    /// the NixOS assertion (not clap at unit start).
    #[test]
    fn nixos_queue_listen_and_socket_file_are_exclusive() {
        let module = include_str!("../nix/module.nix");
        assert!(module.contains("!(cfg.queueEnable && queueHasSocket && queueHasListen)"));
        assert!(module.contains("TCP needs queueSocketFile = null"));
        let flake = include_str!("../flake.nix");
        assert!(flake.contains("evalQueueListenWithDefaultSocket"));
        assert!(flake.contains("nixosQueueListenXorSocket"));
        assert!(flake.contains("queueListen = \"127.0.0.1:18493\""));
    }

    /// popular-scripts stdout is isolated from the allowlist parent.
    #[test]
    fn popular_scripts_output_dir_is_not_allowlist_parent() {
        let module = include_str!("../nix/module.nix");
        assert!(
            module.contains("default = \"/var/lib/splora/popular-scripts/popular-scripts.txt\"")
        );
        assert!(module.contains("dirOf cfg.popularScripts.outputFile"));
        assert!(
            !module.contains("default = \"/var/lib/splora/popular-scripts.txt\""),
            "do not write popular-scripts into the allowlist parent"
        );
        let allow_parent = std::path::Path::new("/var/lib/splora/allow-npubs")
            .parent()
            .unwrap();
        let out_parent =
            std::path::Path::new("/var/lib/splora/popular-scripts/popular-scripts.txt")
                .parent()
                .unwrap();
        assert_ne!(allow_parent, out_parent);
    }

    /// Named contract: appliance bitcoind is Bitcoin Core 32.2 from
    /// `nix/bitcoind.nix`, not 31.1. Hash is the verified bitcoincore.org
    /// SHA-256 (hex or Nix SRI).
    #[test]
    fn bitcoind_package_is_core_32_2() {
        let src = include_str!("../nix/bitcoind.nix");
        assert!(
            src.contains("version = \"32.2\""),
            "nix/bitcoind.nix must pin version 32.2"
        );
        assert!(
            src.contains("690b67bddadc5e86f12b375b23524f55d33608d39278d0d0e5391af59d19bc6b")
                || src.contains("sha256-aQtnvdrcXobxKzdbI1JPVdM2CNOSeNDQ5Tka9Z0ZvGs="),
            "nix/bitcoind.nix must pin the verified Core 32.2 SHA-256"
        );
        assert!(
            !src.contains("version = \"31.1\""),
            "nix/bitcoind.nix must not pin Core 31.1"
        );
    }

    /// Named contract: bitcoind links system `pkgs.secp256k1` via
    /// `WITH_SYSTEM_LIBSECP256K1`. The 31.1 patch file is not the living pin.
    #[test]
    fn bitcoind_package_links_system_libsecp256k1() {
        let src = include_str!("../nix/bitcoind.nix");
        assert!(
            src.contains("(lib.cmakeBool \"WITH_SYSTEM_LIBSECP256K1\" true)"),
            "nix/bitcoind.nix must set WITH_SYSTEM_LIBSECP256K1 true"
        );
        assert!(
            src.lines().any(|line| line.trim() == "secp256k1"),
            "nix/bitcoind.nix buildInputs must include secp256k1"
        );
        assert!(
            !src.contains("bitcoin-31.1-with-system-libsecp256k1.patch"),
            "nix/bitcoind.nix must not apply the Core 31.1 secp patch"
        );
    }

    fn config_from_argv(args: &[&str]) -> super::Config {
        let m = super::Config::indexer_clap_app()
            .try_get_matches_from(args)
            .expect("indexer clap parses argv");
        super::Config::from_matches(&m, false)
    }

    /// Clap omits `--network` as `"mainnet"` via `unwrap_or`. Under
    /// `--features liquid` that name panics in `Network::from`. These
    /// blocks_dir tests pass `--network liquid` so Config is built and
    /// the join asserts run.
    fn config_from_blocks_dir_argv(rest: &[&str]) -> super::Config {
        let mut args = vec!["splora"];
        #[cfg(feature = "liquid")]
        args.extend_from_slice(&["--network", "liquid"]);
        args.extend_from_slice(rest);
        config_from_argv(&args)
    }

    /// Named contract: `--network testnet5` selects Testnet5 and RPC 18352.
    #[cfg(not(feature = "liquid"))]
    #[test]
    fn testnet5_network_from_cli() {
        let cfg = config_from_argv(&[
            "splora",
            "--network",
            "testnet5",
            "--daemon-dir",
            "/tmp/splora-testnet5-cli",
        ]);
        assert_eq!(cfg.network_type, crate::chain::Network::from("testnet5"));
        assert_eq!(cfg.daemon_rpc_addr.port(), 18352);
        assert_eq!(super::TESTNET5_RPC_PORT, 18352);
        assert_eq!(cfg.daemon_rpc_addr.port(), super::TESTNET5_RPC_PORT);
        assert_eq!(cfg.http_addr.port(), super::TESTNET5_HTTP_PORT);
        assert_eq!(cfg.electrum_rpc_addr.port(), super::TESTNET5_ELECTRUM_PORT);
    }

    /// Named contract: `--network xbt` selects XBT and RPC 28332. P2P is
    /// 28333. HTTP 3006 and Electrum 50006 stay. Ports are clear of
    /// 8332-8335 and every other net's P2P+1.
    #[cfg(not(feature = "liquid"))]
    #[test]
    fn xbt_network_from_cli() {
        assert_eq!(super::XBT_P2P_PORT, 28333);
        assert_eq!(super::XBT_RPC_PORT, 28332);
        assert_eq!(super::XBT_HTTP_PORT, 3006);
        assert_eq!(super::XBT_ELECTRUM_PORT, 50006);

        let cfg = config_from_argv(&[
            "splora",
            "--network",
            "xbt",
            "--daemon-dir",
            "/tmp/splora-xbt-cli",
        ]);
        assert_eq!(cfg.network_type, crate::chain::Network::from("xbt"));
        assert_eq!(cfg.daemon_rpc_addr.port(), 28332);
        assert_eq!(cfg.daemon_rpc_addr.port(), super::XBT_RPC_PORT);
        assert_eq!(cfg.http_addr.port(), 3006);
        assert_eq!(cfg.electrum_rpc_addr.port(), 50006);

        for port in [super::XBT_P2P_PORT, super::XBT_RPC_PORT] {
            assert!(
                !(8332..=8335).contains(&port),
                "XBT port {port} must be clear of 8332-8335"
            );
        }
        let other_p2p_plus_one = [8334u16, 18334, 18354, 38334, 48334];
        assert!(
            !other_p2p_plus_one.contains(&super::XBT_P2P_PORT)
                && !other_p2p_plus_one.contains(&super::XBT_RPC_PORT),
            "XBT ports must not collide with another net's P2P+1"
        );
    }

    /// Named contract: Testnet5 Clap defaults are frozen (P2P 18353, RPC
    /// 18352, HTTP 3005, Electrum 40005, monitoring 55224). Signet keeps
    /// its existing ports; HTTP 307 to mutinynet is http_front, not here.
    #[cfg(not(feature = "liquid"))]
    #[test]
    fn config_testnet5_default_ports_are_frozen() {
        assert_eq!(super::TESTNET5_P2P_PORT, 18353);
        assert_eq!(super::TESTNET5_RPC_PORT, 18352);
        assert_eq!(super::TESTNET5_HTTP_PORT, 3005);
        assert_eq!(super::TESTNET5_ELECTRUM_PORT, 40005);
        assert_eq!(super::TESTNET5_MONITORING_PORT, 55224);

        let cfg = config_from_argv(&[
            "splora",
            "--network",
            "testnet5",
            "--daemon-dir",
            "/tmp/splora-testnet5-daemon",
        ]);
        assert_eq!(cfg.network_type, crate::chain::Network::from("testnet5"));
        assert_eq!(cfg.daemon_rpc_addr.port(), super::TESTNET5_RPC_PORT);
        assert_eq!(cfg.http_addr.port(), super::TESTNET5_HTTP_PORT);
        assert_eq!(cfg.electrum_rpc_addr.port(), super::TESTNET5_ELECTRUM_PORT);
        assert_eq!(cfg.monitoring_addr.port(), super::TESTNET5_MONITORING_PORT);
        assert_eq!(
            cfg.daemon_dir,
            std::path::PathBuf::from("/tmp/splora-testnet5-daemon/testnet5"),
            "bitcoind -testnet5 / -chain=testnet5 uses datadir subdir testnet5"
        );
        assert_eq!(
            cfg.blocks_dir,
            std::path::PathBuf::from("/tmp/splora-testnet5-daemon/testnet5/blocks")
        );

        let signet = config_from_argv(&[
            "splora",
            "--network",
            "signet",
            "--daemon-dir",
            "/tmp/splora-signet-daemon",
        ]);
        assert_eq!(signet.daemon_rpc_addr.port(), 38332);
        assert_eq!(signet.http_addr.port(), 3003);
        assert_eq!(signet.electrum_rpc_addr.port(), 60601);
        assert_eq!(signet.monitoring_addr.port(), 54224);
        assert_eq!(
            signet.daemon_dir,
            std::path::PathBuf::from("/tmp/splora-signet-daemon/signet")
        );
    }

    /// Named contract: XBT Clap defaults are frozen (P2P 28333, RPC 28332,
    /// HTTP 3006, Electrum 50006, monitoring 6224). Mainnet-like datadir
    /// (no extra Core nested subdir).
    #[cfg(not(feature = "liquid"))]
    #[test]
    fn config_xbt_default_ports_are_frozen() {
        assert_eq!(super::XBT_P2P_PORT, 28333);
        assert_eq!(super::XBT_RPC_PORT, 28332);
        assert_eq!(super::XBT_HTTP_PORT, 3006);
        assert_eq!(super::XBT_ELECTRUM_PORT, 50006);
        assert_eq!(super::XBT_MONITORING_PORT, 6224);

        let cfg = config_from_argv(&[
            "splora",
            "--network",
            "xbt",
            "--daemon-dir",
            "/tmp/splora-xbt-daemon",
        ]);
        assert_eq!(cfg.network_type, crate::chain::Network::from("xbt"));
        assert_eq!(cfg.daemon_rpc_addr.port(), super::XBT_RPC_PORT);
        assert_eq!(cfg.http_addr.port(), super::XBT_HTTP_PORT);
        assert_eq!(cfg.electrum_rpc_addr.port(), super::XBT_ELECTRUM_PORT);
        assert_eq!(cfg.monitoring_addr.port(), super::XBT_MONITORING_PORT);
        assert_eq!(
            cfg.daemon_dir,
            std::path::PathBuf::from("/tmp/splora-xbt-daemon")
        );
        assert_eq!(
            cfg.blocks_dir,
            std::path::PathBuf::from("/tmp/splora-xbt-daemon/blocks")
        );
    }

    /// Named contract: default --blocks-dir is daemon_dir.join("blocks").
    #[test]
    fn config_default_blocks_dir_is_daemon_dir_join_blocks() {
        let cfg = config_from_blocks_dir_argv(&["--daemon-dir", "/tmp/splora-default-blocks"]);
        assert_eq!(
            cfg.blocks_dir,
            cfg.daemon_dir.join("blocks"),
            "default blocks_dir must be daemon_dir.join(\"blocks\")"
        );
        #[cfg(not(feature = "liquid"))]
        assert_eq!(
            cfg.blocks_dir,
            std::path::PathBuf::from("/tmp/splora-default-blocks/blocks")
        );
        #[cfg(feature = "liquid")]
        assert_eq!(
            cfg.blocks_dir,
            std::path::PathBuf::from("/tmp/splora-default-blocks/liquidv1/blocks")
        );
    }

    /// Named contract: explicit --blocks-dir overrides the default join.
    #[test]
    fn config_explicit_blocks_dir_overrides_default() {
        let cfg = config_from_blocks_dir_argv(&[
            "--daemon-dir",
            "/tmp/splora-explicit-daemon",
            "--blocks-dir",
            "/tmp/splora-explicit-blocks",
        ]);
        assert_eq!(
            cfg.blocks_dir,
            std::path::PathBuf::from("/tmp/splora-explicit-blocks")
        );
        assert_ne!(cfg.blocks_dir, cfg.daemon_dir.join("blocks"));
    }

    /// Named contract: --features liquid uses liquidv1 under daemon-dir
    /// and blocks as daemon_dir.join("blocks").
    #[cfg(feature = "liquid")]
    #[test]
    fn config_liquid_blocks_dir_with_features_liquid() {
        let cfg = config_from_argv(&[
            "splora",
            "--network",
            "liquid",
            "--daemon-dir",
            "/tmp/splora-liquid-daemon",
        ]);
        assert_eq!(
            cfg.daemon_dir,
            std::path::PathBuf::from("/tmp/splora-liquid-daemon/liquidv1")
        );
        assert_eq!(
            cfg.blocks_dir,
            std::path::PathBuf::from("/tmp/splora-liquid-daemon/liquidv1/blocks")
        );
        assert_eq!(cfg.blocks_dir, cfg.daemon_dir.join("blocks"));
    }

    /// Named contract: xor.dat sits next to blk*.dat under Config.blocks_dir.
    #[test]
    fn config_xor_dat_is_read_from_custom_blocks_dir() {
        let tmp = tempfile::tempdir().expect("temp blocks dir");
        let blocks = tmp.path();
        let xor_bytes = [0x11u8, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
        std::fs::write(blocks.join("xor.dat"), xor_bytes).expect("write xor.dat");
        std::fs::write(blocks.join("blk00000.dat"), b"ABCDEFGH").expect("write blk*.dat");

        let cfg = config_from_blocks_dir_argv(&[
            "--daemon-dir",
            "/tmp/splora-xor-daemon",
            "--blocks-dir",
            blocks.to_str().expect("utf-8 blocks dir"),
        ]);
        assert_eq!(cfg.blocks_dir, blocks);
        assert!(
            cfg.blocks_dir.join("xor.dat").is_file(),
            "xor.dat must sit under Config.blocks_dir"
        );
        assert!(
            cfg.blocks_dir.join("blk00000.dat").is_file(),
            "blk*.dat must sit under Config.blocks_dir next to xor.dat"
        );
        let xor_key = std::fs::read(cfg.blocks_dir.join("xor.dat")).expect("xor.dat exists");
        assert_eq!(xor_key, xor_bytes);
    }

    /// Named contract: nix/bitcoind.nix default x86-64 is -march=x86-64-v3
    /// when gcc.arch is unset. Forbids -march=native.
    #[test]
    fn bitcoind_package_cpu_flags_default_x86_64_v3() {
        let src = include_str!("../nix/bitcoind.nix");
        assert!(
            src.contains("NIX_CFLAGS_COMPILE"),
            "nix/bitcoind.nix must set NIX_CFLAGS_COMPILE"
        );
        assert!(
            src.contains("NIX_CXXFLAGS_COMPILE"),
            "nix/bitcoind.nix must set NIX_CXXFLAGS_COMPILE"
        );
        assert!(
            src.contains("-march=x86-64-v3"),
            "nix/bitcoind.nix default x86-64 must be -march=x86-64-v3"
        );
        assert!(
            src.contains("forbids -march=native"),
            "nix/bitcoind.nix must contain a forbid for -march=native"
        );
        assert!(
            src.contains("lib.hasInfix \"native\""),
            "nix/bitcoind.nix must reject gcc.arch native"
        );
    }

    /// Named contract: nix/bitcoind.nix inherits stdenv.hostPlatform.gcc.arch
    /// when set. Overlay callPackage supplies the consuming host gcc.arch.
    #[test]
    fn bitcoind_package_cpu_flags_inherit_gcc_arch() {
        let src = include_str!("../nix/bitcoind.nix");
        assert!(
            src.contains("stdenv.hostPlatform.gcc.arch"),
            "nix/bitcoind.nix must inherit stdenv.hostPlatform.gcc.arch"
        );
        assert!(
            src.contains("-march=${gccArch}"),
            "nix/bitcoind.nix must pass gcc.arch into -march"
        );
        let flake = include_str!("../flake.nix");
        assert!(
            flake.contains("callPackage ./nix/bitcoind.nix"),
            "flake.nix must callPackage ./nix/bitcoind.nix"
        );
        assert!(
            flake.contains("final.callPackage ./nix/bitcoind.nix"),
            "overlays.default must use final.callPackage ./nix/bitcoind.nix so the consuming host gcc.arch is supplied"
        );
    }

    /// Named contract: aarch64-linux gets no x86 -march.
    #[test]
    fn bitcoind_package_cpu_flags_aarch64_has_no_x86_march() {
        let src = include_str!("../nix/bitcoind.nix");
        assert!(
            src.contains("stdenv.hostPlatform.isAarch64"),
            "nix/bitcoind.nix must branch on isAarch64"
        );
        assert!(
            src.contains("else if stdenv.hostPlatform.isAarch64 then"),
            "aarch64 must take an explicit branch before the x86-64-v3 default"
        );
        let aarch64_empty = src
            .split("stdenv.hostPlatform.isAarch64 then")
            .nth(1)
            .expect("aarch64 branch body");
        let aarch64_body = aarch64_empty.split("else if").next().expect("aarch64 body");
        assert!(
            aarch64_body.contains("\"\""),
            "aarch64-linux must set empty NIX_*FLAGS, not -march=x86-64"
        );
        assert!(
            !aarch64_body.contains("-march=x86-64"),
            "aarch64-linux must not receive -march=x86-64"
        );
    }

    fn debug_redact_test_config() -> super::Config {
        super::Config {
            log: crate::stderr_log::new(),
            #[cfg(not(feature = "liquid"))]
            network_type: crate::chain::Network::Regtest,
            #[cfg(feature = "liquid")]
            network_type: crate::chain::Network::LiquidRegtest,
            magic: None,
            db_path: std::path::PathBuf::from("/tmp/db"),
            daemon_dir: std::path::PathBuf::from("/tmp/daemon"),
            blocks_dir: std::path::PathBuf::from("/tmp/blocks"),
            daemon_rpc_addr: "127.0.0.1:18443".parse().unwrap(),
            cookie: None,
            cookie_file: None,
            electrum_rpc_addr: "127.0.0.1:50001".parse().unwrap(),
            http_addr: "127.0.0.1:3000".parse().unwrap(),
            http_socket_file: None,
            rpc_socket_file: None,
            monitoring_addr: "127.0.0.1:4224".parse().unwrap(),
            jsonrpc_import: false,
            light_mode: false,
            main_loop_delay: 500,
            address_search: false,
            index_unspendables: false,
            enable_mining_rest: false,
            prices_url: None,
            lnd_rest_url: None,
            lnd_macaroon_path: None,
            lnd_tls_cert_path: None,
            db_block_cache_mb: 24,
            db_parallelism: 2,
            cors: None,
            precache_scripts: None,
            precache_threads: 1,
            utxos_limit: 500,
            electrum_txs_limit: 500,
            electrum_banner: String::new(),
            mempool_backlog_stats_ttl: 10,
            mempool_recent_txs_size: 10,
            rest_default_block_limit: 10,
            rest_default_chain_txs_per_page: 25,
            rest_default_max_mempool_txs: 50,
            rest_default_max_address_summary_txs: 5000,
            rest_max_mempool_page_size: 1000,
            rest_max_mempool_txid_page_size: 10000,
            electrum_max_line_size: 65536,
            electrum_max_subscriptions: 100,
            electrum_max_clients: 100,
            electrum_idle_timeout: 60,
            electrum_haproxy_depth: 0,
            electrum_connections_per_client: 1,
            electrum_public_hosts: None,
            allow_npubs_file: None,
            postgres_url: None,
            migrate_allow_npubs: None,
            migrate_queue_file: None,
            public_health: false,
            #[cfg(feature = "liquid")]
            parent_network: bitcoin::Network::Regtest,
            #[cfg(feature = "liquid")]
            asset_db_path: None,
            #[cfg(feature = "electrum-discovery")]
            electrum_announce: false,
            #[cfg(feature = "electrum-discovery")]
            tor_proxy: None,
        }
    }

    /// Named contract: Config Debug redacts cookie credentials.
    #[test]
    fn config_debug_redacts_cookie_credentials() {
        let mut cfg = debug_redact_test_config();
        cfg.cookie = Some("rpcuser:supersecretpassword".to_string());
        let rendered = format!("{cfg:?}");
        assert!(
            rendered.contains("\"<redacted>\""),
            "cookie Debug must contain quoted <redacted>, got {rendered}"
        );
        assert!(
            !rendered.contains("supersecretpassword"),
            "cookie Debug must not leak the password, got {rendered}"
        );
        cfg.cookie = None;
        assert!(
            format!("{cfg:?}").contains("cookie: None"),
            "None cookie must print cookie: None"
        );
    }

    /// Named contract: Config Debug redacts postgres_url. cookie stays None
    /// so the two secrets are distinct.
    #[test]
    fn config_debug_redacts_postgres_url() {
        let mut cfg = debug_redact_test_config();
        cfg.cookie = None;
        cfg.postgres_url = Some("postgres://user:secret@127.0.0.1/splora".to_string());
        let rendered = format!("{cfg:?}");
        assert!(
            rendered.contains("\"<redacted>\""),
            "postgres_url Debug must contain quoted <redacted>, got {rendered}"
        );
        assert!(
            !rendered.contains("secret@"),
            "postgres_url Debug must not leak secret@, got {rendered}"
        );
        assert!(
            !rendered.contains("postgres://user:secret@127.0.0.1/splora"),
            "postgres_url Debug must not leak the raw URL, got {rendered}"
        );
    }
}
