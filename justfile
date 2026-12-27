# check-local is the laptop cargo list.
# check-remote is nix flake check on the remote builder.
# Agents do not run these recipes as crate-wide proof.

# Bare `just` lists recipes. It does not run clippy.
[private]
default:
    @just --list

# Fail unless rustc, cargo, and the Nix crane toolchain are 1.101.0 and rustc-wrapper is unset.
toolchain-1-101-0:
    #!/usr/bin/env bash
    set -euo pipefail
    cd "{{justfile_directory()}}"
    want="1.101.0"
    fail() { printf '%s\n' "$*" >&2; exit 1; }
    assert_contains() {
        local label="$1"
        local text="$2"
        printf '%s\n' "$text" | grep -F -q "$want" || fail "$label is not $want: $text"
    }

    test -f rust-toolchain.toml || fail "missing rust-toolchain.toml"
    grep -E '^[[:space:]]*channel[[:space:]]*=[[:space:]]*"'"$want"'"' rust-toolchain.toml >/dev/null \
        || fail "rust-toolchain.toml channel is not $want"
    grep -F -q "rust-version = \"$want\"" Cargo.toml \
        || fail "Cargo.toml rust-version is not $want"
    grep -F -q "rust-bin.stable.\"$want\"" flake.nix \
        || fail "flake.nix crane rust-overlay pin is not $want"
    if [ -f rust-toolchain ]; then
        grep -F -q "$want" rust-toolchain || fail "rust-toolchain is not $want"
    fi

    if [ -n "${RUSTC_WRAPPER:-}" ]; then
        fail "RUSTC_WRAPPER is set (${RUSTC_WRAPPER}); it must be unset"
    fi
    if command -v rustc-wrapper >/dev/null 2>&1; then
        fail "rustc-wrapper is on PATH ($(command -v rustc-wrapper)); it must be unset"
    fi

    wrapper_hits="$(
        grep -R -n -E 'rustc-wrapper|RUSTC_WRAPPER' \
            --include='config.toml' --include='config' --include='*.nix' \
            .cargo flake.nix nix 2>/dev/null || true
    )"
    if [ -n "$wrapper_hits" ]; then
        fail "$(printf 'repo sets rustc-wrapper; it must be unset\n%s' "$wrapper_hits")"
    fi

    assert_contains "rustc" "$(rustc --version)"
    assert_contains "cargo" "$(cargo --version)"

    if command -v nix >/dev/null 2>&1; then
        grep -F -q "overrideToolchain rustToolchain" flake.nix \
            || fail "flake.nix does not pass rust-overlay ${want} to crane"
        other_pins="$(grep -E 'rust-bin\.stable\."[0-9.]+"' flake.nix | grep -v -F "$want" || true)"
        if [ -n "$other_pins" ]; then
            fail "$(printf 'flake.nix has a rust-bin.stable pin that is not %s:\n%s' "$want" "$other_pins")"
        fi
        nix_rustc=""
        if command -v timeout >/dev/null 2>&1; then
            nix_rustc="$(
                timeout 60 nix eval --offline --impure --raw --expr "
                  let
                    flake = builtins.getFlake \"path:$(pwd)\";
                    pkgs = import flake.inputs.nixpkgs {
                      system = builtins.currentSystem;
                      overlays = [ flake.inputs.rust-overlay.overlays.default ];
                    };
                    rust = pkgs.rust-bin.stable.\"${want}\".default;
                  in rust.version
                " 2>/dev/null || true
            )"
        else
            nix_rustc="$(
                nix eval --offline --impure --raw --expr "
                  let
                    flake = builtins.getFlake \"path:$(pwd)\";
                    pkgs = import flake.inputs.nixpkgs {
                      system = builtins.currentSystem;
                      overlays = [ flake.inputs.rust-overlay.overlays.default ];
                    };
                    rust = pkgs.rust-bin.stable.\"${want}\".default;
                  in rust.version
                " 2>/dev/null || true
            )"
        fi
        if [ -n "$nix_rustc" ]; then
            assert_contains "nix rust-overlay rustc" "$nix_rustc"
        fi
    fi

