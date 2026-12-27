// SPDX-License-Identifier: Unlicense
//! Repo-root SECURITY.md must exist so security reports have a named policy.

use std::path::Path;

#[test]
fn security_policy_file_exists_at_repo_root() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = root.join("SECURITY.md");
    assert!(
        path.exists(),
        "SECURITY.md must exist at the repo root ({})",
        path.display()
    );
}

#[test]
fn security_policy_names_rustc_1_101_0_and_fork_md() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(root.join("SECURITY.md")).expect("read SECURITY.md");
    assert!(
        text.contains("1.101.0"),
        "SECURITY.md must name the Surmount rustc 1.101.0 packaging pin"
    );
    assert!(
        text.contains("FORK.md"),
        "SECURITY.md must point appliance policy at FORK.md"
    );
    assert!(
        text.contains("security@mempool.space"),
        "SECURITY.md must keep the mempool/electrs upstream reporting address"
    );
}
