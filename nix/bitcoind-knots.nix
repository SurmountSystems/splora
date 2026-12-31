# SPDX-License-Identifier: Unlicense
#
# Bitcoin Knots v29.5.1.knots20260508 bitcoind for XBT on the splora
# appliance. Source is fetchFromGitHub for bitcoinknots/bitcoin commit
# b4c8f9f4aa5715c98d0d550fc1395c2cc7a416f1 (tag v29.5.1.knots20260508).
# This tree does not vendor C.
#
# CMake flags follow nix/bitcoind.nix (BUILD_GUI, ENABLE_WALLET,
# BUILD_BENCH, WITH_ZMQ, BUILD_TESTS, BUILD_FUZZ_BINARY, BUILD_GUI_TESTS,
# WITH_BDB). Knots 29.5.1 CMake already has WITH_SYSTEM_LIBSECP256K1
# (CMakeLists.txt). Do not copy
# nix/patches/bitcoin-32.2-with-system-libsecp256k1.patch.
# pkgs.secp256k1 stays in buildInputs. Wallet is off, so no BDB/SQLite.
# Knots 29 has no ENABLE_IPC; WITH_MULTIPROCESS stays off in upstream CMake.
#
# hash is the unpacked fetchFromGitHub NAR SRI from
# /tmp/s5-daemons-prefetch.log on surmount-2 (SAMPLED_knots, 2026-12-31).
{
  lib,
  stdenv,
  fetchFromGitHub,
  cmake,
  pkg-config,
  python3,
  installShellFiles,
  boost,
  libevent,
  zeromq,
  zlib,
  libsodium,
  secp256k1,
}:

let
  gccArch = stdenv.hostPlatform.gcc.arch or null;
  cpuFlags =
    if gccArch == "native" || (gccArch != null && lib.hasInfix "native" gccArch) then
      throw "bitcoind-knots forbids -march=native"
    else if stdenv.hostPlatform.isx86_64 then
      "-march=${if gccArch == null || gccArch == "" then "x86-64-v3" else gccArch}"
    else
      "";
in
stdenv.mkDerivation {
  pname = "bitcoind-knots";
  version = "29.5.1.knots20260508";

  src = fetchFromGitHub {
    owner = "bitcoinknots";
    repo = "bitcoin";
    rev = "b4c8f9f4aa5715c98d0d550fc1395c2cc7a416f1";
    hash = "sha256-y/3oX9RytUJ5zjwBZ1kFW/efvBPN+XBomWL0/wRfAI4=";
  };

  nativeBuildInputs = [
    cmake
    pkg-config
    python3
    installShellFiles
  ];

  buildInputs = [
    boost
    libevent
    zeromq
    zlib
    libsodium
    secp256k1
  ];

  cmakeFlags = [
    (lib.cmakeBool "BUILD_GUI" false)
    (lib.cmakeBool "ENABLE_WALLET" false)
    (lib.cmakeBool "WITH_BDB" false)
    (lib.cmakeBool "BUILD_BENCH" false)
    (lib.cmakeBool "WITH_ZMQ" true)
    (lib.cmakeBool "BUILD_TESTS" false)
    (lib.cmakeBool "BUILD_FUZZ_BINARY" false)
    (lib.cmakeBool "BUILD_GUI_TESTS" false)
    (lib.cmakeBool "WITH_SYSTEM_LIBSECP256K1" true)
  ];

  env = lib.optionalAttrs (cpuFlags != "") {
    NIX_CFLAGS_COMPILE = cpuFlags;
    NIX_CXXFLAGS_COMPILE = cpuFlags;
  };

  # cmake -L does not print compiler flags. Cached builds have no
  # tagged lines in a later captured log. These tagged prints match
  # nix/bitcoind.nix so check-remote-release can grep the knots nix
  # log on surmount-2.
  preConfigure = ''
    echo "SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE=''${NIX_CFLAGS_COMPILE}"
    echo "SPLORA_BITCOIND_KNOTS_NIX_CXXFLAGS_COMPILE=''${NIX_CXXFLAGS_COMPILE}"
    echo "SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE_set=''${NIX_CFLAGS_COMPILE+set}"
    echo "SPLORA_BITCOIND_KNOTS_NIX_CXXFLAGS_COMPILE_set=''${NIX_CXXFLAGS_COMPILE+set}"
    echo "SPLORA_BITCOIND_KNOTS_NIX_CFLAGS_COMPILE_length=''${#NIX_CFLAGS_COMPILE}"
    echo "SPLORA_BITCOIND_KNOTS_NIX_CXXFLAGS_COMPILE_length=''${#NIX_CXXFLAGS_COMPILE}"
  '';

  doCheck = false;

  meta = {
    description = "Bitcoin Knots 29.5.1.knots20260508 daemon (wallet off, no GUI) for the splora appliance";
    homepage = "https://bitcoinknots.org/";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "bitcoind";
  };
}
