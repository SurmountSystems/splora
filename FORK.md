<!-- SPDX-License-Identifier: Unlicense -->

# Fork law for this tree

This file is Surmount documentation. It is released under the Unlicense (`UNLICENSE` in this repository). It names every way this checkout diverges from upstream Mempool electrs, and from older Esplora/electrs behavior we copied without merging those trees. It is not a product changelog and not an invitation to open pull requests against those projects.

Do not invent unshipped work here. If a behavior is not in this tree, it is not a fork difference yet.

## 1. Lineage

This tree is **SurmountSystems/splora**. It was forked from **Mempool electrs**. That is the git parent.

Historical line (oldest first). This is ancestry. It is not a list of remotes to `git merge`:

1. `romanz/electrs`
2. Blockstream Esplora (`Blockstream/esplora` is the explorer. The electrs backend Mempool forked is `Blockstream/electrs`, often `new-index`.)
3. `mempool/electrs` (`https://github.com/mempool/electrs`)
4. `SurmountSystems/splora` (this repository)

**Git parent for updates is step 3 only.** `git merge` / fast-forward into `surmount` means `https://github.com/mempool/electrs`. We did not fork Blockstream. We did not fork romanz. Never merge `Blockstream/electrs`, `Blockstream/esplora`, or `romanz/electrs` into this branch unless the operator names that remote in those words. Ported Esplora/electrs behavior in section 3 is copy. It is not a git parent.

