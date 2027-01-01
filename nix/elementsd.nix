# SPDX-License-Identifier: Unlicense
#
# Elements 23.3.4 elementsd for Liquid on the splora appliance.
# Tag elements-23.3.4 is autotools (configure.ac, HTTP 200). It is not
# CMake (CMakeLists.txt HTTP 404). Wallet off, no GUI, no BDB.
# secp256k1 and leveldb stay in-tree in this tag; configure.ac on
# elements-23.3.4 does not expose a WITH_SYSTEM switch. pkgs.secp256k1,
# pkgs.leveldb, boost, and libevent are still linked where the build
# allows (boost and libevent are real --with-boost-libdir / pkg-config
# deps).
#
# hash is the unpacked fetchFromGitHub NAR SRI for tag elements-23.3.4
# (PASS 2026-12-31, store
# /nix/store/h8axv7vnzfwrk7gxxi4rzjk1550xgn62-source). Use the tag name
# as rev, not the peeled commit, so the GitHub archive unpacks.
{
  lib,
  stdenv,
  fetchFromGitHub,
  autoreconfHook,
  pkg-config,
  util-linux,
  python3,
  hexdump,
  boost,
  libevent,
  zeromq,
  zlib,
  secp256k1,
  leveldb,
}:

stdenv.mkDerivation rec {
  pname = "elementsd";
  version = "23.3.4";

  src = fetchFromGitHub {
    owner = "ElementsProject";
    repo = "elements";
    rev = "elements-${version}";
    hash = "sha256-LGVjwt3jJsegBKj59AlihqL2F3t35vIrrdiopgJveJU=";
  };

  nativeBuildInputs = [
    autoreconfHook
    pkg-config
    python3
    hexdump
  ]
  ++ lib.optionals stdenv.hostPlatform.isLinux [ util-linux ];

  buildInputs = [
    boost
    libevent
    zeromq
    zlib
    secp256k1
    leveldb
  ];

  configureFlags = [
    "--with-boost-libdir=${lib.getLib boost}/lib"
    "--disable-wallet"
    "--without-gui"
    "--without-miniupnpc"
    "--without-natpmp"
    "--disable-bench"
    "--disable-tests"
    "--disable-gui-tests"
    "--disable-fuzz"
    "--disable-fuzz-binary"
    "--with-daemon"
  ];

  doCheck = false;

  meta = {
    description = "Elements 23.3.4 daemon (wallet off, no GUI) for Liquid on the splora appliance";
    homepage = "https://github.com/ElementsProject/elements";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "elementsd";
  };
}
