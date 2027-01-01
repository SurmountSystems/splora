# Splora

**Surmount Systems Splora** is a Bitcoin and Elements chain index with a REST API, a WebSocket, and Electrum over HTTP and/or a Unix socket.

This tree forked [Mempool electrs](https://github.com/mempool/electrs). It did not fork Blockstream. Historical ancestry (oldest first) is `romanz/electrs`, then Blockstream Esplora / `Blockstream/electrs` (`new-index`), then `mempool/electrs`, then this repository. Git updates come from Mempool electrs only. Fork differences live in [FORK.md](FORK.md). Pins live in [doc/upstream-pins.md](doc/upstream-pins.md).

This tree is not the `mempool/mempool` explorer. MWCK talks to `/api/v1/ws` on this binary. You do not need `mempool/mempool`.

The Cargo crate name is `splora`. The library crate is `electrs`. The indexer source is `src/bin/electrs.rs`. Cargo ships binaries named `splora` (default-run) and `electrs` from that same source. Nix packages and the NixOS module install and start `splora`. Liquid uses the same `splora` binary name from package `splora-liquid` (`--features liquid`). Import is `splora-import`. Queue HTTP is `splora-queue`. Public TLS path routing is `splora-http`.

## Networks

`--network` names come from `src/chain.rs` (`Network::names()`). Mutinynet is not a CLI network name. One process per network. Do not share one RocksDB across chains.

**Bitcoin** (`splora`, no liquid feature): `mainnet`, `testnet` (testnet3), `testnet4`, `testnet5`, `signet`, `regtest`, and opt-in `xbt` (Bitcoin mainnet genesis, BLAKE2b headers after the split).

**Liquid** (`splora-liquid`, `--features liquid`): `liquid`, `liquidtestnet`, `liquidregtest`.

The NixOS appliance defaults five instances: mainnet, testnet3, testnet4, mutinynet, and liquid. The painted explorer switcher is those five (`Network::DEFAULT_SWITCHER`). URL routing still knows all seven nets (`Network::ALL`): the five defaults plus opt-in `testnet5` and `xbt`. Direct `/testnet5` and `/xbt` URLs parse. They return HTTP 502 only when those backends are not enabled.

Mutinynet is this appliance's signet (`--network signet --magic a5df2dcb`). Default Bitcoin signet magic is `0x0A03CF40`. Public `/signet` is HTTP 307 to `/mutinynet` and is not a backend. Bitcoin Core 32.2 [doc/files.md](https://github.com/bitcoin/bitcoin/blob/v32.2/doc/files.md) (accessed: 2026-12-30) documents `-chain=signet` or `-signet` as `path_to_datadir/signet/`. It does not document a `mutinynet/` subdirectory or a per-challenge `signet_<magic>` path. This appliance's nested `--blocks-dir` `/mnt/hdd/bitcoind/mutinynet/signet/blocks` is Core's `signet/blocks` suffix under this tree's `-blocksdir` `/mnt/hdd/bitcoind/mutinynet`.

**Opt-in (not default instances):**

- **testnet5** ([BIP 95](https://github.com/bitcoin/bips/blob/master/bip-0095.md) v1.0.0, accessed: 2026-12-29). CLI `--network testnet5` is a real indexer network. Frozen ports: P2P 18353, RPC 18352, HTTP 3005. Match public `/testnet5` before `/testnet`. Stock Bitcoin Core 32.2 has no `-testnet5` / `-chain=testnet5`. Local `bitcoind-testnet5` is off by default (`startLocalDaemon = false`). Enabling a local testnet5 daemon requires an explicit package override. Never silent Core 32.2. The chain selector is exactly `["-chain=testnet5"]`. Never both `-testnet5` and `-chain=testnet5`. Never `-testnet5` alone.
- **xbt**. CLI `--network xbt`. This tree's name for the Knots BLAKE2b mainnet fork. Bitcoin Knots **v29.5.1.knots20260508** (git commit `b4c8f9f4aa5715c98d0d550fc1395c2cc7a416f1`) implements BLAKE2b header v2 (`VERSION_HEADER_V2_FLAG` `0x80000000` in `src/primitives/block.h`, `blake2b_nokey` in `src/primitives/block.cpp`, `consensus.Blake2bHeight = 961640` in `src/kernel/chainparams.cpp`). Knots source does not name that chain XBT. Local daemon is Knots, not Core 32.2. Frozen ports: P2P 28333, RPC 28332, HTTP 3006, Electrum 50006. Public `/xbt` is a real backend. The XBT Electrum default peer list is empty until a real peer exists.

XBT shares Bitcoin mainnet magic `f9beb4d9`, genesis `000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f`, and `bc` / 0 / 5 address encodings with Core mainnet. That is a minority-chain fork (BIP-110 / RDTS split at height 961632). Replay and address confusion are real risks. "XBT" is also Bitcoin's historical ticker. This tree keeps the name as the CLI network only.

CLI `regtest` / `liquidregtest` are indexer networks. They are not default appliance instances and have no public HTTP prefix.

## Appliance daemons

Splora is the appliance. Local units keep wallet off (`-disablewallet`). There is no BDB. This tree does not pass `assumevalid`. Local Bitcoin units keep `-txindex=1` (`nix/module.nix` daemonArgv). The operator `start` script does not pass `-txindex=1`. Cookie files only. Do not put cookie contents or `USER:PASSWORD` in Nix or on argv. Every appliance local daemon (Core, Knots, Elements) also gets `-listenonion=0` so Core and Knots cannot bind `127.0.0.1:(p2p+1)` and collide.

| Daemon | Pin | Role |
| --- | --- | --- |
| Bitcoin Core | **32.2** (`nix/bitcoind.nix`; tag `v32.2`; tarball SHA-256 `690b67bddadc5e86f12b375b23524f55d33608d39278d0d0e5391af59d19bc6b`) | Default `bitcoind` for mainnet, testnet3, testnet4, and mutinynet. CVE-2026-117348 and CVE-2026-117349 are the named reason this tree left 31.1. Opt-in testnet5 does not use silent Core 32.2. |
| Elements | **23.3.4** (`nix/elementsd.nix`) | `elementsd-liquid`. |
| Bitcoin Knots | **v29.5.1.knots20260508** (`nix/bitcoind-knots.nix`; git commit `b4c8f9f4aa5715c98d0d550fc1395c2cc7a416f1`) | Opt-in xbt daemon only. This tag implements BLAKE2b header v2 on Bitcoin mainnet. Knots source does not name that chain XBT. Native `WITH_SYSTEM_LIBSECP256K1`. Do not copy the Core 32.2 secp patch. |
| DATUM Gateway | **v0.5.0beta** (`nix/datum.nix`; CONVOYMining/datum_gateway git commit `69c61a95cb941c35138c30b8d738e789ad8cdac1`) | Opt-in xbt mining. User and group `datum`. `StateDirectory = "datum"` (`/var/lib/datum`). DATUM never reads or writes `/var/lib/splora`. `datum.enable = false` keeps the unit off even when `mining.pool_address` is set. Enabling DATUM requires the `xbt` instance enabled. `mining.pool_address` is written into the DATUM JSON config. Credentials never enter the Nix store. |

Default enable starts four Core `bitcoind` units from one `bitcoindPackage` plus `elementsd-liquid`. Set instance `startLocalDaemon = false` with `daemonDir = null`, `cookieFile`, and `daemonRpcAddr` to use a remote node instead.

Packaged Core 32.2 and Knots compile with `NIX_CFLAGS_COMPILE` / `NIX_CXXFLAGS_COMPILE`. Default x86-64 is `-march=x86-64-v3` (Haswell-class). That binary SIGILL on older CPUs. To build without that arch, set `stdenv.hostPlatform.gcc.arch` to a named baseline such as `x86-64` or `x86-64-v2`. Overlay `final.callPackage` inherits that arch for Core and Knots. `-march=native` is forbidden. aarch64-linux gets no x86 `-march=` flags.

The host this is sized for has 256 GiB of RAM and about 8 TB of NVMe SAN. LSM indexes sit on NVMe (`--db-dir` under `/var/lib/splora`). The RocksDB block cache is RAM. Rust is **1.101.0**.

### HDD block storage

**Upgrade:** the default `services.splora.hddBlocksDir = "/mnt/hdd"` requires that path to be a mount. Hosts without `/mnt/hdd` as a mount must set `hddBlocksDir = null`. Move existing `/var/lib/.../blocks` onto the HDD first, or set null so `-blocksdir` stays under `/var/lib`. After upgrade, a host that still has `blk*.dat` under `/var/lib` while `/mnt/hdd` is empty or unmounted will fail closed.

`services.splora.hddBlocksDir` is `nullOr str`, default `"/mnt/hdd"` (`nix/hdd-blocks.nix` `defaultHddRoot`). `-datadir` and `-rpccookiefile` stay under `/var/lib/bitcoind/<net>` and `/var/lib/elementsd/liquid`. `--db-dir` stays under `/var/lib/splora`. Non-null `hddBlocksDir` must be an absolute path, must not be a `/nix/store` path, and must not overlap `dbDir` / `assetDbPath`. `hddBlocksDir = null` restores `-blocksdir` equal to `-datadir` under `/var/lib`. Units check `mountpoint -q` on the configured directory.

Nested indexer `--blocks-dir` at the default root (what Core 32.2 / Elements 23.3.4 append under `-blocksdir`):

| net | `--blocks-dir` |
| --- | --- |
| mainnet | `/mnt/hdd/bitcoind/mainnet/blocks` |
| testnet3 | `/mnt/hdd/bitcoind/testnet3/testnet3/blocks` |
| testnet4 | `/mnt/hdd/bitcoind/testnet4/testnet4/blocks` |
| mutinynet | `/mnt/hdd/bitcoind/mutinynet/signet/blocks` |
| liquid | `/mnt/hdd/elementsd/liquid/liquidv1/blocks` |
| testnet5 | `/mnt/hdd/bitcoind/testnet5/testnet5/blocks` |
| xbt | `/mnt/hdd/bitcoind/xbt/blocks` |

tmpfiles create nested `<net>/blocks` at mode 0750 owned by `bitcoind:bitcoind` / `elementsd:elementsd`. They do not create `/mnt/hdd` itself. They must not mkdir parents that hide an unmounted disk.

## Nix flake

`flake.nix` exports `nixosModules.splora` (`import ./nix/module.nix`) and `overlays.default`. Packages (x86_64-linux and aarch64-linux):

| Package | Aliases | Notes |
| --- | --- | --- |
| `splora` | `default` | Bitcoin-family indexer. `meta.mainProgram` is `splora`. Also installs `popular-scripts`, `splora-import`, `splora-queue`. |
| `splora-liquid` | | Liquid indexer. Cargo `--bin splora`; `meta.mainProgram` is `splora`, not `splora-liquid`. |
| `splora-http` | | TLS path-routing front. `meta.mainProgram` is `splora-http`. |
| `bitcoind` | | Bitcoin Core 32.2. Overlay uses `final.callPackage` of `nix/bitcoind.nix`. |
| `bitcoind-knots` | `knots` | Bitcoin Knots v29.5.1.knots20260508. Overlay `final.callPackage`. |
| `datum` | `datum_gateway` | DATUM Gateway v0.5.0beta. Binary is `datum_gateway`. |
| `elementsd` | | Elements 23.3.4. |

Also packaged: `rocksdbMoldLink` (ELF `NEEDED librocksdb` proof) and `getExeMainProgram`. Crane sets `useSystemRocksdb = true`. Mold stays off.

Apply `overlays.default` so `pkgs.bitcoind` and `pkgs.elementsd` are this project's Core 32.2 and Elements 23.3.4, or set `services.splora.bitcoindPackage` and `services.splora.elementsdPackage` from those packages.

## Build and check

Operator recipes in `justfile` (read at write time): `check-local`, `check-remote`, `check-remote-release`, `install`. `check-local` also runs helper `toolchain-1-101-0`. Bare `just` lists recipes.

| Recipe | What it does on disk |
| --- | --- |
| `just check-local` | Laptop cargo list: fmt, clippy, nextest, frontend crates, `cargo build --release --bin electrs`, `cargo deny --offline --locked`, `cargo audit --no-fetch`. |
| `just check-remote` | Of-record remote flake checks. Eval is `--eval-store auto` on this machine. Builds stay on the remote builder via `--store ssh-ng` and `--option max-jobs 0`. The recipe holds the **file lock** on the builder for the whole run. Do not steal that file lock. |
| `just check-remote-release` | Same store flags and file lock as `check-remote`. Copies and builds `packages.x86_64-linux.{splora,splora-liquid,splora-http,rocksdbMoldLink,getExeMainProgram,bitcoind,bitcoind-knots,datum}`. Verifies Core `bitcoind -version` contains `v32.2.0`, Knots `v29.5.1.knots20260508` with `-march=x86-64-v3` and no `-march=native` (drv flags plus `nix log` on the builder when the current captured log is a cache hit), and `datum_gateway --version` contains `v0.5.0-beta`. |
| `just install` | Realizes `.#splora` and `.#splora-liquid` on the remote builder (`--option max-jobs 0`, `--eval-store auto`, `nix copy --derivation`). Copies realized outputs onto the local store (`nix copy --from`). Pins local GC-root out-links under `${XDG_STATE_HOME:-$HOME/.local/state}/splora/` (`splora` and `splora-liquid`), tees the log to `.cache/install-*.log`, then runs `--version` on both. If a signed `nix copy --from` fails because of signatures, the recipe retries with `--no-check-sigs` as a fallback only. The recipe holds the file lock on the builder for the whole run. |

GitHub CI clippy is four feature combinations, each `--all-targets -- -D warnings`:

- `cargo clippy --all-targets -- -D warnings` (`clippyDefaultAllTargets`)
- `cargo clippy -F electrum-discovery --all-targets -- -D warnings` (`clippyElectrumDiscoveryAllTargets`)
- `cargo clippy -F liquid --all-targets -- -D warnings` (`clippyLiquidAllTargets`)
- `cargo clippy -F electrum-discovery,liquid --all-targets -- -D warnings` (`clippyElectrumDiscoveryLiquidAllTargets`)

`just check-remote` copies and builds those four flake checks. `just check-local` lists those four cargo clippy commands. Named tests: `electrum_start_without_unix_socket_does_not_bind_tcp`, `clippyDefaultAllTargets`, `clippyElectrumDiscoveryAllTargets`, `clippyLiquidAllTargets`, `clippyElectrumDiscoveryLiquidAllTargets`, `check_remote_copies_four_ci_clippy_flake_checks`, and `check_local_lists_four_ci_clippy_commands`. The four remote recipes wait more than 1800 seconds in the file-lock queue so other projects finish first; timeout or interrupt cleans the entire local and remote process tree (`remote_recipes_file_lock_wait_exceeds_other_projects`, `remote_recipes_file_lock_cleanup_kills_local_and_remote_process_tree`). The file-lock waiter reaches remote bash without a fish login shell parsing `$$` (`remote_recipes_file_lock_waiter_reaches_bash_without_fish_parsing_pid`). Tests are contracts. Changing or deleting a named test changes the contract and needs the owner's approval.

Fetch uses crates.io plus `Cargo.lock`. `just check-local` runs cargo-deny and cargo-audit. How to add a crate is in [doc/supply-chain.md](doc/supply-chain.md).

## NixOS

```nix
nixosModules.splora = import ./nix/module.nix;
```

Example (unix sockets; local appliance datadirs; five networks on by default; HDD blocks at `/mnt/hdd`):

```nix
{
  services.splora.enable = true;
}
```

That starts indexers `splora-mainnet`, `splora-testnet3`, `splora-testnet4`, `splora-mutinynet`, `splora-liquid` and daemons `bitcoind-mainnet`, `bitcoind-testnet3`, `bitcoind-testnet4`, `bitcoind-mutinynet`, `elementsd-liquid`. Living allowlist and queue default to PostgreSQL (`metadataBackend = "postgresql"`, `--postgres-url`). File CSV paths are migration inputs on that default.

Hosts without `/mnt/hdd` as a mount must set `services.splora.hddBlocksDir = null`.

Opt-in testnet5: merge `services.splora.testnet5InstanceDefaults` into `instances`, set `enable = true`, keep `startLocalDaemon = false` unless you also set an explicit testnet5-capable `bitcoindPackage`. Never silent Core 32.2. Opt-in xbt: merge `xbtInstanceDefaults` and set `enable = true`. DATUM stays off when `datum.enable` is false, even if `mining.pool_address` is set. Enabling DATUM requires the `xbt` instance enabled. `mining.pool_address` is written into the DATUM JSON under `/var/lib/datum`.

Example (one instance, remote bitcoind JSON-RPC, no local datadir, no local daemon):

```nix
{
  services.splora.enable = true;
  services.splora.instances = {
    mainnet = {
      network = "mainnet";
      jsonrpcImport = true;
      startLocalDaemon = false;
      daemonRpcAddr = "10.0.0.1:8332";
      cookieFile = "/run/bitcoind/.cookie";
      daemonDir = null;
    };
  };
}
```

That unit passes `--jsonrpc-import`, `--daemon-rpc-addr`, and `--cookie-file`. It does not pass `--daemon-dir`. It does not start `bitcoind-mainnet`. Cookie bytes never appear in the module. Optional instance `memoryMax` sets systemd `MemoryMax`.

Local daemon argv includes `-disablewallet`, `-txindex=1`, `-listenonion=0`, `-server=1`, `-rpcallowip=127.0.0.1`, `-rpcbind=127.0.0.1`, and `-rpccookiefile` under the named datadir. P2P stays on. Cookie files are group-readable by `splora` (bitcoind `-rpccookieperms=group` plus supplementary groups `bitcoind` and `elementsd`).

`RuntimeDirectory` is `splora` (`/run/splora`). Default sockets:

| Socket | Path | NixOS option |
| --- | --- | --- |
| Indexer HTTP (REST, `POST /electrum`, `/api/v1/ws`) | `/run/splora/<instance>.http.sock` | `httpSocketFile` (already this path; do not change the default to TCP) |
| Electrum newline JSON-RPC | `/run/splora/<instance>.electrum.sock` | `electrumSocketFile` (not an HTTP edge target) |
| Queue HTTP | `/run/splora/queue.sock` | `queueSocketFile` |

The edge binds Splora HTTP only at `/run/splora/<instance>.http.sock`. Electrum newline stays on `/run/splora/<instance>.electrum.sock`. The edge must not point at the Electrum socket.

TCP remains optional. Set instance `httpAddr` and `httpSocketFile = null` for indexer HTTP on a host port. Set `services.splora.queueListen` and `queueSocketFile = null` for queue TCP. The queue binary takes `--socket-file` or `--bind`, not both. The queue is unauthenticated; prefer the unix socket.

Optional `services.splora.popularScripts.enable` starts a systemd timer that runs `popular-scripts` against one instance DB.

Light mode stays off unless you pass `--lightmode`. The NixOS module does not pass it. Do not pass it for this deployment.

### CLI default vs NixOS module

CLI defaults and production module argv are allowed to differ. The binary does not secretly use NixOS numbers. Production gets those numbers because the unit passes them.

| Setting | CLI default (no flags) | NixOS production module |
| --- | --- | --- |
| HTTP | TCP `127.0.0.1` plus the per-network port, or `--http-socket-file` if set | Unix socket `/run/splora/<instance>.http.sock`. TCP only if you set instance `httpAddr` and `httpSocketFile = null`. |
| Electrum | No TCP bind. Unix socket if `--rpc-socket-file`. Else `POST /electrum` only | Unix socket `/run/splora/<instance>.electrum.sock` plus `POST /electrum` on the HTTP socket. |
| Queue | `splora-queue --bind` or `--socket-file`, not both | Own unit. Prefer `/run/splora/queue.sock`. Not on indexer `ExecStart`. |
| `--db-block-cache-mb` | **24** per DB | **24** per instance. REST does not require 4096. |
| `--db-parallelism` | **2** | **32** |
| `--lightmode` | off unless passed | off |
| `--jsonrpc-import` | off unless passed | on (`jsonrpcImport` default true) |
| Allowlist | refuses start with neither `--allow-npubs-file` nor `--postgres-url` | default PostgreSQL `--postgres-url`; files backend uses one shared `--allow-npubs-file` |
| Local bitcoind | not started by the binary | four Core units from one `bitcoindPackage`, plus `elementsd-liquid`, unless `startLocalDaemon = false` |
| Blocks dir | daemon datadir | `hddBlocksDir` default `/mnt/hdd`; `null` restores `/var/lib` |

### Surmount edge (no nginx)

There is no nginx in this tree. Do not add nginx here.

This host terminates public TLS, HTTP/2, and HTTP/3 on first-party `splora-http`. TCP ALPN is `h2` plus `http/1.1`. UDP QUIC ALPN is `h3`. QUIC is UDP, not a Unix domain socket. Do not put QUIC on a unix socket. Indexer sockets stay local cleartext HTTP/1.1. Fork law is [FORK.md](FORK.md) section 5.

| Public hop | Process | Transport |
| --- | --- | --- |
| TLS HTTP/1.1 and HTTP/2 | `splora-http` | TCP, TLS 1.3, ALPN `h2` and `http/1.1` |
| HTTP/3 | `splora-http` | UDP QUIC, TLS 1.3, ALPN `h3` |
| Indexer REST, `POST /electrum`, `/api/v1/ws` | `splora` / `splora-liquid` | Unix cleartext HTTP/1.1, `*.http.sock` |
| Electrum newline | `splora` / `splora-liquid` | Unix, `*.electrum.sock` (not an HTTP target) |

`splora-http` can run instead of surmount-server on this appliance, or in front of the same indexer sockets while surmount-server still proxies this host. `splora-http` refuses Electrum newline sockets.

Public prefixes: bare `/api` is mainnet; `/testnet`, `/testnet4`, `/testnet5`, `/mutinynet`, `/liquid`, `/xbt` go to the matching `*.http.sock`. Match `/testnet5` before `/testnet`. Public `/signet` is HTTP 307 to `/mutinynet` and does not connect a backend. Esplora REST strips `/api` so the indexer sees `/block`. `/api/v1/ws` stays `/api/v1/ws`. When `X-Forwarded-Proto` is missing, `splora-http` inserts `https` so NIP-98 `u` reconstructs as HTTPS. The painted switcher lists the five default appliance nets. Direct `/testnet5` and `/xbt` still parse and 502 when those backends are off.

Authenticated indexer HTTP uses a **NIP-98** header. Queue POST stays unauthenticated. `--public-health` (instance `publicHealth`) opens tip health only; an empty allowlist still 401s address, tx, and mempool REST.

## Allowlist, queue, and import CLI

The indexer binary has no `queue` subcommand. Writes onto the allowlist are `splora-import` only (`approve`, `reject`, `remove`). Queue HTTP is `splora-queue`. Do not put the queue on indexer HTTP. Do not pass an npub list on indexer `ExecStart`.

NixOS default `metadataBackend` is `postgresql` (tables `splora.allowed_npubs` and `splora.import_queue`, conninfo `host=/run/postgresql user=splora_meta dbname=surmount`, peer auth, no `password=`). On that default, file CSV paths are migration inputs only.

PostgreSQL (living store):

```bash
splora-import approve --postgres-url 'host=/run/postgresql user=splora_meta dbname=surmount' <npub>
splora-import reject --postgres-url 'host=/run/postgresql user=splora_meta dbname=surmount' <npub>
splora-import remove --postgres-url 'host=/run/postgresql user=splora_meta dbname=surmount' <npub>
```

Files backend (`metadataBackend = "files"`): pending queue is one line `npub,email` with no status column. Allowlist is one npub per line. The queue file must live in its own directory so the queue unit cannot write the allowlist parent.

```bash
splora-import approve --queue /var/lib/splora/queue/import-queue --allowlist /var/lib/splora/allow-npubs <npub>
splora-import reject --queue /var/lib/splora/queue/import-queue <npub>
splora-import remove --allowlist /var/lib/splora/allow-npubs <npub>
```

`splora-queue` accepts unauthenticated POST (`{npub,email}` JSON on the wire). It does not write the allowlist.

## HTTP, Electrum, and MWCK

REST and WebSocket listen on `--http-addr` (CLI default `127.0.0.1`, ports 3000/3001/3003/3004 by network, plus 3005 testnet5 and 3006 xbt) or `--http-socket-file`. MWCK connects to `/api/v1/ws` on this process. Authenticated routes include `POST /electrum` and `POST /txs/package`.

XBT REST `id` is `header_entry.hash()` (BLAKE2b for v2). `GET /block/:hash/header` returns hex of `header_entry.wire_bytes()` (328 hex characters for an XBT v2 164-byte header, 160 hex characters for an 80-byte Bitcoin header). REST JSON `version` keeps bit 31 set for XBT v2. REST `weight` is BIP141 weight of the 80-byte prefix plus transactions and excludes the extra 84 header bytes.

`POST /electrum` is one JSON-RPC 2.0 body per request (object or batch array) with the same method names as socket Electrum. It is not a wrapped TCP framer. Socket Electrum is newline JSON-RPC on `--rpc-socket-file`. Omitting `--rpc-socket-file` does not bind Electrum TCP. Electrum `electrum_header_hex` encodes `entry.wire_bytes()`: 80 bytes for Bitcoin-family networks, 80 or 164 bytes for XBT. `blockchain.block.headers` concatenates those hex strings. Standard Electrum clients cannot split concatenated XBT responses into fixed 80-byte headers. XBT clients should use REST `GET /block/:hash/header` (328 hex characters for a 164-byte XBT v2 header). The XBT Electrum default peer list is empty until a real peer exists.

## Build without Nix

Install Rust 1.101.0, a synced bitcoind (`txindex` is not required for a local run), `clang`, and `cmake`. Clap has `--db-dir`, `--allow-npubs-file`, and `--postgres-url`. The binary refuses start with neither `--allow-npubs-file` nor `--postgres-url`.

```bash
cargo run --release --bin splora -- -vvvv --daemon-dir ~/.bitcoin --allow-npubs-file ./allow-npubs
# or:
cargo run --release --bin splora -- -vvvv --daemon-dir ~/.bitcoin --postgres-url 'host=/run/postgresql user=splora_meta dbname=surmount'
# liquid:
cargo run --features liquid --release --bin splora -- -vvvv --network liquid --daemon-dir ~/.liquid --allow-npubs-file ./allow-npubs
```

Index layout is in [doc/schema.md](doc/schema.md). Historical electrs usage notes are in [doc/usage.md](doc/usage.md).

## License

Inherited electrs stays MIT ([LICENSE](LICENSE)). Novel Surmount files use the Unlicense ([UNLICENSE](UNLICENSE)).
