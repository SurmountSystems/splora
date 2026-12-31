# SPDX-License-Identifier: Unlicense
#
# DATUM Gateway v0.5.0beta for the splora appliance (opt-in xbt mining).
# Source is fetchFromGitHub for CONVOYMining/datum_gateway commit
# 69c61a95cb941c35138c30b8d738e789ad8cdac1. Annotated tag v0.5.0beta
# points at that commit. CMake project() is 0.5.0. Protocol UA is
# v0.5.0-beta. This tree does not vendor C.
#
# hash is the unpacked fetchFromGitHub NAR SRI from
# /tmp/s5-daemons-prefetch.log on surmount-2 (SAMPLED_datum, 2026-12-31).
# No credentials in this expression. Runtime pool address and RPC
# secrets stay out of the Nix store.
{
  lib,
  stdenv,
  fetchFromGitHub,
  cmake,
  pkg-config,
  curl,
  jansson,
  libmicrohttpd,
  libsodium,
}:

stdenv.mkDerivation {
  pname = "datum_gateway";
  version = "0.5.0beta";

  src = fetchFromGitHub {
    owner = "CONVOYMining";
    repo = "datum_gateway";
    rev = "69c61a95cb941c35138c30b8d738e789ad8cdac1";
    hash = "sha256-y2A0W3Wh57S7sBPEjb6+GOIiYHMmO7r3ztTwa/5Trk4=";
  };

  nativeBuildInputs = [
    cmake
    pkg-config
  ];

  buildInputs = [
    curl
    jansson
    libmicrohttpd
    libsodium
  ];

  # GitHub tarball has no .git. GenerateBuildInfo.cmake would otherwise
  # write UNKNOWN_GIT_HASH. Pin the frozen commit into git_version.h.
  env.BITCOIN_GENBUILD_NO_GIT = "1";

  postPatch = ''
    substituteInPlace cmake/script/GenerateBuildInfo.cmake \
      --replace-fail 'set(HEAD_COMMIT UNKNOWN_GIT_HASH)' \
        'set(HEAD_COMMIT "69c61a95cb941c35138c30b8d738e789ad8cdac1")'
  '';

  cmakeFlags = [
    (lib.cmakeBool "ENABLE_API" true)
  ];

  doCheck = false;

  meta = {
    description = "DATUM Gateway v0.5.0beta (CMake, no credentials) for the splora appliance";
    homepage = "https://github.com/CONVOYMining/datum_gateway";
    license = lib.licenses.mit;
    platforms = lib.platforms.linux;
    mainProgram = "datum_gateway";
  };
}
