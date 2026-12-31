# NixOS module for the splora appliance. Import from a flake with:
#   nixosModules.splora = import ./nix/module.nix;
#
# Splora is the appliance: this module starts the indexer processes and,
# by default, local bitcoind / elementsd units built in this project.
# One indexer process per network. Do not pass npubs on ExecStart.
# Writes to the allowlist are:
#   splora-import approve --postgres-url <conninfo> <npub>
#   splora-import reject --postgres-url <conninfo> <npub>
#   splora-import remove --postgres-url <conninfo> <npub>
# File CSV paths remain migration inputs when metadataBackend is postgresql.
# Files-backend import still uses --queue / --allowlist.
# Queue HTTP is only the `splora-queue` unit. The binary takes --socket-file
# or --bind, not both. Prefer --socket-file /run/splora/queue.sock. TCP is
# --bind from queueListen when queueSocketFile is null. Queue listen is
# never on indexer ExecStart. Default postgresql passes --postgres-url.
# Pending queue file is CSV npub,email. Allowlist is approved npubs, one per
# line. splora-queue does not write the allowlist; splora-import does.
# Mutinynet uses --network signet --magic a5df2dcb.
# Default Bitcoin signet magic is 0x0A03CF40.
#
# Local daemons: four systemd bitcoind units from one bitcoindPackage
# (bitcoind-mainnet, bitcoind-testnet3, bitcoind-testnet4,
# bitcoind-mutinynet) plus elementsd-liquid. Wallet off. Cookie paths
# only. Never put rpc user/password pairs on argv. RPC on 127.0.0.1.
# P2P stays on (no -listen=0). Per-instance startLocalDaemon=false skips
# that chain's daemon unit and uses remote cookieFile + daemonRpcAddr +
# daemonDir=null. Default instances stay those five. testnet5 and xbt
# are opt-in (network enum plus testnet5InstanceDefaults /
# xbtInstanceDefaults). They are not in the default instances attrset.
#
# HDD blk*.dat: services.splora.hddBlocksDir is nullOr str, default
# /mnt/hdd (nix/hdd-blocks.nix defaultHddRoot). -datadir and
# -rpccookiefile stay under /var/lib/bitcoind/<net> and
# /var/lib/elementsd/liquid. --db-dir stays under /var/lib/splora.
# Non-null hddBlocksDir must be an absolute path, must not be a
# /nix/store path, and must not overlap dbDir / assetDbPath.
# -blocksdir is daemonBlocksdir (Core 32.2 / Elements 23.3.3 then
# append nested <net>/blocks). Indexer --blocks-dir is
# indexerBlocksDir. hddBlocksDir = null restores -blocksdir equal to
# -datadir under /var/lib. tmpfiles never mkdir /mnt/hdd or
# /mnt/hdd/... . ExecStartPre runs mountpoint -q, then mkdir nested
# <net>/blocks at 0750 owned by bitcoind:bitcoind / elementsd:elementsd.
# RestartPreventExitStatus includes 2. HDD --blocks-dir,
# RequiresMountsFor, and ReadOnlyPaths are gated on startLocalDaemon so
# remote-daemon indexers do not hit 226/NAMESPACE. Fail-closed if the
# path is not a mount (unless hddRequireMountpoint is false), or if old
# blk*.dat remain under /var/lib while the new blocks dir is empty.
#
# Opt-in testnet5: stock Core 32.2 has no -chain=testnet5. The single
# chain selector is [ "-chain=testnet5" ]. startLocalDaemon defaults
# false. A local testnet5 daemon requires an explicit bitcoindPackage
# override. Frozen ports in nix/instance-testnet5.nix. Opt-in xbt:
# Knots v29.5.1.knots20260508 (pkgs.bitcoind-knots). Frozen P2P 28333
# RPC 28332. Every local daemon gets -listenonion=0 and
# -bind=127.0.0.1:<p2p> without =onion. -listenonion=0 only skips Tor
# hidden-service creation; Core 32.2 and Knots 29 still bind
# 127.0.0.1:(p2p+1) when -bind is omitted. DATUM Gateway
# stays off unless datum.enable is true, an xbt instance is enabled,
# and mining.pool_address is a non-empty string. datum.enable = false
# keeps DATUM off even if pool_address is set. User and group datum.
# StateDirectory = "datum" (/var/lib/datum). No credentials in Nix.
#
# Indexer HTTP is the unix socket /run/splora/<name>.http.sock. No nginx.
# Electrum is unix socket only (never TCP). Public TLS, HTTP/2 (TCP 443),
# and HTTP/3 (QUIC UDP 443) terminate on splora-http.service. That unit
# is distinct from indexer instances. It passes --socket-dir /run/splora
# and proxies to <name>.http.sock files (the five default instances, plus
# testnet5.http.sock / xbt.http.sock when those instances are enabled).
# It never opens *.electrum.sock. --tls-cert and --tls-key are file
# paths. Never put private key or certificate PEM bytes in Nix or git.
{
  config,
  lib,
  pkgs,
  ...
}:

