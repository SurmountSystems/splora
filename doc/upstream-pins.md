# Upstream pins

Pinned revs are quoted from files on disk. `flake.lock` locked and original revs match for every flake input. This pass is 2026-12-27. Latest git revs were **not_sampled** (this slice did not run `git ls-remote`). SHAs below are from on-disk pins, from this file already, or from objects already in this clone (`36e5ac45a028535acdc763e5a6ad1b8f80fb55c9`). The Debian index digest, Bitcoin Core, and Elements latest lines stay as previously recorded on 2026-12-26; they were not re-sampled. Do not invent SHAs. Do not treat this table as a lockfile.

`frontend/native/cargo-deny.toml` is on disk. Native TEMPORARY ignore ids are in that file and in `frontend/native/.cargo/audit.toml` (those comments use the word TEMPORARY). Parent crates in those comments name crates.io `gpui` 0.3.0 and `gpui_platform_linux` 0.3.0.

| item | upstream link | pinned rev | latest rev checked | date checked |
| --- | --- | --- | --- | --- |
| nixpkgs (`nixos-unstable`) | https://github.com/NixOS/nixpkgs | `cdaea047fcab9e534ffff5011e32872ec500665d` (from `flake.lock`) | not_sampled | 2026-12-27 |
| rust-overlay | https://github.com/oxalica/rust-overlay | `d4c16057e15ae2f8bb7111d065bdbb6cd50dfae3` (from `flake.lock`; `narHash` `sha256-+iYIytyKcriYO5+NlCPa9pNllYLcE+hQg0rSODPBGrI=`; `manifests/stable/1.101.0.nix` `v="1.101.0"`) | not_sampled | 2026-12-27 |
| crane | https://github.com/ipetkov/crane | `d34be037e76a38deabf3b0e5605781e667f806f0` (from `flake.lock`) | not_sampled | 2026-12-27 |
| asset-registry | https://github.com/Blockstream/asset_registry_db | `9a6dbd614b74f56b43e47e3bc64e8c6aa320ca24` (from `flake.lock`) | not_sampled | 2026-12-27 |
| mempool | https://github.com/mempool/mempool | `9b6d4375c1a9cdb0212f2ff517dfed21f2e8f03c` (from `flake.lock`; `ref/mempool` working tree same SHA) | not_sampled | 2026-12-27 |
| mempool/electrs (git parent) | https://github.com/mempool/electrs | `36e5ac45a028535acdc763e5a6ad1b8f80fb55c9` (living parent tip; MERGE_HEAD second parent) | not_sampled | 2026-12-27 |
| `debian:bookworm-slim` | https://github.com/docker-library/repo-info/blob/master/repos/debian/remote/bookworm-slim.md | `sha256:8fc23199a66929a35c183c2592c022cd5a99f07fd512fc0e1b9cee4b7329fe2c` (`Dockerfile` `FROM`) | not_sampled | 2026-12-27 |
| `actions/cache` | https://github.com/actions/cache | `55cc8345863c7cc4c66a329aec7e433d2d1c52a9` (`ci.yml` comment `v6.1.0`) | not_sampled | 2026-12-27 |
| bitcoind | https://bitcoincore.org/en/download/ | `31.1` (`nix/bitcoind.nix`) | not_sampled | 2026-12-27 |
| elementsd | https://github.com/ElementsProject/elements/releases | `23.3.3` (`nix/elementsd.nix`) | not_sampled | 2026-12-27 |
| FreeBSD rust install | `.github/workflows/ci.yml` (`compile-freebsd`) | rustup `--default-toolchain 1.101.0` then `rustc --version | grep -F 1.101.0` (same channel as `rust-toolchain.toml`) | rustc 1.101.0 is the tree pin. The FreeBSD job installs that toolchain with rustup, not `pkg` rust. | 2026-12-27 |
| gpui 0.3.0 | https://crates.io/crates/gpui/0.3.0 | crates.io `gpui` 0.3.0 (`frontend/native/Cargo.toml`; `frontend/native/Cargo.lock`) | not_sampled | 2026-12-27 |
| gpui_platform 0.3.0 | https://crates.io/crates/gpui/0.3.0 | crates.io `gpui_platform_linux` 0.3.0 (`frontend/native/Cargo.toml`; `frontend/native/Cargo.lock`) | not_sampled | 2026-12-27 |
| native TEMPORARY paste (`RUSTSEC-2024-0436`) | https://rustsec.org/advisories/RUSTSEC-2024-0436 | `RUSTSEC-2024-0436` in `frontend/native/.cargo/audit.toml` and `frontend/native/cargo-deny.toml`. Parent crate on disk comments: paste unmaintained, also reached via `gpui` 0.3.0. | not_sampled | 2026-12-27 |
| native TEMPORARY `ttf-parser` (`RUSTSEC-2026-0192`) | https://rustsec.org/advisories/RUSTSEC-2026-0192 | `RUSTSEC-2026-0192` in `frontend/native/.cargo/audit.toml` and `frontend/native/cargo-deny.toml`. Parent crate on disk comments: `gpui` 0.3.0 (`ttf-parser` ^0.25). | not_sampled | 2026-12-27 |
| native TEMPORARY zbus 5 `zvariant` (`RUSTSEC-2026-0370`) | https://rustsec.org/advisories/RUSTSEC-2026-0370 | `RUSTSEC-2026-0370` in `frontend/native/.cargo/audit.toml` and `frontend/native/cargo-deny.toml`. Parent crate on disk comments: `gpui_platform_linux` 0.3.0 (oo7 + ashpd). | not_sampled | 2026-12-27 |
| native TEMPORARY zbus 5 `zbus_names` (`RUSTSEC-2026-0371`) | https://rustsec.org/advisories/RUSTSEC-2026-0371 | `RUSTSEC-2026-0371` in `frontend/native/.cargo/audit.toml` and `frontend/native/cargo-deny.toml`. Parent crate on disk comments: `gpui_platform_linux` 0.3.0 (oo7 + ashpd). | not_sampled | 2026-12-27 |
| native TEMPORARY zbus 5 `zvariant_derive` (`RUSTSEC-2026-0372`) | https://rustsec.org/advisories/RUSTSEC-2026-0372 | `RUSTSEC-2026-0372` in `frontend/native/.cargo/audit.toml` and `frontend/native/cargo-deny.toml`. Parent crate on disk comments: `gpui_platform_linux` 0.3.0 (oo7 + ashpd). | not_sampled | 2026-12-27 |
