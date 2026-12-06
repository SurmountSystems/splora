# check-local is the laptop cargo list.
# check-remote is nix flake check on the remote builder.
# Agents do not run these recipes as crate-wide proof.

# Bare `just` lists recipes. It does not run clippy.
[private]
default:
    @just --list

check-local:
    cargo fmt --all --check
    cargo fmt --all -- --check
    cargo check --all-features
    cargo check --no-default-features
    cargo check -F liquid
    cargo check -F electrum-discovery
    cargo check -F electrum-discovery,liquid
    cargo clippy -- -D warnings
    cargo clippy -F electrum-discovery -- -D warnings
    cargo clippy -F liquid -- -D warnings
    cargo clippy -F electrum-discovery,liquid -- -D warnings
    cargo clippy --all -- -D warnings
    cargo test --lib --all-features
    # .github/workflows/ci.yml names the bin electrs. Cargo.toml's bin is splora.
    cargo build --release --bin electrs
    cargo deny --offline --locked check --config cargo-deny.toml
    cargo audit --no-fetch

# Local max-jobs 0. The store queried is the ssh-ng machine in
# ~/.config/nix/machines. A laptop cache hit must not satisfy this.
# Eval stays on this machine. Nothing compiles here.
check-remote:
    nix flake check --option max-jobs 0 --store 'ssh-ng://surmount-1?remote-program=/etc/surmount/niced-nix-daemon-stdio'

install:
    nix build .#splora
    nix build .#splora-liquid

# Clone official tracing 0.1.40 outside this product tree and apply
# patches/tracing-pin-project-lite-0.2.6.patch then
# patches/tracing-instrument-pinneddrop-0.2.6.patch. Not a crates.io dump.
# Durable git dir: /home/hunter/.cache/splora-patches/tracing-0.1.40
prepare-tracing-pin-project-lite:
    #!/usr/bin/env bash
    set -euo pipefail
    dest="/home/hunter/.cache/splora-patches/tracing-0.1.40"
    req_patch="{{justfile_directory()}}/patches/tracing-pin-project-lite-0.2.6.patch"
    src_patch="{{justfile_directory()}}/patches/tracing-instrument-pinneddrop-0.2.6.patch"
    mkdir -p "$(dirname "$dest")"
    if [ ! -d "$dest/.git" ]; then
        nice -n 19 git clone --depth 1 --branch tracing-0.1.40 https://github.com/tokio-rs/tracing.git "$dest"
    fi
    commit_patch() {
        local msg="$1"
        shift
        git -C "$dest" add -- "$@"
        local tree parent commit
        tree=$(git -C "$dest" write-tree)
        parent=$(git -C "$dest" rev-parse HEAD)
        commit=$(
            env GIT_AUTHOR_NAME="splora-patches" \
                GIT_AUTHOR_EMAIL="splora-patches@localhost" \
                GIT_COMMITTER_NAME="splora-patches" \
                GIT_COMMITTER_EMAIL="splora-patches@localhost" \
                git -C "$dest" commit-tree "$tree" -p "$parent" \
                    -m "$msg"
        )
        git -C "$dest" update-ref refs/heads/pin-project-lite-0.2.6 "$commit"
        git -C "$dest" symbolic-ref HEAD refs/heads/pin-project-lite-0.2.6
    }
    if grep -Fqx 'pin-project-lite = "0.2.9"' "$dest/tracing/Cargo.toml"; then
        git -C "$dest" apply "$req_patch"
        commit_patch "Relax pin-project-lite requirement to 0.2.6." tracing/Cargo.toml
    fi
    if grep -q 'impl<T> PinnedDrop for Instrumented' "$dest/tracing/src/instrument.rs"; then
        git -C "$dest" apply "$src_patch"
        commit_patch "Replace PinnedDrop with a pin-project-lite 0.2.6 Drop." tracing/src/instrument.rs
    fi
    git -C "$dest" rev-parse HEAD

