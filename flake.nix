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
    # nixos-unstable 0a961f2ba865a8881a7689536f72d7a37a9b0c9b, read 2026-12-31
    # (commit date 2026-12-29). Subject: python3Packages.xknxproject: 3.12.0
    # -> 3.12.1 (#609152). Do not float nixos-unstable.
    nixpkgs.url = "github:NixOS/nixpkgs/0a961f2ba865a8881a7689536f72d7a37a9b0c9b";

    # rust-overlay a1f0647af3cee99ebb5588c72b326ec46437bd9f, read 2026-12-31
    # (commit date 2026-12-31). Subject: manifest: update.
    # Confirmed manifests/stable/1.101.0.nix exists on this rev
    # (`v="1.101.0"`). Do not float master.
    rust-overlay = {
      url = "github:oxalica/rust-overlay/a1f0647af3cee99ebb5588c72b326ec46437bd9f";
      inputs.nixpkgs.follows = "nixpkgs";
    };

    # Crane 4686550ff7a79ed02bde8837276354f25a9a88fd, read 2026-12-31
    # (commit date 2026-12-30). Subject: Update CHANGELOG. Do not float
    # master.
    crane.url = "github:ipetkov/crane/4686550ff7a79ed02bde8837276354f25a9a88fd";

    # Blockstream Liquid asset registry data only.
    # 9a6dbd614b74f56b43e47e3bc64e8c6aa320ca24, read 2026-12-31
    # (commit date 2026-12-06). Subject: add asset 6194b7f0...
    # HEAD still this rev on 2026-12-31.
    asset-registry = {
      url = "github:Blockstream/asset_registry_db/9a6dbd614b74f56b43e47e3bc64e8c6aa320ca24";
      flake = false;
    };

    # mempool/mempool 11cc76f9385e5968151829a5f43fc1a9f6e5a1f8,
    # read 2026-12-31 (commit date 2026-12-29). Subject: Merge pull request
    # #7108 from mempool/orangesurf/static-research. frontend/shared
    # style_catalog and style_scan read frontend/src scss. flake
    # `self` gitlink is empty.
    mempool = {
      url = "github:mempool/mempool/11cc76f9385e5968151829a5f43fc1a9f6e5a1f8";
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
          # Keep repo-root ./start so src/mwck.rs include_str of that
          # launcher stays in crane src. filterCargoSources drops it.
          # Nested files named start stay out.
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
                  || p == toString ./start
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

          # Default-features Bitcoin crate only. Do not pass --all-features
          # or liquid: those compile out testnet5/XBT indexer tests.
          cargoArtifactsDevBitcoinOnly = craneLib.buildDepsOnly (
            commonArgs
            // {
              CARGO_PROFILE = "dev";
              cargoExtraArgs = commonArgs.cargoExtraArgs;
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

          # Bitcoin-only nextest (default features, Bitcoin crate). No
          # --all-features and no liquid. Named check sploraNextestBitcoinOnly.
          sploraNextestBitcoinOnly = craneLib.cargoNextest (
            commonArgs
            // {
              pname = "splora-nextest-bitcoin-only";
              CARGO_PROFILE = "dev";
              cargoArtifacts = cargoArtifactsDevBitcoinOnly;
              cargoExtraArgs = commonArgs.cargoExtraArgs;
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

          # GitHub Actions clippy matrix (.github/workflows/ci.yml).
          # Four feature combinations, each --all-targets -- -D warnings.
          # Keep the --all-features clippy check above. rustc 1.101.0
          # via craneLib / rustToolchain.
          clippyDefaultAllTargets = craneLib.cargoClippy (
            commonArgs
            // {
              pname = "clippyDefaultAllTargets";
              CARGO_PROFILE = "dev";
              cargoArtifacts = cargoArtifactsDevBitcoinOnly;
              cargoExtraArgs = commonArgs.cargoExtraArgs;
              cargoClippyExtraArgs = "--all-targets -- -D warnings";
              doInstallCargoArtifacts = false;
            }
          );

          clippyElectrumDiscoveryAllTargets = craneLib.cargoClippy (
            commonArgs
            // {
              pname = "clippyElectrumDiscoveryAllTargets";
              CARGO_PROFILE = "dev";
              cargoArtifacts = cargoArtifactsDev;
              cargoExtraArgs = "${commonArgs.cargoExtraArgs} -F electrum-discovery";
              cargoClippyExtraArgs = "--all-targets -- -D warnings";
              doInstallCargoArtifacts = false;
            }
          );

          clippyLiquidAllTargets = craneLib.cargoClippy (
            commonArgs
            // {
              pname = "clippyLiquidAllTargets";
              CARGO_PROFILE = "dev";
              cargoArtifacts = cargoArtifactsDev;
              cargoExtraArgs = "${commonArgs.cargoExtraArgs} -F liquid";
              cargoClippyExtraArgs = "--all-targets -- -D warnings";
              doInstallCargoArtifacts = false;
            }
          );

          clippyElectrumDiscoveryLiquidAllTargets = craneLib.cargoClippy (
            commonArgs
            // {
              pname = "clippyElectrumDiscoveryLiquidAllTargets";
              CARGO_PROFILE = "dev";
              cargoArtifacts = cargoArtifactsDev;
              cargoExtraArgs = "${commonArgs.cargoExtraArgs} -F electrum-discovery,liquid";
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
          applianceKnots = pkgs.callPackage ./nix/bitcoind-knots.nix { };
          applianceDatum = pkgs.callPackage ./nix/datum.nix { };
          getExeMainProgram =
            assert lib.getExe built.splora == "${built.splora}/bin/splora";
            assert lib.getExe built.splora-liquid == "${built.splora-liquid}/bin/splora";
            assert lib.getExe built.splora-http == "${built.splora-http}/bin/splora-http";
            assert lib.getExe applianceBitcoind == "${applianceBitcoind}/bin/bitcoind";
            assert lib.getExe applianceElementsd == "${applianceElementsd}/bin/elementsd";
            assert lib.getExe applianceKnots == "${applianceKnots}/bin/bitcoind";
            assert lib.getExe applianceDatum == "${applianceDatum}/bin/datum_gateway";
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
            sploraNextestBitcoinOnly
            clippy
            clippyDefaultAllTargets
            clippyElectrumDiscoveryAllTargets
            clippyLiquidAllTargets
            clippyElectrumDiscoveryLiquidAllTargets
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
          bitcoind-knots = pkgs.callPackage ./nix/bitcoind-knots.nix { };
          knots = bitcoind-knots;
          datum = pkgs.callPackage ./nix/datum.nix { };
          datum_gateway = datum;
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
            bitcoind-knots
            knots
            datum
            datum_gateway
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

      # callPackage so a consuming host's stdenv.hostPlatform.gcc.arch
      # applies. Do not assign bitcoind or knots from self.packages.
      overlays.default = final: _prev: {
        splora = self.packages.${final.system}.splora;
        splora-liquid = self.packages.${final.system}.splora-liquid;
        splora-http = self.packages.${final.system}.splora-http;
        bitcoind = final.callPackage ./nix/bitcoind.nix { };
        bitcoind-knots = final.callPackage ./nix/bitcoind-knots.nix { };
        knots = final.bitcoind-knots;
        datum = final.callPackage ./nix/datum.nix { };
        datum_gateway = final.datum;
        elementsd = self.packages.${final.system}.elementsd;
      };

      checks = forEachSystem (
        pkgs:
        let
          inherit (pkgs) lib;
          built = mkPkgs pkgs;
          firstWord =
            s: lib.head (lib.filter (x: x != "") (lib.splitString " " s));
          asText =
            v:
            if v == null then
              ""
            else if builtins.isList v then
              lib.concatMapStringsSep " " asText v
            else
              toString v;
          flagsOf =
            drv:
            let
              envSet = drv.env or { };
              c = toString (drv.NIX_CFLAGS_COMPILE or envSet.NIX_CFLAGS_COMPILE or "");
              cxx = toString (drv.NIX_CXXFLAGS_COMPILE or envSet.NIX_CXXFLAGS_COMPILE or "");
            in
            {
              inherit c cxx;
            };
          wantedByOf = svc: lib.toList (svc.wantedBy or [ ]);
          isDatumUnit = n: lib.hasInfix "datum" (lib.toLower n);
          fiveDefaultInstances = {
            mainnet.network = "mainnet";
            testnet3.network = "testnet3";
            testnet4.network = "testnet4";
            mutinynet.network = "mutinynet";
            liquid.network = "liquid";
          };
          failedAssertions =
            eval: lib.filter (a: !(a.assertion or true)) (eval.config.assertions or [ ]);
          hasFailedInfix =
            eval: needle: lib.any (a: lib.hasInfix needle (a.message or "")) (failedAssertions eval);
          # Dummy packages: this check is argv/unit eval, not a crane rebuild
          # and not a Bitcoin Core compile. evalPkgs adds Knots/DATUM so
          # module defaults can name pkgs.bitcoind-knots without compiling.
          # Dummy hello bitcoindPackage / elementsdPackage still win on
          # the five default units.
          evalPkgs = pkgs.extend (
            final: _prev: {
              bitcoind = final.callPackage ./nix/bitcoind.nix { };
              bitcoind-knots = final.callPackage ./nix/bitcoind-knots.nix { };
              knots = final.bitcoind-knots;
              datum = final.callPackage ./nix/datum.nix { };
              datum_gateway = final.datum;
            }
          );
          mkSploraEval =
            extraSplora:
            import (pkgs.path + "/nixos/lib/eval-config.nix") {
              system = pkgs.stdenv.hostPlatform.system;
              modules = [
                {
                  nixpkgs.pkgs = evalPkgs;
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
                    instances = fiveDefaultInstances;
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
          listenonionAll = lib.all (s: lib.hasInfix "-listenonion=0" s) (
            bitcoindStarts ++ [ (exec "elementsd-liquid") ]
          );
          # Explicit P2P -bind without =onion so Core/Knots do not open
          # 127.0.0.1:(p2p+1). -listenonion=0 does not skip that socket.
          bindP2pAll = lib.all (
            s: lib.hasInfix "-bind=127.0.0.1:" s && !(lib.hasInfix "=onion" s)
          ) (bitcoindStarts ++ [ (exec "elementsd-liquid") ]);
          bindP2pMainnet = lib.hasInfix "-bind=127.0.0.1:8333" (exec "bitcoind-mainnet");
          cookieGroupBitcoind = lib.all (s: lib.hasInfix "-rpccookieperms=group" s) bitcoindStarts;
          nixosTenUnits =
            assert tenUnitsPresent;
            assert sameBitcoind;
            assert disablewalletAll;
            assert cookiePaths;
            assert noUserPassword;
            assert indexerAfterDaemon;
            assert mutinynetStockCoreArgv;
            assert listenonionAll;
            assert bindP2pAll;
            assert bindP2pMainnet;
            assert cookieGroupBitcoind;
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

          evalModuleDefaults = import (pkgs.path + "/nixos/lib/eval-config.nix") {
            system = pkgs.stdenv.hostPlatform.system;
            modules = [
              {
                nixpkgs.pkgs = evalPkgs;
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
                };
              }
            ];
          };

          bitcoindCpuFlags =
            let
              pkgsX86 =
                if pkgs.stdenv.hostPlatform.isx86_64 then
                  pkgs
                else
                  import nixpkgs { system = "x86_64-linux"; };
              pkgsAarch =
                if pkgs.stdenv.hostPlatform.isAarch64 then
                  pkgs
                else
                  import nixpkgs { system = "aarch64-linux"; };
              defaultFlags = flagsOf (pkgsX86.callPackage ./nix/bitcoind.nix { });
              knotsDefaultFlags = flagsOf (pkgsX86.callPackage ./nix/bitcoind-knots.nix { });
              stdenvV4 =
                pkgsX86.stdenv
                // {
                  hostPlatform = pkgsX86.lib.recursiveUpdate pkgsX86.stdenv.hostPlatform {
                    gcc.arch = "x86-64-v4";
                  };
                };
              v4Flags = flagsOf (pkgsX86.callPackage ./nix/bitcoind.nix { stdenv = stdenvV4; });
              aarchFlags = flagsOf (pkgsAarch.callPackage ./nix/bitcoind.nix { });
              pkgsOverlayV4 = import nixpkgs {
                localSystem = {
                  system = "x86_64-linux";
                  gcc.arch = "x86-64-v4";
                };
                overlays = [ self.overlays.default ];
              };
              overlayV4Flags = flagsOf pkgsOverlayV4.bitcoind;
              overlayV4KnotsFlags = flagsOf pkgsOverlayV4.bitcoind-knots;
            in
            assert lib.hasInfix "-march=x86-64-v3" defaultFlags.c;
            assert lib.hasInfix "-march=x86-64-v3" defaultFlags.cxx;
            assert lib.hasInfix "-march=x86-64-v3" knotsDefaultFlags.c;
            assert !(lib.hasInfix "-march=native" defaultFlags.c);
            assert lib.hasInfix "-march=x86-64-v4" v4Flags.c;
            assert lib.hasInfix "-march=x86-64-v4" v4Flags.cxx;
            assert !(lib.hasInfix "-march=x86-64-v3" v4Flags.c);
            assert lib.hasInfix "-march=x86-64-v4" overlayV4Flags.c;
            assert lib.hasInfix "-march=x86-64-v4" overlayV4KnotsFlags.c;
            assert !(lib.hasInfix "x86-64" aarchFlags.c);
            assert !(lib.hasInfix "x86-64" aarchFlags.cxx);
            pkgs.runCommand "splora-bitcoind-cpu-flags" { } "echo ok > $out";

          nixosHddBlockStorage =
            let
              hdd = import ./nix/hdd-blocks.nix { inherit lib; };
              hddRoot = hdd.defaultHddRoot;
              evalHdd = mkSploraEval { popularScripts.enable = true; };
              evalHddNull = mkSploraEval { hddBlocksDir = null; };
              evalHddNoMp = mkSploraEval { hddRequireMountpoint = false; };
              execHdd = name: evalHdd.config.systemd.services.${name}.serviceConfig.ExecStart;
              execNull = name: evalHddNull.config.systemd.services.${name}.serviceConfig.ExecStart;
              tmpRules = evalHdd.config.systemd.tmpfiles.rules;
              requiresMounts =
                name:
                let
                  svc = evalHdd.config.systemd.services.${name};
                in
                map toString (
                  lib.toList (svc.requiresMountsFor or [ ])
                  ++ lib.toList (svc.unitConfig.RequiresMountsFor or [ ])
                );
              daemonPre =
                name:
                let
                  svc = evalHdd.config.systemd.services.${name};
                in
                asText (svc.preStart or "") + asText (svc.serviceConfig.ExecStartPre or "");
              nets = [
                {
                  net = "mainnet";
                  daemon = "bitcoind-mainnet";
                  indexer = "splora-mainnet";
                  datadir = "/var/lib/bitcoind/mainnet";
                  owner = "bitcoind";
                }
                {
                  net = "testnet3";
                  daemon = "bitcoind-testnet3";
                  indexer = "splora-testnet3";
                  datadir = "/var/lib/bitcoind/testnet3";
                  owner = "bitcoind";
                }
                {
                  net = "testnet4";
                  daemon = "bitcoind-testnet4";
                  indexer = "splora-testnet4";
                  datadir = "/var/lib/bitcoind/testnet4";
                  owner = "bitcoind";
                }
                {
                  net = "mutinynet";
                  daemon = "bitcoind-mutinynet";
                  indexer = "splora-mutinynet";
                  datadir = "/var/lib/bitcoind/mutinynet";
                  owner = "bitcoind";
                }
                {
                  net = "liquid";
                  daemon = "elementsd-liquid";
                  indexer = "splora-liquid";
                  datadir = "/var/lib/elementsd/liquid";
                  owner = "elementsd";
                }
              ];
              netOk =
                n:
                let
                  blocksdir = hdd.daemonBlocksdir hddRoot n.net;
                  blocksDir = hdd.indexerBlocksDir hddRoot n.net;
                  dStart = execHdd n.daemon;
                  iStart = execHdd n.indexer;
                  rwText = asText (
                    evalHdd.config.systemd.services.${n.daemon}.serviceConfig.ReadWritePaths or ""
                  );
                  roText = asText (
                    evalHdd.config.systemd.services.${n.indexer}.serviceConfig.ReadOnlyPaths or ""
                  );
                  pre = daemonPre n.daemon;
                in
                lib.hasInfix "-datadir=${n.datadir}" dStart
                && lib.hasInfix "-rpccookiefile=${n.datadir}/.cookie" dStart
                && lib.hasInfix "-blocksdir=${blocksdir}" dStart
                && lib.hasInfix "--blocks-dir" iStart
                && lib.hasInfix blocksDir iStart
                && lib.hasInfix "--db-dir" iStart
                && lib.hasInfix "/var/lib/splora" iStart
                && lib.hasInfix blocksdir rwText
                && lib.hasInfix blocksDir roText
                && lib.any (p: lib.hasInfix "/mnt/hdd" p) (requiresMounts n.daemon)
                && lib.any (p: lib.hasInfix "/mnt/hdd" p) (requiresMounts n.indexer)
                && pre != ""
                && lib.hasInfix "hdd-blocks-guard" pre
                && (
                  lib.hasPrefix "+" pre
                  || lib.hasPrefix "/nix/store" (lib.removePrefix "+" pre)
                )
                && (
                  let
                    rpes =
                      evalHdd.config.systemd.services.${n.daemon}.serviceConfig.RestartPreventExitStatus
                        or [ ];
                  in
                  lib.elem 2 (lib.toList rpes)
                  || lib.elem "2" (map toString (lib.toList rpes))
                  || lib.hasInfix "2" (asText rpes)
                );
              popularRoText = asText (
                evalHdd.config.systemd.services.splora-popular-scripts.serviceConfig.ReadOnlyPaths or ""
              );
              mainBlocksDir = hdd.indexerBlocksDir hddRoot "mainnet";
              nullMain = execNull "bitcoind-mainnet";
              remoteHddStart = remoteStart;
              preNoMp =
                let
                  svc = evalHddNoMp.config.systemd.services.bitcoind-mainnet;
                in
                asText (svc.preStart or "") + asText (svc.serviceConfig.ExecStartPre or "");
            in
            assert hdd.defaultHddRoot == "/mnt/hdd";
            assert hdd.daemonBlocksdir "/mnt/hdd" "mainnet" == "/mnt/hdd/bitcoind/mainnet";
            assert hdd.daemonBlocksdir "/mnt/hdd" "testnet3" == "/mnt/hdd/bitcoind/testnet3";
            assert hdd.daemonBlocksdir "/mnt/hdd" "testnet4" == "/mnt/hdd/bitcoind/testnet4";
            assert hdd.daemonBlocksdir "/mnt/hdd" "mutinynet" == "/mnt/hdd/bitcoind/mutinynet";
            assert hdd.daemonBlocksdir "/mnt/hdd" "liquid" == "/mnt/hdd/elementsd/liquid";
            assert hdd.daemonBlocksdir "/mnt/hdd" "testnet5" == "/mnt/hdd/bitcoind/testnet5";
            assert hdd.daemonBlocksdir "/mnt/hdd" "xbt" == "/mnt/hdd/bitcoind/xbt";
            assert hdd.indexerBlocksDir "/mnt/hdd" "mainnet" == "/mnt/hdd/bitcoind/mainnet/blocks";
            assert hdd.indexerBlocksDir "/mnt/hdd" "testnet3" == "/mnt/hdd/bitcoind/testnet3/testnet3/blocks";
            assert hdd.indexerBlocksDir "/mnt/hdd" "testnet4" == "/mnt/hdd/bitcoind/testnet4/testnet4/blocks";
            assert hdd.indexerBlocksDir "/mnt/hdd" "mutinynet" == "/mnt/hdd/bitcoind/mutinynet/signet/blocks";
            assert hdd.indexerBlocksDir "/mnt/hdd" "liquid" == "/mnt/hdd/elementsd/liquid/liquidv1/blocks";
            assert hdd.indexerBlocksDir "/mnt/hdd" "testnet5" == "/mnt/hdd/bitcoind/testnet5/testnet5/blocks";
            assert hdd.indexerBlocksDir "/mnt/hdd" "xbt" == "/mnt/hdd/bitcoind/xbt/blocks";
            assert hdd.nestedBlocksSubdir "mainnet" == "blocks";
            assert hdd.nestedBlocksSubdir "testnet3" == "testnet3/blocks";
            assert hdd.nestedBlocksSubdir "mutinynet" == "signet/blocks";
            assert hdd.nestedBlocksSubdir "liquid" == "liquidv1/blocks";
            assert hdd.nestedBlocksSubdir "xbt" == "blocks";
            assert hdd.tmpfilesRules "/mnt/hdd" [ "mainnet" "liquid" ] == [ ];
            assert !(lib.any (r: lib.hasPrefix "d /mnt/hdd" r) (
              hdd.tmpfilesRules "/mnt/hdd" [ "mainnet" "liquid" ]
            ));
            assert hdd.pathsOverlapDb "/mnt/hdd/bitcoind/mainnet/blocks" "/var/lib/splora/mainnet/db" == false;
            assert hdd.pathsOverlapDb "/mnt/hdd" "/mnt/hdd2" == false;
            assert hdd.pathsOverlapDb "/var/lib/splora/mainnet/db" "/var/lib/splora/mainnet/db" == true;
            assert evalHdd.config.services.splora.hddBlocksDir == "/mnt/hdd";
            assert !(lib.hasPrefix "/nix/store" (toString evalHdd.config.services.splora.hddBlocksDir));
            assert lib.all netOk nets;
            assert evalHdd.config.services.splora.hddRequireMountpoint == true;
            assert evalHddNoMp.config.services.splora.hddRequireMountpoint == false;
            assert !(lib.any (r: lib.hasPrefix "d /mnt/hdd" r) tmpRules);
            assert lib.hasInfix "mountpoint -q" moduleText;
            assert lib.hasInfix "RestartPreventExitStatus = [ 2 ]" moduleText;
            assert preNoMp != asText (
              evalHdd.config.systemd.services.bitcoind-mainnet.serviceConfig.ExecStartPre or ""
            );
            assert lib.hasInfix mainBlocksDir popularRoText;
            assert lib.any (p: lib.hasInfix "/mnt/hdd" p) (requiresMounts "splora-popular-scripts");
            assert lib.hasInfix "-blocksdir=/var/lib/bitcoind/mainnet" nullMain;
            assert !(lib.hasInfix "-blocksdir=/mnt/hdd" nullMain);
            assert lib.hasInfix "-datadir=/var/lib/bitcoind/mainnet" nullMain;
            assert !(evalRemoteJsonrpc.config.systemd.services ? bitcoind-mainnet);
            assert !(lib.hasInfix "--daemon-dir" remoteHddStart);
            assert !(lib.hasInfix "--blocks-dir" remoteHddStart);
            assert lib.hasInfix "/run/bitcoind/.cookie" remoteHddStart;
            pkgs.runCommand "splora-nixos-hdd-block-storage" { } "echo ok > $out";

          nixosTestnet5OptIn =
            let
              t5 = (import ./nix/instance-testnet5.nix).testnet5InstanceDefaults;
              defaultNames = lib.sort builtins.lessThan (
                lib.attrNames evalModuleDefaults.config.services.splora.instances
              );
              evalT5 = mkSploraEval {
                instances = fiveDefaultInstances // {
                  testnet5 = {
                    enable = true;
                    network = "testnet5";
                  };
                };
              };
              t5Inst = evalT5.config.services.splora.instances.testnet5;
              t5Indexer = evalT5.config.systemd.services.splora-testnet5.serviceConfig.ExecStart;
              mainDaemon = evalT5.config.systemd.services.bitcoind-mainnet.serviceConfig.ExecStart;
              evalT5Local = mkSploraEval {
                instances = fiveDefaultInstances // {
                  testnet5 = {
                    enable = true;
                    network = "testnet5";
                    startLocalDaemon = true;
                    bitcoindPackage = pkgs.hello;
                  };
                };
              };
              t5Daemon = evalT5Local.config.systemd.services.bitcoind-testnet5.serviceConfig.ExecStart;
              evalT5Silent = builtins.tryEval (
                (mkSploraEval {
                  instances = fiveDefaultInstances // {
                    testnet5 = {
                      enable = true;
                      network = "testnet5";
                      startLocalDaemon = true;
                    };
                  };
                }).config.systemd.services.bitcoind-testnet5.serviceConfig.ExecStart
              );
            in
            assert t5.enable == false;
            assert t5.network == "testnet5";
            assert t5.startLocalDaemon == false;
            assert t5.p2pPort == 18353;
            assert t5.rpcPort == 18352;
            assert t5.httpPort == 3005;
            assert t5.electrumPort == 40005;
            assert t5.monitoringPort == 55224;
            assert t5.datadirSubdir == "testnet5";
            assert t5.chainArgv == [ "-chain=testnet5" ];
            assert !(lib.elem "-testnet5" t5.chainArgv);
            assert defaultNames == [
              "liquid"
              "mainnet"
              "mutinynet"
              "testnet3"
              "testnet4"
            ];
            assert !(evalModuleDefaults.config.services.splora.instances ? testnet5);
            assert !(evalModuleDefaults.config.systemd.services ? splora-testnet5);
            assert !(evalModuleDefaults.config.systemd.services ? bitcoind-testnet5);
            assert !(eval.config.systemd.services ? splora-testnet5);
            assert !(eval.config.systemd.services ? bitcoind-testnet5);
            assert t5Inst.startLocalDaemon == false;
            assert evalT5.config.systemd.services ? splora-testnet5;
            assert !(evalT5.config.systemd.services ? bitcoind-testnet5);
            assert lib.hasInfix "127.0.0.1:18352" t5Indexer;
            assert lib.hasInfix "testnet5.http.sock" t5Indexer;
            assert !(lib.hasInfix "-testnet5" mainDaemon);
            assert !(lib.hasInfix "-chain=testnet5" mainDaemon);
            assert lib.hasInfix "-rpcport=18352" t5Daemon;
            assert lib.hasInfix "-port=18353" t5Daemon;
            assert lib.hasInfix "-chain=testnet5" t5Daemon;
            assert !(lib.hasInfix "-testnet5" t5Daemon);
            assert lib.hasInfix "-listenonion=0" t5Daemon;
            assert lib.hasInfix "-bind=127.0.0.1:18353" t5Daemon;
            assert !(lib.hasInfix "=onion" t5Daemon);
            assert lib.hasInfix "-datadir=/var/lib/bitcoind/testnet5" t5Daemon;
            assert !evalT5Silent.success;
            pkgs.runCommand "splora-nixos-testnet5-opt-in" { } "echo ok > $out";

          nixosXbtOptIn =
            let
              xbtNix = import ./nix/instance-xbt.nix;
              xbt = xbtNix.xbtInstanceDefaults;
              datumDefaults = xbtNix.datumServiceDefaults;
              xbtText = builtins.readFile ./nix/instance-xbt.nix;
              defaultNames = lib.sort builtins.lessThan (
                lib.attrNames evalModuleDefaults.config.services.splora.instances
              );
              evalXbt = mkSploraEval {
                instances = fiveDefaultInstances // {
                  xbt = {
                    enable = true;
                    network = "xbt";
                  };
                };
              };
              evalXbtPoolOnly = mkSploraEval {
                instances = fiveDefaultInstances // {
                  xbt = {
                    enable = true;
                    network = "xbt";
                  };
                };
                mining.pool_address = "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh";
              };
              xbtDaemon = evalXbt.config.systemd.services.bitcoind-xbt.serviceConfig.ExecStart;
              xbtIndexer = evalXbt.config.systemd.services.splora-xbt.serviceConfig.ExecStart;
              xbtWord = firstWord xbtDaemon;
              datumOff = lib.filterAttrs (
                n: s: isDatumUnit n && wantedByOf s != [ ]
              ) evalXbt.config.systemd.services;
              datumPoolOnly = lib.filterAttrs (
                n: s: isDatumUnit n && wantedByOf s != [ ]
              ) evalXbtPoolOnly.config.systemd.services;
            in
            assert xbt.enable == false;
            assert xbt.network == "xbt";
            assert xbt.p2pPort == 28333;
            assert xbt.rpcPort == 28332;
            assert xbt.httpPort == 3006;
            assert xbt.electrumPort == 50006;
            assert xbt.monitoringPort == 6224;
            assert xbt.datadirSubdir == "xbt";
            assert xbt.bitcoindPackage == "bitcoind-knots";
            assert xbt.chainArgv == [ ];
            assert datumDefaults.enable == false;
            assert datumDefaults.mining.pool_address == null;
            assert !(lib.hasInfix "USER:PASSWORD" xbtText);
            assert !(lib.hasInfix "rpcpassword" (lib.toLower xbtText));
            assert defaultNames == [
              "liquid"
              "mainnet"
              "mutinynet"
              "testnet3"
              "testnet4"
            ];
            assert !(evalModuleDefaults.config.services.splora.instances ? xbt);
            assert !(evalModuleDefaults.config.systemd.services ? splora-xbt);
            assert !(evalModuleDefaults.config.systemd.services ? bitcoind-xbt);
            assert !(eval.config.systemd.services ? splora-xbt);
            assert !(eval.config.systemd.services ? bitcoind-xbt);
            assert lib.hasInfix "-rpcport=28332" xbtDaemon;
            assert lib.hasInfix "-port=28333" xbtDaemon;
            assert lib.hasInfix "-listenonion=0" xbtDaemon;
            assert lib.hasInfix "-bind=127.0.0.1:28333" xbtDaemon;
            assert !(lib.hasInfix "=onion" xbtDaemon);
            assert lib.hasInfix "-datadir=/var/lib/bitcoind/xbt" xbtDaemon;
            assert !(lib.hasInfix "-testnet5" xbtDaemon);
            assert !(lib.hasInfix "-chain=testnet5" xbtDaemon);
            assert lib.hasInfix "bitcoind-knots" xbtWord;
            assert lib.hasInfix "knots20260508" xbtWord;
            assert lib.hasInfix "127.0.0.1:28332" xbtIndexer;
            assert lib.hasInfix "xbt.http.sock" xbtIndexer;
            assert datumOff == { };
            assert datumPoolOnly == { };
            pkgs.runCommand "splora-nixos-xbt-opt-in" { } "echo ok > $out";

          nixosDatumUserAndCookie =
            let
              evalDatum = mkSploraEval {
                instances = fiveDefaultInstances // {
                  xbt = {
                    enable = true;
                    network = "xbt";
                  };
                };
                datum.enable = true;
                mining.pool_address = "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh";
              };
              datumUnit = evalDatum.config.systemd.services.datum-gateway or { };
              datumSvc = datumUnit.serviceConfig or { };
              datumStart = asText (datumSvc.ExecStart or "");
              bindRoText = lib.concatMapStringsSep " " toString (
                lib.flatten [ (lib.toList (datumSvc.BindReadOnlyPaths or [ ])) ]
              );
              xbtDaemon = evalDatum.config.systemd.services.bitcoind-xbt.serviceConfig.ExecStart;
              datumUser = evalDatum.config.users.users.datum or { };
            in
            assert evalDatum.config.services.splora.datum.enable == true;
            assert evalDatum.config.systemd.services ? datum-gateway;
            assert (datumSvc.User or "") == "datum";
            assert (datumSvc.Group or "") == "datum";
            assert asText (datumSvc.StateDirectory or "") == "datum";
            assert lib.hasInfix "bitcoind" (asText (datumSvc.SupplementaryGroups or ""));
            assert lib.elem "multi-user.target" (wantedByOf datumUnit);
            assert datumUser.isSystemUser or false;
            assert (datumUser.group or "") == "datum";
            assert lib.hasInfix "bitcoind" (asText (datumUser.extraGroups or ""));
            assert lib.hasInfix "datum_gateway" datumStart;
            assert !(lib.hasInfix "USER:PASSWORD" datumStart);
            assert !(lib.hasInfix "rpcpassword" (lib.toLower datumStart));
            assert lib.hasInfix "/var/lib/bitcoind/xbt/.cookie" bindRoText;
            assert !(lib.hasInfix "/var/lib/datum" bindRoText);
            assert !(lib.hasInfix "/var/lib/splora" bindRoText);
            assert lib.hasInfix "-rpccookieperms=group" xbtDaemon;
            pkgs.runCommand "splora-nixos-datum-user-and-cookie" { } "echo ok > $out";

          nixosDaemonPortsPairwiseDistinct =
            let
              evalDistinct = mkSploraEval {
                instances = fiveDefaultInstances // {
                  xbt = {
                    enable = true;
                    network = "xbt";
                  };
                };
              };
              evalOverlap = mkSploraEval {
                instances = fiveDefaultInstances // {
                  xbt = {
                    enable = true;
                    network = "xbt";
                    p2pPort = 8333;
                  };
                };
              };
            in
            assert !(hasFailedInfix evalDistinct "overlapping");
            assert hasFailedInfix evalOverlap "overlapping";
            assert hasFailedInfix evalOverlap "P2P";
            pkgs.runCommand "splora-nixos-daemon-ports-pairwise-distinct" { } "echo ok > $out";

          nixosInstancesRejectUnknownKeys =
            let
              unknown = builtins.tryEval (
                (mkSploraEval {
                  instances = fiveDefaultInstances // {
                    mainnet = {
                      network = "mainnet";
                      startLocalDeamon = false;
                    };
                  };
                }).config.systemd.services.splora-mainnet.serviceConfig.ExecStart
              );
            in
            assert !unknown.success;
            pkgs.runCommand "splora-nixos-instances-reject-unknown-keys" { } "echo ok > $out";

          # Real QEMU VM: start bitcoind-mainnet (Core 32.2) next to
          # bitcoind-xbt (Knots). Eval-time echo-ok checks cannot see
          # bind failures. Test-only bitcoin.conf uses connect=0 so the
          # daemons do not download mainnet or xbt chain.
          # testers.runNixOSTest (nixpkgs testers.chapter.md).
          nixosDaemonXbtAlongsideMainnet =
            let
              applianceBitcoind = pkgs.callPackage ./nix/bitcoind.nix { };
              applianceKnots = pkgs.callPackage ./nix/bitcoind-knots.nix { };
              noIbdConf = pkgs.writeText "splora-vm-no-ibd.conf" ''
                # Test-only. Empty datadir. Do not download chain.
                # No prune: daemon argv keeps -txindex=1.
                connect=0
                dnsseed=0
                discover=0
                listen=1
                listenonion=0
                maxconnections=0
                dbcache=64
                maxmempool=8
              '';
            in
            pkgs.testers.runNixOSTest {
              name = "nixos-daemon-xbt-alongside-mainnet";
              # Single guest. Do not require /dev/net extra sandbox paths.
              requiredFeatures = {
                kvm = true;
                nixos-test = true;
                devnet = false;
              };
              nodes.machine = {
                imports = [ (import ./nix/module.nix) ];
                system.stateVersion = "25.05";
                # Test node only. documentation.doc.enable (default true)
                # realizes python3.14-doc. That Sphinx HTML build fails
                # FileNotFoundError tools/static/search_scorer.js.
                documentation.enable = false;
                documentation.doc.enable = false;
                virtualisation.memorySize = 8192;
                virtualisation.cores = 4;
                virtualisation.diskSize = 8192;
                networking.firewall.enable = false;
                environment.systemPackages = [
                  pkgs.iproute2
                  pkgs.procps
                ];
                environment.etc."splora-vm-no-ibd.conf".source = noIbdConf;
                systemd.tmpfiles.rules = [
                  "f /var/lib/bitcoind/mainnet/bitcoin.conf 0640 bitcoind bitcoind -"
                  "f /var/lib/bitcoind/xbt/bitcoin.conf 0640 bitcoind bitcoind -"
                ];
                services.splora = {
                  enable = true;
                  hddBlocksDir = null;
                  queueEnable = false;
                  http.enable = false;
                  package = pkgs.hello;
                  httpPackage = pkgs.hello;
                  liquidPackage = pkgs.hello;
                  bitcoindPackage = applianceBitcoind;
                  elementsdPackage = pkgs.hello;
                  instances = lib.mkForce {
                    mainnet = {
                      enable = true;
                      network = "mainnet";
                      startLocalDaemon = true;
                    };
                    xbt = {
                      enable = true;
                      network = "xbt";
                      startLocalDaemon = true;
                      bitcoindPackage = applianceKnots;
                    };
                  };
                };
                systemd.services.splora-mainnet.enable = false;
                systemd.services.splora-xbt.enable = false;
                systemd.services.bitcoind-mainnet.serviceConfig = {
                  Restart = lib.mkForce "no";
                  BindReadOnlyPaths = [
                    "/etc/splora-vm-no-ibd.conf:/var/lib/bitcoind/mainnet/bitcoin.conf"
                  ];
                  IPAddressDeny = "any";
                  IPAddressAllow = [
                    "localhost"
                    "127.0.0.0/8"
                    "::1"
                  ];
                };
                systemd.services.bitcoind-xbt.serviceConfig = {
                  Restart = lib.mkForce "no";
                  BindReadOnlyPaths = [
                    "/etc/splora-vm-no-ibd.conf:/var/lib/bitcoind/xbt/bitcoin.conf"
                  ];
                  IPAddressDeny = "any";
                  IPAddressAllow = [
                    "localhost"
                    "127.0.0.0/8"
                    "::1"
                  ];
                };
              };
              testScript = ''
                def cmdline(unit):
                    pid = machine.succeed(
                        f"systemctl show -p MainPID --value {unit}"
                    ).strip()
                    return machine.succeed(
                        f"tr '\\0' ' ' < /proc/{pid}/cmdline"
                    )

                def port_closed(port):
                    out = machine.succeed(
                        f"ss -H -ltn sport = :{port}"
                    )
                    assert out.strip() == "", out

                main_cli = "${applianceBitcoind}/bin/bitcoin-cli"
                knots_cli = "${applianceKnots}/bin/bitcoin-cli"

                def rpc(cli, datadir, rpcport, method):
                    return machine.succeed(
                        f"{cli} -datadir={datadir} -rpcport={rpcport} {method}"
                    ).strip()

                machine.start()
                machine.wait_for_unit("bitcoind-mainnet.service")
                machine.wait_for_unit("bitcoind-xbt.service")
                machine.succeed("systemctl is-active bitcoind-mainnet.service")
                machine.succeed("systemctl is-active bitcoind-xbt.service")
                machine.wait_until_succeeds("test -s /var/lib/bitcoind/mainnet/.cookie")
                machine.wait_until_succeeds("test -s /var/lib/bitcoind/xbt/.cookie")
                machine.wait_for_open_port(8332)
                machine.wait_for_open_port(8333)
                machine.wait_for_open_port(28332)
                machine.wait_for_open_port(28333)

                main_cmd = cmdline("bitcoind-mainnet")
                xbt_cmd = cmdline("bitcoind-xbt")
                assert "-listenonion=0" in main_cmd, main_cmd
                assert "-listenonion=0" in xbt_cmd, xbt_cmd
                assert "-bind=127.0.0.1:8333" in main_cmd, main_cmd
                assert "-bind=127.0.0.1:28333" in xbt_cmd, xbt_cmd
                assert "=onion" not in main_cmd, main_cmd
                assert "=onion" not in xbt_cmd, xbt_cmd
                assert "-rpcport=8332" in main_cmd, main_cmd
                assert "-rpcport=28332" in xbt_cmd, xbt_cmd
                assert "-port=28333" in xbt_cmd, xbt_cmd
                assert "-rpcport=28332" not in main_cmd, main_cmd
                assert "-rpcport=8332" not in xbt_cmd, xbt_cmd
                assert "-port=28333" not in main_cmd, main_cmd
                assert "bitcoind-knots" in xbt_cmd, xbt_cmd
                assert "knots20260508" in xbt_cmd, xbt_cmd
                assert "bitcoind-knots" not in main_cmd, main_cmd

                # Pairwise distinct including P2P+1 onion targets.
                # listenonion=0 plus -bind without =onion must leave
                # 8334 and 28334 unbound.
                port_closed(8334)
                port_closed(28334)

                assert rpc(main_cli, "/var/lib/bitcoind/mainnet", "8332", "getconnectioncount") == "0"
                assert rpc(main_cli, "/var/lib/bitcoind/mainnet", "8332", "getblockcount") == "0"
                assert rpc(knots_cli, "/var/lib/bitcoind/xbt", "28332", "getconnectioncount") == "0"
                assert rpc(knots_cli, "/var/lib/bitcoind/xbt", "28332", "getblockcount") == "0"
              '';
            };
        in
        {
          nextest = built.nextest;
          clippy = built.clippy;
          clippyDefaultAllTargets = built.clippyDefaultAllTargets;
          clippyElectrumDiscoveryAllTargets = built.clippyElectrumDiscoveryAllTargets;
          clippyLiquidAllTargets = built.clippyLiquidAllTargets;
          clippyElectrumDiscoveryLiquidAllTargets = built.clippyElectrumDiscoveryLiquidAllTargets;
          fmt = built.fmt;
          sploraNextestBitcoinOnly = built.sploraNextestBitcoinOnly;
          inherit nixosFiveInstances;
          inherit nixosTenUnits;
          inherit nixosQueueListenXorSocket;
          inherit nixosRemoteJsonrpcImport;
          inherit bitcoindCpuFlags;
          inherit nixosHddBlockStorage;
          inherit nixosTestnet5OptIn;
          inherit nixosXbtOptIn;
          inherit nixosDatumUserAndCookie;
          inherit nixosDaemonPortsPairwiseDistinct;
          inherit nixosInstancesRejectUnknownKeys;
          inherit nixosDaemonXbtAlongsideMainnet;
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