# Laptop cargo list. Matches flake checks that check-remote copies:
# fmt, clippy --all-features --all-targets, nextest --all-features,
# frontendShared / frontendWeb / frontendNative / frontendSploraApi
# (fmt --all -- --check, clippy --all-targets -- -D warnings, nextest),
# and craneToolchainVersions via toolchain-1-101-0. NixOS evals stay
# on check-remote. frontendWeb clippy is host --all-targets only; it
# does not pass --target wasm32-unknown-unknown.
check-local: toolchain-1-101-0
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
    cargo clippy --all-features --all-targets -- -D warnings
    cargo test --lib --all-features
    cargo nextest run --all-features
    cargo fmt --all --check --manifest-path frontend/shared/Cargo.toml
    cargo fmt --all -- --check --manifest-path frontend/shared/Cargo.toml
    cargo clippy --manifest-path frontend/shared/Cargo.toml --all-targets -- -D warnings
    cargo nextest run --manifest-path frontend/shared/Cargo.toml
    cargo fmt --all --check --manifest-path frontend/web/Cargo.toml
    cargo fmt --all -- --check --manifest-path frontend/web/Cargo.toml
    cargo clippy --manifest-path frontend/web/Cargo.toml --all-targets -- -D warnings
    cargo nextest run --manifest-path frontend/web/Cargo.toml
    cargo fmt --all --check --manifest-path frontend/splora-api/Cargo.toml
    cargo fmt --all -- --check --manifest-path frontend/splora-api/Cargo.toml
    cargo clippy --manifest-path frontend/splora-api/Cargo.toml --all-targets -- -D warnings
    cargo nextest run --manifest-path frontend/splora-api/Cargo.toml
    cargo fmt --all --check --manifest-path frontend/native/Cargo.toml
    cargo fmt --all -- --check --manifest-path frontend/native/Cargo.toml
    cargo clippy --manifest-path frontend/native/Cargo.toml --all-targets -- -D warnings
    xvfb-run --auto-servernum cargo nextest run --manifest-path frontend/native/Cargo.toml
    # .github/workflows/ci.yml names the bin electrs. Cargo.toml's bin is splora.
    cargo build --release --bin electrs
    cargo deny --offline --locked check --config cargo-deny.toml
    cargo audit --no-fetch
    cargo audit --no-fetch --file frontend/web/Cargo.lock
    cargo audit --no-fetch --file frontend/shared/Cargo.lock
    cargo audit --no-fetch --file frontend/splora-api/Cargo.lock
    cd frontend/native && cargo audit --no-fetch

# Eval is --eval-store auto on this machine. Builds stay on surmount-2
# via --store ssh-ng and max-jobs 0. A laptop cache hit must not
# satisfy the build. Do not change server nix.conf.
# Nix 2.36 flake check with --eval-store auto and --store ssh-ng prints
# "running 0 flake checks" unless the drv closure is already on the
# remote store. Copy derivations first, then flake check.
# Hold the file lock on surmount-2 for the whole recipe.
# flock(2) here is the file lock.
check-remote:
    #!/usr/bin/env bash
    set -euo pipefail
    cd "{{justfile_directory()}}"
    mkdir -p .cache
    epoch="$(date -u +%s)"
    log=".cache/check-remote-${epoch}.log"
    store='ssh-ng://surmount-2?remote-program=/etc/surmount/niced-nix-daemon-stdio'
    start="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "SPLORA_CHECK_REMOTE_START ${start}" | tee "${log}"
    echo "SPLORA_CHECK_REMOTE_LOG ${log}" | tee -a "${log}"
    file_lock_pid=""
    cleanup_file_lock() {
        if [ -n "${file_lock_pid}" ]; then
            kill "${file_lock_pid}" 2>/dev/null || true
            wait "${file_lock_pid}" 2>/dev/null || true
        fi
    }
    trap cleanup_file_lock EXIT
    # flock(2) here is the file lock.
    coproc FILE_LOCK {
        ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
            'bash -lc "exec 9>/tmp/grok-oss-builder.lock && flock 9 && echo LOCKED && exec cat >/dev/null"'
    }
    file_lock_pid="${FILE_LOCK_PID}"
    lock_line=""
    IFS= read -r -t 30 lock_line <&"${FILE_LOCK[0]}" || true
    if [ "${lock_line}" != "LOCKED" ]; then
        echo "could not hold file lock /tmp/grok-oss-builder.lock on surmount-2" | tee -a "${log}" >&2
        exit 1
    fi
    echo "SPLORA_CHECK_REMOTE_FILE_LOCK holding /tmp/grok-oss-builder.lock on surmount-2" | tee -a "${log}"
    set +e
    {
        nix copy --derivation --to "${store}" --eval-store auto \
            .#checks.x86_64-linux.nextest \
            .#checks.x86_64-linux.clippy \
            .#checks.x86_64-linux.fmt \
            .#checks.x86_64-linux.frontendShared \
            .#checks.x86_64-linux.frontendWeb \
            .#checks.x86_64-linux.frontendNative \
            .#checks.x86_64-linux.frontendSploraApi \
            .#checks.x86_64-linux.craneToolchainVersions \
            .#checks.x86_64-linux.nixosFiveInstances \
            .#checks.x86_64-linux.nixosTenUnits \
            .#checks.x86_64-linux.nixosQueueListenXorSocket \
            .#checks.x86_64-linux.nixosRemoteJsonrpcImport
        nix flake check -L --option max-jobs 0 \
            --store "${store}" \
            --eval-store auto
    } 2>&1 | tee -a "${log}"
    exit_code="${PIPESTATUS[0]}"
    set -e
    end="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "SPLORA_CHECK_REMOTE_END ${end}" | tee -a "${log}"
    echo "SPLORA_CHECK_REMOTE_EXIT ${exit_code}" | tee -a "${log}"
    exit "${exit_code}"

