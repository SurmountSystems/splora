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
# fmt, clippy --all-targets (feature matrix plus --all-features),
# Bitcoin-only nextest (default features, named check
# sploraNextestBitcoinOnly), nextest --all-features, frontendShared /
# frontendWeb / frontendNative / frontendSploraApi (fmt --all -- --check,
# clippy --all-targets -- -D warnings, nextest), and
# craneToolchainVersions via toolchain-1-101-0. NixOS evals stay on
# check-remote. frontendWeb clippy is host --all-targets only; it
# does not pass --target wasm32-unknown-unknown.
check-local: toolchain-1-101-0
    cargo fmt --all --check
    cargo fmt --all -- --check
    cargo check --all-features
    cargo check --no-default-features
    cargo check -F liquid
    cargo check -F electrum-discovery
    cargo check -F electrum-discovery,liquid
    cargo clippy --all-targets -- -D warnings
    cargo clippy -F electrum-discovery --all-targets -- -D warnings
    cargo clippy -F liquid --all-targets -- -D warnings
    cargo clippy -F electrum-discovery,liquid --all-targets -- -D warnings
    cargo clippy --all --all-targets -- -D warnings
    cargo clippy --all-features --all-targets -- -D warnings
    cargo test --lib
    cargo nextest run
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
# nix flake check with --eval-store auto and --store ssh-ng can print
# "running 0 flake checks" and EXIT 0 while check outputs are absent
# on surmount-2. Copy every check derivation, including bitcoindCpuFlags,
# then nix build every check. Fail if any output is missing on
# surmount-2. Dump each derivation's build log with nix log on
# surmount-2. Do not call nix log over ssh-ng.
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
    file_lock_remote_pid=""
    cleanup_file_lock() {
        if [ -n "${file_lock_pid}" ]; then
            pkill -P "${file_lock_pid}" 2>/dev/null || true
            kill "${file_lock_pid}" 2>/dev/null || true
            wait "${file_lock_pid}" 2>/dev/null || true
        fi
        if [ -n "${file_lock_remote_pid}" ]; then
            ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "pkill -P ${file_lock_remote_pid} 2>/dev/null || true; kill ${file_lock_remote_pid} 2>/dev/null || true" \
                || true
        fi
    }
    trap cleanup_file_lock INT TERM EXIT
    # flock(2) here is the file lock.
    coproc FILE_LOCK {
        ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
            'bash --noprofile --norc -lc '\''echo FILE_LOCK_REMOTE_PID $$; exec 9>/tmp/grok-oss-builder.lock && flock 9 && echo LOCKED && exec cat >/dev/null'\'''
    }
    file_lock_pid="${FILE_LOCK_PID}"
    lock_line=""
    pid_line=""
    IFS= read -r -t 2400 pid_line <&"${FILE_LOCK[0]}" || true
    case "${pid_line}" in
      FILE_LOCK_REMOTE_PID*)
        file_lock_remote_pid="${pid_line#FILE_LOCK_REMOTE_PID }"
        IFS= read -r -t 2400 lock_line <&"${FILE_LOCK[0]}" || true
        ;;
      *)
        lock_line="${pid_line}"
        ;;
    esac
    if [ "${lock_line}" != "LOCKED" ]; then
        echo "could not hold file lock /tmp/grok-oss-builder.lock on surmount-2" | tee -a "${log}" >&2
        exit 1
    fi
    echo "SPLORA_CHECK_REMOTE_FILE_LOCK holding /tmp/grok-oss-builder.lock on surmount-2" | tee -a "${log}"
    set +e
    {
        set -euo pipefail
        nix copy --derivation --to "${store}" --eval-store auto \
            .#checks.x86_64-linux.nextest \
            .#checks.x86_64-linux.clippy \
            .#checks.x86_64-linux.clippyDefaultAllTargets \
            .#checks.x86_64-linux.clippyElectrumDiscoveryAllTargets \
            .#checks.x86_64-linux.clippyLiquidAllTargets \
            .#checks.x86_64-linux.clippyElectrumDiscoveryLiquidAllTargets \
            .#checks.x86_64-linux.fmt \
            .#checks.x86_64-linux.frontendShared \
            .#checks.x86_64-linux.frontendSploraApi \
            .#checks.x86_64-linux.frontendWeb \
            .#checks.x86_64-linux.frontendNative \
            .#checks.x86_64-linux.craneToolchainVersions \
            .#checks.x86_64-linux.nixosFiveInstances \
            .#checks.x86_64-linux.nixosTenUnits \
            .#checks.x86_64-linux.nixosQueueListenXorSocket \
            .#checks.x86_64-linux.nixosRemoteJsonrpcImport \
            .#checks.x86_64-linux.bitcoindCpuFlags \
            .#checks.x86_64-linux.nixosHddBlockStorage \
            .#checks.x86_64-linux.nixosTestnet5OptIn \
            .#checks.x86_64-linux.nixosXbtOptIn \
            .#checks.x86_64-linux.nixosDatumUserAndCookie \
            .#checks.x86_64-linux.nixosDaemonPortsPairwiseDistinct \
            .#checks.x86_64-linux.nixosInstancesRejectUnknownKeys \
            .#checks.x86_64-linux.sploraNextestBitcoinOnly
        nix build -L --option max-jobs 0 --no-link \
            --store "${store}" \
            --eval-store auto \
            .#checks.x86_64-linux.nextest \
            .#checks.x86_64-linux.clippy \
            .#checks.x86_64-linux.clippyDefaultAllTargets \
            .#checks.x86_64-linux.clippyElectrumDiscoveryAllTargets \
            .#checks.x86_64-linux.clippyLiquidAllTargets \
            .#checks.x86_64-linux.clippyElectrumDiscoveryLiquidAllTargets \
            .#checks.x86_64-linux.fmt \
            .#checks.x86_64-linux.frontendShared \
            .#checks.x86_64-linux.frontendSploraApi \
            .#checks.x86_64-linux.frontendWeb \
            .#checks.x86_64-linux.frontendNative \
            .#checks.x86_64-linux.craneToolchainVersions \
            .#checks.x86_64-linux.nixosFiveInstances \
            .#checks.x86_64-linux.nixosTenUnits \
            .#checks.x86_64-linux.nixosQueueListenXorSocket \
            .#checks.x86_64-linux.nixosRemoteJsonrpcImport \
            .#checks.x86_64-linux.bitcoindCpuFlags \
            .#checks.x86_64-linux.nixosHddBlockStorage \
            .#checks.x86_64-linux.nixosTestnet5OptIn \
            .#checks.x86_64-linux.nixosXbtOptIn \
            .#checks.x86_64-linux.nixosDatumUserAndCookie \
            .#checks.x86_64-linux.nixosDaemonPortsPairwiseDistinct \
            .#checks.x86_64-linux.nixosInstancesRejectUnknownKeys \
            .#checks.x86_64-linux.sploraNextestBitcoinOnly
        for attr in \
            .#checks.x86_64-linux.nextest \
            .#checks.x86_64-linux.clippy \
            .#checks.x86_64-linux.clippyDefaultAllTargets \
            .#checks.x86_64-linux.clippyElectrumDiscoveryAllTargets \
            .#checks.x86_64-linux.clippyLiquidAllTargets \
            .#checks.x86_64-linux.clippyElectrumDiscoveryLiquidAllTargets \
            .#checks.x86_64-linux.fmt \
            .#checks.x86_64-linux.frontendShared \
            .#checks.x86_64-linux.frontendSploraApi \
            .#checks.x86_64-linux.frontendWeb \
            .#checks.x86_64-linux.frontendNative \
            .#checks.x86_64-linux.craneToolchainVersions \
            .#checks.x86_64-linux.nixosFiveInstances \
            .#checks.x86_64-linux.nixosTenUnits \
            .#checks.x86_64-linux.nixosQueueListenXorSocket \
            .#checks.x86_64-linux.nixosRemoteJsonrpcImport \
            .#checks.x86_64-linux.bitcoindCpuFlags \
            .#checks.x86_64-linux.nixosHddBlockStorage \
            .#checks.x86_64-linux.nixosTestnet5OptIn \
            .#checks.x86_64-linux.nixosXbtOptIn \
            .#checks.x86_64-linux.nixosDatumUserAndCookie \
            .#checks.x86_64-linux.nixosDaemonPortsPairwiseDistinct \
            .#checks.x86_64-linux.nixosInstancesRejectUnknownKeys \
            .#checks.x86_64-linux.sploraNextestBitcoinOnly
        do
            out="$(nix build --option max-jobs 0 --no-link --print-out-paths \
                --store "${store}" \
                --eval-store auto \
                "${attr}")"
            echo "SPLORA_CHECK_REMOTE_OUT ${attr} ${out}"
            case "${out}" in
                /nix/store/*) ;;
                *)
                    echo "check output is not a nix store path: ${attr} ${out}" >&2
                    exit 1
                    ;;
            esac
            if [ "$(printf '%s\n' "${out}" | wc -l)" -ne 1 ]; then
                echo "check produced multiple outputs: ${attr} ${out}" >&2
                exit 1
            fi
            ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "bash -lc 'test -e ${out}'" || {
                echo "check output missing on surmount-2: ${attr} ${out}" >&2
                exit 1
            }
            echo "SPLORA_CHECK_REMOTE_NIX_LOG start ${attr}"
            printf '%s\n' \
                'set -euo pipefail' \
                'out="${CHECK_OUT:?}"' \
                'test -e "${out}"' \
                'deriver="$(nix-store -q --deriver "${out}")"' \
                'printf "%s\n" "SPLORA_CHECK_REMOTE_DERIVER=${deriver}"' \
                'if [ -z "${deriver}" ] || [ "${deriver}" = unknown-deriver ]; then' \
                '  echo "check deriver is missing or unknown-deriver" >&2' \
                '  exit 1' \
                'fi' \
                'test -e "${deriver}"' \
                'nix log "${deriver}"' \
            | ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "bash -lc 'export CHECK_OUT=${out}; bash -s'"
            echo "SPLORA_CHECK_REMOTE_NIX_LOG end ${attr}"
        done
    } 2>&1 | tee -a "${log}"
    exit_code="${PIPESTATUS[0]}"
    set -e
    end="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "SPLORA_CHECK_REMOTE_END ${end}" | tee -a "${log}"
    echo "SPLORA_CHECK_REMOTE_EXIT ${exit_code}" | tee -a "${log}"
    exit "${exit_code}"

# Four GitHub CI clippy flake checks, each nix-built separately. File
# lock around each nix command. Record stdout, stderr, and exit
# (including nonzero). Export nix log next to each .cache log. TMPDIR
# and CARGO_TARGET_DIR on /mnt/hdd or /dev/shm. Do not chmod the file
# lock. Do not skip liquid.
clippy-ci-matrix:
    #!/usr/bin/env bash
    set -euo pipefail
    cd "{{justfile_directory()}}"
    mkdir -p .cache
    epoch="$(date -u +%s)"
    store='ssh-ng://surmount-2?remote-program=/etc/surmount/niced-nix-daemon-stdio'
    if [ -d /mnt/hdd ]; then
        scratch=/mnt/hdd
    elif [ -d /dev/shm ]; then
        scratch=/dev/shm
    else
        echo "TMPDIR requires /mnt/hdd or /dev/shm" >&2
        exit 1
    fi
    export TMPDIR="${scratch}/splora-clippy-ci-matrix-tmp"
    export CARGO_TARGET_DIR="${scratch}/splora-clippy-ci-matrix-target"
    mkdir -p "${TMPDIR}" "${CARGO_TARGET_DIR}"
    start="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "SPLORA_CLIPPY_CI_MATRIX_START ${start}"
    echo "SPLORA_CLIPPY_CI_MATRIX_EPOCH ${epoch}"
    echo "SPLORA_CLIPPY_CI_MATRIX_TMPDIR ${TMPDIR}"
    echo "SPLORA_CLIPPY_CI_MATRIX_CARGO_TARGET_DIR ${CARGO_TARGET_DIR}"
    file_lock_pid=""
    file_lock_remote_pid=""
    cleanup_file_lock() {
        if [ -n "${file_lock_pid}" ]; then
            pkill -P "${file_lock_pid}" 2>/dev/null || true
            kill "${file_lock_pid}" 2>/dev/null || true
            wait "${file_lock_pid}" 2>/dev/null || true
        fi
        if [ -n "${file_lock_remote_pid}" ]; then
            ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "pkill -P ${file_lock_remote_pid} 2>/dev/null || true; kill ${file_lock_remote_pid} 2>/dev/null || true" \
                || true
        fi
    }
    trap cleanup_file_lock INT TERM EXIT
    # flock(2) here is the file lock.
    coproc FILE_LOCK {
        ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
            'bash --noprofile --norc -lc '\''echo FILE_LOCK_REMOTE_PID $$; exec 9>/tmp/grok-oss-builder.lock && flock 9 && echo LOCKED && exec cat >/dev/null'\'''
    }
    file_lock_pid="${FILE_LOCK_PID}"
    lock_line=""
    pid_line=""
    IFS= read -r -t 2400 pid_line <&"${FILE_LOCK[0]}" || true
    case "${pid_line}" in
      FILE_LOCK_REMOTE_PID*)
        file_lock_remote_pid="${pid_line#FILE_LOCK_REMOTE_PID }"
        IFS= read -r -t 2400 lock_line <&"${FILE_LOCK[0]}" || true
        ;;
      *)
        lock_line="${pid_line}"
        ;;
    esac
    if [ "${lock_line}" != "LOCKED" ]; then
        echo "could not hold file lock /tmp/grok-oss-builder.lock on surmount-2" >&2
        exit 1
    fi
    echo "SPLORA_CLIPPY_CI_MATRIX_FILE_LOCK holding /tmp/grok-oss-builder.lock"
    matrix_exit=0
    set +e
    for pair in \
        'clippyDefaultAllTargets default' \
        'clippyElectrumDiscoveryAllTargets electrum-discovery' \
        'clippyLiquidAllTargets liquid' \
        'clippyElectrumDiscoveryLiquidAllTargets electrum-discovery-liquid'
    do
        check="${pair%% *}"
        slug="${pair#* }"
        attr=".#checks.x86_64-linux.${check}"
        log=".cache/clippy-${slug}-${epoch}.log"
        nix_log=".cache/clippy-${slug}-${epoch}.nix-log"
        : >"${log}"
        : >"${nix_log}"
        echo "SPLORA_CLIPPY_CI_MATRIX_ATTR ${attr}" | tee -a "${log}"
        echo "SPLORA_CLIPPY_CI_MATRIX_SLUG ${slug}" | tee -a "${log}"
        echo "SPLORA_CLIPPY_CI_MATRIX_LOG ${log}" | tee -a "${log}"
        echo "SPLORA_CLIPPY_CI_MATRIX_TMPDIR ${TMPDIR}" | tee -a "${log}"
        echo "SPLORA_CLIPPY_CI_MATRIX_CARGO_TARGET_DIR ${CARGO_TARGET_DIR}" | tee -a "${log}"
        # File lock is held for this nix copy.
        nix copy --derivation --to "${store}" --eval-store auto "${attr}" 2>&1 | tee -a "${log}"
        copy_code="${PIPESTATUS[0]}"
        echo "SPLORA_CLIPPY_CI_MATRIX_COPY_EXIT ${copy_code}" | tee -a "${log}"
        if [ "${copy_code}" -ne 0 ]; then
            matrix_exit=1
        fi
        # File lock is held for this nix build.
        nix build -L --option max-jobs 0 --no-link \
            --store "${store}" \
            --eval-store auto \
            "${attr}" 2>&1 | tee -a "${log}"
        build_code="${PIPESTATUS[0]}"
        echo "SPLORA_CLIPPY_CI_MATRIX_BUILD_EXIT ${build_code}" | tee -a "${log}"
        echo "SPLORA_CLIPPY_CI_MATRIX_EXIT ${build_code}" | tee -a "${log}"
        if [ "${build_code}" -ne 0 ]; then
            matrix_exit=1
        fi
        drv="$(nix eval --raw --eval-store auto "${attr}.drvPath" 2>>"${log}")"
        drv_code=$?
        echo "SPLORA_CLIPPY_CI_MATRIX_DRV ${drv}" | tee -a "${log}"
        echo "SPLORA_CLIPPY_CI_MATRIX_DRV_EXIT ${drv_code}" | tee -a "${log}"
        nix_log_code=0
        if [ "${drv_code}" -eq 0 ] && [ -n "${drv}" ]; then
            # File lock is held for this remote nix log. Do not call
            # nix log over ssh-ng.
            printf '%s\n' \
                'set -euo pipefail' \
                'if [ -d /mnt/hdd ]; then scratch=/mnt/hdd' \
                'elif [ -d /dev/shm ]; then scratch=/dev/shm' \
                'else echo TMPDIR requires /mnt/hdd or /dev/shm >&2; exit 1' \
                'fi' \
                'export TMPDIR="${scratch}/splora-clippy-ci-matrix-tmp"' \
                'export CARGO_TARGET_DIR="${scratch}/splora-clippy-ci-matrix-target"' \
                'mkdir -p "${TMPDIR}" "${CARGO_TARGET_DIR}"' \
                'drv="${CLIPPY_DRV:?}"' \
                'nix log "${drv}"' \
            | ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "bash -lc 'export CLIPPY_DRV=${drv}; bash -s'" \
                >"${nix_log}" 2>&1 || nix_log_code=$?
        else
            echo "no drvPath for ${attr}" >"${nix_log}"
            nix_log_code=1
        fi
        echo "SPLORA_CLIPPY_CI_MATRIX_NIX_LOG ${nix_log}" | tee -a "${log}"
        echo "SPLORA_CLIPPY_CI_MATRIX_NIX_LOG_EXIT ${nix_log_code}" | tee -a "${log}"
    done
    set -e
    end="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "SPLORA_CLIPPY_CI_MATRIX_END ${end}"
    echo "SPLORA_CLIPPY_CI_MATRIX_MATRIX_EXIT ${matrix_exit}"
    exit "${matrix_exit}"

# Deploy gate: packages.x86_64-linux.{splora,splora-liquid,splora-http,bitcoind}
# plus rocksdbMoldLink (ELF NEEDED librocksdb) and getExeMainProgram.
# Those two live as packages, not flake checks, so the fast gate stays
# without release ELFs. Same store flags as check-remote. Do not overlap
# a live check-remote. Copy drv closures first so --eval-store auto plus
# --store ssh-ng actually realizes (same Nix 2.36 miss as check-remote).
# After the bitcoind package build: bitcoind -version contains v32.2.0,
# readelf -d shows NEEDED libsecp256k1.so.7, the realized drv env on
# surmount-2 has NIX_CFLAGS_COMPILE and NIX_CXXFLAGS_COMPILE with
# -march=x86-64-v3 (or host gcc.arch if the drv set that), and tagged
# SPLORA_BITCOIND_NIX_CFLAGS_COMPILE and SPLORA_BITCOIND_NIX_CXXFLAGS_COMPILE
# prints come from that derivation's nix log on surmount-2 when the
# current captured log has none (cached bitcoind). Do not call nix log
# over ssh-ng. cmake -L does not print compiler flags.
# Hold the file lock on surmount-2 for the whole recipe.
# flock(2) here is the file lock.
check-remote-release:
    #!/usr/bin/env bash
    set -euo pipefail
    # Also realize bitcoind-knots and datum. Knots -version contains
    # v29.5.1.knots20260508. Drv env flags plus tagged
    # SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE and
    # SPLORA_BITCOIND_KNOTS_NIX_CXXFLAGS_COMPILE come from that
    # derivation's nix log on surmount-2 when the current captured log
    # has none (cached knots). Same -march=x86-64-v3 / no -march=native
    # rule as Core. datum_gateway exists and --version contains v0.5.0-beta.
    cd "{{justfile_directory()}}"
    mkdir -p .cache
    epoch="$(date -u +%s)"
    log=".cache/check-remote-release-${epoch}.log"
    store='ssh-ng://surmount-2?remote-program=/etc/surmount/niced-nix-daemon-stdio'
    start="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "SPLORA_CHECK_REMOTE_RELEASE_START ${start}" | tee "${log}"
    echo "SPLORA_CHECK_REMOTE_RELEASE_LOG ${log}" | tee -a "${log}"
    file_lock_pid=""
    file_lock_remote_pid=""
    cleanup_file_lock() {
        if [ -n "${file_lock_pid}" ]; then
            pkill -P "${file_lock_pid}" 2>/dev/null || true
            kill "${file_lock_pid}" 2>/dev/null || true
            wait "${file_lock_pid}" 2>/dev/null || true
        fi
        if [ -n "${file_lock_remote_pid}" ]; then
            ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "pkill -P ${file_lock_remote_pid} 2>/dev/null || true; kill ${file_lock_remote_pid} 2>/dev/null || true" \
                || true
        fi
    }
    trap cleanup_file_lock INT TERM EXIT
    # flock(2) here is the file lock.
    coproc FILE_LOCK {
        ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
            'bash --noprofile --norc -lc '\''echo FILE_LOCK_REMOTE_PID $$; exec 9>/tmp/grok-oss-builder.lock && flock 9 && echo LOCKED && exec cat >/dev/null'\'''
    }
    file_lock_pid="${FILE_LOCK_PID}"
    lock_line=""
    pid_line=""
    IFS= read -r -t 2400 pid_line <&"${FILE_LOCK[0]}" || true
    case "${pid_line}" in
      FILE_LOCK_REMOTE_PID*)
        file_lock_remote_pid="${pid_line#FILE_LOCK_REMOTE_PID }"
        IFS= read -r -t 2400 lock_line <&"${FILE_LOCK[0]}" || true
        ;;
      *)
        lock_line="${pid_line}"
        ;;
    esac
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
            .#packages.x86_64-linux.getExeMainProgram \
            .#packages.x86_64-linux.bitcoind \
            .#packages.x86_64-linux.bitcoind-knots \
            .#packages.x86_64-linux.datum
        nix build -L --option max-jobs 0 --no-link \
            --store "${store}" \
            --eval-store auto \
            .#packages.x86_64-linux.splora \
            .#packages.x86_64-linux.splora-liquid \
            .#packages.x86_64-linux.splora-http \
            .#packages.x86_64-linux.rocksdbMoldLink \
            .#packages.x86_64-linux.getExeMainProgram \
            .#packages.x86_64-linux.bitcoind \
            .#packages.x86_64-linux.bitcoind-knots \
            .#packages.x86_64-linux.datum
    } 2>&1 | tee -a "${log}"
    exit_code="${PIPESTATUS[0]}"
    if [ "${exit_code}" -eq 0 ]; then
        # After the bitcoind package build.
        {
            set -euo pipefail
            echo "SPLORA_CHECK_REMOTE_RELEASE_BITCOIND_VERIFY start"
            bitcoind_out="$(nix build --option max-jobs 0 --no-link --print-out-paths \
                --store "${store}" \
                --eval-store auto \
                .#packages.x86_64-linux.bitcoind)"
            echo "SPLORA_CHECK_REMOTE_RELEASE_BITCOIND ${bitcoind_out}"
            case "${bitcoind_out}" in
                /nix/store/*) ;;
                *)
                    echo "bitcoind store path is not a nix store path: ${bitcoind_out}" >&2
                    exit 1
                    ;;
            esac
            version_out="$(ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "bash -lc '${bitcoind_out}/bin/bitcoind -version'")"
            printf '%s\n' "${version_out}"
            printf '%s\n' "${version_out}" | grep -F -q 'v32.2.0' || {
                echo "bitcoind -version does not contain v32.2.0" >&2
                exit 1
            }
            needed_out="$(ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "bash -lc 'readelf -d ${bitcoind_out}/bin/bitcoind'")"
            printf '%s\n' "${needed_out}"
            printf '%s\n' "${needed_out}" | grep -E -q 'NEEDED.*libsecp256k1\.so\.7' || {
                echo "readelf -d missing NEEDED libsecp256k1.so.7" >&2
                exit 1
            }
            drv_probe="$(
                printf '%s\n' \
                    'set -euo pipefail' \
                    'out="${BITCOIND_OUT:?}"' \
                    'bin="${out}/bin/bitcoind"' \
                    'test -x "${bin}"' \
                    'deriver="$(nix-store -q --deriver "${out}")"' \
                    'printf "%s\n" "SPLORA_BITCOIND_DERIVER=${deriver}"' \
                    'if [ -z "${deriver}" ] || [ "${deriver}" = unknown-deriver ]; then' \
                    '  echo "bitcoind deriver is missing or unknown-deriver" >&2' \
                    '  exit 1' \
                    'fi' \
                    'test -f "${deriver}"' \
                    'extract_drv_env() {' \
                    '  local key="$1"' \
                    '  sed -n "s/.*(\"${key}\",\"\\([^\"]*\\)\").*/\\1/p" "${deriver}" | head -n 1' \
                    '}' \
                    'cflags="$(extract_drv_env NIX_CFLAGS_COMPILE)"' \
                    'cxxflags="$(extract_drv_env NIX_CXXFLAGS_COMPILE)"' \
                    'gcc_arch="$(extract_drv_env gcc.arch)"' \
                    'json="$(nix --extra-experimental-features "nix-command flakes" derivation show "${out}" || true)"' \
                    'if [ -n "${json}" ]; then' \
                    '  extract_json_env() {' \
                    '    local key="$1"' \
                    '    printf "%s\n" "${json}" | sed -n "s/.*\"${key}\":[[:space:]]*\"\\([^\"]*\\)\".*/\\1/p" | head -n 1' \
                    '  }' \
                    '  json_cflags="$(extract_json_env NIX_CFLAGS_COMPILE)"' \
                    '  json_cxxflags="$(extract_json_env NIX_CXXFLAGS_COMPILE)"' \
                    '  printf "%s\n" "SPLORA_BITCOIND_JSON_NIX_CFLAGS_COMPILE=${json_cflags}"' \
                    '  printf "%s\n" "SPLORA_BITCOIND_JSON_NIX_CXXFLAGS_COMPILE=${json_cxxflags}"' \
                    '  if [ -z "${cflags}" ]; then' \
                    '    cflags="${json_cflags}"' \
                    '  elif [ -n "${json_cflags}" ] && [ "${cflags}" != "${json_cflags}" ]; then' \
                    '    echo "bitcoind drv NIX_CFLAGS_COMPILE ATerm and nix derivation show disagree: ${cflags} vs ${json_cflags}" >&2' \
                    '    exit 1' \
                    '  fi' \
                    '  if [ -z "${cxxflags}" ]; then' \
                    '    cxxflags="${json_cxxflags}"' \
                    '  elif [ -n "${json_cxxflags}" ] && [ "${cxxflags}" != "${json_cxxflags}" ]; then' \
                    '    echo "bitcoind drv NIX_CXXFLAGS_COMPILE ATerm and nix derivation show disagree: ${cxxflags} vs ${json_cxxflags}" >&2' \
                    '    exit 1' \
                    '  fi' \
                    'fi' \
                    'printf "%s\n" "SPLORA_BITCOIND_DRV_NIX_CFLAGS_COMPILE=${cflags}"' \
                    'printf "%s\n" "SPLORA_BITCOIND_DRV_NIX_CXXFLAGS_COMPILE=${cxxflags}"' \
                    'printf "%s\n" "SPLORA_BITCOIND_DRV_GCC_ARCH=${gcc_arch}"' \
                | ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                    "bash -lc 'export BITCOIND_OUT=${bitcoind_out}; bash -s'"
            )"
            printf '%s\n' "${drv_probe}"
            cflags="$(printf '%s\n' "${drv_probe}" | sed -n 's/^SPLORA_BITCOIND_DRV_NIX_CFLAGS_COMPILE=//p' | tail -n 1)"
            cxxflags="$(printf '%s\n' "${drv_probe}" | sed -n 's/^SPLORA_BITCOIND_DRV_NIX_CXXFLAGS_COMPILE=//p' | tail -n 1)"
            gcc_arch="$(printf '%s\n' "${drv_probe}" | sed -n 's/^SPLORA_BITCOIND_DRV_GCC_ARCH=//p' | tail -n 1)"
            want_march="-march=x86-64-v3"
            if [ -n "${gcc_arch}" ] && [ "${gcc_arch}" != native ]; then
                want_march="-march=${gcc_arch}"
            fi
            echo "SPLORA_CHECK_REMOTE_RELEASE_BITCOIND_WANT_MARCH ${want_march}"
            fail_flags() {
                echo "$1" >&2
                exit 1
            }
            assert_drv_flags() {
                local name="$1"
                local value="$2"
                if [ -z "${value}" ]; then
                    fail_flags "bitcoind drv ${name} is missing or empty"
                fi
                if printf '%s\n' "${value}" | grep -F -q -- '-march=native'; then
                    fail_flags "bitcoind drv ${name} contains -march=native: ${value}"
                fi
                local tokens
                tokens="$(printf '%s\n' "${value}" | grep -oE -- '-march=[^[:space:]]+' || true)"
                if [ -z "${tokens}" ]; then
                    fail_flags "bitcoind drv ${name} has no -march=: ${value}"
                fi
                printf '%s\n' "${tokens}" | grep -F -x -q -- "${want_march}" || \
                    fail_flags "bitcoind drv ${name} missing ${want_march}: ${value}"
            }
            assert_drv_flags NIX_CFLAGS_COMPILE "${cflags}"
            assert_drv_flags NIX_CXXFLAGS_COMPILE "${cxxflags}"
            deriver="$(printf '%s\n' "${drv_probe}" | sed -n 's/^SPLORA_BITCOIND_DERIVER=//p' | tail -n 1)"
            if [ -z "${deriver}" ] || [ "${deriver}" = unknown-deriver ]; then
                echo "bitcoind deriver is missing or unknown-deriver" >&2
                exit 1
            fi
            echo "SPLORA_CHECK_REMOTE_RELEASE_NIX_LOG start ${deriver}"
            bitcoind_nix_log="$(
                printf '%s\n' \
                    'set -euo pipefail' \
                    'deriver="${BITCOIND_DERIVER:?}"' \
                    'test -e "${deriver}"' \
                    'nix log "${deriver}"' \
                | ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                    "bash -lc 'export BITCOIND_DERIVER=${deriver}; bash -s'"
            )"
            printf '%s\n' "${bitcoind_nix_log}"
            echo "SPLORA_CHECK_REMOTE_RELEASE_NIX_LOG end ${deriver}"
            # Tagged prints from this run's captured log first. nix log on
            # surmount-2 only when that log has none (cached bitcoind).
            # Do not treat SPLORA_BITCOIND_DRV_* env probe lines as tagged
            # prints. Missing tags fail; do not hide them with drv flags.
            c_tag="$(grep -E '^SPLORA_BITCOIND_NIX_CFLAGS_COMPILE=' "${log}" | tail -n 1 || true)"
            cxx_tag="$(grep -E '^SPLORA_BITCOIND_NIX_CXXFLAGS_COMPILE=' "${log}" | tail -n 1 || true)"
            if [ -z "${c_tag}" ]; then
                c_tag="$(printf '%s\n' "${bitcoind_nix_log}" | grep -E '^SPLORA_BITCOIND_NIX_CFLAGS_COMPILE=' | tail -n 1 || true)"
            fi
            if [ -z "${cxx_tag}" ]; then
                cxx_tag="$(printf '%s\n' "${bitcoind_nix_log}" | grep -E '^SPLORA_BITCOIND_NIX_CXXFLAGS_COMPILE=' | tail -n 1 || true)"
            fi
            if [ -z "${c_tag}" ] || [ -z "${cxx_tag}" ]; then
                echo "bitcoind derivation build log missing SPLORA_BITCOIND_NIX_CFLAGS_COMPILE / SPLORA_BITCOIND_NIX_CXXFLAGS_COMPILE tagged prints" >&2
                exit 1
            fi
            printf '%s\n' "${c_tag}"
            printf '%s\n' "${cxx_tag}"
            assert_tag() {
                local name="$1"
                local line="$2"
                if printf '%s\n' "${line}" | grep -F -q -- '-march=native'; then
                    fail_flags "tagged ${name} contains -march=native: ${line}"
                fi
                local tokens
                tokens="$(printf '%s\n' "${line}" | grep -oE -- '-march=[^[:space:]]+' || true)"
                if [ -z "${tokens}" ]; then
                    fail_flags "tagged ${name} has no -march=: ${line}"
                fi
                printf '%s\n' "${tokens}" | grep -F -x -q -- "${want_march}" || \
                    fail_flags "tagged ${name} missing ${want_march}: ${line}"
            }
            assert_tag SPLORA_BITCOIND_NIX_CFLAGS_COMPILE "${c_tag}"
            assert_tag SPLORA_BITCOIND_NIX_CXXFLAGS_COMPILE "${cxx_tag}"
            echo "SPLORA_CHECK_REMOTE_RELEASE_BITCOIND_VERIFY ok"
        } 2>&1 | tee -a "${log}"
        verify_code="${PIPESTATUS[0]}"
        if [ "${verify_code}" -ne 0 ]; then
            exit_code="${verify_code}"
        fi
    fi
    if [ "${exit_code}" -eq 0 ]; then
        {
            echo "SPLORA_CHECK_REMOTE_RELEASE_BITCOIND_KNOTS_VERIFY start"
            knots_out="$(nix build --option max-jobs 0 --no-link --print-out-paths \
                --store "${store}" \
                --eval-store auto \
                .#packages.x86_64-linux.bitcoind-knots)"
            echo "SPLORA_CHECK_REMOTE_RELEASE_BITCOIND_KNOTS ${knots_out}"
            case "${knots_out}" in
                /nix/store/*) ;;
                *)
                    echo "bitcoind-knots store path is not a nix store path: ${knots_out}" >&2
                    exit 1
                    ;;
            esac
            version_out="$(ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "bash -lc '${knots_out}/bin/bitcoind -version'")"
            printf '%s\n' "${version_out}"
            printf '%s\n' "${version_out}" | grep -F -q 'v29.5.1.knots20260508' || {
                echo "bitcoind-knots -version does not contain v29.5.1.knots20260508" >&2
                exit 1
            }
            echo "SPLORA_CHECK_REMOTE_RELEASE_BITCOIND_KNOTS_DRV_PROBE start"
            deriver="$(ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "bash -lc 'nix-store --query --deriver ${knots_out}'")"
            echo "SPLORA_BITCOIND_KNOTS_DERIVER=${deriver}"
            case "${deriver}" in
                /nix/store/*.drv) ;;
                *)
                    echo "bitcoind-knots deriver is not a drv path: ${deriver}" >&2
                    exit 1
                    ;;
            esac
            drv_probe="$(printf '%s\n' \
                    'set -euo pipefail' \
                    'out="${BITCOIND_KNOTS_OUT:?}"' \
                    'deriver="${BITCOIND_KNOTS_DERIVER:?}"' \
                    'test -e "${deriver}"' \
                    'extract_drv_env() {' \
                    '  local key="$1"' \
                    '  sed -n "s/.*(\"${key}\",\"\\([^\"]*\\)\").*/\\1/p" "${deriver}" | head -n 1' \
                    '}' \
                    'cflags="$(extract_drv_env NIX_CFLAGS_COMPILE)"' \
                    'cxxflags="$(extract_drv_env NIX_CXXFLAGS_COMPILE)"' \
                    'gcc_arch="$(extract_drv_env gcc.arch)"' \
                    'json="$(nix --extra-experimental-features "nix-command flakes" derivation show "${out}" || true)"' \
                    'if [ -n "${json}" ]; then' \
                    '  extract_json_env() {' \
                    '    local key="$1"' \
                    '    printf "%s\n" "${json}" | sed -n "s/.*\"${key}\":[[:space:]]*\"\\([^\"]*\\)\".*/\\1/p" | head -n 1' \
                    '  }' \
                    '  json_cflags="$(extract_json_env NIX_CFLAGS_COMPILE)"' \
                    '  json_cxxflags="$(extract_json_env NIX_CXXFLAGS_COMPILE)"' \
                    '  printf "%s\n" "SPLORA_BITCOIND_KNOTS_JSON_NIX_CFLAGS_COMPILE=${json_cflags}"' \
                    '  printf "%s\n" "SPLORA_BITCOIND_KNOTS_JSON_NIX_CXXFLAGS_COMPILE=${json_cxxflags}"' \
                    '  if [ -z "${cflags}" ]; then' \
                    '    cflags="${json_cflags}"' \
                    '  elif [ -n "${json_cflags}" ] && [ "${cflags}" != "${json_cflags}" ]; then' \
                    '    echo "bitcoind-knots drv NIX_CFLAGS_COMPILE ATerm and nix derivation show disagree: ${cflags} vs ${json_cflags}" >&2' \
                    '    exit 1' \
                    '  fi' \
                    '  if [ -z "${cxxflags}" ]; then' \
                    '    cxxflags="${json_cxxflags}"' \
                    '  elif [ -n "${json_cxxflags}" ] && [ "${cxxflags}" != "${json_cxxflags}" ]; then' \
                    '    echo "bitcoind-knots drv NIX_CXXFLAGS_COMPILE ATerm and nix derivation show disagree: ${cxxflags} vs ${json_cxxflags}" >&2' \
                    '    exit 1' \
                    '  fi' \
                    'fi' \
                    'printf "%s\n" "SPLORA_BITCOIND_KNOTS_DRV_NIX_CFLAGS_COMPILE=${cflags}"' \
                    'printf "%s\n" "SPLORA_BITCOIND_KNOTS_DRV_NIX_CXXFLAGS_COMPILE=${cxxflags}"' \
                    'printf "%s\n" "SPLORA_BITCOIND_KNOTS_DRV_GCC_ARCH=${gcc_arch}"' \
                | ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                    "bash -lc 'export BITCOIND_KNOTS_OUT=${knots_out}; export BITCOIND_KNOTS_DERIVER=${deriver}; bash -s'")"
            printf '%s\n' "${drv_probe}"
            echo "SPLORA_CHECK_REMOTE_RELEASE_BITCOIND_KNOTS_DRV_PROBE end"
            cflags="$(printf '%s\n' "${drv_probe}" | sed -n 's/^SPLORA_BITCOIND_KNOTS_DRV_NIX_CFLAGS_COMPILE=//p' | tail -n 1)"
            cxxflags="$(printf '%s\n' "${drv_probe}" | sed -n 's/^SPLORA_BITCOIND_KNOTS_DRV_NIX_CXXFLAGS_COMPILE=//p' | tail -n 1)"
            gcc_arch="$(printf '%s\n' "${drv_probe}" | sed -n 's/^SPLORA_BITCOIND_KNOTS_DRV_GCC_ARCH=//p' | tail -n 1)"
            want_march="-march=x86-64-v3"
            if [ -n "${gcc_arch}" ] && [ "${gcc_arch}" != native ]; then
                want_march="-march=${gcc_arch}"
            fi
            fail_flags() {
                echo "$*" >&2
                exit 1
            }
            assert_drv_flags() {
                local name="$1"
                local flags="$2"
                if [ -z "${flags}" ]; then
                    fail_flags "bitcoind-knots drv ${name} is missing or empty"
                fi
                if printf '%s\n' "${flags}" | grep -F -q -- '-march=native'; then
                    fail_flags "bitcoind-knots drv ${name} contains -march=native: ${flags}"
                fi
                local tokens
                tokens="$(printf '%s\n' "${flags}" | grep -oE -- '-march=[^[:space:]]+' || true)"
                if [ -z "${tokens}" ]; then
                    fail_flags "bitcoind-knots drv ${name} has no -march=: ${flags}"
                fi
                printf '%s\n' "${tokens}" | grep -F -x -q -- "${want_march}" || \
                    fail_flags "bitcoind-knots drv ${name} missing ${want_march}: ${flags}"
            }
            assert_drv_flags NIX_CFLAGS_COMPILE "${cflags}"
            assert_drv_flags NIX_CXXFLAGS_COMPILE "${cxxflags}"
            echo "SPLORA_CHECK_REMOTE_RELEASE_NIX_LOG start ${deriver}"
            nix_log_out="$(printf '%s\n' \
                    'set -euo pipefail' \
                    'deriver="${BITCOIND_KNOTS_DERIVER:?}"' \
                    'test -e "${deriver}"' \
                    'nix log "${deriver}"' \
                | ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                    "bash -lc 'export BITCOIND_KNOTS_DERIVER=${deriver}; bash -s'")"
            printf '%s\n' "${nix_log_out}"
            echo "SPLORA_CHECK_REMOTE_RELEASE_NIX_LOG end ${deriver}"
            # Tagged prints from this run's captured log first. nix log on
            # surmount-2 only when that log has none (cached knots). Do not
            # treat SPLORA_BITCOIND_KNOTS_DRV_* env probe lines as tagged
            # prints. Missing tags fail; do not hide them with drv flags.
            c_tag="$(grep -E '^SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE=' "${log}" | tail -n 1 || true)"
            cxx_tag="$(grep -E '^SPLORA_BITCOIND_KNOTS_NIX_CXXFLAGS_COMPILE=' "${log}" | tail -n 1 || true)"
            if [ -z "${c_tag}" ]; then
                c_tag="$(printf '%s\n' "${nix_log_out}" | grep -E '^SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE=' | tail -n 1 || true)"
            fi
            if [ -z "${cxx_tag}" ]; then
                cxx_tag="$(printf '%s\n' "${nix_log_out}" | grep -E '^SPLORA_BITCOIND_KNOTS_NIX_CXXFLAGS_COMPILE=' | tail -n 1 || true)"
            fi
            if [ -z "${c_tag}" ] || [ -z "${cxx_tag}" ]; then
                echo "bitcoind-knots derivation build log missing SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE / SPLORA_BITCOIND_KNOTS_NIX_CXXFLAGS_COMPILE tagged prints" >&2
                exit 1
            fi
            printf '%s\n' "${c_tag}"
            printf '%s\n' "${cxx_tag}"
            assert_tag() {
                local name="$1"
                local line="$2"
                if printf '%s\n' "${line}" | grep -F -q -- '-march=native'; then
                    fail_flags "tagged ${name} contains -march=native: ${line}"
                fi
                local tokens
                tokens="$(printf '%s\n' "${line}" | grep -oE -- '-march=[^[:space:]]+' || true)"
                if [ -z "${tokens}" ]; then
                    fail_flags "tagged ${name} has no -march=: ${line}"
                fi
                printf '%s\n' "${tokens}" | grep -F -x -q -- "${want_march}" || \
                    fail_flags "tagged ${name} missing ${want_march}: ${line}"
            }
            assert_tag SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE "${c_tag}"
            assert_tag SPLORA_BITCOIND_KNOTS_NIX_CXXFLAGS_COMPILE "${cxx_tag}"
            echo "SPLORA_CHECK_REMOTE_RELEASE_BITCOIND_KNOTS_VERIFY ok"
        } 2>&1 | tee -a "${log}"
        verify_code="${PIPESTATUS[0]}"
        if [ "${verify_code}" -ne 0 ]; then
            exit_code="${verify_code}"
        fi
    fi
    if [ "${exit_code}" -eq 0 ]; then
        {
            echo "SPLORA_CHECK_REMOTE_RELEASE_DATUM_VERIFY start"
            datum_out="$(nix build --option max-jobs 0 --no-link --print-out-paths \
                --store "${store}" \
                --eval-store auto \
                .#packages.x86_64-linux.datum)"
            echo "SPLORA_CHECK_REMOTE_RELEASE_DATUM ${datum_out}"
            case "${datum_out}" in
                /nix/store/*) ;;
                *)
                    echo "datum store path is not a nix store path: ${datum_out}" >&2
                    exit 1
                    ;;
            esac
            ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "bash -lc 'test -x ${datum_out}/bin/datum_gateway'" || {
                echo "datum_gateway binary missing: ${datum_out}/bin/datum_gateway" >&2
                exit 1
            }
            version_out="$(ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "bash -lc '${datum_out}/bin/datum_gateway --version'")"
            printf '%s\n' "${version_out}"
            printf '%s\n' "${version_out}" | grep -F -q 'v0.5.0-beta' || {
                echo "datum_gateway --version does not contain v0.5.0-beta" >&2
                exit 1
            }
            echo "SPLORA_CHECK_REMOTE_RELEASE_DATUM_VERIFY ok"
        } 2>&1 | tee -a "${log}"
        verify_code="${PIPESTATUS[0]}"
        if [ "${verify_code}" -ne 0 ]; then
            exit_code="${verify_code}"
        fi
    fi
    set -e
    end="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "SPLORA_CHECK_REMOTE_RELEASE_END ${end}" | tee -a "${log}"
    echo "SPLORA_CHECK_REMOTE_RELEASE_EXIT ${exit_code}" | tee -a "${log}"
    exit "${exit_code}"

# Remote install: compile on surmount-2 (--option max-jobs 0). Copy
# realized outputs onto the local store (`nix copy --from`), then pin
# local --out-link paths under
# "${XDG_STATE_HOME:-$HOME/.local/state}/splora/". Do not create
# --out-link with --store ssh-ng. Do not pin
# /home/nixbuilder/splora-gcroots/.
# Hold the file lock on surmount-2 for the whole recipe.
# flock(2) here is the file lock.
install:
    #!/usr/bin/env bash
    set -euo pipefail
    cd "{{justfile_directory()}}"
    mkdir -p .cache
    epoch="$(date -u +%s)"
    log=".cache/install-${epoch}.log"
    store='ssh-ng://surmount-2?remote-program=/etc/surmount/niced-nix-daemon-stdio'
    state_dir="${XDG_STATE_HOME:-$HOME/.local/state}/splora/"
    start="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "SPLORA_INSTALL_START ${start}" | tee "${log}"
    echo "SPLORA_INSTALL_LOG ${log}" | tee -a "${log}"
    file_lock_pid=""
    file_lock_remote_pid=""
    cleanup_file_lock() {
        if [ -n "${file_lock_pid}" ]; then
            pkill -P "${file_lock_pid}" 2>/dev/null || true
            kill "${file_lock_pid}" 2>/dev/null || true
            wait "${file_lock_pid}" 2>/dev/null || true
        fi
        if [ -n "${file_lock_remote_pid}" ]; then
            ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
                "pkill -P ${file_lock_remote_pid} 2>/dev/null || true; kill ${file_lock_remote_pid} 2>/dev/null || true" \
                || true
        fi
    }
    trap cleanup_file_lock INT TERM EXIT
    # flock(2) here is the file lock.
    coproc FILE_LOCK {
        ssh -o BatchMode=yes -o ConnectTimeout=20 surmount-2 \
            'bash --noprofile --norc -lc '\''echo FILE_LOCK_REMOTE_PID $$; exec 9>/tmp/grok-oss-builder.lock && flock 9 && echo LOCKED && exec cat >/dev/null'\'''
    }
    file_lock_pid="${FILE_LOCK_PID}"
    lock_line=""
    pid_line=""
    IFS= read -r -t 2400 pid_line <&"${FILE_LOCK[0]}" || true
    case "${pid_line}" in
      FILE_LOCK_REMOTE_PID*)
        file_lock_remote_pid="${pid_line#FILE_LOCK_REMOTE_PID }"
        IFS= read -r -t 2400 lock_line <&"${FILE_LOCK[0]}" || true
        ;;
      *)
        lock_line="${pid_line}"
        ;;
    esac
    if [ "${lock_line}" != "LOCKED" ]; then
        echo "could not hold file lock /tmp/grok-oss-builder.lock on surmount-2" | tee -a "${log}" >&2
        exit 1
    fi
    echo "SPLORA_INSTALL_FILE_LOCK holding /tmp/grok-oss-builder.lock on surmount-2" | tee -a "${log}"
    set +e
    {
        set -euo pipefail
        mkdir -p "${state_dir}"
        nix copy --derivation --to "${store}" --eval-store auto \
            .#splora \
            .#splora-liquid
        splora_out="$(nix build -L --option max-jobs 0 --no-link --print-out-paths \
            --store "${store}" \
            --eval-store auto \
            .#splora)"
        liquid_out="$(nix build -L --option max-jobs 0 --no-link --print-out-paths \
            --store "${store}" \
            --eval-store auto \
            .#splora-liquid)"
        case "${splora_out}" in
            /nix/store/*) ;;
            *)
                echo "splora store path is not a nix store path: ${splora_out}" >&2
                exit 1
                ;;
        esac
        case "${liquid_out}" in
            /nix/store/*) ;;
            *)
                echo "splora-liquid store path is not a nix store path: ${liquid_out}" >&2
                exit 1
                ;;
        esac
        echo "SPLORA_INSTALL_SPLORA ${splora_out}"
        echo "SPLORA_INSTALL_SPLORA_LIQUID ${liquid_out}"
        copy_err="$(mktemp)"
        if ! nix copy --from "${store}" "${splora_out}" "${liquid_out}" 2>"${copy_err}"; then
            if grep -qiE 'does not have a valid signature|signature mismatch|lacks a valid signature' "${copy_err}"; then
                echo "signed nix copy failed; retrying with --no-check-sigs" >&2
                cat "${copy_err}" >&2
                nix copy --from "${store}" --no-check-sigs "${splora_out}" "${liquid_out}"
            else
                cat "${copy_err}" >&2
                rm -f "${copy_err}"
                exit 1
            fi
        fi
        rm -f "${copy_err}"
        nix build --out-link "${state_dir}splora" "${splora_out}"
        nix build --out-link "${state_dir}splora-liquid" "${liquid_out}"
        echo "SPLORA_INSTALL_SPLORA_VERSION $("${state_dir}splora/bin/splora" --version)"
        echo "SPLORA_INSTALL_SPLORA_LIQUID_VERSION $("${state_dir}splora-liquid/bin/splora" --version)"
    } 2>&1 | tee -a "${log}"
    exit_code="${PIPESTATUS[0]}"
    set -e
    end="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
    echo "SPLORA_INSTALL_END ${end}" | tee -a "${log}"
    echo "SPLORA_INSTALL_EXIT ${exit_code}" | tee -a "${log}"
    exit "${exit_code}"
