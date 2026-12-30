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
# not Core 32.2. DATUM Gateway stays off unless mining.pool_address is
# set. No RPC passwords, API passwords, or other credentials in this
# file.
{
  xbtInstanceDefaults = rec {
    enable = false;
    network = "xbt";

    # Frozen ports. P2P is Knots -port. RPC is Knots -rpcport and
    # indexer --daemon-rpc-addr. HTTP TCP is indexer --http-addr when
    # the unix socket is unset. Electrum TCP is the clap default for
    # --electrum-rpc-addr; production still prefers the unix socket.
    # Monitoring is indexer --monitoring-addr.
    p2pPort = 8334;
    rpcPort = 8335;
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
    # pkgs.bitcoind-knots. Not Core 32.2.
    bitcoindPackage = "bitcoind-knots";

    # XBT is mainnet-like on Knots. No -testnet5 / -chain=testnet5.
    chainArgv = [ ];
  };

  datumServiceDefaults = {
    # DATUM Gateway unit stays off until mining.pool_address is a
    # non-empty string. Default address is unset, so enable is false.
    # The consuming module must not start the unit on a null or empty
    # address. RPC user/password and API admin password never live in
    # this attrset; use a runtime credentials file or directory.
    enable = false;
    mining.pool_address = null;
  };
}
