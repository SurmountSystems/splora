//! Shared, web, and splora-api lockfiles must not name gpui.
//! A missing lockfile fails closed.

use std::fs;
use std::path::Path;

const NEEDLE: &str = r#"name = "gpui"#;

#[test]
fn lockfiles_do_not_name_gpui() {
    let shared_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let frontend = shared_root.parent().expect("frontend directory");
    let locks = [
        shared_root.join("Cargo.lock"),
        frontend.join("web").join("Cargo.lock"),
        frontend.join("splora-api").join("Cargo.lock"),
    ];
    let mut problems = Vec::new();
    for path in locks {
        let text = fs::read_to_string(&path).unwrap_or_else(|error| {
            panic!("missing lockfile {}: {error}", path.display());
        });
        for (index, line) in text.lines().enumerate() {
            if line.contains(NEEDLE) {
                problems.push(format!("{}:{}:{line}", path.display(), index + 1));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "lockfiles must not name gpui:\n{}",
        problems.join("\n")
    );
}