The living Mempool electrs parent tip is `36e5ac45a028535acdc763e5a6ad1b8f80fb55c9` (Merge pull request #173 from mempool/revert-167-disable-ttl-compaction).

The local branch named `mempool` tracks Mempool electrs. Do not open pull requests against romanz, Blockstream, or Mempool for Surmount-only work.

`Cargo.toml` still records `homepage` and `repository` as `https://github.com/mempool/electrs`. The crate name is `splora`. The library crate is still named `electrs`. The indexer source path is still `src/bin/electrs.rs`. The cargo bin name is `splora`.

## 2. Schema we keep

RocksDB keys stay Mempool shapes. Confirmation rows are `C{txid}{confirmed-blockhash}`. Spend rows are paired `S{outpoint}{inpoint}` (`S{funding-txid:vout}{spending-txid:vin}`).

The full index layout is in [doc/schema.md](doc/schema.md). Do not copy that file here.

Do not revert confirmation keys to Blockstream height-only `C{txid}`. A height-only confirmation key cannot name which block confirmed the transaction when the same txid appears on more than one chain. This tree keeps the confirmed block hash in the key.

## 3. Behavior ported from Blockstream `new-index` without merging trees

We copied these behaviors into this tree. We did not merge Blockstream `new-index` as a git parent. Call that **ported behavior, trees not merged**.

- `--db-block-cache-mb` sets the RocksDB LRU block cache size in MiB for each of `txstore`, `history`, and `cache`. The clap default is 24. Production NixOS numbers are a different argv. See section 6.
- `--db-parallelism` sets RocksDB compaction and flush parallelism. The clap default is 2.
- `--enable-mining-rest` gates `GET /block-template`. When the flag is on, Bitcoin uses daemon `getblocktemplate` and Elements uses `getnewblockhex`. When the flag is off, that route is forbidden.
- `POST /txs/package` proxies daemon `submitpackage` (at most 25 hex transactions, optional `maxfeerate` and `maxburnamount` query params).
- Electrum method `blockchain.transaction.broadcast_package` is the same package submit on the Electrum JSON-RPC surface.
- REST body and time valves: request body collection times out after 30 seconds (`REQUEST_BODY_TIMEOUT`) and rejects bodies larger than 1,000,000 bytes (`MAX_BODY_SIZE`) with HTTP 413. HTTP/1 header-read timeout is 10 seconds (`HTTP1_HEADER_READ_TIMEOUT`) via hyper **1** `http1::Builder::timer(TokioTimer)` plus `header_read_timeout`. Without a Timer, hyper 1 panics if the timeout is set. Default with a timer is 30 seconds. This crate sets 10 seconds. Indexer REST (TCP and unix) and queue unix HTTP set it. Queue TCP still uses tiny_http and does not. `POST /electrum` stays one JSON-RPC 2.0 body. It is not an Electrum newline wrapper.
- REST paths that proxy the daemon map occupancy to HTTP 503 (`ErrorKind::DaemonBusy`) and a missing or timed-out daemon to HTTP 504 (`ErrorKind::DaemonUnavailable`, and `ErrorKind::Connection` on that HTTP mapping). Electrum JSON-RPC stays JSON on the wire. Those HTTP statuses are REST only.

## 4. Surmount-only (not in mempool/electrs)

These modules and policies exist in this tree and are not upstream Mempool electrs.

- **NIP-98 and an allowlist file.** `src/auth.rs` loads a read-only npub list, reloads it, and verifies NIP-98 (`Authorization` header, kind 27235). Omitting `--allow-npubs-file` is an empty snapshot. Nobody is authorized, including localhost. The NixOS path is one shared `--allow-npubs-file`.
- **Two-file CSV queue.** Pending rows are `npub,email` with no status column (`src/queue.rs`, `tests/queue_csv.rs`). `splora-queue` is unauthenticated HTTP onto that file. `splora-import` is the only writer of the allowlist (`approve`, `reject`, `remove`). The indexer clap app has no `queue` subcommand. Queue disk writes serialize on a `Mutex`.
- **MWCK in-process `/api/v1/ws`.** `src/mwck.rs` speaks the Mempool Wallet Connector Kit JSON dialect on this binary. This tree is not `mempool/mempool` and does not vendor that explorer. Subscribe snapshots fill from `Query` on first `track-addresses` / `track-scriptpubkeys`. Block notify walks every new height after the previous tip (not a full reorg replay). Dropped mempool txs put a full object in `removed` when the body is still available; `{txid}` only when it is not.
- **`POST /electrum` JSON-RPC 2.0.** One JSON-RPC 2.0 body per request (object or batch array) with the same method names as socket Electrum. It is not a wrapped TCP framer.
- **No default Electrum TCP.** Omitting `--rpc-socket-file` does not bind Electrum TCP (`ElectrumListenPlan::HttpOnly`). Production Electrum is the unix socket and/or `POST /electrum`.
- **Unix sockets.** Indexer HTTP, Electrum JSON-RPC, and queue HTTP can listen on unix paths. NixOS defaults live under `/run/splora/`. Instance `httpSocketFile` already defaults to `/run/splora/${name}.http.sock`. Do not change that default to TCP. Electrum newline stays on `/run/splora/${name}.electrum.sock`. The HTTP edge must not point at the Electrum socket.
- **`splora-http` path-routing TLS front.** Cargo bin `splora-http` (`src/bin/splora-http.rs`, `src/http_front`) terminates TLS 1.3, HTTP/1.1, HTTP/2, and HTTP/3 on this host. It is not upstream Mempool electrs. Public path routing, `/signet` 307, and the unix proxy live there. Detail is section 5.
- **Toolchain.** This tree uses Rust 1.101.0.
- **Bitcoin Core.** The appliance daemon is Bitcoin Core **32.2**. Tag `v32.2` is commit `361336edc54e2215eb48f2f0bbd8974327817145`. The bitcoincore.org tarball SHA-256 is `690b67bddadc5e86f12b375b23524f55d33608d39278d0d0e5391af59d19bc6b`. The Nix SRI is `sha256-aQtnvdrcXobxKzdbI1JPVdM2CNOSeNDQ5Tka9Z0ZvGs=`. CVE-2026-117348 and CVE-2026-117349 are the named reason this tree left 31.1. splora#2 retargeted 32.1 to 32.2. The 32.1 pin never shipped. Local units keep `-txindex=1` (`nix/module.nix` line 427). This tree does not pass `assumevalid`. Core 32 changes the txindex database version. An existing `-txindex=1` datadir upgraded to Core 32 cannot simply roll back to Core 31 without reindexing txindex. This wave documents the CPU targets for that Core 32.2 pin in the next bullet.
- **CPU targets (splora#2).** Packaged Core 32.2 `bitcoind` compiles with `env.NIX_CFLAGS_COMPILE` and `env.NIX_CXXFLAGS_COMPILE` in `nix/bitcoind.nix`, matching surmount-server `modules/mail-host-cpu.nix`. Default x86-64 is `-march=x86-64-v3`. When `stdenv.hostPlatform.gcc.arch` is set, inherit that arch. Explicitly forbid `-march=native`. aarch64-linux gets no x86 `-march=` flags. Overlay `bitcoind` and overlay Knots use `final.callPackage` of those nix files so a consuming host's `gcc.arch` applies. Do not assign overlay `bitcoind` from `self.packages.${final.system}.bitcoind`.
- **`rust-toolchain.toml` in git and Nix src.** `src/config.rs` packaging_pins uses `include_str!("../rust-toolchain.toml")`. rustup and CI read `rust-toolchain.toml` (channel 1.101.0). Crane `src` must keep `rust-toolchain.toml` via `isIncludeStrPackaging`. Do not require the deleted `rust-toolchain` filename. Do not invent a second rust-toolchain file.
- **Appliance.** Splora is the appliance. Bitcoin Core **32.2** and Elements 23.3.3 are packaged in this tree (`nix/bitcoind.nix`, `nix/elementsd.nix`). The NixOS module starts four `bitcoind` units from one package plus `elementsd-liquid`, wallet off. Default instances stay those five: mainnet, testnet3, testnet4, mutinynet, liquid. Public `/signet` is HTTP 307 to `/mutinynet`. LSM indexes sit on NVMe. The RocksDB block cache is RAM (256 GiB host RAM versus about 8 TB NVMe SAN). Opt-in testnet5 and xbt are the bullets below. They are not default instances.
- **HDD blocks dir (splora#4).** Option `services.splora.hddBlocksDir` is `nullOr str`, default `"/mnt/hdd"`. `-datadir` and `-rpccookiefile` stay under `/var/lib/bitcoind/<net>` and `/var/lib/elementsd/liquid`. `--db-dir` stays under `/var/lib/splora`. Non-null `hddBlocksDir` must be an absolute path and must not overlap `dbDir` / `assetDbPath`. `-blocksdir` at that default root is `/mnt/hdd/bitcoind/<net>` and `/mnt/hdd/elementsd/liquid`. `hddBlocksDir = null` restores `-blocksdir` equal to `-datadir` under `/var/lib`. Nested `--blocks-dir` (what Core 32.2 / Elements 23.3.3 append under `-blocksdir`):
  | net | `--blocks-dir` |
  | --- | --- |
  | mainnet | `/mnt/hdd/bitcoind/mainnet/blocks` |
  | testnet3 | `/mnt/hdd/bitcoind/testnet3/testnet3/blocks` |
  | testnet4 | `/mnt/hdd/bitcoind/testnet4/testnet4/blocks` |
  | mutinynet | `/mnt/hdd/bitcoind/mutinynet/signet/blocks` |
  | liquid | `/mnt/hdd/elementsd/liquid/liquidv1/blocks` |
  | testnet5 | `/mnt/hdd/bitcoind/testnet5/testnet5/blocks` |
  | xbt | `/mnt/hdd/bitcoind/xbt/blocks` |
  tmpfiles create nested `<net>/blocks` at mode 0750 owned by `bitcoind:bitcoind` / `elementsd:elementsd`. They do not create `/mnt/hdd` itself. Fail closed if `hddBlocksDir` is set and that directory is missing, or if old block files remain under `/var/lib` while the new blocks dir is empty or unmounted. Never a `/nix/store` path.
- **Opt-in testnet5 (splora#8).** testnet5 is not a default instance. Stock Core 32.2 has no `-testnet5` / `-chain=testnet5`. Those flags exist only on an opt-in daemon. [BIP 95](https://github.com/bitcoin/bips/blob/master/bip-0095.md) v1.0.0 (accessed: 2026-12-29) wire magic is bytes `46 49 56 45` (ASCII `FIVE`, little-endian u32 `0x45564946`; BIP 95 writes the same message start as `0x46495645`). Genesis is `00000000000008c1637e7d3252dc1c333d4546fd6fff6a474b200d674a91d497`. Addresses use Bech32 `tb` and Base58 pubkey 111 / script 196 (`BNetwork::Testnet4`). CLI `--network testnet5`. HTTP prefix `/testnet5` to `/testnet5/api` on `testnet5.http.sock`. Match `/testnet5` before `/testnet`. Frozen ports: P2P 18353, RPC 18352, HTTP 3005. Datadir subdir `testnet5`. Public `/signet` stays HTTP 307 to `/mutinynet` and is not a backend.
- **Opt-in xbt / Knots / DATUM (splora#3).** xbt is not a default instance. The opt-in daemon is Bitcoin Knots **v29.5.1.knots20260508**, git commit `b4c8f9f4aa5715c98d0d550fc1395c2cc7a416f1` ([release](https://github.com/bitcoinknots/bitcoin/releases/tag/v29.5.1.knots20260508), accessed: 2026-12-29). Native `WITH_SYSTEM_LIBSECP256K1`. Do not copy the Core 32.2 secp patch. DATUM Gateway is CONVOYMining/datum_gateway **v0.5.0beta**, git commit `69c61a95cb941c35138c30b8d738e789ad8cdac1` ([release](https://github.com/CONVOYMining/datum_gateway/releases/tag/v0.5.0beta), accessed: 2026-12-29). DATUM stays off until `mining.pool_address` is set. Credentials never enter the Nix store. XBT uses Bitcoin mainnet genesis `000000000019d6689c085ae165831e934ff763ae46a2a6c172b3f1b60a8ce26f` and mainnet magic `f9beb4d9`. Split height 961632. Last SHA256d height 961639, hash `00000000000000000001bbc439e13f749dca850d32c7a2834165338713027e65`. First BLAKE2b height 961640, hash `0000000000000050c1e5f69672f459293be14f46e5a494e7a8c8541396f18eeb`. Headers are 164 bytes from that first BLAKE2b height, with version bit `0x80000000`. Addresses use `BNetwork::Bitcoin` (`bc` / 0 / 5). CLI `--network xbt`. HTTP prefix `/xbt` to `/xbt/api` on `xbt.http.sock`. Frozen ports: P2P 8334, RPC 8335, HTTP 3006. Public `/signet` stays HTTP 307 to `/mutinynet` and is not a backend.
- **Flake and NixOS module.** `flake.nix` and `nix/module.nix` export `nixosModules.splora`, crane packages `splora` and `splora-liquid`, overlay packages `bitcoind` and `elementsd`, five-instance eval checks, ten-unit appliance eval (`nixosTenUnits`: four bitcoind ExecStart share one store path, `-disablewallet`, cookie paths, no rpc user/password pairs in module source, mutinynet published challenge plus addnode plus `dnsseed=0`, no `-signetblocktime` on any daemon including mutinynet; Mutinynet's 30-second interval is a miner/network property and stock Core 32.2 has no `-signetblocktime`), one-instance remote JSON-RPC eval (`nixosRemoteJsonrpcImport`: cookie path plus rpc addr plus `--jsonrpc-import`, no local datadir, `startLocalDaemon = false`), queue listen XOR socket, optional popular-scripts timer, and named check `rocksdbMoldLink`. Overlay `bitcoind` and overlay Knots use `final.callPackage` (CPU targets bullet). Default `nixosFiveInstances` / `nixosTenUnits` stay five indexers and four Core bitcoind units plus elementsd-liquid. Opt-in evals are `nixosHddBlockStorage`, `nixosTestnet5OptIn`, and `nixosXbtOptIn`. The flake sets `useSystemRocksdb = true` and inspects ELF `NEEDED librocksdb`. It does not require mold in `.comment`. Mold stays off. clang or default ld. Never gcc `-fuse-ld=` plus a mold store path. Fallback history is in [doc/supply-chain.md](doc/supply-chain.md).
- **crates.io, Cargo.lock, and cargo-deny.** Fetch uses the standard crates.io index. There is no repo-root `.cargo/config.toml` crates-io rewrite. Do not copy crates.io trees into git. `cargo-deny.toml` denies unknown registries and git sources. `just check-local` runs cargo-deny and cargo-audit. How to add a crate, and the validated `[bans.skip]` inventory, is in [doc/supply-chain.md](doc/supply-chain.md). Do not duplicate that file here.
- **Caret reqs after a yanked pin-project-lite window.** Commit `0f7890d` exact-pinned `pin-project-lite = "=0.2.6"` because a retired 3-day cooldown index yanked pin-project-lite 0.2.11 through 0.2.18 (0.2.19 was absent). Extra-disk `cargo generate-lockfile` uses crates.io. Root `Cargo.toml` therefore uses caret reqs (`pin-project-lite = "^0.2.6"`, tokio `^1.28.2`, `tokio-util = "^0.7.8"`) so extra-disk can unify with leptos 0.8.23 and h3. Fetch uses crates.io. Do not treat the old exact 0.2.6 / 1.28.2 / 0.7.8 pins as the living reqs.
- **Do not downgrade serde_json to match a retired cooldown index.** Extra-disk `cargo generate-lockfile` wrote crates.io versions. One example is serde_json locked to 1.0.156. A 2026-12-06 laptop run against a retired cooldown index stopped at 1.0.154. The quoted miss is `failed to select a version for the requirement serde_json = "^1.0.154" (locked to 1.0.156)`. Do not recapture `cargo update --aggressive` against a cooldown index. Do not downgrade serde_json. Do not leave exact pin-project-lite `=0.2.6`.
- **License split.** Inherited electrs stays MIT (`LICENSE`). Novel Surmount files use the Unlicense (`UNLICENSE` and `SPDX-License-Identifier: Unlicense` on those files). This document is Unlicense.
- Splora talks to LND over REST (`GET /v1/graph`, macaroon header, CA cert), not gRPC.
- Prices default off. `--prices-url` has no API key. History is in RocksDB.

## 5. HTTP/2 and HTTP/3 (this tree, `splora-http`)

This crate terminates TLS, HTTP/2, and HTTP/3 on the path-routing process `splora-http`. Do not say the public edge lives only on surmount-server. Do not claim HTTP/2 and HTTP/3 do not terminate in this crate.

`splora-http` listens on TCP for TLS 1.3 with ALPN `h2` and `http/1.1`, and on UDP QUIC for HTTP/3 with ALPN `h3`. QUIC is UDP. QUIC is not a Unix domain socket. Do not put QUIC on a unix socket.

Unix indexers stay local cleartext **HTTP/1.1** on `/run/splora/<instance>.http.sock`. Queue HTTP on `/run/splora/queue.sock` stays HTTP/1.1. `splora-http` proxies those sockets after it terminates TLS. It never connects `*.electrum.sock`. Electrum newline stays on `/run/splora/<instance>.electrum.sock` and is not an HTTP/2 or HTTP/3 surface.

Public `/signet` (and `/signet/...`) is HTTP 307 to `/mutinynet` (same suffix). That redirect does not open a backend socket. Named test `signet_api_tx_returns_307_to_mutinynet_and_does_not_connect_backend`. Path prefixes `/testnet`, `/testnet4`, `/testnet5`, `/mutinynet`, `/liquid`, and `/xbt` go to the matching `*.http.sock`. Match `/testnet5` before `/testnet`. Bare `/api` is mainnet. Esplora REST strips `/api` so the indexer sees `/block`. `/api/v1/ws` stays `/api/v1/ws`. When `X-Forwarded-Proto` is missing, `splora-http` inserts `https` so NIP-98 `u` reconstructs as HTTPS.

The NixOS option `services.splora.instances.<name>.httpSocketFile` already defaults to `/run/splora/${name}.http.sock`. Do not change that default to TCP. Splora indexer HTTP for the edge binds that path only. The first-party public path on this host is `splora-http` in front of those sockets. surmount-server `sploraProxy` can still sit in front of this process, or instead of it on a host that does not run `splora-http`. That other tree is not the only terminator.

There is no nginx in this repository. Do not add an nginx vhost for TLS, HTTP/2, or HTTP/3. Do not add HTTP/2 or HTTP/3 to the indexer hyper listeners to match the public edge. Indexer REST stays HTTP/1.1. README points at this section. Socket paths and the NIP-98 `X-Forwarded-Proto` contract are in [README.md](README.md) under **Surmount edge**.

## 6. CLI versus NixOS numbers

CLI defaults and production module argv are allowed to differ. The binary does not secretly use NixOS numbers. Production gets those numbers because the unit passes them.

The table lives in [README.md](README.md) under **CLI default vs NixOS module**. `--db-block-cache-mb` is **24** on the CLI and **24** on the module unless the operator sets more. REST does not require 4096. `--db-parallelism` is **2** on the CLI versus **32** on the module. Do not maintain a second full copy of that table here.

## 7. What we did not change

- `src/new_index` key shapes stay Mempool (section 2). Do not “simplify” them.
- Liquid stays a cfg/feature split (`--features liquid`, cargo bin `splora-liquid` from the same indexer source with Elements types). It is not a second schema language.
- Two indexer binaries remain: `splora` (Bitcoin networks) and `splora-liquid` (Elements). Crane builds both. Do not collapse them into one process that shares one RocksDB across chains.
- Light mode stays off in production. The NixOS module does not pass `--lightmode`. Do not pass it for this deployment unless you intend the reduced index.
- There is no nginx in this tree. Do not add an nginx vhost here. Public TLS, HTTP/2, and HTTP/3 terminate on `splora-http` (section 5). Indexer unix sockets stay HTTP/1.1.

The indexer was not rewritten. `mempool/mempool` was not vendored.

## 8. How to add a divergence

When you ship a new Surmount behavior, add a bullet to this file in the same wave as the code. Put Blockstream ports in section 3 and say the trees were not merged. Put Surmount-only modules in section 4. If the change is a schema lock, put it in section 2 and keep [doc/schema.md](doc/schema.md) true. If the change is a CLI versus module number, update the README table and leave this file as a pointer. If the public HTTP edge contract changes, update section 5. Do not add HTTP/2 or HTTP/3 to the indexer unix sockets. Those stay HTTP/1.1. Public TLS, HTTP/2, and HTTP/3 stay on `splora-http`.

Do not list planned-but-unshipped work as a divergence. Do not claim HTTP/2 and HTTP/3 do not terminate in this crate. They terminate on `splora-http`. 2026-09-09 `just check-remote` ran `rocksdbMoldLink` and observed `NEEDED librocksdb` on the builder. Mold stays off.

## 9. Open Mempool electrs pull requests

Git parent stays `https://github.com/mempool/electrs` (section 1). The living parent tip is `36e5ac45a028535acdc763e5a6ad1b8f80fb55c9`. Take, already-here, and skip decisions for the open parent pull requests, plus branch `mononaut/page-sizes`, live in [doc/mempool-latent-prs.md](doc/mempool-latent-prs.md). That file is quoted from live GitHub diffs and from this clone. It is not a merge list and not a Blockstream invitation.
