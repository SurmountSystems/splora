use crate::stderr_log;
use clap::{Arg, ArgAction, Command};
use dirs::home_dir;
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

#[derive(Debug, Clone)]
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

        let network_name = clap_opt(&m, "network").unwrap_or("mainnet");
        let network_type = Network::from(network_name);
        let magic: Option<u32> = clap_opt(&m, "magic")
            .filter(|s| !s.is_empty())
            .map(|s| u32::from_str_radix(s, 16).expect("invalid network magic"));
        let db_dir = Path::new(clap_opt(&m, "db_dir").unwrap_or("./db"));
        let db_path = db_dir.join(network_name);

        #[cfg(feature = "liquid")]
        let parent_network = clap_opt(&m, "parent_network")
            .map(|s| s.parse().expect("invalid parent network"))
            .unwrap_or_else(|| match network_type {
                Network::Liquid => BNetwork::Bitcoin,
                // XXX liquid testnet/regtest don't have a parent chain
                Network::LiquidTestnet | Network::LiquidRegtest => BNetwork::Regtest,
            });

        #[cfg(feature = "liquid")]
        let asset_db_path = clap_opt(&m, "asset_db_path").map(PathBuf::from);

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
            Network::Regtest => 60401,
            #[cfg(not(feature = "liquid"))]
            Network::Signet => 60601,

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

            #[cfg(feature = "liquid")]
            Network::Liquid => 34224,
            #[cfg(feature = "liquid")]
            Network::LiquidTestnet => 44324,
            #[cfg(feature = "liquid")]
            Network::LiquidRegtest => 44224,
        };

        let daemon_rpc_addr: SocketAddr = str_to_socketaddr(
            clap_opt(&m, "daemon_rpc_addr")
                .unwrap_or(&format!("127.0.0.1:{}", default_daemon_port)),
            "Bitcoin RPC",
        );
        let electrum_rpc_addr: SocketAddr = str_to_socketaddr(
            clap_opt(&m, "electrum_rpc_addr")
                .unwrap_or(&format!("127.0.0.1:{}", default_electrum_port)),
            "Electrum RPC",
        );
        let http_addr: SocketAddr = str_to_socketaddr(
            clap_opt(&m, "http_addr").unwrap_or(&format!("127.0.0.1:{}", default_http_port)),
            "HTTP Server",
        );

        let http_socket_file: Option<PathBuf> = clap_opt(&m, "http_socket_file").map(PathBuf::from);
        let rpc_socket_file: Option<PathBuf> = clap_opt(&m, "rpc_socket_file").map(PathBuf::from);
        let monitoring_addr: SocketAddr = str_to_socketaddr(
            clap_opt(&m, "monitoring_addr")
                .unwrap_or(&format!("127.0.0.1:{}", default_monitoring_port)),
            "Prometheus monitoring",
        );

        let mut daemon_dir = clap_opt(&m, "daemon_dir")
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
            Network::Regtest => daemon_dir.push("regtest"),
            #[cfg(not(feature = "liquid"))]
            Network::Signet => daemon_dir.push("signet"),

            #[cfg(feature = "liquid")]
            Network::Liquid => daemon_dir.push("liquidv1"),
            #[cfg(feature = "liquid")]
            Network::LiquidTestnet => daemon_dir.push("liquidtestnet"),
            #[cfg(feature = "liquid")]
            Network::LiquidRegtest => daemon_dir.push("liquidregtest"),
        }
        let blocks_dir = clap_opt(&m, "blocks_dir")
            .map(PathBuf::from)
            .unwrap_or_else(|| daemon_dir.join("blocks"));
        let cookie = clap_opt(&m, "cookie").map(|s| s.to_owned());

        let electrum_banner = clap_opt(&m, "electrum_banner")
            .map_or_else(|| format!("Welcome to {}", *VERSION_STRING), |s| s.into());

        #[cfg(feature = "electrum-discovery")]
        let electrum_public_hosts = clap_opt(&m, "electrum_public_hosts")
            .map(|s| serde_json::from_str(s).expect("invalid --electrum-public-hosts"));
        #[cfg(not(feature = "electrum-discovery"))]
        let electrum_public_hosts: Option<crate::electrum::ServerHosts> = None;

        let mut log = stderr_log::new();
        log.verbosity(m.get_count("verbosity") as usize);
        log.timestamp(if m.get_flag("timestamp") {
            stderr_log::Timestamp::Millisecond
        } else {
            stderr_log::Timestamp::Off
        });
        log.init().expect("logging initialization failed");
        let config = Config {
            log,
            network_type,
            magic,
            db_path,
            daemon_dir,
            blocks_dir,
            daemon_rpc_addr,
            cookie,
            cookie_file: clap_opt(&m, "cookie_file").map(PathBuf::from),
            utxos_limit: clap_parse(&m, "utxos_limit"),
            electrum_rpc_addr,
            electrum_txs_limit: clap_parse(&m, "electrum_txs_limit"),
            electrum_banner,
            http_addr,
            http_socket_file,
            rpc_socket_file,
            monitoring_addr,
            mempool_backlog_stats_ttl: clap_parse(&m, "mempool_backlog_stats_ttl"),
            mempool_recent_txs_size: clap_parse(&m, "mempool_recent_txs_size"),
            rest_default_block_limit: clap_parse(&m, "rest_default_block_limit"),
            rest_default_chain_txs_per_page: clap_parse(&m, "rest_default_chain_txs_per_page"),
            rest_default_max_mempool_txs: clap_parse(&m, "rest_default_max_mempool_txs"),
            rest_default_max_address_summary_txs: clap_parse(
                &m,
                "rest_default_max_address_summary_txs",
            ),
            rest_max_mempool_page_size: clap_parse(&m, "rest_max_mempool_page_size"),
            rest_max_mempool_txid_page_size: clap_parse(&m, "rest_max_mempool_txid_page_size"),
            electrum_max_line_size: clap_parse(&m, "electrum_max_line_size"),
            electrum_max_subscriptions: clap_parse(&m, "electrum_max_subscriptions"),
            electrum_max_clients: clap_parse(&m, "electrum_max_clients"),
            electrum_idle_timeout: clap_parse(&m, "electrum_idle_timeout"),
            electrum_haproxy_depth: clap_parse(&m, "electrum_haproxy_depth"),
            electrum_connections_per_client: clap_parse(&m, "electrum_connections_per_client"),
            jsonrpc_import: m.get_flag("jsonrpc_import"),
            light_mode: m.get_flag("light_mode"),
            main_loop_delay: clap_parse(&m, "main_loop_delay"),
            address_search: m.get_flag("address_search"),
            index_unspendables: m.get_flag("index_unspendables"),
            enable_mining_rest: m.get_flag("enable_mining_rest"),
            prices_url: clap_opt(&m, "prices_url").map(|s| s.to_string()),
            lnd_rest_url: clap_opt(&m, "lnd_rest_url").map(|s| s.to_string()),
            lnd_macaroon_path: clap_opt(&m, "lnd_macaroon_path").map(PathBuf::from),
            lnd_tls_cert_path: clap_opt(&m, "lnd_tls_cert_path").map(PathBuf::from),
            db_block_cache_mb: clap_parse(&m, "db_block_cache_mb"),
            db_parallelism: clap_parse(&m, "db_parallelism"),
            cors: clap_opt(&m, "cors").map(|s| s.to_string()),
            precache_scripts: clap_opt(&m, "precache_scripts").map(|s| s.to_string()),
            precache_threads: clap_opt(&m, "precache_threads").map_or_else(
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
            allow_npubs_file: clap_opt(&m, "allow_npubs_file").map(PathBuf::from),
            postgres_url: clap_opt(&m, "postgres_url").map(str::to_owned),
            migrate_allow_npubs: clap_opt(&m, "migrate_allow_npubs").map(PathBuf::from),
            migrate_queue_file: clap_opt(&m, "migrate_queue_file").map(PathBuf::from),
            public_health: m.get_flag("public_health"),
            #[cfg(feature = "electrum-discovery")]
            electrum_announce: m.get_flag("electrum_announce"),
            #[cfg(feature = "electrum-discovery")]
            tor_proxy: clap_opt(&m, "tor_proxy").map(|s| s.parse().unwrap()),
        };
        eprintln!("{:?}", config);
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
            justfile.contains(
                "ssh-ng://surmount-2?remote-program=/etc/surmount/niced-nix-daemon-stdio"
            ) && justfile.contains("--eval-store auto"),
            "justfile check-remote must use surmount-2 and --eval-store auto"
        );
        assert!(
            !justfile.contains("ssh-ng://surmount-1?"),
            "justfile must not use the surmount-1 store URL"
        );
        assert!(
            justfile.contains("/tmp/grok-oss-builder.lock"),
            "justfile must hold the file lock on surmount-2"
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
}
