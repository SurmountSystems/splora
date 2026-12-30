# Splora

**Surmount Systems Splora** is a Bitcoin and Elements chain index with a REST API, a WebSocket, and Electrum over HTTP and/or a Unix socket.

This tree forked [Mempool electrs](https://github.com/mempool/electrs). It did not fork Blockstream. Historical ancestry (oldest first) is `romanz/electrs`, then Blockstream Esplora / `Blockstream/electrs` (`new-index`), then `mempool/electrs`, then this repository. Git updates come from Mempool electrs only. Fork differences live in [FORK.md](FORK.md). Pins live in [doc/upstream-pins.md](doc/upstream-pins.md).

This tree is not the `mempool/mempool` explorer. MWCK talks to `/api/v1/ws` on this binary. You do not need `mempool/mempool`.

The Cargo crate name is `splora`. The library crate is `electrs`. The indexer source is `src/bin/electrs.rs`. Cargo ships binaries named `splora` (default-run) and `electrs` from that same source. Nix packages and the NixOS module install and start `splora`. Liquid uses the same `splora` binary name from package `splora-liquid` (`--features liquid`). Import is `splora-import`. Queue HTTP is `splora-queue`. Public TLS path routing is `splora-http`.

## Networks

`--network` names come from `src/chain.rs` (`Network::names()`). Mutinynet is not a CLI network name. One process per network. Do not share one RocksDB across chains.

**Bitcoin** (`splora`, no liquid feature): `mainnet`, `testnet` (testnet3), `testnet4`, `testnet5`, `signet`, `regtest`, and opt-in `xbt` (Bitcoin mainnet genesis, BLAKE2b headers after the split).

**Liquid** (`splora-liquid`, `--features liquid`): `liquid`, `liquidtestnet`, `liquidregtest`.

The NixOS appliance defaults five instances: mainnet, testnet3, testnet4, mutinynet, and liquid. Mutinynet is this appliance's signet (`--network signet --magic a5df2dcb`). Default Bitcoin signet magic is `0x0A03CF40`. Public `/signet` is HTTP 307 to `/mutinynet` and is not a backend.

**Opt-in (not default instances):**

- **testnet5** ([BIP 95](https://github.com/bitcoin/bips/blob/master/bip-0095.md) v1.0.0, accessed: 2026-12-29). CLI `--network testnet5`. Stock Bitcoin Core 32.2 has no `-testnet5` / `-chain=testnet5`. Frozen ports: P2P 18353, RPC 18352, HTTP 3005. Match public `/testnet5` before `/testnet`.
- **xbt**. CLI `--network xbt`. Local daemon is Bitcoin Knots, not Core 32.2. Frozen ports: P2P 8334, RPC 8335, HTTP 3006. Public `/xbt` is a real backend.

CLI `regtest` / `liquidregtest` are indexer networks. They are not default appliance instances and have no public HTTP prefix.

## Appliance daemons

Splora is the appliance. Local units keep wallet off (`-disablewallet`). There is no BDB. This tree does not pass `assumevalid`. Local Bitcoin units keep `-txindex=1`. Cookie files only. Do not put cookie contents or `USER:PASSWORD` in Nix or on argv.

| Daemon | Pin | Role |
| --- | --- | --- |
| Bitcoin Core | **32.2** (`nix/bitcoind.nix`; tag `v32.2`; tarball SHA-256 `690b67bddadc5e86f12b375b23524f55d33608d39278d0d0e5391af59d19bc6b`) | Default `bitcoind` for mainnet, testnet3, testnet4, mutinynet, and opt-in testnet5. CVE-2026-117348 and CVE-2026-117349 are the named reason this tree left 31.1. |
| Elements | **23.3.3** (`nix/elementsd.nix`) | `elementsd-liquid`. |
| Bitcoin Knots | **v29.5.1.knots20260508** (`nix/bitcoind-knots.nix`; git commit `b4c8f9f4aa5715c98d0d550fc1395c2cc7a416f1`; tarball SHA-256 `1aa37d87d35657c88d96e2bf9c0a2e5adceb512e9d7938fa7db2a8582a9bda3f`) | Opt-in xbt daemon only. Native `WITH_SYSTEM_LIBSECP256K1`. Do not copy the Core 32.2 secp patch. |
| DATUM Gateway | **v0.5.0beta** (`nix/datum.nix`; CONVOYMining/datum_gateway git commit `69c61a95cb941c35138c30b8d738e789ad8cdac1`; tarball SHA-256 `c623e8b95276147d4550c5adc84df07fb46d7b3660c5ae02975d2dd986e90ca4`) | Opt-in xbt mining. Stays off until `services.splora.mining.pool_address` is a non-empty string. Credentials never enter the Nix store. |

Default enable starts four Core `bitcoind` units from one `bitcoindPackage` plus `elementsd-liquid`. Set instance `startLocalDaemon = false` with `daemonDir = null`, `cookieFile`, and `daemonRpcAddr` to use a remote node instead.

Packaged Core 32.2 and Knots compile with `NIX_CFLAGS_COMPILE` / `NIX_CXXFLAGS_COMPILE`. Default x86-64 is `-march=x86-64-v3`. When `stdenv.hostPlatform.gcc.arch` is set, inherit that arch. `-march=native` is forbidden. aarch64-linux gets no x86 `-march=` flags.

The host this is sized for has 256 GiB of RAM and about 8 TB of NVMe SAN. LSM indexes sit on NVMe (`--db-dir` under `/var/lib/splora`). The RocksDB block cache is RAM. Rust is **1.101.0**.

### HDD block storage

`services.splora.hddBlocksDir` is `nullOr str`, default `"/mnt/hdd"` (`nix/hdd-blocks.nix` `defaultHddRoot`). `-datadir` and `-rpccookiefile` stay under `/var/lib/bitcoind/<net>` and `/var/lib/elementsd/liquid`. `--db-dir` stays under `/var/lib/splora`. Non-null `hddBlocksDir` must be an absolute path, must not be a `/nix/store` path, and must not overlap `dbDir` / `assetDbPath`. `hddBlocksDir = null` restores `-blocksdir` equal to `-datadir` under `/var/lib`.

Nested indexer `--blocks-dir` at the default root (what Core 32.2 / Elements 23.3.3 append under `-blocksdir`):

| net | `--blocks-dir` |
| --- | --- |
| mainnet | `/mnt/hdd/bitcoind/mainnet/blocks` |
| testnet3 | `/mnt/hdd/bitcoind/testnet3/testnet3/blocks` |
| testnet4 | `/mnt/hdd/bitcoind/testnet4/testnet4/blocks` |
| mutinynet | `/mnt/hdd/bitcoind/mutinynet/signet/blocks` |
| liquid | `/mnt/hdd/elementsd/liquid/liquidv1/blocks` |
| testnet5 | `/mnt/hdd/bitcoind/testnet5/testnet5/blocks` |
| xbt | `/mnt/hdd/bitcoind/xbt/blocks` |

tmpfiles create nested `<net>/blocks` at mode 0750 owned by `bitcoind:bitcoind` / `elementsd:elementsd`. They do not create `/mnt/hdd` itself. Units fail closed if `hddBlocksDir` is set and that directory is missing, or if old `blk*.dat` remain under `/var/lib` while the new blocks dir is empty or unmounted.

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
| `elementsd` | | Elements 23.3.3. |

Also packaged: `rocksdbMoldLink` (ELF `NEEDED librocksdb` proof) and `getExeMainProgram`. Crane sets `useSystemRocksdb = true`. Mold stays off.

Apply `overlays.default` so `pkgs.bitcoind` and `pkgs.elementsd` are this project's Core 32.2 and Elements 23.3.3, or set `services.splora.bitcoindPackage` and `services.splora.elementsdPackage` from those packages.

## Build and check

Operator recipes in `justfile` (read at write time): `check-local`, `check-remote`, `check-remote-release`, `install`. `check-local` also runs helper `toolchain-1-101-0`. Bare `just` lists recipes.

| Recipe | What it does on disk |
| --- | --- |
| `just check-local` | Laptop cargo list: fmt, clippy, nextest, frontend crates, `cargo build --release --bin electrs`, `cargo deny --offline --locked`, `cargo audit --no-fetch`. |
| `just check-remote` | Of-record remote flake checks on **surmount-2**. Eval is `--eval-store auto` on this machine. Builds stay on surmount-2 via `--store ssh-ng` and `--option max-jobs 0`. The recipe holds the **file lock** on surmount-2 for the whole run. Do not steal that file lock. |
| `just check-remote-release` | Same store flags and file lock as `check-remote`. Copies and builds `packages.x86_64-linux.{splora,splora-liquid,splora-http,rocksdbMoldLink,getExeMainProgram,bitcoind,bitcoind-knots,datum}`. Verifies Core `bitcoind -version` contains `v32.2.0`, Knots `v29.5.1.knots20260508` with `-march=x86-64-v3` and no `-march=native` (drv flags plus `nix log` on surmount-2 when the current captured log is a cache hit), and `datum_gateway --version` contains `v0.5.0-beta`. |
| `just install` | Builds `.#splora` and `.#splora-liquid` on surmount-2 (`--option max-jobs 0`, `--eval-store auto`, `nix copy --derivation`). Copies realized outputs onto the local store (`nix copy --from`). Pins local GC-root out-links under `${XDG_STATE_HOME:-$HOME/.local/state}/splora/` (`splora` and `splora-liquid`), then runs `--version` on both. The recipe holds the file lock on surmount-2 for the whole run. |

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

Opt-in testnet5 / xbt: merge `services.splora.testnet5InstanceDefaults` / `xbtInstanceDefaults` into `instances` and set `enable = true`. DATUM stays off until `mining.pool_address` is set.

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

Local daemon argv includes `-disablewallet`, `-txindex=1`, `-server=1`, `-rpcallowip=127.0.0.1`, `-rpcbind=127.0.0.1`, and `-rpccookiefile` under the named datadir. P2P stays on. Cookie files are group-readable by `splora` (bitcoind `-rpccookieperms=group` plus supplementary groups `bitcoind` and `elementsd`).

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

Public prefixes: bare `/api` is mainnet; `/testnet`, `/testnet4`, `/testnet5`, `/mutinynet`, `/liquid`, `/xbt` go to the matching `*.http.sock`. Match `/testnet5` before `/testnet`. Public `/signet` is HTTP 307 to `/mutinynet` and does not connect a backend. Esplora REST strips `/api` so the indexer sees `/block`. `/api/v1/ws` stays `/api/v1/ws`. When `X-Forwarded-Proto` is missing, `splora-http` inserts `https` so NIP-98 `u` reconstructs as HTTPS.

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

`POST /electrum` is one JSON-RPC 2.0 body per request (object or batch array) with the same method names as socket Electrum. It is not a wrapped TCP framer. Socket Electrum is newline JSON-RPC on `--rpc-socket-file`. Omitting `--rpc-socket-file` does not bind Electrum TCP.

## Build without Nix

Install Rust 1.101.0, a synced bitcoind (`txindex` is not required for a local run), `clang`, and `cmake`.

```bash
cargo run --release --bin splora -- -vvvv --daemon-dir ~/.bitcoin
# liquid:
cargo run --features liquid --release --bin splora -- -vvvv --network liquid --daemon-dir ~/.liquid
```

Index layout is in [doc/schema.md](doc/schema.md). Historical electrs usage notes are in [doc/usage.md](doc/usage.md).

## License

Inherited electrs stays MIT ([LICENSE](LICENSE)). Novel Surmount files use the Unlicense ([UNLICENSE](UNLICENSE)).
