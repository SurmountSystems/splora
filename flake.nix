# SPDX-License-Identifier: Unlicense
{
  description = "splora: Surmount production Bitcoin and Liquid indexer appliance";

  inputs = {
    # Git submodules in `self` (ref/mempool). Nix 2.27:
    # https://nixos.org/manual/nix/stable/release-notes/rl-2.27.html
    # (accessed: 2026-12-16). frontend/shared style_catalog and style_scan
    # read ref/mempool/frontend/src scss.
    self.submodules = true;

    # Pin input URLs to full revs (surmount-server determinate-nix style).
    # nixos-unstable cdaea047fcab9e534ffff5011e32872ec500665d, read 2026-12-26
    # (commit date 2026-12-24). Subject: mtr: fix build on darwin and
    # modernize (#606959). Do not float nixos-unstable.
    nixpkgs.url = "github:NixOS/nixpkgs/cdaea047fcab9e534ffff5011e32872ec500665d";

    # rust-overlay d4c16057e15ae2f8bb7111d065bdbb6cd50dfae3, read 2026-12-26
    # (commit date 2026-12-24). Subject: manifest: update.
    # Confirmed manifests/stable/1.101.0.nix exists on this rev
    # (`v="1.101.0"`). Do not float master.
    rust-overlay = {
      url = "github:oxalica/rust-overlay/d4c16057e15ae2f8bb7111d065bdbb6cd50dfae3";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    # Crane d34be037e76a38deabf3b0e5605781e667f806f0, read 2026-12-26
    # (commit date 2026-12-18). Subject: Update internal flake.lock
    # (#1109). Do not float master.
    crane.url = "github:ipetkov/crane/d34be037e76a38deabf3b0e5605781e667f806f0";

    # Blockstream Liquid asset registry data only.
    # 9a6dbd614b74f56b43e47e3bc64e8c6aa320ca24, read 2026-12-26
    # (commit date 2026-12-06). Subject: add asset 6194b7f0...
    # HEAD still this rev on 2026-12-26.
    asset-registry = {
      url = "github:Blockstream/asset_registry_db/9a6dbd614b74f56b43e47e3bc64e8c6aa320ca24";
      flake = false;
    };

    # mempool/mempool 9b6d4375c1a9cdb0212f2ff517dfed21f2e8f03c,
    # read 2026-12-26 (commit date 2026-12-26). Same gitlink as
    # ref/mempool. Subject: Merge pull request #7083 from
    # mempool/mononaut/stale-block-parent-lookups. frontend/shared
    # style_catalog and style_scan read frontend/src scss. flake
    # `self` gitlink is empty.
    mempool = {
      url = "github:mempool/mempool/9b6d4375c1a9cdb0212f2ff517dfed21f2e8f03c";
      flake = false;
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      rust-overlay,
      crane,
      asset-registry,
      mempool,
    }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forEachSystem =
        f:
        nixpkgs.lib.genAttrs systems (
          system:
          f (import nixpkgs {
            inherit system;
            overlays = [ rust-overlay.overlays.default ];
          })
        );

      # Shared builder so packages and checks do not drift.
      mkPkgs =
        pkgs:
        let
          inherit (pkgs) lib;
          # Linux default profile sets enableLibsecret. That wraps cargo
          # with libsecret, whose build inputs pull gjs, gtk, sassc, and
          # libsass. Offline locked builds do not use that credential helper.
          rustToolchain = pkgs.rust-bin.stable."1.101.0".default.override {
            enableLibsecret = false;
            extensions = [
              "clippy"
              "rustfmt"
            ];
            targets = [ "wasm32-unknown-unknown" ];
          };
          craneLib = (crane.mkLib pkgs).overrideToolchain rustToolchain;

          # Link nixpkgs rocksdb. Use clang / default ld. Never gcc
          # -fuse-ld= plus a mold store path. Mold stays off.
          # src/config.rs packaging_pins_rust_1_101_0_edition_2024_and_system_rocksdb
          # asserts rustc 1.101.0 and useSystemRocksdb = true. ELF NEEDED
          # librocksdb is still unproven until a builder runs rocksdbMoldLink.
          # Keep crate rocksdb 0.24.0 because 0.25.0 failed on the record.
          # Tried 0.25.0 through this flake with useSystemRocksdb true and
          # dynamic nixpkgs librocksdb.so.10. nix develop --command cargo
          # build --release --bin splora EXIT 101 at 2026-12-30T01:17:45Z:
          # slice_transform.rs:49 ffi::rocksdb_slicetransform_create 5 args
          # vs nixpkgs 10.4.2 / librocksdb.so.10 bindings requiring 6
          # (E0061 plus E0308). Not a SONAME .so.10 vs 11.8.1 guess. Log:
          # /home/hunter/Projects/surmount/splora/.cache/rocksdb-0.25-attempt-1798592750.log
          useSystemRocksdb = true;

          # Keep flake.nix, rust-toolchain.toml, justfile, SECURITY.md,
          # nextest.toml, nix/module.nix, and nix/bitcoind.nix so
          # src/config.rs tests can include_str those files. Do not
          # require the deleted rust-toolchain basename.
          # filterCargoSources also drops SECURITY.md (not .rs/.toml);
          # tests/security_policy.rs path-exists it at the repo root, so
          # keep that basename. Keep .config/nextest.toml (basename
          # nextest.toml) so cargo-nextest retries stay in crane src.
          # Keep frontend json/txt/hex fixtures used by include_str.
          # Keep repo-root tests/fixtures/*.json so Core 32.2 RPC tests can
          # include_str those files. filterCargoSources drops .json.
          # Native .cargo/audit.toml is a .toml and stays.
          # Compose filterCargoSources from the unfiltered tree so those
          # packaging files and test fixtures stay in src.
          src = lib.cleanSourceWith {
            src = lib.cleanSource ./.;
            filter =
              path: type:
              let
                p = toString path;
                base = baseNameOf p;
                parent = baseNameOf (dirOf p);
                isIncludeStrPackaging =
                  base == "flake.nix"
                  || base == "rust-toolchain.toml"
                  || base == "justfile"
                  || base == "SECURITY.md"
                  || base == "nextest.toml"
                  || (parent == ".config" && base == "nextest.toml")
                  || (parent == "nix" && base == "module.nix")
                  || (parent == "nix" && base == "bitcoind.nix");
                isTestData =
                  (
                    (
                      lib.hasSuffix ".json" base
                      || lib.hasSuffix ".txt" base
                      || lib.hasSuffix ".hex" base
                    )
                    && (
                      lib.hasInfix "/frontend/" p
                      || lib.hasInfix "/cypress/fixtures/" p
                      || lib.hasInfix "/tests/fixtures/" p
                      || parent == "fixtures"
                    )
                  )
                  || (
                    lib.hasInfix "/ref/mempool" p
                    && (type == "directory" || lib.hasSuffix ".scss" base)
                  );
              in
              craneLib.filterCargoSources path type
              || isIncludeStrPackaging
              || isTestData;
            name = "source";
          };

          commonArgs = {
            inherit src;
            pname = "splora";
            version = "3.4.0-dev";
            strictDeps = true;
            cargoExtraArgs = "--offline --locked";
            nativeBuildInputs = with pkgs; [
              clang
              cmake
              # aws-lc-sys (rustls / splora-http). cmake is required.
              # nasm is the x86 assembler path; unused on aarch64.
              nasm
              pkg-config
              rustPlatform.bindgenHook
            ];
            buildInputs =
              with pkgs;
              [ ]
              ++ lib.optionals useSystemRocksdb [
                rocksdb
                snappy
                lz4
                zstd
                bzip2
                liburing
              ];
            LIBCLANG_PATH = "${lib.getLib pkgs.llvmPackages.libclang}/lib";
            GIT_HASH = self.shortRev or self.dirtyShortRev or "unknown";
          }
          // lib.optionalAttrs useSystemRocksdb {
            ROCKSDB_LIB_DIR = "${pkgs.rocksdb}/lib";
            ROCKSDB_INCLUDE_DIR = "${pkgs.rocksdb}/include";
          };

          cargoArtifacts = craneLib.buildDepsOnly commonArgs;

          # Quality checks compile in cargo's dev profile. Do not set
          # CARGO_PROFILE=dev on commonArgs (release ELFs stay release).
          cargoArtifactsDev = craneLib.buildDepsOnly (
            commonArgs
            // {
              CARGO_PROFILE = "dev";
              cargoExtraArgs = "${commonArgs.cargoExtraArgs} --all-features";
            }
          );

          mkFrontendQuality =
            {
              pname,
              crateDir,
              extraNativeBuildInputs ? [ ],
              extraBuildInputs ? [ ],
              inheritIndexer ? false,
              wrapNextest ? "",
              mempoolFrontendSrc ? null,
              # Native GPUI/smol still EAGAIN at eight concurrent tests.
              nextestTestThreads ? "8",
            }:
            let
              # rust-lld llvm::parallelFor throws system_error (EAGAIN) when
              # cargo links hundreds of web integration tests at full
              # NIX_BUILD_CORES. Cap rustc/lld at eight concurrent jobs.
              # Native GPUI/smol tests panic the same EAGAIN (code 11,
              # WouldBlock) when nextest runs many tests at once. Cap
              # --test-threads; --build-jobs does not.
              frontendQualityJobs = "8";
              base = if inheritIndexer then commonArgs else { inherit src; };
              crateArgs = base // {
                inherit pname;
                version = "0.1.0";
                strictDeps = true;
                CARGO_PROFILE = "dev";
                CARGO_BUILD_JOBS = frontendQualityJobs;
                cargoExtraArgs = "--offline --locked";
                cargoToml = ./. + "/${crateDir}/Cargo.toml";
                cargoLock = ./. + "/${crateDir}/Cargo.lock";
                sourceRoot = "source/${crateDir}";
                GIT_HASH = self.shortRev or self.dirtyShortRev or "unknown";
                nativeBuildInputs =
                  (base.nativeBuildInputs or [ ])
                  ++ extraNativeBuildInputs
                  ++ [ pkgs.cargo-nextest ];
                buildInputs = (base.buildInputs or [ ]) ++ extraBuildInputs;
              };
              dummyArgs = crateArgs // {
                doCheck = false;
                # crane always sets checkPhase (runHook preCheck). A boolean
                # doCheck = false is omitted from the builder env, so
                # checkPhase still runs on *-deps. Keep this hook empty so
                # the mempool SCSS copy never hits the dummy src.
                preCheck = "";
                extraDummyScript = ''
                  mkdir -p "$out/${crateDir}"
                  cp ${./. + "/${crateDir}/Cargo.lock"} "$out/${crateDir}/Cargo.lock"
                '';
              };
              crateArtifacts = craneLib.buildDepsOnly dummyArgs;
            in
            craneLib.mkCargoDerivation (
              crateArgs
              // {
                cargoArtifacts = crateArtifacts;
                pnameSuffix = "-quality";
                doCheck = true;
                doInstallCargoArtifacts = false;
                preCheck = lib.optionalString (mempoolFrontendSrc != null) ''
                  chmod -R u+w "$NIX_BUILD_TOP/source"
                  mkdir -p "$NIX_BUILD_TOP/source/ref/mempool/frontend/src"
                  chmod -R u+w "$NIX_BUILD_TOP/source/ref/mempool/frontend"
                  cp -R ${mempoolFrontendSrc}/. "$NIX_BUILD_TOP/source/ref/mempool/frontend/src/"
                  chmod -R u+w "$NIX_BUILD_TOP/source/ref/mempool/frontend/src"
                '';
                buildPhaseCargoCommand = ''
                  export CARGO_BUILD_JOBS=${frontendQualityJobs}
                  export NIX_BUILD_CORES=${frontendQualityJobs}
                  cargo fmt --all -- --check
                  cargo clippy --jobs ${frontendQualityJobs} --profile "$CARGO_PROFILE" --offline --locked --all-targets -- -D warnings
                '';
                checkPhaseCargoCommand = ''
                  export CARGO_BUILD_JOBS=${frontendQualityJobs}
                  export NIX_BUILD_CORES=${frontendQualityJobs}
                  ${wrapNextest}cargo nextest run ''${CARGO_PROFILE:+--cargo-profile $CARGO_PROFILE} --offline --locked --build-jobs ${frontendQualityJobs} --test-threads ${nextestTestThreads}
                '';
              }
            );

          splora = craneLib.buildPackage (
            commonArgs
            // {
              inherit cargoArtifacts;
              pname = "splora";
              cargoExtraArgs = "${commonArgs.cargoExtraArgs} --bin splora --bin popular-scripts --bin splora-import --bin splora-queue";
              doCheck = false;
              meta.mainProgram = "splora";
            }
          );

          splora-liquid = craneLib.buildPackage (
            commonArgs
            // {
              inherit cargoArtifacts;
              pname = "splora-liquid";
              cargoExtraArgs = "${commonArgs.cargoExtraArgs} --features liquid --bin splora --bin popular-scripts --bin splora-import --bin splora-queue";
              doCheck = false;
              passthru.asset-registry = asset-registry;
              # Cargo --bin splora; pname is splora-liquid. getExe must not
              # guess the binary is named splora-liquid.
              meta.mainProgram = "splora";
            }
          );

          # Default (non-liquid) lineage. Same Cargo.lock and cargoArtifacts
          # as splora. Third package next to splora and splora-liquid.
          splora-http = craneLib.buildPackage (
            commonArgs
            // {
              inherit cargoArtifacts;
              pname = "splora-http";
              cargoExtraArgs = "${commonArgs.cargoExtraArgs} --bin splora-http";
              doCheck = false;
              meta.mainProgram = "splora-http";
            }
          );

          nextest = craneLib.cargoNextest (
            commonArgs
            // {
              CARGO_PROFILE = "dev";
              cargoArtifacts = cargoArtifactsDev;
              cargoExtraArgs = "${commonArgs.cargoExtraArgs} --all-features";
              partitions = 1;
              partitionType = "count";
              doInstallCargoArtifacts = false;
            }
          );

          clippy = craneLib.cargoClippy (
            commonArgs
            // {
              CARGO_PROFILE = "dev";
              cargoArtifacts = cargoArtifactsDev;
              cargoExtraArgs = "${commonArgs.cargoExtraArgs} --all-features";
              cargoClippyExtraArgs = "--all-targets -- -D warnings";
              doInstallCargoArtifacts = false;
            }
          );

          fmt = craneLib.cargoFmt { inherit src; };

          frontendShared = mkFrontendQuality {
            pname = "splora-frontend-shared";
            crateDir = "frontend/shared";
            mempoolFrontendSrc = "${mempool}/frontend/src";
          };

          frontendSploraApi = mkFrontendQuality {
            pname = "splora-api";
            crateDir = "frontend/splora-api";
          };

          frontendWeb = mkFrontendQuality {
            pname = "splora-web";
            crateDir = "frontend/web";
            inheritIndexer = true;
          };

          # mempool frontend lock bootstrap 5.3.8. styles.scss
          # `@use "bootstrap/scss/bootstrap"`. Do not copy into
          # ref/mempool/frontend: source maps would treat library
          # rules as planned mempool CSS.
          bootstrapNpm = pkgs.fetchurl {
            url = "https://registry.npmjs.org/bootstrap/-/bootstrap-5.3.8.tgz";
            hash = "sha512-HP1SZDqaLDPwsNiqRqi5NcP0SSXciX2s9E+RyqJIIqGo+vJeN5AJVM98CXmW/Wux0nQ5L7jeWUdplCEf0Ee+tg==";
          };
          sassLoad = pkgs.runCommand "splora-sass-load-bootstrap-5.3.8" { } ''
            mkdir -p "$out"
            tar -xzf ${bootstrapNpm}
            mv package "$out/bootstrap"
          '';
          # kcpk dart-sass ran; styles.scss failed exit 65 without this
          # load path. Wrapper stays ahead of nixpkgs `sass` on PATH.
          sassWithBootstrap = pkgs.writeShellScriptBin "sass" ''
            exec ${pkgs.dart-sass}/bin/sass --load-path=${sassLoad} "$@"
          '';

          frontendNative = mkFrontendQuality {
            pname = "splora-native";
            crateDir = "frontend/native";
            inheritIndexer = true;
            extraNativeBuildInputs = [
              pkgs.xvfb-run
              pkgs.dart-sass
              sassWithBootstrap
            ];
            nextestTestThreads = "1";
            mempoolFrontendSrc = "${mempool}/frontend/src";
            extraBuildInputs = with pkgs; [
              xorg.libX11
              xorg.libXcursor
              xorg.libXrandr
              xorg.libXi
              xorg.libXext
              xorg.libXfixes
              xorg.libXrender
              xorg.libxcb
              libxkbcommon
              wayland
              libGL
              vulkan-loader
              fontconfig
              freetype
            ];
            # Native style_proof looks up `sass` / `sassc` on PATH. The
            # failing 8gxkpjrg drv had xvfb-run only, so invented empty
            # `{}` never compared compiler CSS. kcpk had dart-sass and
            # failed `@use "bootstrap/scss/bootstrap"`.
            wrapNextest = "PATH=${sassWithBootstrap}/bin:${pkgs.dart-sass}/bin:$PATH xvfb-run --auto-servernum ";
          };

          built = {
            inherit
              splora
              splora-liquid
              splora-http
              useSystemRocksdb
              ;
          };

          # Named proof that crane linked nixpkgs rocksdb when
          # useSystemRocksdb is true. Do not require mold in .comment.
          # Mold does not link. clang / default ld only.
          # Keep crate rocksdb 0.24.0 because 0.25.0 failed on the record.
          # Tried 0.25.0 through this flake with useSystemRocksdb true and
          # dynamic nixpkgs librocksdb.so.10. nix develop --command cargo
          # build --release --bin splora EXIT 101 at 2026-12-30T01:17:45Z:
          # slice_transform.rs:49 ffi::rocksdb_slicetransform_create 5 args
          # vs nixpkgs 10.4.2 / librocksdb.so.10 bindings requiring 6
          # (E0061 plus E0308). Not a SONAME .so.10 vs 11.8.1 guess. Log:
          # /home/hunter/Projects/surmount/splora/.cache/rocksdb-0.25-attempt-1798592750.log
          rocksdbMoldLink =
            if built.useSystemRocksdb then
              pkgs.runCommand "splora-nixpkgs-rocksdb-mold" {
                nativeBuildInputs = [ pkgs.binutils-unwrapped ];
              } ''
                set -eu
                check_bin() {
                  local bin="$1"
                  readelf -d "$bin" | grep -E 'NEEDED.*librocksdb'
                }
                check_bin ${built.splora}/bin/splora
                check_bin ${built.splora-liquid}/bin/splora
                mkdir "$out"
                echo "nixpkgs rocksdb ${pkgs.rocksdb.version}" > "$out/ok"
                echo "bindgen ROCKSDB_INCLUDE_DIR ${pkgs.rocksdb}/include" >> "$out/ok"
                echo "SONAME librocksdb.so.10; mold is not required in .comment" >> "$out/ok"
              ''
            else
              pkgs.runCommand "splora-bundled-rocksdb" { } ''
                echo "useSystemRocksdb is false; bundled rocksdb 0.24.0" > "$out"
              '';

          # Named eval: lib.getExe on the real crane packages. Dummy
          # hello packages in nixosTenUnits never hit this. splora-liquid
          # installs Cargo --bin splora; without mainProgram, getExe
          # would guess the pname and look for /bin/splora-liquid.
          applianceBitcoind = pkgs.callPackage ./nix/bitcoind.nix { };
          applianceElementsd = pkgs.callPackage ./nix/elementsd.nix { };
          getExeMainProgram =
            assert lib.getExe built.splora == "${built.splora}/bin/splora";
            assert lib.getExe built.splora-liquid == "${built.splora-liquid}/bin/splora";
            assert lib.getExe built.splora-http == "${built.splora-http}/bin/splora-http";
            assert lib.getExe applianceBitcoind == "${applianceBitcoind}/bin/bitcoind";
            assert lib.getExe applianceElementsd == "${applianceElementsd}/bin/elementsd";
            pkgs.runCommand "splora-getexe-main-program" { } "echo ok > $out";

          # Crane toolchain is rust-overlay stable 1.101.0. rustc-wrapper
          # must stay unset (no RUSTC_WRAPPER, rustc path is not
          # nixpkgs rustc-wrapper).
          craneToolchainVersions =
            pkgs.runCommand "splora-crane-toolchain-1-101-0"
              {
                nativeBuildInputs = [ rustToolchain ];
              }
              ''
                set -eu
                rustc --version | grep -F 'rustc 1.101.0'
                cargo --version | grep -F 'cargo 1.101.0'
                test -z "''${RUSTC_WRAPPER-}"
                case "$(command -v rustc)" in
                  *rustc-wrapper*)
                    echo "rustc is rustc-wrapper: $(command -v rustc)" >&2
                    exit 1
                    ;;
                esac
                mkdir "$out"
                rustc --version > "$out/rustc"
                cargo --version > "$out/cargo"
              '';
        in
        {
          inherit
            splora
            splora-liquid
            splora-http
            nextest
            clippy
            fmt
            frontendShared
            frontendWeb
            frontendNative
            frontendSploraApi
            rocksdbMoldLink
            getExeMainProgram
            useSystemRocksdb
            craneToolchainVersions
            ;
        };
    in
    {
      packages = forEachSystem (
        pkgs:
        let
          inherit (mkPkgs pkgs)
            splora
            splora-liquid
            splora-http
            rocksdbMoldLink
            getExeMainProgram
            ;
          bitcoind = pkgs.callPackage ./nix/bitcoind.nix { };
          elementsd = pkgs.callPackage ./nix/elementsd.nix { };
        in
        {
          inherit
            splora
            splora-liquid
            splora-http
            rocksdbMoldLink
            getExeMainProgram
            bitcoind
            elementsd
            ;
          default = splora;
        }
      );

      apps = forEachSystem (
        pkgs:
        let
          inherit (mkPkgs pkgs) splora;
        in
        {
          popular-scripts = {
            type = "app";
            program = "${splora}/bin/popular-scripts";
          };
        }
      );

      overlays.default = final: _prev: {
        splora = self.packages.${final.system}.splora;
        splora-liquid = self.packages.${final.system}.splora-liquid;
        splora-http = self.packages.${final.system}.splora-http;
        bitcoind = self.packages.${final.system}.bitcoind;
        elementsd = self.packages.${final.system}.elementsd;
      };

      checks = forEachSystem (
        pkgs:
        let
          inherit (pkgs) lib;
          built = mkPkgs pkgs;
          firstWord =
            s: lib.head (lib.filter (x: x != "") (lib.splitString " " s));
          # Dummy packages: this check is argv/unit eval, not a crane rebuild
          # and not a Bitcoin Core compile.
          mkSploraEval =
            extraSplora:
            import (pkgs.path + "/nixos/lib/eval-config.nix") {
              system = pkgs.stdenv.hostPlatform.system;
              modules = [
                {
                  nixpkgs.pkgs = pkgs;
                  nixpkgs.hostPlatform = pkgs.stdenv.hostPlatform.system;
                }
                (import ./nix/module.nix)
                {
                  boot.isContainer = true;
                  system.stateVersion = "25.05";
                  services.splora = {
                    enable = true;
                    package = pkgs.hello;
                    httpPackage = pkgs.hello;
                    liquidPackage = pkgs.hello;
                    bitcoindPackage = pkgs.hello;
                    elementsdPackage = pkgs.hello;
                    instances = {
                      mainnet.network = "mainnet";
                      testnet3.network = "testnet3";
                      testnet4.network = "testnet4";
                      mutinynet.network = "mutinynet";
                      liquid.network = "liquid";
                    };
                  }
                  // extraSplora;
                }
              ];
            };
          eval = mkSploraEval { };
          exec = name: eval.config.systemd.services.${name}.serviceConfig.ExecStart;
          countNeedle =
            needle: str:
            lib.length (lib.filter (x: x == needle) (lib.splitString " " str));
          indexerNames = [
            "splora-mainnet"
            "splora-testnet3"
            "splora-testnet4"
            "splora-mutinynet"
            "splora-liquid"
          ];
          daemonNames = [
            "bitcoind-mainnet"
            "bitcoind-testnet3"
            "bitcoind-testnet4"
            "bitcoind-mutinynet"
            "elementsd-liquid"
          ];
          indexersOk = lib.all (
            name:
            let
              s = exec name;
            in
            countNeedle "--postgres-url" s == 1
            && countNeedle "--allow-npubs-file" s == 0
            && lib.hasInfix "host=/run/postgresql" s
            && lib.hasInfix "user=splora_meta" s
            && lib.hasInfix "dbname=surmount" s
            && !(lib.hasInfix "password=" s)
            && !(lib.hasInfix "queue --bind" s)
          ) indexerNames;
          queueStart = exec "splora-queue";
          # Default unit prefers unix --socket-file. TCP --bind is only
          # when queueListen is set (queueSocketFile = null). Default
          # postgresql passes --postgres-url, not living --queue-file.
          queueOk =
            lib.hasInfix "splora-queue" queueStart
            && lib.hasInfix "--socket-file" queueStart
            && lib.hasInfix "/run/splora/queue.sock" queueStart
            && lib.hasInfix "--postgres-url" queueStart
            && lib.hasInfix "user=splora_meta" queueStart
            && !(lib.hasInfix "--queue-file" queueStart)
            && !(lib.hasInfix "--bind" queueStart)
            && !(lib.hasInfix " queue " (" " + queueStart + " "));
          allowParent = lib.any (p: p == "/var/lib/splora") (
            lib.toList eval.config.systemd.services.splora-mainnet.serviceConfig.ReadOnlyPaths
          );
          queueRw = lib.toList eval.config.systemd.services.splora-queue.serviceConfig.ReadWritePaths;
          queueDir = lib.any (p: p == "/var/lib/splora/queue") queueRw;
          queueNotAllowParent = !(lib.any (p: p == "/var/lib/splora") queueRw);
          nixosFiveInstances =
            assert indexersOk;
            assert queueOk;
            assert allowParent;
            assert queueDir;
            assert queueNotAllowParent;
            pkgs.runCommand "splora-nixos-five-instances" { } "echo ok > $out";
          bitcoindStarts = map exec [
            "bitcoind-mainnet"
            "bitcoind-testnet3"
            "bitcoind-testnet4"
            "bitcoind-mutinynet"
          ];
          bitcoindStore = firstWord (lib.head bitcoindStarts);
          tenUnitsPresent = lib.all (name: lib.hasAttr name eval.config.systemd.services) (
            indexerNames ++ daemonNames
          );
          sameBitcoind = lib.all (s: firstWord s == bitcoindStore) bitcoindStarts;
          disablewalletAll = lib.all (s: lib.hasInfix "-disablewallet" s) bitcoindStarts;
          cookiePaths =
            lib.hasInfix "/var/lib/bitcoind/mainnet/.cookie" (exec "bitcoind-mainnet")
            && lib.hasInfix "/var/lib/bitcoind/testnet3/.cookie" (exec "bitcoind-testnet3")
            && lib.hasInfix "/var/lib/bitcoind/testnet4/.cookie" (exec "bitcoind-testnet4")
            && lib.hasInfix "/var/lib/bitcoind/mutinynet/.cookie" (exec "bitcoind-mutinynet")
            && lib.hasInfix "/var/lib/elementsd/liquid/.cookie" (exec "elementsd-liquid");
          moduleText = builtins.readFile ./nix/module.nix;
          noUserPassword = !(lib.hasInfix "USER:PASSWORD" moduleText);
          indexerAfterDaemon =
            lib.elem "bitcoind-mainnet.service" eval.config.systemd.services.splora-mainnet.after
            && lib.elem "bitcoind-testnet3.service" eval.config.systemd.services.splora-testnet3.after
            && lib.elem "bitcoind-testnet4.service" eval.config.systemd.services.splora-testnet4.after
            && lib.elem "bitcoind-mutinynet.service" eval.config.systemd.services.splora-mutinynet.after
            && lib.elem "elementsd-liquid.service" eval.config.systemd.services.splora-liquid.after;
          # Mutinynet follower argv on stock Core 32.2: published unwrapped
          # challenge, addnode, dnsseed=0, wallet off. Mutinynet's 30-second
          # interval is a miner/network property; stock 32.2 has no
          # -signetblocktime (unregistered: the unit would refuse start).
          mutinynetExec = exec "bitcoind-mutinynet";
          mutinynetStockCoreArgv =
            lib.hasInfix "-signetchallenge=512102f7561d208dd9ae99bf497273e16f389bdbd6c4742ddb8e6b216e64fa2928ad8f51ae" mutinynetExec
            && lib.hasInfix "-addnode=45.79.52.207:38333" mutinynetExec
            && lib.hasInfix "-dnsseed=0" mutinynetExec
            && lib.hasInfix "-disablewallet" mutinynetExec
            && !(lib.hasInfix "-signetblocktime" mutinynetExec)
            && !(lib.hasInfix "-signetblocktime" (exec "bitcoind-mainnet"))
            && !(lib.hasInfix "-signetblocktime" (exec "bitcoind-testnet3"))
            && !(lib.hasInfix "-signetblocktime" (exec "bitcoind-testnet4"))
            && !(lib.hasInfix "-signetblocktime" (exec "elementsd-liquid"));
          nixosTenUnits =
            assert tenUnitsPresent;
            assert sameBitcoind;
            assert disablewalletAll;
            assert cookiePaths;
            assert noUserPassword;
            assert indexerAfterDaemon;
            assert mutinynetStockCoreArgv;
            pkgs.runCommand "splora-nixos-ten-units" { } "echo ok > $out";
          # Default socket plus queueListen must fail the module assertion,
          # not wait for clap to refuse both flags at start.
          evalQueueListenWithDefaultSocket = mkSploraEval {
            queueListen = "127.0.0.1:18493";
          };
          nixosQueueListenXorSocket =
            assert lib.any (
              a:
              (!a.assertion)
              && lib.hasInfix "queueSocketFile" a.message
              && lib.hasInfix "queueListen" a.message
            ) evalQueueListenWithDefaultSocket.config.assertions;
            pkgs.runCommand "splora-nixos-queue-listen-xor-socket" { } "echo ok > $out";
          # One-instance remote JSON-RPC: cookie path + rpc addr, no local
          # bitcoind datadir. Dummy package; not a crane rebuild. Cookie
          # bytes never appear in argv (path only). startLocalDaemon false
          # skips the appliance bitcoind unit.
          evalRemoteJsonrpc = mkSploraEval {
            instances = {
              mainnet = {
                network = "mainnet";
                jsonrpcImport = true;
                startLocalDaemon = false;
                daemonRpcAddr = "10.0.0.1:8332";
                cookieFile = "/run/bitcoind/.cookie";
                daemonDir = null;
              };
            };
          };
          remoteStart = evalRemoteJsonrpc.config.systemd.services.splora-mainnet.serviceConfig.ExecStart;
          remoteReadOnly = lib.toList evalRemoteJsonrpc.config.systemd.services.splora-mainnet.serviceConfig.ReadOnlyPaths;
          remoteModuleText = builtins.readFile ./nix/module.nix;
          nixosRemoteJsonrpcImport =
            assert lib.hasInfix "--jsonrpc-import" remoteStart;
            assert lib.hasInfix "--daemon-rpc-addr" remoteStart;
            assert lib.hasInfix "10.0.0.1:8332" remoteStart;
            assert lib.hasInfix "--cookie-file" remoteStart;
            assert lib.hasInfix "/run/bitcoind/.cookie" remoteStart;
            assert !(lib.hasInfix "--daemon-dir" remoteStart);
            assert !(lib.any (p: p == "/var/lib/bitcoind") remoteReadOnly);
            assert !(lib.hasInfix "/var/lib/bitcoind" (lib.concatStringsSep " " remoteReadOnly));
            assert !(lib.hasInfix "--cookie " (" " + remoteStart + " "));
            assert !(lib.hasInfix "USER:PASSWORD" remoteStart);
            assert !(lib.hasInfix "USER:PASSWORD" remoteModuleText);
            assert !(evalRemoteJsonrpc.config.systemd.services ? bitcoind-mainnet);
            pkgs.runCommand "splora-nixos-remote-jsonrpc-import" { } "echo ok > $out";
        in
        {
          nextest = built.nextest;
          clippy = built.clippy;
          fmt = built.fmt;
          inherit nixosFiveInstances;
          inherit nixosTenUnits;
          inherit nixosQueueListenXorSocket;
          inherit nixosRemoteJsonrpcImport;
          inherit (built)
            craneToolchainVersions
            frontendShared
            frontendWeb
            frontendNative
            frontendSploraApi
            ;
        }
      );

      nixosModules.splora = import ./nix/module.nix;

      # Develop shell: the same rust-overlay 1.101.0 as rustToolchain
      # (clippy and rustfmt on that toolchain). Native inputs match
      # commonArgs so librocksdb-sys bindgen finds libclang. Do not
      # call mkPkgs here (that would realize crane cargoArtifacts).
      # Not a handmade overlay.
      devShells = forEachSystem (
        pkgs: {
          default = pkgs.mkShellNoCC {
            packages = [
              (pkgs.rust-bin.stable."1.101.0".default.override {
                enableLibsecret = false;
                extensions = [
                  "clippy"
                  "rustfmt"
                ];
                targets = [ "wasm32-unknown-unknown" ];
              })
              pkgs.clang
              pkgs.cmake
              pkgs.nasm
              pkgs.pkg-config
              pkgs.rocksdb
              pkgs.snappy
              pkgs.lz4
              pkgs.zstd
              pkgs.bzip2
              pkgs.liburing
            ];
            nativeBuildInputs = [ pkgs.rustPlatform.bindgenHook ];
            LIBCLANG_PATH = "${pkgs.lib.getLib pkgs.llvmPackages.libclang}/lib";
            ROCKSDB_LIB_DIR = "${pkgs.rocksdb}/lib";
            ROCKSDB_INCLUDE_DIR = "${pkgs.rocksdb}/include";
          };
        }
      );
    };
}