# Clone official async-channel 2.5.0 outside this product tree and apply
# patches/async-channel-pin-project-lite-0.2.6.patch. Not a crates.io dump
# and not unmodified smol-rs GitHub v2.5.0 as the cargo patch source.
# Durable git dir: /home/hunter/.cache/splora-patches/async-channel-2.5.0
prepare-async-channel-pin-project-lite:
    #!/usr/bin/env bash
    set -euo pipefail
    dest="/home/hunter/.cache/splora-patches/async-channel-2.5.0"
    patch_file="{{justfile_directory()}}/patches/async-channel-pin-project-lite-0.2.6.patch"
    mkdir -p "$(dirname "$dest")"
    if [ ! -d "$dest/.git" ]; then
        nice -n 19 git clone --depth 1 --branch v2.5.0 https://github.com/smol-rs/async-channel.git "$dest"
    fi
    if grep -Fqx 'pin-project-lite = "0.2.11"' "$dest/Cargo.toml"; then
        git -C "$dest" apply "$patch_file"
        git -C "$dest" add -- Cargo.toml
        tree=$(git -C "$dest" write-tree)
        parent=$(git -C "$dest" rev-parse HEAD)
        commit=$(
            env GIT_AUTHOR_NAME="splora-patches" \
                GIT_AUTHOR_EMAIL="splora-patches@localhost" \
                GIT_COMMITTER_NAME="splora-patches" \
                GIT_COMMITTER_EMAIL="splora-patches@localhost" \
                git -C "$dest" commit-tree "$tree" -p "$parent" \
                    -m "Relax pin-project-lite requirement to 0.2.6."
        )
        git -C "$dest" update-ref refs/heads/pin-project-lite-0.2.6 "$commit"
        git -C "$dest" symbolic-ref HEAD refs/heads/pin-project-lite-0.2.6
    fi
    git -C "$dest" rev-parse HEAD

# Clone official event-listener-strategy 0.5.4 outside this product tree
# and apply patches/event-listener-strategy-pin-project-lite-0.2.6.patch.
# Durable git dir: /home/hunter/.cache/splora-patches/event-listener-strategy-0.5.4
prepare-event-listener-strategy-pin-project-lite:
    #!/usr/bin/env bash
    set -euo pipefail
    dest="/home/hunter/.cache/splora-patches/event-listener-strategy-0.5.4"
    patch_file="{{justfile_directory()}}/patches/event-listener-strategy-pin-project-lite-0.2.6.patch"
    mkdir -p "$(dirname "$dest")"
    if [ ! -d "$dest/.git" ]; then
        nice -n 19 git clone --depth 1 --branch v0.5.4 https://github.com/smol-rs/event-listener-strategy.git "$dest"
    fi
    if grep -Fqx 'pin-project-lite = "0.2.12"' "$dest/Cargo.toml"; then
        git -C "$dest" apply "$patch_file"
        git -C "$dest" add -- Cargo.toml
        tree=$(git -C "$dest" write-tree)
        parent=$(git -C "$dest" rev-parse HEAD)
        commit=$(
            env GIT_AUTHOR_NAME="splora-patches" \
                GIT_AUTHOR_EMAIL="splora-patches@localhost" \
                GIT_COMMITTER_NAME="splora-patches" \
                GIT_COMMITTER_EMAIL="splora-patches@localhost" \
                git -C "$dest" commit-tree "$tree" -p "$parent" \
                    -m "Relax pin-project-lite requirement to 0.2.6."
        )
        git -C "$dest" update-ref refs/heads/pin-project-lite-0.2.6 "$commit"
        git -C "$dest" symbolic-ref HEAD refs/heads/pin-project-lite-0.2.6
    fi
    git -C "$dest" rev-parse HEAD

