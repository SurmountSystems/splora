# check-local is the laptop cargo list.
# check-remote is nix flake check on the remote builder.
# Agents do not run these recipes as crate-wide proof.

# Bare `just` lists recipes. It does not run clippy.
[private]
default:
    @just --list

# Fail unless rustc, cargo, and the Nix crane toolchain are 1.100.1 and rustc-wrapper is unset.
toolchain-1-100-1:
    #!/usr/bin/env bash
    set -euo pipefail
    cd "{{justfile_directory()}}"
    want="1.100.1"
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

check-local: toolchain-1-100-1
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
    cargo audit --no-fetch --file frontend/web/Cargo.lock
    cargo audit --no-fetch --file frontend/shared/Cargo.lock
    cargo audit --no-fetch --file frontend/splora-api/Cargo.lock
    cd frontend/native && cargo audit --no-fetch

# Local max-jobs 0. The store queried is the ssh-ng machine in
# ~/.config/nix/machines. A laptop cache hit must not satisfy this.
# Eval stays on this machine. Nothing compiles here.
check-remote:
    nix flake check --option max-jobs 0 --store 'ssh-ng://surmount-1?remote-program=/etc/surmount/niced-nix-daemon-stdio'

install:
    nix build .#splora
    nix build .#splora-liquid
