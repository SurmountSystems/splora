/// Public splora origin. Network prefixes are path-only.
pub const BASE_URL: &str = "https://splora.surmount.systems";

/// Signet is an HTTP redirect, not an indexer backend.
pub const SIGNET_PATH: &str = "/signet";

/// Signet answers 307. It is not proxied to an indexer.
pub const SIGNET_STATUS: u16 = 307;

/// Networks that have an indexer prefix. Signet is intentionally absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Network {
    Mainnet,
    Testnet3,
    Testnet4,
    Testnet5,
    Mutinynet,
    Liquid,
    Xbt,
}

impl Network {
    pub const ALL: [Network; 7] = [
        Network::Mainnet,
        Network::Testnet3,
        Network::Testnet4,
        Network::Testnet5,
        Network::Mutinynet,
        Network::Liquid,
        Network::Xbt,
    ];

    /// Default painted switcher: mainnet, testnet, testnet4, mutinynet (signet), liquid.
    /// Opt-in testnet5 and xbt stay on ALL for URL routing.
    pub const DEFAULT_SWITCHER: [Network; 5] = [
        Network::Mainnet,
        Network::Testnet3,
        Network::Testnet4,
        Network::Mutinynet,
        Network::Liquid,
    ];

    pub fn api_prefix(self) -> &'static str {
        match self {
            Network::Mainnet => "/api",
            Network::Testnet3 => "/testnet/api",
            Network::Testnet4 => "/testnet4/api",
            Network::Testnet5 => "/testnet5/api",
            Network::Mutinynet => "/mutinynet/api",
            Network::Liquid => "/liquid/api",
            Network::Xbt => "/xbt/api",
        }
    }
}

pub fn api_prefix(network: Network) -> &'static str {
    network.api_prefix()
}

pub fn api_root(network: Network) -> String {
    format!("{BASE_URL}{}", network.api_prefix())
}

pub fn signet_is_backend() -> bool {
    false
}

/// HTTP 307 from `/signet` to `/mutinynet`. Signet is not an indexer.
pub fn signet_redirect() -> (u16, &'static str) {
    (SIGNET_STATUS, "/mutinynet")
}

