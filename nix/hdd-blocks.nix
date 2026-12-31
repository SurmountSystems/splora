# SPDX-License-Identifier: Unlicense
#
# HDD block-file path helpers for services.splora.hddBlocksDir.
# Bitcoin Core 32.2 and Elements 23.3.3 append <net>/blocks (blocks on
# mainnet-like chains) under -blocksdir. -datadir and -rpccookiefile stay
# under /var/lib. Unknown network names fail the attr lookup; this file
# does not invent aliases.
#
# tmpfilesRules never emits a line for the HDD root or for any nested
# path under it. systemd-tmpfiles must not mkdir /mnt/hdd/... on the
# root filesystem; that would hide an unmounted disk. Nested
# <net>/blocks dirs are created in daemon ExecStartPre after
# mountpoint -q succeeds.
{ lib }:
let
  inherit (lib)
    concatMap
    hasPrefix
    last
    removePrefix
    removeSuffix
    splitString
    unique
    ;

  normalizeRoot = root: if root == "/" then "/" else removeSuffix "/" root;

  joinPath =
    base: part:
    if base == "/" then
      "/${part}"
    else
      "${base}/${part}";

  # Relative suffix Core / Elements append under -blocksdir.
  nestedBlocksSubdirByNet = {
    mainnet = "blocks";
    testnet3 = "testnet3/blocks";
    testnet4 = "testnet4/blocks";
    mutinynet = "signet/blocks";
    liquid = "liquidv1/blocks";
    testnet5 = "testnet5/blocks";
    xbt = "blocks";
  };

  daemonSubdirByNet = {
    mainnet = "bitcoind/mainnet";
    testnet3 = "bitcoind/testnet3";
    testnet4 = "bitcoind/testnet4";
    mutinynet = "bitcoind/mutinynet";
    liquid = "elementsd/liquid";
    testnet5 = "bitcoind/testnet5";
    xbt = "bitcoind/xbt";
  };

  nestedBlocksSubdir = net: nestedBlocksSubdirByNet.${net};

  daemonOwner = net: if net == "liquid" then "elementsd" else "bitcoind";

  daemonBlocksdir = hddRoot: net: joinPath (normalizeRoot hddRoot) daemonSubdirByNet.${net};

  indexerBlocksDir = hddRoot: net: "${daemonBlocksdir hddRoot net}/${nestedBlocksSubdir net}";

  # Directories from just under hddRoot down to nested <net>/blocks.
  # The HDD root is a mount; it is never in this list.
  nestedDirTree =
    hddRoot: net:
    let
      root = normalizeRoot hddRoot;
      leaf = indexerBlocksDir hddRoot net;
      rel = if root == "/" then removePrefix "/" leaf else removePrefix "${root}/" leaf;
      parts = lib.filter (p: p != "") (splitString "/" rel);
    in
    lib.foldl'
      (
        xs: part:
        let
          prev = if xs == [ ] then root else last xs;
        in
        xs ++ [ (joinPath prev part) ]
      )
      [ ]
      parts;

  # Empty on purpose: do not tmpfiles d /mnt/hdd or /mnt/hdd/... .
  # ExecStartPre mkdir after mountpoint -q.
  tmpfilesRules = _hddRoot: _nets: [ ];

  normalizePath = p: if p == "/" then "/" else removeSuffix "/" p;

  isPathPrefix =
    prefix: path:
    let
      a = normalizePath prefix;
      b = normalizePath path;
    in
    a != ""
    && b != ""
    && (a == b || (a == "/" && hasPrefix "/" b) || hasPrefix (a + "/") b);

  # True when --blocks-dir is the same as, or a path prefix of, --db-dir /
  # assetDbPath, or the reverse. /mnt/hdd vs /mnt/hdd2 is not overlap.
  pathsOverlapDb =
    blocksDir: dbDir: isPathPrefix blocksDir dbDir || isPathPrefix dbDir blocksDir;
in
{
  defaultHddRoot = "/mnt/hdd";
  inherit
    nestedBlocksSubdir
    daemonOwner
    daemonBlocksdir
    indexerBlocksDir
    nestedDirTree
    tmpfilesRules
    pathsOverlapDb
    ;
}
