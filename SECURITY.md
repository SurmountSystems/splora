# Security Policy

This tree is [SurmountSystems/splora](https://github.com/SurmountSystems/splora), forked from mempool/electrs. It is not the mempool/mempool explorer.

## Reporting a Vulnerability

If you find a vulnerability in this tree, report it privately to Hunter Beast <hunter@surmount.systems>. Do not file public GitHub issues for unreleased vulnerabilities.

If you find a vulnerability in `mempool/electrs` itself, report it privately using
[GitHub's vulnerability reporting form](https://github.com/mempool/electrs/security/advisories/new)
or email [security@mempool.space](mailto:security@mempool.space).

Do not open pull requests or vulnerability reports against mempool, Blockstream, or romanz for issues that exist only in this tree.

Include the affected version or commit, the impact, and steps to reproduce the issue.
Only test on systems you own or have permission to test.

Please keep vulnerability details out of public issues, discussions, and pull requests.
Give maintainers a reasonable opportunity to release a fix before disclosing the issue publicly.

## Packaging pin

This tree's Surmount packaging pin is rustc 1.101.0 (`rust-toolchain.toml` and `Cargo.toml` `rust-version`). Do not treat a mempool/electrs rustc 1.88 or edition 2018 pin as this tree's toolchain.

The appliance Bitcoin Core pin is **32.2**. CVE-2026-117348 and CVE-2026-117349 are the named reason this tree left 31.1. Appliance policy (NixOS units, Bitcoin Core 32.2, Elements 23.3.4, unix sockets, NIP-98) lives in [FORK.md](FORK.md).
