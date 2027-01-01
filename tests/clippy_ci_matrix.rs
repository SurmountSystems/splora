// SPDX-License-Identifier: Unlicense
//! CI clippy feature-matrix contracts for `just check-remote` and
//! `just check-local`. Named tests are contracts.

const JUSTFILE: &str = include_str!("../justfile");

const CI_CLIPPY_FLAKE_CHECKS: [&str; 4] = [
    "clippyDefaultAllTargets",
    "clippyElectrumDiscoveryAllTargets",
    "clippyLiquidAllTargets",
    "clippyElectrumDiscoveryLiquidAllTargets",
];

const CI_CLIPPY_COMMANDS: [&str; 4] = [
    "cargo clippy --all-targets -- -D warnings",
    "cargo clippy -F electrum-discovery --all-targets -- -D warnings",
    "cargo clippy -F liquid --all-targets -- -D warnings",
    "cargo clippy -F electrum-discovery,liquid --all-targets -- -D warnings",
];

/// Column-0 recipe named `name`, including `name: deps`. Stops at the next
/// column-0 recipe header. `check-remote` must not pick up
/// `clippy-ci-matrix` or `check-remote-release`.
fn just_recipe<'a>(justfile: &'a str, name: &str) -> &'a str {
    let header = format!("{name}:");
    let header_deps = format!("{name}: ");
    let mut line_start = 0usize;
    let mut found = None;
    for line in justfile.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\n', '\r']);
        if trimmed == header || trimmed.starts_with(&header_deps) {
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

/// Named contract: `just check-remote` must copy, realize, and loop the
/// four GitHub CI clippy flake checks plus existing `--all-features`
/// clippy. Searching the whole justfile is not evidence: a later
/// clippy-ci-matrix recipe also names those attrs.
#[test]
fn check_remote_copies_four_ci_clippy_flake_checks() {
    let recipe = just_recipe(JUSTFILE, "check-remote");
    assert!(
        recipe.lines().next() == Some("check-remote:"),
        "parser must start at the check-remote recipe"
    );
    assert!(
        !recipe.contains("check-remote-release:") && !recipe.contains("clippy-ci-matrix:"),
        "parser must not include clippy-ci-matrix or check-remote-release"
    );
    let copy = continued_command(recipe, "nix copy --derivation");
    let build = continued_command(recipe, "nix build -L --option max-jobs 0 --no-link");
    let loop_list = continued_command(recipe, "for attr in");
    assert!(
        copy.contains("nix copy --derivation"),
        "check-remote copy stanza must be nix copy --derivation"
    );
    assert!(
        !build.contains("nix copy") && !build.contains("--print-out-paths"),
        "check-remote nix build stanza must be the realize build, not copy or print-out-paths"
    );
    assert!(
        loop_list.contains("for attr in"),
        "check-remote loop stanza must start at for attr in"
    );
    for stanza_name in ["copy", "build", "loop"] {
        let stanza = match stanza_name {
            "copy" => copy,
            "build" => build,
            _ => loop_list,
        };
        assert!(
            stanza.contains(".#checks.x86_64-linux.clippy\n")
                || stanza.contains(".#checks.x86_64-linux.clippy \\"),
            "check-remote {stanza_name} must keep existing clippy"
        );
        for check in CI_CLIPPY_FLAKE_CHECKS {
            let attr = format!(".#checks.x86_64-linux.{check}");
            assert!(
                stanza.contains(&attr),
                "check-remote {stanza_name} must name {attr}"
            );
        }
    }
}

/// Named contract: `just check-local` lists the four GitHub CI clippy
/// commands (`--all-targets -- -D warnings` with the feature matrix).
#[test]
fn check_local_lists_four_ci_clippy_commands() {
    let recipe = just_recipe(JUSTFILE, "check-local");
    assert!(
        recipe
            .lines()
            .next()
            .is_some_and(|line| line.starts_with("check-local:")),
        "parser must start at the check-local recipe"
    );
    assert!(
        !recipe.contains("check-remote:"),
        "parser must not include the check-remote recipe"
    );
    let lines: Vec<&str> = recipe.lines().map(str::trim).collect();
    for cmd in CI_CLIPPY_COMMANDS {
        assert!(
            lines.iter().any(|line| *line == cmd),
            "check-local must list {cmd}"
        );
    }
}

/// Recipes that hold the builder file lock for the whole run.
const FILE_LOCK_RECIPES: [&str; 4] = [
    "check-remote",
    "clippy-ci-matrix",
    "check-remote-release",
    "install",
];

/// Other projects wait up to this many seconds on the builder file lock.
const OTHER_PROJECTS_FILE_LOCK_WAIT_SECONDS: u64 = 1800;

/// Shortest `read -r -t N` or `flock -w N` wait in `recipe`. Missing wait is 0.
fn file_lock_queue_wait_seconds(recipe: &str) -> u64 {
    let mut waits = Vec::new();
    let mut rest = recipe;
    let read_needle = "read -r -t ";
    while let Some(i) = rest.find(read_needle) {
        let after = &rest[i + read_needle.len()..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        if let Ok(n) = digits.parse::<u64>() {
            waits.push(n);
        }
        rest = after;
    }
    for line in recipe.lines() {
        if !line.contains("flock") {
            continue;
        }
        let mut search = line;
        while let Some(i) = search.find("-w") {
            let after = &search[i + 2..];
            let after = after.strip_prefix(' ').unwrap_or(after);
            let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
            if !digits.is_empty() {
                if let Ok(n) = digits.parse::<u64>() {
                    waits.push(n);
                }
            }
            search = &search[i + 2..];
        }
    }
    waits.into_iter().min().unwrap_or(0)
}

fn file_lock_trap_covers_int_term_exit(recipe: &str) -> bool {
    let mut int = false;
    let mut term = false;
    let mut exit = false;
    for line in recipe.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('#') || !trimmed.contains("trap") {
            continue;
        }
        if trimmed.contains("INT") {
            int = true;
        }
        if trimmed.contains("TERM") {
            term = true;
        }
        if trimmed.contains("EXIT") {
            exit = true;
        }
    }
    int && term && exit
}

fn file_lock_cleanup_kills_local_process_tree(recipe: &str) -> bool {
    let pkill_children =
        recipe.contains("pkill") && recipe.contains("-P") && recipe.contains("file_lock_pid");
    let kill_process_group = recipe.contains("file_lock_pid")
        && (recipe.contains(r#"-"${file_lock_pid}""#)
            || recipe.contains(r#"-- "-${file_lock_pid}""#)
            || recipe.contains(r#"-- -${file_lock_pid}"#));
    pkill_children || kill_process_group
}

fn file_lock_cleanup_kills_remote_process_tree(recipe: &str) -> bool {
    let records_remote =
        recipe.contains("FILE_LOCK_REMOTE_PID") && recipe.contains("file_lock_remote_pid");
    let pkill_remote_children = recipe.contains("pkill -P ${file_lock_remote_pid}")
        || recipe.contains(r#"pkill -P "${file_lock_remote_pid}""#);
    let kill_remote = recipe.contains("kill ${file_lock_remote_pid}")
        || recipe.contains(r#"kill "${file_lock_remote_pid}""#);
    records_remote && pkill_remote_children && kill_remote
}

/// Named contract: the four remote recipes wait in the file-lock queue
/// longer than other projects (those wait up to 1800 seconds).
#[test]
fn remote_recipes_file_lock_wait_exceeds_other_projects() {
    for name in FILE_LOCK_RECIPES {
        let recipe = just_recipe(JUSTFILE, name);
        assert!(
            recipe
                .lines()
                .next()
                .is_some_and(|line| line.starts_with(&format!("{name}:"))),
            "parser must start at the {name} recipe"
        );
        let wait = file_lock_queue_wait_seconds(recipe);
        assert!(
            wait > OTHER_PROJECTS_FILE_LOCK_WAIT_SECONDS,
            "{name} file-lock queue wait is {wait} seconds; \
             must be greater than {OTHER_PROJECTS_FILE_LOCK_WAIT_SECONDS} \
             so other projects (up to {OTHER_PROJECTS_FILE_LOCK_WAIT_SECONDS} seconds) \
             finish first"
        );
        assert!(
            recipe.contains(r#"[ "${lock_line}" != "LOCKED" ]"#) && recipe.contains("exit 1"),
            "{name} times out with LOCKED and exit 1"
        );
    }
}

/// Named contract: a timed-out or interrupted file-lock wait cleans up
/// the entire local and remote process tree, not only local
/// `FILE_LOCK_PID`, and not trap EXIT only.
#[test]
fn remote_recipes_file_lock_cleanup_kills_local_and_remote_process_tree() {
    // Records the remote pid and traps INT/TERM/EXIT, but only kills the
    // local coproc. Must fail the remote-tree helper (local `pkill` is not
    // remote cleanup).
    let local_only_cleanup = r#"
file_lock_remote_pid=""
echo FILE_LOCK_REMOTE_PID
trap cleanup_file_lock INT TERM EXIT
pkill -P "${file_lock_pid}"; kill "${file_lock_pid}"
"#;
    assert!(
        !file_lock_cleanup_kills_remote_process_tree(local_only_cleanup),
        "local-only pkill of file_lock_pid must fail the remote-tree helper \
         even when FILE_LOCK_REMOTE_PID is recorded"
    );
    for name in FILE_LOCK_RECIPES {
        let recipe = just_recipe(JUSTFILE, name);
        assert!(
            recipe
                .lines()
                .next()
                .is_some_and(|line| line.starts_with(&format!("{name}:"))),
            "parser must start at the {name} recipe"
        );
        assert!(
            file_lock_trap_covers_int_term_exit(recipe),
            "{name} file-lock cleanup trap must cover INT, TERM, and EXIT, not EXIT only"
        );
        assert!(
            file_lock_cleanup_kills_local_process_tree(recipe),
            "{name} file-lock cleanup must kill the local process tree, not only FILE_LOCK_PID"
        );
        assert!(
            file_lock_cleanup_kills_remote_process_tree(recipe),
            "{name} file-lock cleanup must kill the remote process tree"
        );
    }
}

/// Coproc ssh waiter payload (the ssh after `coproc FILE_LOCK`, not the
/// cleanup ssh that runs before the coproc).
fn file_lock_coproc_ssh_payload(recipe: &str) -> &str {
    let start = recipe
        .find("coproc FILE_LOCK")
        .unwrap_or_else(|| panic!("recipe must contain coproc FILE_LOCK"));
    continued_command(&recipe[start..], "ssh -o BatchMode=yes")
}

/// True when some double-quoted span in `payload` contains `$$`. A fish
/// login shell parses that pid token (`$$ is not the pid`) and never
/// starts remote bash.
fn file_lock_ssh_payload_has_double_quoted_pid(payload: &str) -> bool {
    let mut rest = payload;
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let bytes = after.as_bytes();
        let mut i = 0usize;
        let mut end = None;
        while i < bytes.len() {
            if bytes[i] == b'\\' {
                i = i.saturating_add(2);
                continue;
            }
            if bytes[i] == b'"' {
                end = Some(i);
                break;
            }
            i += 1;
        }
        let Some(end) = end else {
            return false;
        };
        if after[..end].contains("$$") {
            return true;
        }
        rest = &after[end + 1..];
    }
    false
}

/// The waiter must invoke remote bash without a fish login shell parsing
/// `$$`. Product: ssh runs `bash --noprofile --norc -lc` and the `-lc`
/// script is single-quoted so fish never sees `$$`. Keep
/// `FILE_LOCK_REMOTE_PID` so cleanup still has a remote pid.
fn file_lock_waiter_reaches_bash_without_fish_parsing_pid(recipe: &str) -> bool {
    let payload = file_lock_coproc_ssh_payload(recipe);
    if file_lock_ssh_payload_has_double_quoted_pid(payload) {
        return false;
    }
    let runs_bash_directly = payload.contains("bash --noprofile --norc -lc")
        || payload.contains("bash --norc --noprofile -lc");
    let single_quoted_script = payload.contains("-lc '");
    let records_remote_pid = payload.contains("FILE_LOCK_REMOTE_PID");
    let has_bash_pid = payload.contains("$$") || payload.contains(r"\$\$");
    runs_bash_directly && single_quoted_script && records_remote_pid && has_bash_pid
}

/// Named contract: each of the four remote recipes' file-lock waiter
/// must reach remote bash without a fish login shell parsing `$$`.
#[test]
fn remote_recipes_file_lock_waiter_reaches_bash_without_fish_parsing_pid() {
    let fish_hostile_double_quoted_pid = r#"
coproc FILE_LOCK {
    ssh -o BatchMode=yes -o ConnectTimeout=20 host \
        'bash -lc "echo FILE_LOCK_REMOTE_PID $$; exec 9>/tmp/x && flock 9 && echo LOCKED && exec cat >/dev/null"'
}
"#;
    assert!(
        file_lock_ssh_payload_has_double_quoted_pid(file_lock_coproc_ssh_payload(
            fish_hostile_double_quoted_pid
        )),
        "fixture with double-quoted $$ must be detected as fish-hostile"
    );
    assert!(
        !file_lock_waiter_reaches_bash_without_fish_parsing_pid(fish_hostile_double_quoted_pid),
        "double-quoted $$ in the ssh payload must fail: a fish login shell \
         parses $$ and never starts remote bash"
    );

    let noprofile_still_double_quoted = r#"
coproc FILE_LOCK {
    ssh -o BatchMode=yes -o ConnectTimeout=20 host \
        'bash --noprofile --norc -lc "echo FILE_LOCK_REMOTE_PID $$; echo LOCKED"'
}
"#;
    assert!(
        !file_lock_waiter_reaches_bash_without_fish_parsing_pid(noprofile_still_double_quoted),
        "bash --noprofile --norc -lc with double-quoted $$ must still fail: \
         fish parses the pid token before bash starts"
    );

    let single_quoted_without_direct_bash = r#"
coproc FILE_LOCK {
    ssh -o BatchMode=yes -o ConnectTimeout=20 host \
        'bash -lc '\''echo FILE_LOCK_REMOTE_PID $$; echo LOCKED'\'''
}
"#;
    assert!(
        !file_lock_waiter_reaches_bash_without_fish_parsing_pid(single_quoted_without_direct_bash),
        "single-quoted $$ without ssh running bash --noprofile --norc -lc \
         must fail the helper"
    );

    for name in FILE_LOCK_RECIPES {
        let recipe = just_recipe(JUSTFILE, name);
        assert!(
            recipe
                .lines()
                .next()
                .is_some_and(|line| line.starts_with(&format!("{name}:"))),
            "parser must start at the {name} recipe"
        );
        let payload = file_lock_coproc_ssh_payload(recipe);
        assert!(
            !file_lock_ssh_payload_has_double_quoted_pid(payload),
            "{name} file-lock coproc ssh payload has double-quoted $$; \
             a fish login shell parses that pid token and never starts remote bash"
        );
        assert!(
            file_lock_waiter_reaches_bash_without_fish_parsing_pid(recipe),
            "{name} file-lock waiter must reach remote bash without a fish \
             login shell parsing $$ (ssh runs bash --noprofile --norc -lc \
             with a single-quoted script, and still records FILE_LOCK_REMOTE_PID)"
        );
    }
}