# Clone official async-lock 3.5.0 (web) and 3.4.2 (native) outside this
# product tree and apply patches/async-lock-pin-project-lite-0.2.6.patch
# then patches/async-lock-pinneddrop-0.2.6.patch. oo7 wants
# async-lock ^3.4.2. Official tag v3.4.2 still advertises crate
# version 3.4.1, so web uses v3.5.0. Durable git dirs:
# /home/hunter/.cache/splora-patches/async-lock-3.5.0
# /home/hunter/.cache/splora-patches/async-lock-3.4.2
prepare-async-lock-pin-project-lite:
    #!/usr/bin/env bash
    set -euo pipefail
    dest350="/home/hunter/.cache/splora-patches/async-lock-3.5.0"
    dest342="/home/hunter/.cache/splora-patches/async-lock-3.4.2"
    req_patch="{{justfile_directory()}}/patches/async-lock-pin-project-lite-0.2.6.patch"
    src_patch="{{justfile_directory()}}/patches/async-lock-pinneddrop-0.2.6.patch"
    mkdir -p "$(dirname "$dest350")"
    commit_patch() {
        local dest="$1"
        local msg="$2"
        shift 2
        git -C "$dest" add -- "$@"
        local tree parent commit
        tree=$(git -C "$dest" write-tree)
        parent=$(git -C "$dest" rev-parse HEAD)
        commit=$(
            env GIT_AUTHOR_NAME="splora-patches" \
                GIT_AUTHOR_EMAIL="splora-patches@localhost" \
                GIT_COMMITTER_NAME="splora-patches" \
                GIT_COMMITTER_EMAIL="splora-patches@localhost" \
                git -C "$dest" commit-tree "$tree" -p "$parent" \
                    -m "$msg"
        )
        git -C "$dest" update-ref refs/heads/pin-project-lite-0.2.6 "$commit"
        git -C "$dest" symbolic-ref HEAD refs/heads/pin-project-lite-0.2.6
    }
    prepare_one() {
        local dest="$1"
        local branch="$2"
        if [ ! -d "$dest/.git" ]; then
            nice -n 19 git clone --depth 1 --branch "$branch" https://github.com/smol-rs/async-lock.git "$dest"
        fi
        if grep -Fqx 'pin-project-lite = "0.2.11"' "$dest/Cargo.toml"; then
            git -C "$dest" apply "$req_patch"
            commit_patch "$dest" "Relax pin-project-lite requirement to 0.2.6." Cargo.toml
        fi
        if grep -q 'PinnedDrop for AcquireSlow' "$dest/src/mutex.rs"; then
            git -C "$dest" apply "$src_patch"
            commit_patch "$dest" "Replace PinnedDrop with a pin-project-lite 0.2.6 Drop." \
                src/mutex.rs src/rwlock/raw.rs src/rwlock/futures.rs
        fi
        git -C "$dest" rev-parse HEAD
    }
    prepare_one "$dest350" "v3.5.0"
    prepare_one "$dest342" "v3.4.2"

# Clone official event-listener 5.4.2 outside this product tree and apply
# patches/event-listener-pin-project-lite-0.2.6.patch then
# patches/event-listener-pinneddrop-0.2.6.patch. Durable git dir:
# /home/hunter/.cache/splora-patches/event-listener-5.4.2
prepare-event-listener-pin-project-lite:
    #!/usr/bin/env bash
    set -euo pipefail
    dest="/home/hunter/.cache/splora-patches/event-listener-5.4.2"
    req_patch="{{justfile_directory()}}/patches/event-listener-pin-project-lite-0.2.6.patch"
    src_patch="{{justfile_directory()}}/patches/event-listener-pinneddrop-0.2.6.patch"
    mkdir -p "$(dirname "$dest")"
    if [ ! -d "$dest/.git" ]; then
        nice -n 19 git clone --depth 1 --branch v5.4.2 https://github.com/smol-rs/event-listener.git "$dest"
    fi
    commit_patch() {
        local msg="$1"
        shift
        git -C "$dest" add -- "$@"
        local tree parent commit
        tree=$(git -C "$dest" write-tree)
        parent=$(git -C "$dest" rev-parse HEAD)
        commit=$(
            env GIT_AUTHOR_NAME="splora-patches" \
                GIT_AUTHOR_EMAIL="splora-patches@localhost" \
                GIT_COMMITTER_NAME="splora-patches" \
                GIT_COMMITTER_EMAIL="splora-patches@localhost" \
                git -C "$dest" commit-tree "$tree" -p "$parent" \
                    -m "$msg"
        )
        git -C "$dest" update-ref refs/heads/pin-project-lite-0.2.6 "$commit"
        git -C "$dest" symbolic-ref HEAD refs/heads/pin-project-lite-0.2.6
    }
    if grep -Fqx 'pin-project-lite = "0.2.12"' "$dest/Cargo.toml"; then
        git -C "$dest" apply "$req_patch"
        commit_patch "Relax pin-project-lite requirement to 0.2.6." Cargo.toml
    fi
    if grep -q 'PinnedDrop for InnerListener' "$dest/src/lib.rs"; then
        git -C "$dest" apply "$src_patch"
        commit_patch "Replace PinnedDrop with a pin-project-lite 0.2.6 Drop." src/lib.rs
    fi
    git -C "$dest" rev-parse HEAD

