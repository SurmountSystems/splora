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
