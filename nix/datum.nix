# SPDX-License-Identifier: Unlicense
#
# DATUM Gateway v0.5.0beta for the splora appliance (opt-in xbt mining).
# Source is the GitHub archive for CONVOYMining/datum_gateway commit
# 69c61a95cb941c35138c30b8d738e789ad8cdac1. Annotated tag v0.5.0beta
# points at that commit. CMake project() is 0.5.0. Protocol UA is
# v0.5.0-beta. This tree does not vendor C.
#
# sha256 is the packed GitHub commit tarball (sha256sum of the .tar.gz,
# sampled 2026-12-29). No credentials in this expression. Runtime pool
# address and RPC secrets stay out of the Nix store.
{
  lib,
  stdenv,
  fetchurl,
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

  src = fetchurl {
    url = "https://github.com/CONVOYMining/datum_gateway/archive/69c61a95cb941c35138c30b8d738e789ad8cdac1.tar.gz";
    sha256 = "c623e8b95276147d4550c5adc84df07fb46d7b3660c5ae02975d2dd986e90ca4";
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