# Deploy gate: packages.x86_64-linux.{splora,splora-liquid,splora-http}
# plus rocksdbMoldLink (ELF NEEDED librocksdb) and getExeMainProgram.
# Those two live as packages, not flake checks, so the fast gate stays
# without release ELFs. Same store flags as check-remote. Do not overlap
# a live check-remote. Copy drv closures first so --eval-store auto plus
# --store ssh-ng actually realizes (same Nix 2.36 miss as check-remote).
# Hold the file lock on surmount-2 for the whole recipe.
# flock(2) here is the file lock.
check-remote-release:
    #!/usr/bin/env bash
    set -euo pipefail
    cd "{{justfile_directory()}}"
    mkdir -p .cache
    epoch="$(date -u +%s)"
    log=".cache/check-remote-release-${epoch}.log"
    store='ssh-ng://surmount-2?remote-program=/etc/surmount/niced-nix-daemon-stdio'
    start="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "SPLORA_CHECK_REMOTE_RELEASE_START ${start}" | tee "${log}"
    echo "SPLORA_CHECK_REMOTE_RELEASE_LOG ${log}" | tee -a "${log}"
    file_lock_pid=""
    cleanup_file_lock() {
        if [ -n "${file_lock_pid}" ]; then
            kill "${file_lock_pid}" 2>/dev/null || true
            wait "${file_lock_pid}" 2>/dev/null || true
        fi
    }
    trap cleanup_file_lock EXIT
    # flock(2) here is the file lock.
    coproc FILE_LOCK {
        ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
            'bash -lc "exec 9>/tmp/grok-oss-builder.lock && flock 9 && echo LOCKED && exec cat >/dev/null"'
    }
    file_lock_pid="${FILE_LOCK_PID}"
    lock_line=""
    IFS= read -r -t 30 lock_line <&"${FILE_LOCK[0]}" || true
    if [ "${lock_line}" != "LOCKED" ]; then
        echo "could not hold file lock /tmp/grok-oss-builder.lock on surmount-2" | tee -a "${log}" >&2
        exit 1
    fi
    echo "SPLORA_CHECK_REMOTE_RELEASE_FILE_LOCK holding /tmp/grok-oss-builder.lock on surmount-2" | tee -a "${log}"
    set +e
    {
        nix copy --derivation --to "${store}" --eval-store auto \
            .#packages.x86_64-linux.splora \
            .#packages.x86_64-linux.splora-liquid \
            .#packages.x86_64-linux.splora-http \
            .#packages.x86_64-linux.rocksdbMoldLink \
            .#packages.x86_64-linux.getExeMainProgram
        nix build -L --option max-jobs 0 --no-link \
            --store "${store}" \
            --eval-store auto \
            .#packages.x86_64-linux.splora \
            .#packages.x86_64-linux.splora-liquid \
            .#packages.x86_64-linux.splora-http \
            .#packages.x86_64-linux.rocksdbMoldLink \
            .#packages.x86_64-linux.getExeMainProgram
    } 2>&1 | tee -a "${log}"
    exit_code="${PIPESTATUS[0]}"
    set -e
    end="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "SPLORA_CHECK_REMOTE_RELEASE_END ${end}" | tee -a "${log}"
    echo "SPLORA_CHECK_REMOTE_RELEASE_EXIT ${exit_code}" | tee -a "${log}"
    exit "${exit_code}"

install:
    nix build .#splora
    nix build .#splora-liquid
