# SPDX-License-Identifier: Unlicense
#
# Opt-in XBT instance defaults for the splora appliance.
# This file only exports xbtInstanceDefaults and datumServiceDefaults.
# It does not enable xbt in default services.splora.instances. Default
# eval checks stay five indexers plus four Core bitcoind units plus
# elementsd-liquid.
#
# The local daemon is Bitcoin Knots v29.5.1.knots20260508 (git commit
# b4c8f9f4aa5715c98d0d550fc1395c2cc7a416f1 from nix/bitcoind-knots.nix),
# not Core 32.2. Frozen ports: P2P 28333, RPC 28332. P2P+1 is 28334.
# Those sit clear of mainnet 8332-8335 (Core's default onion bind is
# 127.0.0.1:(P2P+1)). Every appliance local daemon also gets
# -listenonion=0. XBT is mainnet-like on Knots: empty chainArgv. DATUM
# Gateway stays off unless datum.enable is true, the xbt instance is
# enabled, and mining.pool_address is a non-empty string. datum.enable
# = false keeps DATUM off even if pool_address is set. No RPC
# passwords, API passwords, or other credentials in this file.
{
  xbtInstanceDefaults = rec {
    enable = false;
    network = "xbt";

    # Frozen ports. P2P is Knots -port. RPC is Knots -rpcport and
    # indexer --daemon-rpc-addr. HTTP TCP is indexer --http-addr when
    # the unix socket is unset. Electrum TCP is the clap default for
    # --electrum-rpc-addr; production still prefers the unix socket.
    # Monitoring is indexer --monitoring-addr.
    p2pPort = 28333;
    rpcPort = 28332;
    httpPort = 3006;
    electrumPort = 50006;
    monitoringPort = 6224;

    # Knots / indexer datadir subdirectory under /var/lib/bitcoind.
    datadirSubdir = "xbt";
    daemonDir = "/var/lib/bitcoind/${datadirSubdir}";
    cookieFile = "${daemonDir}/.cookie";
    daemonRpcAddr = "127.0.0.1:${toString rpcPort}";
    httpSocketFile = "/run/splora/${network}.http.sock";

    # Overlay package from nix/bitcoind-knots.nix (pname bitcoind-knots,
    # version 29.5.1.knots20260508). Consuming module assigns
    # pkgs.bitcoind-knots. Not Core 32.2. The module asserts
    # pkgs ? bitcoind-knots and rejects any other string override.
    bitcoindPackage = "bitcoind-knots";

    # XBT is mainnet-like on Knots. No -testnet5 / -chain=testnet5.
    chainArgv = [ ];
  };

  datumServiceDefaults = {
    # DATUM Gateway unit stays off until datum.enable is true, an xbt
    # instance is enabled, and mining.pool_address is a non-empty
    # string. Default address is unset, so enable is false.
    # datum.enable = false keeps the unit off even when pool_address
    # is set. RPC user/password and API admin password never live in
    # this attrset; use a runtime credentials file or directory.
    # State and config live under /var/lib/datum, never /var/lib/splora.
    enable = false;
    mining.pool_address = null;
  };
}