# Clone official async-broadcast 0.7.2 outside this product tree and apply
# patches/async-broadcast-pin-project-lite-0.2.6.patch. Upstream tag is
# 0.7.2 (no v prefix). Durable git dir:
# /home/hunter/.cache/splora-patches/async-broadcast-0.7.2
prepare-async-broadcast-pin-project-lite:
    #!/usr/bin/env bash
    set -euo pipefail
    dest="/home/hunter/.cache/splora-patches/async-broadcast-0.7.2"
    patch_file="{{justfile_directory()}}/patches/async-broadcast-pin-project-lite-0.2.6.patch"
    mkdir -p "$(dirname "$dest")"
    if [ ! -d "$dest/.git" ]; then
        nice -n 19 git clone --depth 1 --branch 0.7.2 https://github.com/smol-rs/async-broadcast.git "$dest"
    fi
    if grep -Fqx 'pin-project-lite = "0.2.13"' "$dest/Cargo.toml"; then
        git -C "$dest" apply "$patch_file"
        git -C "$dest" add -- Cargo.toml
        tree=$(git -C "$dest" write-tree)
        parent=$(git -C "$dest" rev-parse HEAD)
        commit=$(
            env GIT_AUTHOR_NAME="splora-patches" \
                GIT_AUTHOR_EMAIL="splora-patches@localhost" \
                GIT_COMMITTER_NAME="splora-patches" \
                GIT_COMMITTER_EMAIL="splora-patches@localhost" \
                git -C "$dest" commit-tree "$tree" -p "$parent" \
                    -m "Relax pin-project-lite requirement to 0.2.6."
        )
        git -C "$dest" update-ref refs/heads/pin-project-lite-0.2.6 "$commit"
        git -C "$dest" symbolic-ref HEAD refs/heads/pin-project-lite-0.2.6
    fi
    git -C "$dest" rev-parse HEAD

# Clone official polling 3.12.0 outside this product tree and apply
# patches/polling-pin-project-lite-0.2.6.patch. Windows pin-project-lite
# 0.2.9 is yanked on Menhera 3-day; the lockfile still records it.
# Durable git dir: /home/hunter/.cache/splora-patches/polling-3.12.0
prepare-polling-pin-project-lite:
    #!/usr/bin/env bash
    set -euo pipefail
    dest="/home/hunter/.cache/splora-patches/polling-3.12.0"
    patch_file="{{justfile_directory()}}/patches/polling-pin-project-lite-0.2.6.patch"
    mkdir -p "$(dirname "$dest")"
    if [ ! -d "$dest/.git" ]; then
        nice -n 19 git clone --depth 1 --branch v3.12.0 https://github.com/smol-rs/polling.git "$dest"
    fi
    if grep -Fqx 'pin-project-lite = "0.2.9"' "$dest/Cargo.toml"; then
        git -C "$dest" apply "$patch_file"
        git -C "$dest" add -- Cargo.toml
        tree=$(git -C "$dest" write-tree)
        parent=$(git -C "$dest" rev-parse HEAD)
        commit=$(
            env GIT_AUTHOR_NAME="splora-patches" \
                GIT_AUTHOR_EMAIL="splora-patches@localhost" \
                GIT_COMMITTER_NAME="splora-patches" \
                GIT_COMMITTER_EMAIL="splora-patches@localhost" \
                git -C "$dest" commit-tree "$tree" -p "$parent" \
                    -m "Relax pin-project-lite requirement to 0.2.6."
        )
        git -C "$dest" update-ref refs/heads/pin-project-lite-0.2.6 "$commit"
        git -C "$dest" symbolic-ref HEAD refs/heads/pin-project-lite-0.2.6
    fi
    git -C "$dest" rev-parse HEAD