/// True only for the seven indexer networks, by name or by public prefix.
/// `signet`, `Signet`, `/signet`, and `/signet/api` are false.
pub fn is_backend_network(name: &str) -> bool {
    matches!(
        name,
        "mainnet"
            | "Mainnet"
            | "/api"
            | "testnet"
            | "testnet3"
            | "Testnet3"
            | "/testnet/api"
            | "testnet4"
            | "Testnet4"
            | "/testnet4/api"
            | "testnet5"
            | "Testnet5"
            | "/testnet5/api"
            | "mutinynet"
            | "Mutinynet"
            | "/mutinynet/api"
            | "liquid"
            | "Liquid"
            | "/liquid/api"
            | "xbt"
            | "Xbt"
            | "/xbt/api"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_match_the_table() {
        assert_eq!(api_prefix(Network::Mainnet), "/api");
        assert_eq!(api_prefix(Network::Testnet3), "/testnet/api");
        assert_eq!(api_prefix(Network::Testnet4), "/testnet4/api");
        assert_eq!(api_prefix(Network::Testnet5), "/testnet5/api");
        assert_eq!(api_prefix(Network::Mutinynet), "/mutinynet/api");
        assert_eq!(api_prefix(Network::Liquid), "/liquid/api");
        assert_eq!(api_prefix(Network::Xbt), "/xbt/api");
    }

    #[test]
    fn api_root_uses_the_public_origin_and_prefix() {
        for network in Network::ALL {
            let root = api_root(network);
            assert!(root.starts_with(BASE_URL));
            assert!(root.ends_with(network.api_prefix()));
            assert_eq!(root, format!("{BASE_URL}{}", network.api_prefix()));
        }
    }

    #[test]
    fn signet_is_not_a_backend() {
        assert!(!signet_is_backend());
        assert_eq!(SIGNET_STATUS, 307);
        assert_eq!(SIGNET_PATH, "/signet");
        assert!(!is_backend_network("signet"));
        assert!(!is_backend_network("Signet"));
        assert!(!is_backend_network("/signet"));
        assert!(!is_backend_network("/signet/api"));
    }

    #[test]
    fn the_seven_indexer_networks_are_backends() {
        assert!(is_backend_network("mainnet"));
        assert!(is_backend_network("Mainnet"));
        assert!(is_backend_network("testnet"));
        assert!(is_backend_network("testnet3"));
        assert!(is_backend_network("Testnet3"));
        assert!(is_backend_network("testnet4"));
        assert!(is_backend_network("Testnet4"));
        assert!(is_backend_network("testnet5"));
        assert!(is_backend_network("Testnet5"));
        assert!(is_backend_network("mutinynet"));
        assert!(is_backend_network("Mutinynet"));
        assert!(is_backend_network("liquid"));
        assert!(is_backend_network("Liquid"));
        assert!(is_backend_network("xbt"));
        assert!(is_backend_network("Xbt"));
        assert!(is_backend_network("/api"));
        assert!(is_backend_network("/testnet/api"));
        assert!(is_backend_network("/testnet4/api"));
        assert!(is_backend_network("/testnet5/api"));
        assert!(is_backend_network("/mutinynet/api"));
        assert!(is_backend_network("/liquid/api"));
        assert!(is_backend_network("/xbt/api"));
    }

    #[test]
    fn prefix_default_switcher_is_five_appliance_nets() {
        assert_eq!(Network::DEFAULT_SWITCHER.len(), 5);
        assert_eq!(
            Network::DEFAULT_SWITCHER,
            [
                Network::Mainnet,
                Network::Testnet3,
                Network::Testnet4,
                Network::Mutinynet,
                Network::Liquid,
            ]
        );
        assert!(!Network::DEFAULT_SWITCHER.contains(&Network::Testnet5));
        assert!(!Network::DEFAULT_SWITCHER.contains(&Network::Xbt));
        for network in Network::DEFAULT_SWITCHER {
            assert!(Network::ALL.contains(&network));
        }
    }

    #[test]
    fn prefix_all_still_includes_testnet5_and_xbt() {
        assert_eq!(Network::ALL.len(), 7);
        assert!(Network::ALL.contains(&Network::Testnet5));
        assert!(Network::ALL.contains(&Network::Xbt));
        assert_eq!(api_prefix(Network::Testnet5), "/testnet5/api");
        assert_eq!(api_prefix(Network::Xbt), "/xbt/api");
        assert!(is_backend_network("testnet5"));
        assert!(is_backend_network("Testnet5"));
        assert!(is_backend_network("/testnet5/api"));
        assert!(is_backend_network("xbt"));
        assert!(is_backend_network("Xbt"));
        assert!(is_backend_network("/xbt/api"));
        assert!(!is_backend_network("signet"));
        assert_eq!(signet_redirect(), (307, "/mutinynet"));
    }

    #[test]
    fn prefix_testnet5_api_prefix() {
        assert_eq!(api_prefix(Network::Testnet5), "/testnet5/api");
        assert_eq!(Network::Testnet5.api_prefix(), "/testnet5/api");
        assert_eq!(
            api_root(Network::Testnet5),
            format!("{BASE_URL}/testnet5/api")
        );
        assert!(Network::ALL.contains(&Network::Testnet5));
        assert_eq!(Network::ALL.len(), 7);
        assert!(is_backend_network("testnet5"));
        assert!(is_backend_network("Testnet5"));
        assert!(is_backend_network("/testnet5/api"));
        assert!(!is_backend_network("signet"));
        assert_eq!(signet_redirect(), (307, "/mutinynet"));
    }

    #[test]
    fn prefix_xbt_api_prefix() {
        assert_eq!(api_prefix(Network::Xbt), "/xbt/api");
        assert_eq!(Network::Xbt.api_prefix(), "/xbt/api");
        assert_eq!(api_root(Network::Xbt), format!("{BASE_URL}/xbt/api"));
        assert!(Network::ALL.contains(&Network::Xbt));
        assert_eq!(Network::ALL.len(), 7);
        assert!(is_backend_network("xbt"));
        assert!(is_backend_network("Xbt"));
        assert!(is_backend_network("/xbt/api"));
        assert!(!is_backend_network("signet"));
        assert_eq!(signet_redirect(), (307, "/mutinynet"));
    }
}