let
  inherit (lib)
    concatStringsSep
    dirOf
    escapeShellArgs
    filterAttrs
    hasPrefix
    literalExpression
    mapAttrs'
    mkDefault
    mkEnableOption
    mkIf
    mkMerge
    mkOption
    nameValuePair
    optional
    optionalAttrs
    optionals
    optionalString
    types
    ;

  cfg = config.services.splora;

  hddBlocks = import ./hdd-blocks.nix { inherit lib; };
  inherit (hddBlocks)
    defaultHddRoot
    nestedBlocksSubdir
    nestedDirTree
    daemonOwner
    daemonBlocksdir
    indexerBlocksDir
    tmpfilesRules
    pathsOverlapDb
    ;

  inherit (import ./instance-testnet5.nix) testnet5InstanceDefaults;
  inherit (import ./instance-xbt.nix) xbtInstanceDefaults datumServiceDefaults;

  cliNetwork = {
    mainnet = "mainnet";
    testnet3 = "testnet";
    testnet4 = "testnet4";
    # Mutinynet is signet with chain magic a5df2dcb.
    # Default Bitcoin signet magic is 0x0A03CF40 (hex 0a03cf40).
    mutinynet = "signet";
    liquid = "liquid";
    testnet5 = "testnet5";
    xbt = "xbt";
  };

  defaultHttpPort = {
    mainnet = 3000;
    testnet3 = 3001;
    testnet4 = 3004;
    mutinynet = 3003;
    liquid = 3000;
    testnet5 = testnet5InstanceDefaults.httpPort;
    xbt = xbtInstanceDefaults.httpPort;
  };

  defaultDaemonRpcPort = {
    mainnet = 8332;
    testnet3 = 18332;
    testnet4 = 48332;
    mutinynet = 38332;
    liquid = 7041;
    testnet5 = testnet5InstanceDefaults.rpcPort;
    xbt = xbtInstanceDefaults.rpcPort;
  };

  # Frozen P2P -port for opt-in nets only. Default five omit -port so
  # Core / Elements keep their usual listen ports. Pairwise assertions
  # still use implicitDaemonP2pPort for those omitted -port values.
  defaultDaemonP2pPort = {
    testnet5 = testnet5InstanceDefaults.p2pPort;
    xbt = xbtInstanceDefaults.p2pPort;
  };

  # Core / Elements default P2P listen ports when -port is omitted.
  implicitDaemonP2pPort = {
    mainnet = 8333;
    testnet3 = 18333;
    testnet4 = 48333;
    mutinynet = 38333;
    liquid = 7042;
    testnet5 = testnet5InstanceDefaults.p2pPort;
    xbt = xbtInstanceDefaults.p2pPort;
  };

  hddDaemonNets = [
    "mainnet"
    "testnet3"
    "testnet4"
    "mutinynet"
    "liquid"
    "testnet5"
    "xbt"
  ];

  # Mutinynet chain magic. Default signet is 0x0A03CF40.
  mutinynetMagic = "a5df2dcb";

  # Published Mutinynet faucet challenge (mutinynet.com / nobsbitcoin).
  # Indexer magic stays a5df2dcb. Do not wrap the challenge: stock Core
  # treats the hex as the script, so wrapping would change P2P magic away
  # from a5df2dcb. Mutinynet's 30-second interval is a miner/network
  # property. Stock Core 32.2 has no -signetblocktime (unregistered: the
  # unit would refuse start). A follower only needs the unwrapped
  # challenge, addnode, and dnsseed=0.
  mutinynetSignetChallenge = "512102f7561d208dd9ae99bf497273e16f389bdbd6c4742ddb8e6b216e64fa2928ad8f51ae";
  mutinynetAddnode = "45.79.52.207:38333";

  applianceDatadir = net: if net == "liquid" then "/var/lib/elementsd/liquid" else "/var/lib/bitcoind/${net}";

  applianceCookie = net: "${applianceDatadir net}/.cookie";

  daemonUnitName = net: if net == "liquid" then "elementsd-liquid" else "bitcoind-${net}";

  chainArgv = {
    mainnet = [ ];
    testnet3 = [ "-testnet" ];
    testnet4 = [ "-testnet4" ];
    mutinynet = [
      "-signet"
      "-signetchallenge=${mutinynetSignetChallenge}"
      "-addnode=${mutinynetAddnode}"
      "-dnsseed=0"
    ];
    liquid = [ "-chain=liquidv1" ];
    # Opt-in only. Stock Core 32.2 has neither flag and would refuse start.
    testnet5 = testnet5InstanceDefaults.chainArgv;
    xbt = xbtInstanceDefaults.chainArgv;
  };

  instancePackage = inst: if inst.network == "liquid" then cfg.liquidPackage else cfg.package;

  enabledInstances = filterAttrs (_: inst: inst.enable) cfg.instances;

  localDaemonWanted =
    net:
    lib.any (inst: inst.startLocalDaemon && inst.network == net) (lib.attrValues enabledInstances);

  instanceForNet =
    net:
    lib.findFirst (inst: inst.startLocalDaemon && inst.network == net) null (
      lib.attrValues enabledInstances
    );

  hddEnabled = cfg.hddBlocksDir != null;

  daemonBlocksdirFor =
    net: if hddEnabled then daemonBlocksdir cfg.hddBlocksDir net else applianceDatadir net;

  oldVarlibBlocksDir = net: "${applianceDatadir net}/${nestedBlocksSubdir net}";

  oldVarlibBlocksDirFlat = net: "${applianceDatadir net}/blocks";

  hddPathIsStore = p: p == "/nix/store" || hasPrefix "/nix/store/" p;

  hddPathIsAbsolute = p: hasPrefix "/" p && p != "";

  wantedHddNets = lib.filter (net: localDaemonWanted net) hddDaemonNets;

  p2pPortFor =
    net:
    let
      inst = instanceForNet net;
      fromInst = if inst == null then null else inst.p2pPort;
    in
    if fromInst != null then fromInst else (defaultDaemonP2pPort.${net} or null);

  rpcPortFor =
    net:
    let
      inst = instanceForNet net;
      fromInst = if inst == null then null else inst.rpcPort;
    in
    if fromInst != null then fromInst else defaultDaemonRpcPort.${net};

  effectiveP2pPort =
    net:
    let
      p = p2pPortFor net;
    in
    if p != null then p else implicitDaemonP2pPort.${net};

  chainArgvFor =
    net:
    let
      inst = instanceForNet net;
    in
    if inst != null && inst.chainArgv != null then inst.chainArgv else chainArgv.${net};

  daemonPkgFor =
    net:
    if net == "liquid" then
      cfg.elementsdPackage
    else
      let
        inst = instanceForNet net;
        override = if inst == null then null else inst.bitcoindPackage;
        knotsOrThrow =
          if pkgs ? bitcoind-knots then
            pkgs.bitcoind-knots
          else
            throw "opt-in xbt local daemon requires pkgs.bitcoind-knots (nix/bitcoind-knots.nix overlay). No silent Core 32.2.";
      in
      if override == "bitcoind-knots" then
        knotsOrThrow
      else if builtins.isString override then
        throw ''services.splora instance bitcoindPackage string override must be "bitcoind-knots", not ${override}. No silent Core 32.2.''
      else if override != null then
        override
      else if net == "xbt" then
        knotsOrThrow
      else if net == "testnet5" then
        throw "services.splora.instances.testnet5: local daemon requires an explicit bitcoindPackage override. Stock Core 32.2 has no -chain=testnet5. Never silent Core 32.2."
      else
        cfg.bitcoindPackage;

  nonemptyPoolAddress = v: v != null && v != "";

  # Top-level mining.pool_address and datum.mining.pool_address both
  # count. datum.enable = false keeps DATUM off even if an address is
  # set. enable true without a non-empty address fails closed.
  datumPoolAddress =
    let
      nested = cfg.datum.mining.pool_address or null;
      top = cfg.mining.pool_address or null;
    in
    if nonemptyPoolAddress nested then
      nested
    else if nonemptyPoolAddress top then
      top
    else
      nested;

  xbtInstanceEnabled = lib.any (inst: inst.network == "xbt") (lib.attrValues enabledInstances);

  xbtEnabledInstance =
    lib.findFirst (inst: inst.network == "xbt") null (lib.attrValues enabledInstances);

  datumWanted =
    cfg.datum.enable && nonemptyPoolAddress datumPoolAddress && xbtInstanceEnabled;

  datumPackage = pkgs.datum_gateway or pkgs.datum or null;

  datumCookieFile =
    if xbtEnabledInstance != null && xbtEnabledInstance.cookieFile != null then
      xbtEnabledInstance.cookieFile
    else
      applianceCookie "xbt";

  datumRpcUrl =
    let
      addr =
        if xbtEnabledInstance != null then
          xbtEnabledInstance.daemonRpcAddr
        else
          "127.0.0.1:${toString xbtInstanceDefaults.rpcPort}";
    in
    "http://${addr}";

  datumGatewayJsonFile = pkgs.writeText "datum_gateway_config.json" (
    builtins.toJSON {
      bitcoind = {
        rpccookiefile = datumCookieFile;
        rpcurl = datumRpcUrl;
        notify_fallback = true;
      };
      mining = {
        pool_address = if datumPoolAddress == null then "" else datumPoolAddress;
      };
      api = {
        modify_conf = false;
      };
      logger = {
        log_to_console = true;
        log_to_file = true;
        log_file = "/var/lib/datum/datum.log";
      };
    }
  );

  localDaemonNets = lib.filter (net: localDaemonWanted net) hddDaemonNets;

  portTriple =
    net:
    let
      p2p = effectiveP2pPort net;
    in
    {
      inherit net p2p;
      onion = p2p + 1;
      rpc = rpcPortFor net;
    };

  localPortTriples = map portTriple localDaemonNets;

  labeledDaemonPorts = lib.concatMap (
    t:
    [
      {
        inherit (t) net;
        kind = "p2p";
        port = t.p2p;
      }
      {
        inherit (t) net;
        kind = "p2p+1";
        port = t.onion;
      }
      {
        inherit (t) net;
        kind = "rpc";
        port = t.rpc;
      }
    ]
  ) localPortTriples;

  daemonPortCollisions = lib.filterAttrs (_p: xs: lib.length xs > 1) (
    lib.groupBy (x: toString x.port) labeledDaemonPorts
  );

  daemonPortCollisionMessage = lib.concatStringsSep "; " (
    lib.mapAttrsToList (
      port: xs: "port ${port}: ${lib.concatMapStringsSep ", " (x: "${x.net} ${x.kind}") xs}"
    ) daemonPortCollisions
  );

  hddBlocksPreStart =
    net:
    let
      root = cfg.hddBlocksDir;
      newDir = indexerBlocksDir root net;
      oldNested = oldVarlibBlocksDir net;
      oldFlat = oldVarlibBlocksDirFlat net;
      dirs = nestedDirTree root net;
      owner = daemonOwner net;
      mp = lib.getExe' pkgs.util-linux "mountpoint";
      mkdirLines = lib.concatMapStringsSep "\n" (
        d:
        ''
          mkdir -p ${lib.escapeShellArg d}
          chmod 0750 ${lib.escapeShellArg d}
          chown ${owner}:${owner} ${lib.escapeShellArg d}
        ''
      ) dirs;
    in
    pkgs.writeShellScript "splora-${net}-hdd-blocks-guard" ''
      set -eu
      root=${lib.escapeShellArg root}
      new=${lib.escapeShellArg newDir}
      old_nested=${lib.escapeShellArg oldNested}
      old_flat=${lib.escapeShellArg oldFlat}
      case "$root" in
        /nix/store|/nix/store/*)
          echo "services.splora.hddBlocksDir must not be a /nix/store path: $root" >&2
          exit 1
          ;;
      esac
      ${optionalString cfg.hddRequireMountpoint ''
        if ! ${mp} -q "$root"; then
          echo "services.splora.hddBlocksDir is set but is not a mountpoint: $root" >&2
          exit 2
        fi
      ''}
      ${mkdirLines}
      shopt -s nullglob
      new_blks=( "$new"/blk*.dat )
      old_blks=( )
      if [ -d "$old_nested" ]; then
        old_blks+=( "$old_nested"/blk*.dat )
      fi
      if [ "$old_flat" != "$old_nested" ] && [ -d "$old_flat" ]; then
        old_blks+=( "$old_flat"/blk*.dat )
      fi
      if [ "''${#old_blks[@]}" -gt 0 ] && [ "''${#new_blks[@]}" -eq 0 ]; then
        echo "refusing start: blk*.dat remain under /var/lib while $new is empty or unmounted" >&2
        exit 1
      fi
    '';

  instanceOptions =
    { name, config, ... }:
    {
      # No freeformType: unknown keys (typos such as startLocalDeamon)
      # fail eval. Extra keys from testnet5InstanceDefaults /
      # xbtInstanceDefaults are declared below.
      options = {
        enable = mkEnableOption "this splora indexer process" // {
          default = true;
        };

        network = mkOption {
          type = types.enum [
            "mainnet"
            "testnet3"
            "testnet4"
            "mutinynet"
            "liquid"
            "testnet5"
            "xbt"
          ];
          description = ''
            Chain this process indexes. Each network is its own process and
            RocksDB. CLI --network is mainnet, testnet, testnet4, signet
            (mutinynet), liquid, testnet5, or xbt. testnet5 and xbt are
            opt-in; they are not in the default instances attrset. Stock
            Core 32.2 has no -testnet5 / -chain=testnet5.
          '';
        };

        startLocalDaemon = mkOption {
          type = types.bool;
          default = config.network != "testnet5";
          defaultText = literalExpression ''true, except false when network is "testnet5"'';
          description = ''
            Start this module's bitcoind or elementsd unit for this chain.
            When false, skip that daemon unit. Use remote cookieFile plus
            daemonRpcAddr and set daemonDir = null. Cookie path only.
            Never put rpc user/password pairs on argv. testnet5 defaults
            false: stock Core 32.2 has no -chain=testnet5. A local
            testnet5 daemon requires startLocalDaemon = true and an
            explicit bitcoindPackage override. Never silent Core 32.2.
          '';
        };

        daemonDir = mkOption {
          type = types.nullOr types.str;
          description = ''
            Bitcoind or elementsd data-directory root passed as --daemon-dir.
            Appliance defaults are /var/lib/bitcoind/<net> and
            /var/lib/elementsd/liquid. Local daemons keep -datadir and
            -rpccookiefile there. When hddBlocksDir is set, -blocksdir is
            daemonBlocksdir on the HDD (Core 32.2 / Elements 23.3.3 append
            nested <net>/blocks) and the indexer gets --blocks-dir from
            indexerBlocksDir. hddBlocksDir = null restores -blocksdir equal
            to this datadir. jsonrpcImport defaults true. Null daemonDir is
            remote JSON-RPC: omit --daemon-dir and omit that path from
            ReadOnlyPaths. Remote mode requires cookieFile and daemonRpcAddr.
            Never put cookie bytes in this option.
          '';
        };

        p2pPort = mkOption {
          type = types.nullOr types.port;
          default = defaultDaemonP2pPort.${config.network} or null;
          defaultText = literalExpression "null, except frozen opt-in testnet5 18353 and xbt 28333";
          description = ''
            Daemon -port. Null omits -port so Core / Elements keep their
            usual listen ports. Frozen opt-in values: testnet5 18353, xbt
            28333 (from testnet5InstanceDefaults / xbtInstanceDefaults).
          '';
        };

        rpcPort = mkOption {
          type = types.port;
          default = defaultDaemonRpcPort.${config.network};
          defaultText = literalExpression "default RPC port for this network";
          description = ''
            Core / Knots -rpcport and indexer --daemon-rpc-addr port.
            Frozen: mainnet 8332, testnet3 18332, testnet4 48332,
            mutinynet 38332, liquid 7041, testnet5 18352, xbt 28332.
          '';
        };

        electrumPort = mkOption {
          type = types.nullOr types.port;
          default =
            {
              testnet5 = 40005;
              xbt = 50006;
            }.${config.network} or null;
          defaultText = literalExpression "null, except frozen clap defaults testnet5 40005 and xbt 50006";
          description = ''
            Electrum TCP --electrum-rpc-addr when not using a unix socket.
            Frozen clap defaults: testnet5 40005, xbt 50006. Production
            still prefers the unix socket.
          '';
        };

        monitoringPort = mkOption {
          type = types.nullOr types.port;
          default =
            {
              testnet5 = 55224;
              xbt = 6224;
            }.${config.network} or null;
          defaultText = literalExpression "null, except frozen clap defaults testnet5 55224 and xbt 6224";
          description = ''
            Indexer --monitoring-addr port. Frozen clap defaults:
            testnet5 55224, xbt 6224.
          '';
        };

        datadirSubdir = mkOption {
          type = types.nullOr types.str;
          default =
            if config.network == "testnet5" || config.network == "xbt" then config.network else null;
          defaultText = literalExpression ''null, except "testnet5" / "xbt" for those networks'';
          description = ''
            Core / Knots / indexer datadir subdirectory under
            /var/lib/bitcoind or /var/lib/elementsd. Frozen: testnet5
            "testnet5", xbt "xbt".
          '';
        };

        chainArgv = mkOption {
          type = types.nullOr (types.listOf types.str);
          default = null;
          description = ''
            Override daemon chain flags. Null uses the module map.
            testnet5InstanceDefaults is [ "-chain=testnet5" ] only. Never
            both -testnet5 and -chain=testnet5. Never -testnet5 alone.
            Stock Core 32.2 has neither flag.
          '';
        };

        bitcoindPackage = mkOption {
          type = types.nullOr (types.either types.str types.package);
          default = null;
          description = ''
            Override bitcoind for this instance. Null uses
            services.splora.bitcoindPackage except xbt (Knots) and a
            local testnet5 daemon (must set this; never silent Core
            32.2). String "bitcoind-knots" selects pkgs.bitcoind-knots.
            Liquid still uses elementsdPackage.
          '';
        };

        daemonRpcAddr = mkOption {
          type = types.str;
          description = "JSON-RPC address of bitcoind or elementsd.";
        };

        cookieFile = mkOption {
          type = types.nullOr types.str;
          default = null;
          example = "/var/lib/bitcoind/mainnet/.cookie";
          description = ''
            Path to the bitcoind or elementsd cookie file, passed as
            --cookie-file. Never put cookie contents in Nix. Appliance
            default is the stable -rpccookiefile path under the named
            datadir. Required when daemonDir is null (remote JSON-RPC).
          '';
        };

        jsonrpcImport = mkOption {
          type = types.bool;
          default = true;
          description = ''
            Pass --jsonrpc-import so the indexer uses bitcoind JSON-RPC
            instead of local blk*.dat files. Default true on the appliance.
            Set true for a remote node.
          '';
        };

        publicHealth = mkOption {
          type = types.bool;
          default = false;
          description = ''
            Pass --public-health. Tip health is open; an empty allowlist
            still 401s address, tx, and mempool REST.
          '';
        };

        memoryMax = mkOption {
          type = types.nullOr types.str;
          default = null;
          example = "8G";
          description = ''
            Optional systemd MemoryMax for this indexer unit. Null leaves
            MemoryMax unset. Public sample leaves this unset.
          '';
        };

        dbDir = mkOption {
          type = types.str;
          default = "/var/lib/splora/${name}/db";
          description = "RocksDB directory passed as --db-dir.";
        };

        httpAddr = mkOption {
          type = types.nullOr types.str;
          default = null;
          example = "0.0.0.0";
          description = ''
            Optional HTTP TCP bind host. Used only when httpSocketFile is
            null. Production prefers the unix socket. Set this (for example
            0.0.0.0) and httpSocketFile = null to listen on a host port.
          '';
        };

        httpPort = mkOption {
          type = types.port;
          description = "HTTP TCP port. Unused when httpSocketFile is set.";
        };

        httpSocketFile = mkOption {
          type = types.nullOr types.str;
          default = "/run/splora/${name}.http.sock";
          example = "/run/splora/${name}.http.sock";
          description = ''
            HTTP Unix socket (--http-socket-file) for REST, POST /electrum,
            and /api/v1/ws. Default is under RuntimeDirectory splora. Set
            null and set httpAddr to bind TCP instead. When this is set,
            --http-addr is not passed.
          '';
        };

        electrumSocketFile = mkOption {
          type = types.str;
          default = "/run/splora/${name}.electrum.sock";
          description = ''
            Electrum JSON-RPC Unix socket (--rpc-socket-file). Raw TCP
            Electrum is not opened. POST /electrum remains on the HTTP
            socket.
          '';
        };

        assetDbPath = mkOption {
          type = types.nullOr types.str;
          description = "Liquid/Elements asset DB (--asset-db-path). Liquid only.";
        };

        dbBlockCacheMb = mkOption {
          type = types.ints.positive;
          default = cfg.dbBlockCacheMb;
          defaultText = literalExpression "config.services.splora.dbBlockCacheMb";
          description = "RocksDB block cache size in MiB (--db-block-cache-mb).";
        };

        dbParallelism = mkOption {
          type = types.ints.positive;
          default = cfg.dbParallelism;
          defaultText = literalExpression "config.services.splora.dbParallelism";
          description = "RocksDB background threads (--db-parallelism).";
        };

        extraArgs = mkOption {
          type = types.listOf types.str;
          default = [ ];
          description = "Extra argv appended to the indexer.";
        };
      };

      config = {
        daemonDir = mkDefault (
          if config.datadirSubdir != null then
            (
              if config.network == "liquid" then
                "/var/lib/elementsd/${config.datadirSubdir}"
              else
                "/var/lib/bitcoind/${config.datadirSubdir}"
            )
          else
            applianceDatadir config.network
        );
        cookieFile = mkDefault (
          if config.daemonDir != null then "${config.daemonDir}/.cookie" else applianceCookie config.network
        );
        httpPort = mkDefault defaultHttpPort.${config.network};
        daemonRpcAddr = mkDefault "127.0.0.1:${toString config.rpcPort}";
        assetDbPath = mkDefault (
          if config.network == "liquid" then "/var/lib/splora/${name}/asset-db" else null
        );
      };
    };

  indexerArgs =
    _name: inst:
    [
      "-vvv"
      "--timestamp"
      "--network"
      cliNetwork.${inst.network}
      "--daemon-rpc-addr"
      inst.daemonRpcAddr
      "--db-dir"
      inst.dbDir
      "--db-block-cache-mb"
      (toString inst.dbBlockCacheMb)
      "--db-parallelism"
      (toString inst.dbParallelism)
      "--rpc-socket-file"
      inst.electrumSocketFile
    ]
    ++ optionals (cfg.metadataBackend == "postgresql") [
      "--postgres-url"
      cfg.postgresUrl
      "--migrate-allow-npubs"
      cfg.allowNpubsFile
      "--migrate-queue-file"
      cfg.queueFile
    ]
    ++ optionals (cfg.metadataBackend != "postgresql") [
      "--allow-npubs-file"
      cfg.allowNpubsFile
    ]
    ++ optionals (inst.daemonDir != null) [
      "--daemon-dir"
      inst.daemonDir
    ]
    ++ optionals (hddEnabled && inst.startLocalDaemon) [
      "--blocks-dir"
      (indexerBlocksDir cfg.hddBlocksDir inst.network)
    ]
    ++ optionals (inst.httpSocketFile != null) [
      "--http-socket-file"
      inst.httpSocketFile
    ]
    ++ optionals (inst.httpSocketFile == null && inst.httpAddr != null) [
      "--http-addr"
      "${inst.httpAddr}:${toString inst.httpPort}"
    ]
    ++ optionals (inst.cookieFile != null) [
      "--cookie-file"
      inst.cookieFile
    ]
    ++ optional inst.jsonrpcImport "--jsonrpc-import"
    ++ optional inst.publicHealth "--public-health"
    ++ optional (inst.network == "mutinynet") "--magic"
    ++ optional (inst.network == "mutinynet") mutinynetMagic
    ++ optional (inst.network == "liquid" && inst.assetDbPath != null) "--asset-db-path"
    ++ optional (inst.network == "liquid" && inst.assetDbPath != null) inst.assetDbPath
    ++ inst.extraArgs;

  indexerService = name: inst: {
    description = "splora indexer (${name}, ${inst.network})";
    wantedBy = [ "multi-user.target" ];
    after = [ "network.target" ] ++ optional inst.startLocalDaemon "${daemonUnitName inst.network}.service";
    wants = optional inst.startLocalDaemon "${daemonUnitName inst.network}.service";
    # Merge: remote JSON-RPC keeps ConditionPathExists; HDD adds
    # RequiresMountsFor. Different keys, so // keeps both when both apply.
    unitConfig =
      optionalAttrs (inst.cookieFile != null && inst.daemonDir == null) {
        ConditionPathExists = inst.cookieFile;
      }
      // optionalAttrs (hddEnabled && inst.startLocalDaemon) {
        RequiresMountsFor = cfg.hddBlocksDir;
      };
    serviceConfig = {
      Type = "simple";
      User = cfg.user;
      Group = cfg.group;
      ExecStart = "${lib.getExe' (instancePackage inst) "splora"} ${escapeShellArgs (indexerArgs name inst)}";
      Environment = "RUST_BACKTRACE=1";
      Restart = "on-failure";
      RestartSec = 10;
      StateDirectory = "splora/${name}";
      # Shared /run/splora so HTTP, Electrum, and queue sockets sit next
      # to each other. Preserve so one indexer stop does not delete the
      # directory out from under the others.
      RuntimeDirectory = "splora";
      RuntimeDirectoryMode = "0750";
      RuntimeDirectoryPreserve = true;
      UMask = "0007";
      # Prefix BindReadOnlyPaths with '-' so a missing cookie file does
      # not fail the unit at namespace setup (systemd 226/NAMESPACE).
      # Remote JSON-RPC also skips start until the cookie exists so
      # nixos-rebuild switch is not failed by a crash loop.
      BindReadOnlyPaths = optional (inst.cookieFile != null) "-${inst.cookieFile}";
      # Do not pass --lightmode. Light mode stays off.
      NoNewPrivileges = true;
      PrivateTmp = true;
      ProtectSystem = "strict";
      ProtectHome = true;
      ReadWritePaths = [
        inst.dbDir
      ]
      ++ optional (inst.network == "liquid" && inst.assetDbPath != null) inst.assetDbPath;
      ReadOnlyPaths =
        [ (dirOf cfg.allowNpubsFile) ]
        ++ optional (inst.daemonDir != null) inst.daemonDir
        ++ optional (hddEnabled && inst.startLocalDaemon) (
          indexerBlocksDir cfg.hddBlocksDir inst.network
        )
        ++ optionals (cfg.metadataBackend == "postgresql") [ "/run/postgresql" ];
      MemoryDenyWriteExecute = true;
    }
    // optionalAttrs (inst.memoryMax != null) {
      MemoryMax = inst.memoryMax;
    };
  };

  daemonArgv =
    net:
    let
      p2p = p2pPortFor net;
      bindP2p = effectiveP2pPort net;
    in
    [
      "-datadir=${applianceDatadir net}"
      "-blocksdir=${daemonBlocksdirFor net}"
      "-rpccookiefile=${applianceCookie net}"
      "-disablewallet"
      "-txindex=1"
      "-server=1"
      "-rpcallowip=127.0.0.1"
      "-rpcbind=127.0.0.1"
      "-rpcport=${toString (rpcPortFor net)}"
      "-printtoconsole"
      "-listenonion=0"
      # Core/Knots bind 127.0.0.1:(p2p+1) as the default onion incoming
      # socket when -bind is omitted, even with -listenonion=0. An
      # explicit -bind without =onion skips that extra LISTEN.
      "-bind=127.0.0.1:${toString bindP2p}"
    ]
    ++ optional (p2p != null) "-port=${toString p2p}"
    ++ optional (net != "liquid") "-rpccookieperms=group"
    ++ optional (net == "liquid") "-startupnotify=chmod 0640 ${applianceCookie net}"
    ++ chainArgvFor net;

  daemonService =
    net: pkg: userName:
    {
      description = "splora appliance ${if net == "liquid" then "elementsd" else "bitcoind"} (${net})";
      wantedBy = [ "multi-user.target" ];
      after = [ "network.target" ];
      unitConfig = optionalAttrs hddEnabled {
        RequiresMountsFor = cfg.hddBlocksDir;
      };
      serviceConfig = {
        Type = "simple";
        User = userName;
        Group = userName;
        ExecStart = "${lib.getExe pkg} ${escapeShellArgs (daemonArgv net)}";
        Restart = "on-failure";
        RestartSec = 10;
        StateDirectory = if net == "liquid" then "elementsd/liquid" else "bitcoind/${net}";
        StateDirectoryMode = "0750";
        UMask = "0027";
        NoNewPrivileges = true;
        PrivateTmp = true;
        ProtectSystem = "strict";
        ProtectHome = true;
        MemoryDenyWriteExecute = true;
      }
      // optionalAttrs hddEnabled {
        ExecStartPre = "+${hddBlocksPreStart net}";
        ReadWritePaths = [ (daemonBlocksdir cfg.hddBlocksDir net) ];
        RestartPreventExitStatus = [ 2 ];
      };
    };

  queueHasSocket = cfg.queueSocketFile != null;
  queueHasListen = cfg.queueListen != null;

  # Exclusive: --socket-file XOR --bind. clap refuses both. TCP needs
  # queueSocketFile = null so this unit does not pass both flags.
  queueListenArgs =
    optionals queueHasSocket [
      "--socket-file"
      cfg.queueSocketFile
    ]
    ++ optionals queueHasListen [
      "--bind"
      cfg.queueListen
    ];

  popularInstance =
    if cfg.popularScripts.enable then cfg.instances.${cfg.popularScripts.instance} or null else null;

  daemonUnits =
    optionalAttrs (localDaemonWanted "mainnet") {
      bitcoind-mainnet = daemonService "mainnet" (daemonPkgFor "mainnet") "bitcoind";
    }
    // optionalAttrs (localDaemonWanted "testnet3") {
      bitcoind-testnet3 = daemonService "testnet3" (daemonPkgFor "testnet3") "bitcoind";
    }
    // optionalAttrs (localDaemonWanted "testnet4") {
      bitcoind-testnet4 = daemonService "testnet4" (daemonPkgFor "testnet4") "bitcoind";
    }
    // optionalAttrs (localDaemonWanted "mutinynet") {
      bitcoind-mutinynet = daemonService "mutinynet" (daemonPkgFor "mutinynet") "bitcoind";
    }
    // optionalAttrs (localDaemonWanted "testnet5") {
      bitcoind-testnet5 = daemonService "testnet5" (daemonPkgFor "testnet5") "bitcoind";
    }
    // optionalAttrs (localDaemonWanted "xbt") {
      bitcoind-xbt = daemonService "xbt" (daemonPkgFor "xbt") "bitcoind";
    }
    // optionalAttrs (localDaemonWanted "liquid") {
      elementsd-liquid = daemonService "liquid" cfg.elementsdPackage "elementsd";
    };

in
{
  options.services.splora = {
    enable = mkEnableOption "splora indexer, import queue HTTP, TLS HTTP front, local bitcoind/elementsd, and shared allowlist";

    package = mkOption {
      type = types.package;
      default = pkgs.splora;
      defaultText = literalExpression "pkgs.splora";
      description = "splora package for Bitcoin-family instances and the queue service.";
    };

    httpPackage = mkOption {
      type = types.package;
      default = pkgs.splora-http;
      defaultText = literalExpression "pkgs.splora-http";
      description = "splora-http path-routing TLS front (packages.splora-http). Not the indexer package; that crane drv does not install this bin.";
    };

    liquidPackage = mkOption {
      type = types.package;
      default = pkgs.splora-liquid;
      defaultText = literalExpression "pkgs.splora-liquid";
      description = "splora package built with the liquid feature (assetDbPath).";
    };

    bitcoindPackage = mkOption {
      type = types.package;
      default = pkgs.bitcoind;
      defaultText = literalExpression "pkgs.bitcoind";
      description = ''
        One bitcoind derivation for mainnet, testnet3, testnet4, and
        mutinynet units (and opt-in testnet5 unless the instance
        overrides). Prefer this flake overlay so pkgs.bitcoind is
        Bitcoin Core 32.2 from nix/bitcoind.nix. Opt-in xbt uses
        pkgs.bitcoind-knots (Knots v29.5.1.knots20260508) unless the
        instance sets bitcoindPackage.
      '';
    };

    elementsdPackage = mkOption {
      type = types.package;
      default = pkgs.elementsd;
      defaultText = literalExpression "pkgs.elementsd";
      description = "elementsd derivation for the liquid unit. Prefer this flake overlay.";
    };

    hddBlocksDir = mkOption {
      type = types.nullOr types.str;
      default = defaultHddRoot;
      defaultText = literalExpression "\"/mnt/hdd\"";
      example = "/mnt/hdd";
      description = ''
        Absolute filesystem path to the HDD mount that holds blk*.dat
        via -blocksdir. Default /mnt/hdd. null restores the /var/lib
        layout (-blocksdir equals -datadir). Must not overlap dbDir or
        assetDbPath. Never a /nix/store path. Never types.path (that
        copies the directory into the Nix store). -datadir and
        -rpccookiefile stay under /var/lib/bitcoind/<net> and
        /var/lib/elementsd/liquid. --db-dir stays under /var/lib/splora.
      '';
    };

    hddRequireMountpoint = mkOption {
      type = types.bool;
      default = true;
      description = ''
        When true, local daemon and indexer ExecStartPre fail closed
        (exit 2) unless hddBlocksDir is a mountpoint. Set false for
        non-mount test roots so eval tests can use a tmp directory.
      '';
    };

    testnet5InstanceDefaults = mkOption {
      type = types.attrs;
      readOnly = true;
      default = testnet5InstanceDefaults;
      description = ''
        Opt-in BIP 95 testnet5 instance attrset from
        nix/instance-testnet5.nix. enable is false. Not in the default
        instances attrset. Merge into instances.testnet5 and set enable
        = true to start it. Stock Core 32.2 has no -testnet5 /
        -chain=testnet5.
      '';
    };

    xbtInstanceDefaults = mkOption {
      type = types.attrs;
      readOnly = true;
      default = xbtInstanceDefaults;
      description = ''
        Opt-in xbt instance attrset from nix/instance-xbt.nix. enable is
        false. Not in the default instances attrset. Merge into
        instances.xbt and set enable = true to start it. Local daemon is
        Knots v29.5.1.knots20260508.
      '';
    };

    datumServiceDefaults = mkOption {
      type = types.attrs;
      readOnly = true;
      default = datumServiceDefaults;
      description = ''
        DATUM Gateway defaults from nix/instance-xbt.nix. The unit stays
        off unless datum.enable is true, an xbt instance is enabled, and
        mining.pool_address is a non-empty string. enable = false keeps
        DATUM off even if pool_address is set. No credentials in this
        attrset.
      '';
    };

    mining = {
      pool_address = mkOption {
        type = types.nullOr types.str;
        default = datumServiceDefaults.mining.pool_address;
        description = ''
          DATUM mining.pool_address. Null or empty keeps the DATUM unit
          off. Not a credential. datum.enable = false keeps the unit off
          even when this address is set. Enabling DATUM also requires an
          enabled xbt instance. RPC and API secrets stay in a runtime
          config file, never in this option.
        '';
      };
    };

    datum = {
      enable = mkOption {
        type = types.bool;
        default = datumServiceDefaults.enable;
        description = ''
          DATUM Gateway. The unit stays off unless enable is true, an
          xbt instance is enabled, and mining.pool_address is a
          non-empty string. enable = false keeps the unit off even when
          pool_address is set. No credentials in Nix.
        '';
      };

      mining = {
        pool_address = mkOption {
          type = types.nullOr types.str;
          default = cfg.mining.pool_address;
          defaultText = literalExpression "config.services.splora.mining.pool_address";
          description = ''
            DATUM mining.pool_address. Defaults to
            services.splora.mining.pool_address. Null or empty keeps the
            unit off. Not a credential. datum.enable = false keeps the
            unit off even when this address is set. RPC and API secrets
            stay in a runtime config file, never in this option.
          '';
        };
      };

      configFile = mkOption {
        type = types.nullOr types.str;
        default = "/var/lib/datum/datum_gateway_config.json";
        description = ''
          Runtime JSON config path passed as -c. Lives under
          /var/lib/datum. Never /var/lib/splora. Generated JSON includes
          mining.pool_address. Never put RPC or API passwords in Nix.
          Never types.path.
        '';
      };
    };

    user = mkOption {
      type = types.str;
      default = "splora";
      description = "System user for indexer, queue, and splora-http units.";
    };

    group = mkOption {
      type = types.str;
      default = "splora";
      description = "System group for indexer, queue, and splora-http units.";
    };

    metadataBackend = mkOption {
      type = types.enum [
        "postgresql"
        "files"
      ];
      default = "postgresql";
      description = ''
        Living allowlist and import queue. postgresql uses tables
        splora.allowed_npubs and splora.import_queue. File CSV paths are
        migration inputs only: indexer ExecStart does not get living
        --allow-npubs-file, and splora-queue does not get living
        --queue-file. Default postgresql passes --postgres-url (peer
        auth, no password). Queue HTTP never writes the allowlist.
        Approve is the only path from a queue row onto the allowlist.
      '';
    };

    postgresUrl = mkOption {
      type = types.str;
      default = "host=/run/postgresql user=splora_meta dbname=surmount";
      description = ''
        libpq conninfo for living metadata (schema splora in database
        surmount). Unix-socket peer auth as role splora_meta. Must not
        contain password=.
      '';
    };

    allowNpubsFile = mkOption {
      type = types.str;
      default = "/var/lib/splora/allow-npubs";
      description = ''
        CSV migration input (one npub per line) when metadataBackend is
        postgresql. Not the living store. When metadataBackend is files,
        the indexer opens it read-only. An empty allowlist means nobody
        is authorized. This is not the pending queue file.
      '';
    };

    queueFile = mkOption {
      type = types.str;
      default = "/var/lib/splora/queue/import-queue";
      description = ''
        CSV migration input (npub,email) when metadataBackend is
        postgresql. Not the living store. Must live in its own directory
        so a files-backend queue unit cannot write allowNpubsFile.
        Queue HTTP does not write the allowlist.
      '';
    };

    queueSocketFile = mkOption {
      type = types.nullOr types.str;
      default = "/run/splora/queue.sock";
      description = ''
        Unix socket for unauthenticated queue HTTP (--socket-file).
        Preferred production bind. TCP needs this set to null and
        queueListen set. Do not set both. The Surmount Axum edge should
        point at this path. No nginx.
      '';
    };

    queueListen = mkOption {
      type = types.nullOr types.str;
      default = null;
      example = "127.0.0.1:18493";
      description = ''
        Optional TCP bind for splora-queue (--bind) when the operator wants
        a host port. Requires queueSocketFile = null. Do not set both.
        Null means no TCP. This is not required to be localhost. The queue
        is unauthenticated; prefer the unix socket plus the Surmount edge.
        Never passed on indexer ExecStart.
      '';
    };

    queueEnable = mkOption {
      type = types.bool;
      default = true;
      description = "Start the import-queue HTTP service (splora-queue).";
    };

    http = {
      enable = mkEnableOption "splora-http TLS front (TCP 443 and QUIC UDP 443)" // {
        # Default false so existing NixOS evals that do not set TLS file
        # paths still succeed. Set true and set tlsCertFile plus tlsKeyFile
        # on the appliance.
        default = false;
      };

      listen = mkOption {
        type = types.str;
        default = "0.0.0.0:443";
        description = ''
          TCP listen address for TLS HTTP/1.1 and HTTP/2 (--listen).
          Required by splora-http. Default is all interfaces port 443.
        '';
      };

      quic = mkOption {
        type = types.str;
        default = "0.0.0.0:443";
        description = ''
          UDP listen address for HTTP/3 QUIC (--quic). QUIC is UDP, not a
          Unix domain socket. Default matches --listen (0.0.0.0:443).
        '';
      };

      tlsCertFile = mkOption {
        type = types.nullOr types.str;
        default = null;
        example = "/var/lib/splora/tls/fullchain.pem";
        description = ''
          Path to the PEM certificate chain file, passed as --tls-cert.
          File path only. Never put certificate bytes in this option.
          Never use types.path (that copies the file into the Nix store).
          Required when http.enable is true.
        '';
      };

      tlsKeyFile = mkOption {
        type = types.nullOr types.str;
        default = null;
        example = "/var/lib/splora/tls/privkey.pem";
        description = ''
          Path to the PEM private key file, passed as --tls-key. File
          path only. Never put private key bytes in this option, in git,
          or in the Nix store. Never use types.path. Required when
          http.enable is true.
        '';
      };

      socketDir = mkOption {
        type = types.str;
        default = "/run/splora";
        description = ''
          Directory of indexer HTTP unix sockets (--socket-dir). Default
          /run/splora, created as RuntimeDirectory on indexer units and
          on this front. Backends are <instance>.http.sock (the five
          default instances: mainnet, testnet3, testnet4, mutinynet,
          liquid, plus testnet5.http.sock / xbt.http.sock when those
          instances are enabled). Never point this at *.electrum.sock.
        '';
      };
    };

    dbBlockCacheMb = mkOption {
      type = types.ints.positive;
      default = 24;
      description = ''
        Default RocksDB block cache in MiB for new instances. Matches the
        CLI default of 24. REST does not require 4096. Set more if the
        operator wants a larger cache. LSM indexes live on NVMe. The block
        cache is RAM.
      '';
    };

    dbParallelism = mkOption {
      type = types.ints.positive;
      default = 32;
      description = "Default RocksDB parallelism for new instances.";
    };

    popularScripts = {
      enable = mkEnableOption "periodic popular-scripts scan of an instance history DB";

      instance = mkOption {
        type = types.str;
        default = "mainnet";
        description = "instances.<name> whose --db-dir the timer reads.";
      };

      outputFile = mkOption {
        type = types.str;
        default = "/var/lib/splora/popular-scripts/popular-scripts.txt";
        description = ''
          Where the oneshot writes popular-scripts stdout. Must live in its
          own directory so ReadWritePaths is not the allowlist parent.
        '';
      };

      onCalendar = mkOption {
        type = types.str;
        default = "weekly";
        description = "systemd OnCalendar for the popular-scripts timer.";
      };
    };

    instances = mkOption {
      type = types.attrsOf (types.submodule instanceOptions);
      default = {
        mainnet.network = "mainnet";
        testnet3.network = "testnet3";
        testnet4.network = "testnet4";
        mutinynet.network = "mutinynet";
        liquid.network = "liquid";
      };
      example = literalExpression ''
        {
          mainnet.network = "mainnet";
          testnet3.network = "testnet3";
          testnet4.network = "testnet4";
          mutinynet.network = "mutinynet";
          liquid.network = "liquid";
        }
      '';
      description = ''
        One indexer process per network name. Default is five instances
        on: mainnet, testnet3, testnet4, mutinynet, liquid. testnet5 and
        xbt are opt-in via testnet5InstanceDefaults / xbtInstanceDefaults
        and are not enabled here.
      '';
    };
  };

  config = mkIf cfg.enable (mkMerge [
    {
      assertions = [
        {
          assertion = !(cfg.queueEnable && !queueHasSocket && !queueHasListen);
          message = "services.splora.queueEnable requires queueSocketFile (preferred /run/splora/queue.sock) or queueListen for TCP --bind.";
        }
        {
          assertion = !(cfg.queueEnable && queueHasSocket && queueHasListen);
          message = "services.splora.queueEnable: set queueSocketFile or queueListen, not both. TCP needs queueSocketFile = null.";
        }
        {
          assertion = dirOf cfg.queueFile != dirOf cfg.allowNpubsFile;
          message = "services.splora.queueFile must live in a different directory than the allowlist so the unauthenticated queue unit cannot write allowNpubsFile.";
        }
        {
          assertion = !cfg.popularScripts.enable || popularInstance != null;
          message = "services.splora.popularScripts.instance must name an enabled services.splora.instances key.";
        }
        {
          assertion =
            !cfg.popularScripts.enable
            || dirOf cfg.popularScripts.outputFile != dirOf cfg.allowNpubsFile;
          message = "services.splora.popularScripts.outputFile must live in a different directory than the allowlist so the oneshot cannot write allowNpubsFile.";
        }
        {
          assertion = !(cfg.http.enable && (cfg.http.tlsCertFile == null || cfg.http.tlsKeyFile == null));
          message = "services.splora.http.enable requires http.tlsCertFile and http.tlsKeyFile as filesystem paths to PEM files. Never put PEM bytes in Nix.";
        }
        {
          assertion = !(lib.hasInfix "password=" (lib.toLower cfg.postgresUrl));
          message = "services.splora.postgresUrl must not contain password=.";
        }
        {
          assertion = !hddEnabled || hddPathIsAbsolute cfg.hddBlocksDir;
          message = "services.splora.hddBlocksDir must be null or an absolute filesystem path.";
        }
        {
          assertion = !hddEnabled || !(hddPathIsStore cfg.hddBlocksDir);
          message = "services.splora.hddBlocksDir must not be a /nix/store path. Use a mount such as /mnt/hdd.";
        }
        {
          assertion = !cfg.datum.enable || xbtInstanceEnabled;
          message = "services.splora.datum.enable requires an enabled xbt instance.";
        }
        {
          assertion = !cfg.datum.enable || nonemptyPoolAddress datumPoolAddress;
          message = "services.splora.datum.enable requires mining.pool_address to be a non-empty string. No credentials in Nix.";
        }
        {
          assertion = !datumWanted || datumPackage != null;
          message = "DATUM Gateway needs pkgs.datum_gateway or pkgs.datum (nix/datum.nix overlay).";
        }
        {
          assertion = !datumWanted || (cfg.datum.configFile != null && hddPathIsAbsolute cfg.datum.configFile && !(hddPathIsStore cfg.datum.configFile));
          message = "services.splora.datum.configFile must be an absolute runtime path, not a /nix/store path. Never put RPC or API passwords in Nix.";
        }
        {
          assertion =
            cfg.datum.configFile == null
            || !(hasPrefix "/var/lib/splora" cfg.datum.configFile);
          message = "DATUM configFile must not live under /var/lib/splora. Use /var/lib/datum.";
        }
        {
          assertion = daemonPortCollisions == { };
          message = "enabled local daemons have overlapping P2P, P2P+1, or RPC ports: ${daemonPortCollisionMessage}";
        }
        {
          assertion =
            !hddEnabled
            || !(lib.any (r: lib.hasPrefix "d ${cfg.hddBlocksDir} " r) (
              tmpfilesRules cfg.hddBlocksDir wantedHddNets
            ));
          message = "HDD tmpfiles must not modify the mount root itself (${cfg.hddBlocksDir or ""}).";
        }
      ]
      ++ lib.mapAttrsToList (name: inst: {
        assertion = inst.httpSocketFile != null || inst.httpAddr != null;
        message = "services.splora.instances.${name} needs httpSocketFile (preferred /run/splora/${name}.http.sock) or httpAddr for TCP.";
      }) enabledInstances
      ++ lib.mapAttrsToList (name: inst: {
        assertion = inst.daemonDir != null || (inst.cookieFile != null && inst.daemonRpcAddr != "");
        message = "services.splora.instances.${name}: remote mode (daemonDir = null) requires cookieFile and daemonRpcAddr.";
      }) enabledInstances
      ++ lib.mapAttrsToList (
        name: inst:
        let
          argv = if inst.chainArgv != null then inst.chainArgv else chainArgv.${inst.network};
        in
        {
          assertion = inst.network != "testnet5" || !(lib.elem "-testnet5" argv);
          message = "services.splora.instances.${name}: never -testnet5. Use a single selector -chain=testnet5.";
        }
      ) enabledInstances
      ++ lib.mapAttrsToList (
        name: inst:
        let
          argv = if inst.chainArgv != null then inst.chainArgv else chainArgv.${inst.network};
        in
        {
          assertion = inst.network != "testnet5" || argv == [ "-chain=testnet5" ];
          message = "services.splora.instances.${name}: testnet5 chain selector must be [ \"-chain=testnet5\" ] only. Never both -testnet5 and -chain=testnet5. Never silent Core 32.2.";
        }
      ) enabledInstances
      ++ lib.mapAttrsToList (name: inst: {
        assertion = inst.network != "testnet5" || !inst.startLocalDaemon || inst.bitcoindPackage != null;
        message = "services.splora.instances.${name}: local testnet5 daemon requires an explicit bitcoindPackage override. Stock Core 32.2 has no -chain=testnet5. Never silent Core 32.2.";
      }) enabledInstances
      ++ lib.optionals datumWanted (
        let
          datumUnit = config.systemd.services.datum-gateway or { };
          datumSvc = datumUnit.serviceConfig or { };
        in
        [
          {
            assertion = (datumSvc.User or "") == "datum";
            message = "DATUM unit User= must be datum.";
          }
          {
            assertion = (datumSvc.StateDirectory or "") == "datum";
            message = "DATUM StateDirectory must be \"datum\" (/var/lib/datum), never splora/datum.";
          }
          {
            assertion = !(lib.any (
              p:
              let
                s = lib.removePrefix "-" (toString p);
              in
              s == "datum" || s == "/var/lib/datum" || hasPrefix "/var/lib/datum/" s
            ) (lib.flatten [
              (lib.toList (datumSvc.ReadOnlyPaths or [ ]))
              (lib.toList (datumSvc.BindReadOnlyPaths or [ ]))
            ]));
            message = "DATUM must not put its own state dir in ReadOnlyPaths or BindReadOnlyPaths.";
          }
        ]
      )
      ++ lib.optionals hddEnabled (
        lib.mapAttrsToList (name: inst: {
          assertion = !(
            pathsOverlapDb cfg.hddBlocksDir inst.dbDir
            || pathsOverlapDb (indexerBlocksDir cfg.hddBlocksDir inst.network) inst.dbDir
            || pathsOverlapDb (daemonBlocksdir cfg.hddBlocksDir inst.network) inst.dbDir
          );
          message = "services.splora.hddBlocksDir must not overlap instances.${name}.dbDir.";
        }) enabledInstances
      )
      ++ lib.optionals hddEnabled (
        lib.mapAttrsToList (name: inst: {
          assertion =
            inst.assetDbPath == null
            || !(
              pathsOverlapDb cfg.hddBlocksDir inst.assetDbPath
              || pathsOverlapDb (indexerBlocksDir cfg.hddBlocksDir inst.network) inst.assetDbPath
              || pathsOverlapDb (daemonBlocksdir cfg.hddBlocksDir inst.network) inst.assetDbPath
            );
          message = "services.splora.hddBlocksDir must not overlap instances.${name}.assetDbPath.";
        }) enabledInstances
      );

      warnings = lib.filter (w: w != "") (
        lib.mapAttrsToList (
          name: inst:
          optionalString (inst.network != "liquid" && inst.assetDbPath != null)
            "services.splora.instances.${name}.assetDbPath is set but network is not liquid."
        ) enabledInstances
      );

      users.users.${cfg.user} = {
        isSystemUser = true;
        group = cfg.group;
        home = "/var/lib/splora";
        createHome = true;
        extraGroups = [
          "bitcoind"
          "elementsd"
        ];
      };
      users.groups.${cfg.group} = { };

      users.users.bitcoind = {
        isSystemUser = true;
        group = "bitcoind";
      };
      users.groups.bitcoind = { };

      users.users.elementsd = {
        isSystemUser = true;
        group = "elementsd";
      };
      users.groups.elementsd = { };

      systemd.tmpfiles.rules = [
        "d /var/lib/splora 0750 ${cfg.user} ${cfg.group} -"
        "d /run/splora 0750 ${cfg.user} ${cfg.group} -"
        "d ${dirOf cfg.queueFile} 0750 ${cfg.user} ${cfg.group} -"
        # Type f creates the file only when missing. Age - and no argument
        # leaves an empty allowlist or queue. An empty allowlist means nobody
        # is authorized. The queue directory is not the allowlist parent.
        "f ${cfg.allowNpubsFile} 0640 ${cfg.user} ${cfg.group} -"
        "f ${cfg.queueFile} 0640 ${cfg.user} ${cfg.group} -"
        "d /var/lib/bitcoind 0750 bitcoind bitcoind -"
        "d /var/lib/elementsd 0750 elementsd elementsd -"
      ]
      ++ optional cfg.popularScripts.enable "d ${dirOf cfg.popularScripts.outputFile} 0750 ${cfg.user} ${cfg.group} -"
      ++ lib.mapAttrsToList (_name: inst: "d ${inst.dbDir} 0750 ${cfg.user} ${cfg.group} -") enabledInstances
      ++ lib.filter (r: r != "") (
        lib.mapAttrsToList (
          _name: inst:
          optionalString (inst.assetDbPath != null)
            "d ${inst.assetDbPath} 0750 ${cfg.user} ${cfg.group} -"
        ) enabledInstances
      )
      ++ optional (localDaemonWanted "mainnet") "d ${applianceDatadir "mainnet"} 0750 bitcoind bitcoind -"
      ++ optional (localDaemonWanted "testnet3") "d ${applianceDatadir "testnet3"} 0750 bitcoind bitcoind -"
      ++ optional (localDaemonWanted "testnet4") "d ${applianceDatadir "testnet4"} 0750 bitcoind bitcoind -"
      ++ optional (localDaemonWanted "mutinynet") "d ${applianceDatadir "mutinynet"} 0750 bitcoind bitcoind -"
      ++ optional (localDaemonWanted "testnet5") "d ${applianceDatadir "testnet5"} 0750 bitcoind bitcoind -"
      ++ optional (localDaemonWanted "xbt") "d ${applianceDatadir "xbt"} 0750 bitcoind bitcoind -"
      ++ optional (localDaemonWanted "liquid") "d ${applianceDatadir "liquid"} 0750 elementsd elementsd -"
      ++ optionals hddEnabled (tmpfilesRules cfg.hddBlocksDir wantedHddNets);

      systemd.services =
        (mapAttrs' (name: inst: nameValuePair "splora-${name}" (indexerService name inst)) enabledInstances)
        // daemonUnits;
    }

    (mkIf (cfg.http.enable && cfg.http.tlsCertFile != null && cfg.http.tlsKeyFile != null) {
      networking.firewall.allowedTCPPorts = [ 443 ];
      networking.firewall.allowedUDPPorts = [ 443 ];

      systemd.services.splora-http = {
        description = "splora TLS HTTP front (HTTP/2 TCP 443, HTTP/3 QUIC UDP 443)";
        wantedBy = [ "multi-user.target" ];
        # Indexer units own RuntimeDirectory=splora so /run/splora exists.
        # There is no umbrella splora.service; instances are splora-<name>.
        after = [ "network.target" ] ++ lib.mapAttrsToList (name: _: "splora-${name}.service") enabledInstances;
        wants = lib.mapAttrsToList (name: _: "splora-${name}.service") enabledInstances;
        serviceConfig = {
          Type = "simple";
          User = cfg.user;
          Group = cfg.group;
          ExecStart = concatStringsSep " " (
            [
              (lib.getExe' cfg.httpPackage "splora-http")
            ]
            ++ map lib.escapeShellArg [
              "--listen"
              cfg.http.listen
              "--quic"
              cfg.http.quic
              "--tls-cert"
              cfg.http.tlsCertFile
              "--tls-key"
              cfg.http.tlsKeyFile
              "--socket-dir"
              cfg.http.socketDir
            ]
          );
          Restart = "on-failure";
          RestartSec = 5;
          # Shared /run/splora with the indexers. Preserve so stopping this
          # front does not delete indexer HTTP sockets.
          RuntimeDirectory = "splora";
          RuntimeDirectoryMode = "0750";
          RuntimeDirectoryPreserve = true;
          UMask = "0007";
          # Bind TCP 443 and UDP 443 as User=splora.
          AmbientCapabilities = "CAP_NET_BIND_SERVICE";
          CapabilityBoundingSet = "CAP_NET_BIND_SERVICE";
          # File paths only. Never PEM bytes.
          BindReadOnlyPaths = [
            cfg.http.tlsCertFile
            cfg.http.tlsKeyFile
          ];
          NoNewPrivileges = true;
          PrivateTmp = true;
          ProtectSystem = "strict";
          ProtectHome = true;
          MemoryDenyWriteExecute = true;
        };
      };
    })

    (mkIf cfg.queueEnable {
      systemd.services.splora-queue = {
        description = "splora import-queue HTTP (unauthenticated POST)";
        wantedBy = [ "multi-user.target" ];
        after = [ "network.target" ];
        serviceConfig = {
          Type = "simple";
          User = cfg.user;
          Group = cfg.group;
          ExecStart = concatStringsSep " " (
            [
              (lib.getExe' cfg.package "splora-queue")
            ]
            ++ map lib.escapeShellArg (
              queueListenArgs
              ++ optionals (cfg.metadataBackend == "postgresql") [
                "--postgres-url"
                cfg.postgresUrl
              ]
              ++ optionals (cfg.metadataBackend != "postgresql") [
                "--queue-file"
                cfg.queueFile
              ]
            )
          );
          Restart = "on-failure";
          RestartSec = 5;
          RuntimeDirectory = "splora";
          RuntimeDirectoryMode = "0750";
          RuntimeDirectoryPreserve = true;
          UMask = "0007";
          NoNewPrivileges = true;
          PrivateTmp = true;
          ProtectSystem = "strict";
          ProtectHome = true;
          # Only the queue directory. Sibling .tmp writes work. This must
          # not be the allowlist parent or an indexer dbDir. Queue HTTP
          # never writes the allowlist; splora-import does that.
          ReadWritePaths = [ (dirOf cfg.queueFile) ];
          ReadOnlyPaths = optionals (cfg.metadataBackend == "postgresql") [ "/run/postgresql" ];
          MemoryDenyWriteExecute = true;
        };
      };
    })

    (mkIf (cfg.popularScripts.enable && popularInstance != null) {
      systemd.services.splora-popular-scripts = {
        description = "splora popular-scripts scan (${cfg.popularScripts.instance})";
        after = [ "splora-${cfg.popularScripts.instance}.service" ];
        serviceConfig = {
          Type = "oneshot";
          User = cfg.user;
          Group = cfg.group;
          ExecStart = concatStringsSep " " (
            [
              (lib.getExe' cfg.package "popular-scripts")
              "--db-dir"
              (lib.escapeShellArg popularInstance.dbDir)
              "--network"
              cliNetwork.${popularInstance.network}
            ]
            ++ optionals (popularInstance.daemonDir != null) [
              "--daemon-dir"
              (lib.escapeShellArg popularInstance.daemonDir)
            ]
            ++ optionals (hddEnabled && popularInstance.startLocalDaemon) [
              "--blocks-dir"
              (lib.escapeShellArg (indexerBlocksDir cfg.hddBlocksDir popularInstance.network))
            ]
            ++ optional (popularInstance.network == "mutinynet") "--magic"
            ++ optional (popularInstance.network == "mutinynet") mutinynetMagic
          );
          StandardOutput = "truncate:${cfg.popularScripts.outputFile}";
          StandardError = "journal";
          NoNewPrivileges = true;
          PrivateTmp = true;
          ProtectSystem = "strict";
          ProtectHome = true;
          ReadOnlyPaths =
            [ popularInstance.dbDir ]
            ++ optional (popularInstance.daemonDir != null) popularInstance.daemonDir
            ++ optional (hddEnabled && popularInstance.startLocalDaemon) (
              indexerBlocksDir cfg.hddBlocksDir popularInstance.network
            );
          ReadWritePaths = [ (dirOf cfg.popularScripts.outputFile) ];
          MemoryDenyWriteExecute = true;
        };
        unitConfig = optionalAttrs (hddEnabled && popularInstance.startLocalDaemon) {
          RequiresMountsFor = cfg.hddBlocksDir;
        };
      };

      systemd.timers.splora-popular-scripts = {
        description = "splora popular-scripts timer";
        wantedBy = [ "timers.target" ];
        timerConfig = {
          OnCalendar = cfg.popularScripts.onCalendar;
          Persistent = true;
          Unit = "splora-popular-scripts.service";
        };
      };
    })

    (mkIf datumWanted {
      users.groups.bitcoind = { };
      users.groups.datum = { };
      users.users.datum = {
        isSystemUser = true;
        group = "datum";
        extraGroups = [ "bitcoind" ];
        home = "/var/lib/datum";
        description = "DATUM Gateway";
      };
      systemd.tmpfiles.rules = [
        "d ${dirOf cfg.datum.configFile} 0750 datum datum -"
      ];
      systemd.services.datum-gateway = {
        description = "DATUM Gateway (opt-in xbt mining)";
        wantedBy = [ "multi-user.target" ];
        after = [ "network.target" ] ++ optional (localDaemonWanted "xbt") "bitcoind-xbt.service";
        wants = optional (localDaemonWanted "xbt") "bitcoind-xbt.service";
        serviceConfig = {
          Type = "simple";
          User = "datum";
          Group = "datum";
          SupplementaryGroups = [ "bitcoind" ];
          ExecStartPre = pkgs.writeShellScript "splora-datum-install-config" ''
            set -eu
            dest=${lib.escapeShellArg cfg.datum.configFile}
            ${pkgs.coreutils}/bin/install -D -m 0640 ${datumGatewayJsonFile} "$dest"
          '';
          ExecStart = "${lib.getExe datumPackage} -c ${lib.escapeShellArg cfg.datum.configFile}";
          Restart = "on-failure";
          RestartSec = 10;
          StateDirectory = "datum";
          StateDirectoryMode = "0750";
          UMask = "0027";
          # Cookie only. Do not list /var/lib/datum or StateDirectory here:
          # that would make the unit's own state read-only.
          BindReadOnlyPaths = [ "-${datumCookieFile}" ];
          NoNewPrivileges = true;
          PrivateTmp = true;
          ProtectSystem = "strict";
          ProtectHome = true;
          MemoryDenyWriteExecute = true;
        };
      };
    })
  ]);
}