# Clone official hyperium/h3 (tag h3-quinn-v0.0.10: h3 0.0.8 + h3-quinn
# 0.0.10) outside this product tree and apply
# patches/h3-pin-project-lite-0.2.6.patch then
# patches/h3-quinn-pin-project-lite-0.2.6.patch. Not a crates.io dump.
# Durable git dir: /home/hunter/.cache/splora-patches/h3-0.0.8
prepare-h3-pin-project-lite:
    #!/usr/bin/env bash
    set -euo pipefail
    dest="/home/hunter/.cache/splora-patches/h3-0.0.8"
    h3_patch="{{justfile_directory()}}/patches/h3-pin-project-lite-0.2.6.patch"
    quinn_patch="{{justfile_directory()}}/patches/h3-quinn-pin-project-lite-0.2.6.patch"
    mkdir -p "$(dirname "$dest")"
    if [ ! -d "$dest/.git" ]; then
        nice -n 19 git clone --depth 1 --branch h3-quinn-v0.0.10 https://github.com/hyperium/h3.git "$dest"
    fi
    commit_patch() {
        local msg="$1"
        shift
        git -C "$dest" add -- "$@"
        local tree parent commit
        tree=$(git -C "$dest" write-tree)
        parent=$(git -C "$dest" rev-parse HEAD)
        commit=$(
            env GIT_AUTHOR_NAME="splora-patches" \
                GIT_AUTHOR_EMAIL="splora-patches@localhost" \
                GIT_COMMITTER_NAME="splora-patches" \
                GIT_COMMITTER_EMAIL="splora-patches@localhost" \
                git -C "$dest" commit-tree "$tree" -p "$parent" \
                    -m "$msg"
        )
        git -C "$dest" update-ref refs/heads/pin-project-lite-0.2.6 "$commit"
        git -C "$dest" symbolic-ref HEAD refs/heads/pin-project-lite-0.2.6
    }
    if grep -Fqx 'pin-project-lite = { version = "0.2", default-features = false }' "$dest/h3/Cargo.toml"; then
        git -C "$dest" apply "$h3_patch"
        commit_patch "Relax pin-project-lite requirement to 0.2.6." h3/Cargo.toml
    fi
    if grep -Fqx 'tokio-util = { version = "0.7.9" }' "$dest/h3-quinn/Cargo.toml"; then
        git -C "$dest" apply "$quinn_patch"
        commit_patch "Keep tokio-util 0.7.8 so pin-project-lite stays 0.2.6." h3-quinn/Cargo.toml
    fi
    git -C "$dest" rev-parse HEAD

# Clone official hyperlocal 0.9.1 outside this product tree and apply
# patches/hyperlocal-pin-project-lite-0.2.6.patch. Not a crates.io dump.
# Durable git dir: /home/hunter/.cache/splora-patches/hyperlocal-0.9.1
prepare-hyperlocal-pin-project-lite:
    #!/usr/bin/env bash
    set -euo pipefail
    dest="/home/hunter/.cache/splora-patches/hyperlocal-0.9.1"
    patch_file="{{justfile_directory()}}/patches/hyperlocal-pin-project-lite-0.2.6.patch"
    mkdir -p "$(dirname "$dest")"
    if [ ! -d "$dest/.git" ]; then
        nice -n 19 git clone --depth 1 --branch v0.9.1 https://github.com/softprops/hyperlocal.git "$dest"
    fi
    if grep -Fqx 'pin-project-lite = "0.2"' "$dest/Cargo.toml"; then
        git -C "$dest" apply "$patch_file"
        git -C "$dest" add -- Cargo.toml
        tree=$(git -C "$dest" write-tree)
        parent=$(git -C "$dest" rev-parse HEAD)
        commit=$(
            env GIT_AUTHOR_NAME="splora-patches" \
                GIT_AUTHOR_EMAIL="splora-patches@localhost" \
                GIT_COMMITTER_NAME="splora-patches" \
                GIT_COMMITTER_EMAIL="splora-patches@localhost" \
                git -C "$dest" commit-tree "$tree" -p "$parent" \
                    -m "Relax tokio to 1.28.2 and pin-project-lite to 0.2.6."
        )
        git -C "$dest" update-ref refs/heads/pin-project-lite-0.2.6 "$commit"
        git -C "$dest" symbolic-ref HEAD refs/heads/pin-project-lite-0.2.6
    fi
    git -C "$dest" rev-parse HEAD

