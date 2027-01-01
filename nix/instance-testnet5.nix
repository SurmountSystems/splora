# SPDX-License-Identifier: Unlicense
#
# Opt-in BIP 95 testnet5 instance defaults for the splora appliance.
# This file only exports testnet5InstanceDefaults. It does not enable
# testnet5 in default services.splora.instances. Default eval checks
# stay five indexers plus four Core bitcoind units plus elementsd-liquid.
#
# Stock Bitcoin Core 32.2 has no -chain=testnet5. The single chain
# selector is [ "-chain=testnet5" ]. Never both -testnet5 and
# -chain=testnet5. Never -testnet5 alone. The local daemon stays off
# (startLocalDaemon = false). Turning it on without an explicit
# bitcoindPackage override aborts eval. Never silent Core 32.2.
{
  testnet5InstanceDefaults = rec {
    enable = false;
    network = "testnet5";

    # Indexer-only by default. A local testnet5 daemon needs a
    # testnet5-capable bitcoindPackage override; stock Core 32.2
    # refuses -chain=testnet5.
    startLocalDaemon = false;

    # Frozen ports. P2P is Core -port. RPC is Core -rpcport and
    # indexer --daemon-rpc-addr. HTTP TCP is indexer --http-addr when
    # the unix socket is unset. Electrum TCP is the clap default for
    # --electrum-rpc-addr; production still prefers the unix socket.
    # Monitoring is indexer --monitoring-addr.
    p2pPort = 18353;
    rpcPort = 18352;
    httpPort = 3005;
    electrumPort = 40005;
    monitoringPort = 55224;

    # Core / indexer datadir subdirectory under /var/lib/bitcoind.
    datadirSubdir = "testnet5";
    daemonDir = "/var/lib/bitcoind/${datadirSubdir}";
    cookieFile = "${daemonDir}/.cookie";
    daemonRpcAddr = "127.0.0.1:${toString rpcPort}";
    httpSocketFile = "/run/splora/${network}.http.sock";

    # One chain selector. Stock Core 32.2 has no -chain=testnet5.
    chainArgv = [ "-chain=testnet5" ];
  };
}
