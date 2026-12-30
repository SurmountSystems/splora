# SPDX-License-Identifier: Unlicense
#
# Bitcoin Core 32.2 bitcoind for the splora appliance.
# Source is the bitcoincore.org tarball. This tree does not vendor C.
#
# CMake flags follow nixpkgs bitcoin (BUILD_GUI, ENABLE_WALLET,
# BUILD_BENCH, WITH_ZMQ, BUILD_TESTS, BUILD_FUZZ_BINARY, BUILD_GUI_TESTS,
# WITH_BDB). Core 32.2 CMake has no WITH_SYSTEM_SECP256K1 and no
# WITH_SYSTEM_LEVELDB (unused cache variables). Gentoo's option is
# WITH_SYSTEM_LIBSECP256K1 (net-p2p/bitcoin-core
# 32.0-cmake-syslibs.patch). The patch in
# nix/patches/bitcoin-32.2-with-system-libsecp256k1.patch teaches that
# option. pkgs.secp256k1 stays in buildInputs. There is no honest
# system-leveldb switch; cmake/leveldb.cmake still vendors the tarball
# subtree. Wallet is off, so no BDB/SQLite.
#
# CPU flags match surmount-server modules/mail-host-cpu.nix:
# env.NIX_CFLAGS_COMPILE and env.NIX_CXXFLAGS_COMPILE. Inherit
# stdenv.hostPlatform.gcc.arch when set. Default x86-64 is
# -march=x86-64-v3. Forbids -march=native. aarch64-linux gets no x86
# flags. Overlay callPackage supplies the consuming host gcc.arch.
{
  lib,
  stdenv,
  fetchurl,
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

  # Same NIX_CFLAGS_COMPILE / NIX_CXXFLAGS_COMPILE prefix as
  # mail-host-cpu.nix. Named ISA baseline only.
  nixCflagsCompile =
    if gccArch != null && lib.hasInfix "native" gccArch then
      throw "nix/bitcoind.nix forbids -march=native; set stdenv.hostPlatform.gcc.arch to a named baseline such as x86-64-v3"
    else if stdenv.hostPlatform.isAarch64 then
      ""
    else if gccArch != null && gccArch != "" then
      "-march=${gccArch}"
    else if stdenv.hostPlatform.isx86_64 then
      "-march=x86-64-v3"
    else
      "";
in
stdenv.mkDerivation (finalAttrs: {
  pname = "bitcoind";
  version = "32.2";

  src = fetchurl {
    url = "https://bitcoincore.org/bin/bitcoin-core-${finalAttrs.version}/bitcoin-${finalAttrs.version}.tar.gz";
    sha256 = "690b67bddadc5e86f12b375b23524f55d33608d39278d0d0e5391af59d19bc6b";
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

  patches = [ ./patches/bitcoin-32.2-with-system-libsecp256k1.patch ];

  cmakeFlags = [
    (lib.cmakeBool "BUILD_GUI" false)
    (lib.cmakeBool "ENABLE_WALLET" false)
    (lib.cmakeBool "WITH_BDB" false)
    (lib.cmakeBool "BUILD_BENCH" false)
    (lib.cmakeBool "WITH_ZMQ" true)
    (lib.cmakeBool "BUILD_TESTS" false)
    (lib.cmakeBool "BUILD_FUZZ_BINARY" false)
    (lib.cmakeBool "BUILD_GUI_TESTS" false)
    (lib.cmakeBool "ENABLE_IPC" false)
    (lib.cmakeBool "WITH_SYSTEM_LIBSECP256K1" true)
  ];

  env = {
    NIX_CFLAGS_COMPILE = nixCflagsCompile;
    NIX_CXXFLAGS_COMPILE = nixCflagsCompile;
  };

  # cmake -L does not print compiler flags. Cached builds have no
  # nix log. These tagged lines survive in -L output after a rebuild.
  preConfigure = ''
    echo "SPLORA_BITCOIND_NIX_CFLAGS_COMPILE=''${NIX_CFLAGS_COMPILE}"
    echo "SPLORA_BITCOIND_NIX_CXXFLAGS_COMPILE=''${NIX_CXXFLAGS_COMPILE}"
  '';

  doCheck = false;

  meta = {
    description = "Bitcoin Core 32.2 daemon (wallet off, no GUI) for the splora appliance";
    homepage = "https://bitcoincore.org/";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "bitcoind";
  };
})