# Clone official zed d89e9c2124b2786a390c7a451c7488601b4da2e1 (gpui-pre
# 0.3.5 snapshot) outside this product tree, copy gpui/scheduler/zlog into
# a workspace git, and apply patches/gpui-pre-0.3.5-drop-chrono.patch.
# That patch drops chrono for jiff. Not a crates.io dump.
# Official clone: /home/hunter/.cache/splora-patches/zed-d89e9c2
# Durable git dir: /home/hunter/.cache/splora-patches/gpui-pre-0.3.5
prepare-gpui-pre-drop-chrono:
    #!/usr/bin/env bash
    set -euo pipefail
    zed="/home/hunter/.cache/splora-patches/zed-d89e9c2"
    dest="/home/hunter/.cache/splora-patches/gpui-pre-0.3.5"
    patch_file="{{justfile_directory()}}/patches/gpui-pre-0.3.5-drop-chrono.patch"
    zed_rev="d89e9c2124b2786a390c7a451c7488601b4da2e1"
    mkdir -p "$(dirname "$zed")"
    if [ -d "$dest/.git" ] && git -C "$dest" remote get-url origin >/dev/null 2>&1; then
        if git -C "$dest" remote get-url origin | grep -q 'zed-industries/zed'; then
            if [ ! -d "$zed/.git" ]; then
                mv "$dest" "$zed"
            fi
        fi
    fi
    if [ ! -d "$zed/.git" ]; then
        nice -n 19 git clone --depth 1 --filter=blob:none --sparse \
            https://github.com/zed-industries/zed.git "$zed"
        git -C "$zed" sparse-checkout set crates/gpui crates/scheduler crates/zlog
        nice -n 19 git -C "$zed" fetch --depth 1 origin "$zed_rev"
        git -C "$zed" checkout --detach "$zed_rev"
    fi
    commit_tree() {
        local msg="$1"
        local parent="${2:-}"
        git -C "$dest" add -A
        local tree commit
        tree=$(git -C "$dest" write-tree)
        if [ -n "$parent" ]; then
            commit=$(
                env GIT_AUTHOR_NAME="splora-patches" \
                    GIT_AUTHOR_EMAIL="splora-patches@localhost" \
                    GIT_COMMITTER_NAME="splora-patches" \
                    GIT_COMMITTER_EMAIL="splora-patches@localhost" \
                    git -C "$dest" commit-tree "$tree" -p "$parent" \
                        -m "$msg"
            )
        else
            commit=$(
                env GIT_AUTHOR_NAME="splora-patches" \
                    GIT_AUTHOR_EMAIL="splora-patches@localhost" \
                    GIT_COMMITTER_NAME="splora-patches" \
                    GIT_COMMITTER_EMAIL="splora-patches@localhost" \
                    git -C "$dest" commit-tree "$tree" \
                        -m "$msg"
            )
        fi
        git -C "$dest" update-ref refs/heads/drop-chrono "$commit"
        git -C "$dest" symbolic-ref HEAD refs/heads/drop-chrono
    }
    if [ ! -d "$dest/.git" ]; then
        mkdir -p "$dest/crates"
        cp -a "$zed/crates/gpui" "$dest/crates/gpui"
        cp -a "$zed/crates/scheduler" "$dest/crates/scheduler"
        cp -a "$zed/crates/zlog" "$dest/crates/zlog"
        git -C "$dest" init -q
        commit_tree "Official zed ${zed_rev} gpui, scheduler, and zlog."
        git -C "$dest" apply "$patch_file"
        commit_tree "Replace chrono with jiff in gpui-pre 0.3.5." "$(git -C "$dest" rev-parse HEAD)"
    elif grep -q 'chrono.workspace = true' "$dest/crates/gpui/Cargo.toml"; then
        git -C "$dest" apply "$patch_file"
        commit_tree "Replace chrono with jiff in gpui-pre 0.3.5." "$(git -C "$dest" rev-parse HEAD)"
    fi
    git -C "$dest" rev-parse HEAD

