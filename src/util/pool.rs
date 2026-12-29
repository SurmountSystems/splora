//! Mempool-style mining-pool identification from coinbase tags and payout addresses.
//!
//! Table sourced from mempool/mining-pools pools-v2.json (ids, names, tags, addresses).

use serde::{Deserialize, Serialize};

/// Pool identity stored on [`crate::util::BlockMeta`] / block JSON (`pool` field).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockPool {
    pub id: u32,
    pub name: String,
    pub slug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
}

/// Static pool definition used for coinbase matching.
#[derive(Clone, Copy, Debug)]
pub struct PoolDef {
    pub id: u32,
    pub name: &'static str,
    pub link: &'static str,
    pub slug: &'static str,
    pub tags: &'static [&'static str],
    pub addresses: &'static [&'static str],
}

impl PoolDef {
    pub fn to_block_pool(&self) -> BlockPool {
        BlockPool {
            id: self.id,
            name: self.name.to_string(),
            slug: self.slug.to_string(),
            link: if self.link.is_empty() {
                None
            } else {
                Some(self.link.to_string())
            },
        }
    }

    pub fn unique_id(&self) -> u32 {
        self.id
    }
}

/// Known mining pools (Mempool mining-pools ids).
pub static POOLS: &[PoolDef] = &[
    PoolDef {
        id: 1,
        name: "BlockFills",
        link: "https://www.blockfills.com/mining",
        slug: "blockfills",
        tags: &["/BlockfillsPool/"],
        addresses: &["1PzVut5X6Nx7Mv4JHHKPtVM9Jr9LJ4Rbry"],
    },
    PoolDef {
        id: 2,
        name: "ULTIMUSPOOL",
        link: "https://www.ultimuspool.com",
        slug: "ultimuspool",
        tags: &["/ultimus/"],
        addresses: &[
            "1EMVSMe1VJUuqv7D7SFzctnVXk4KdjXATi",
            "3C9sAKXrBVpJVe3b738yik4LPHpPmceBgd",
        ],
    },
    PoolDef {
        id: 3,
        name: "Terra Pool",
        link: "https://terrapool.io",
        slug: "terrapool",
        tags: &["terrapool.io", "Validated with Clean Energy"],
        addresses: &[
            "32P5KVSbZYAkVmSHxDd2oBXaSk372rbV7L",
            "3Qqp7LwxmSjPwRaKkDToysJsM3xA4ThqFk",
            "bc1q39dled8an7enuxtmjql3pk7ny8kzvsxhd924sl",
        ],
    },
    PoolDef {
        id: 4,
        name: "Luxor",
        link: "https://mining.luxor.tech",
        slug: "luxor",
        tags: &["/LUXOR/", "Luxor Tech"],
        addresses: &[
            "1MkCDCzHpBsYQivp8MxjY5AkTGG1f2baoe",
            "39bitUyBcUu3y3hRTtYprKbTp712t4ZWqK",
            "32BfKjhByDSxx3BM5vUkQ3NQq9csZR6nt6",
        ],
    },
    PoolDef {
        id: 5,
        name: "1THash",
        link: "https://www.1thash.top",
        slug: "1thash",
        tags: &["/1THash&58COIN/", "/1THash/"],
        addresses: &[
            "147SwRQdpCfj5p8PnfsXV2SsVVpVcz3aPq",
            "15vgygQ7ZsWdvZpctmTZK4673QBHsos6Sh",
        ],
    },
    PoolDef {
        id: 6,
        name: "CloverPool",
        link: "https://cloverpool.com",
        slug: "cloverpool",
        tags: &["/BTC.COM/", "/BTC.com/", "btccom", "cloverpool"],
        addresses: &[
            "1Bf9sZvBHPFGVPX71WX2njhd1NXKv5y7v5",
            "34qkc2iac6RsyxZVfyE2S5U5WcRsbg2dpK",
            "3EhLZarJUNSfV6TWMZY1Nh5mi3FMsdHa5U",
            "3NA8hsjfdgVkmmVS9moHmkZsVCoLxUkvvv",
            "bc1qjl8uwezzlech723lpnyuza0h2cdkvxvh54v3dn",
        ],
    },
    PoolDef {
        id: 7,
        name: "Bitfarms",
        link: "https://www.bitfarms.io",
        slug: "bitfarms",
        tags: &["BITFARMS"],
        addresses: &["3GvEGtnvgeBJ3p3EpdZhvUkxY4pDARkbjd"],
    },
    PoolDef {
        id: 8,
        name: "Huobi.pool",
        link: "https://www.hpt.com",
        slug: "huobipool",
        tags: &["/HuoBi/", "/Huobi/"],
        addresses: &[
            "18Zcyxqna6h7Z7bRjhKvGpr8HSfieQWXqj",
            "1EepjXgvWUoRyNvuLSAxjiqZ1QqKGDANLW",
            "1MvYASoHjqynMaMnP7SBmenyEWiLsTqoU6",
            "3HuobiNg2wHjdPU2mQczL9on8WF7hZmaGd",
        ],
    },
    PoolDef {
        id: 9,
        name: "WAYI.CN",
        link: "https://www.easy2mine.com",
        slug: "wayicn",
        tags: &["/E2M & BTC.TOP/"],
        addresses: &[],
    },
    PoolDef {
        id: 10,
        name: "CanoePool",
        link: "https://btc.canoepool.com",
        slug: "canoepool",
        tags: &["/CANOE/", "/canoepool/"],
        addresses: &["1GP8eWArgpwRum76saJS4cZKCHWJHs9PQo"],
    },
    PoolDef {
        id: 11,
        name: "BTC.TOP",
        link: "https://btc.top",
        slug: "btctop",
        tags: &["/BTC.TOP/"],
        addresses: &["1Hz96kJKF2HLPGY15JWLB5m9qGNxvt8tHJ"],
    },
    PoolDef {
        id: 12,
        name: "Bitcoin.com",
        link: "https://www.bitcoin.com",
        slug: "bitcoincom",
        tags: &["pool.bitcoin.com"],
        addresses: &[],
    },
    PoolDef {
        id: 13,
        name: "175btc",
        link: "https://www.175btc.com",
        slug: "175btc",
        tags: &["Mined By 175btc.com"],
        addresses: &[],
    },
    PoolDef {
        id: 14,
        name: "GBMiners",
        link: "https://gbminers.com",
        slug: "gbminers",
        tags: &["/mined by gbminers/"],
        addresses: &[],
    },
    PoolDef {
        id: 15,
        name: "A-XBT",
        link: "https://www.a-xbt.com",
        slug: "axbt",
        tags: &["/A-XBT/"],
        addresses: &["1MFsp2txCPwMMBJjNNeKaduGGs8Wi1Ce7X"],
    },
    PoolDef {
        id: 16,
        name: "ASICMiner",
        link: "https://www.asicminer.co",
        slug: "asicminer",
        tags: &["ASICMiner"],
        addresses: &[],
    },
    PoolDef {
        id: 17,
        name: "BitMinter",
        link: "https://bitminter.com",
        slug: "bitminter",
        tags: &["BitMinter"],
        addresses: &["19PkHafEN18mquJ9ChwZt5YEFoCdPP5vYB"],
    },
    PoolDef {
        id: 18,
        name: "BitcoinRussia",
        link: "https://bitcoin-russia.ru",
        slug: "bitcoinrussia",
        tags: &["/Bitcoin-Russia.ru/"],
        addresses: &[
            "14R2r9FkyDmyxGB9xUVwVLdgsX9YfdVamk",
            "165GCEAx81wce33FWEnPCRhdjcXCrBJdKn",
        ],
    },
    PoolDef {
        id: 19,
        name: "BTCServ",
        link: "https://btcserv.net",
        slug: "btcserv",
        tags: &["btcserv"],
        addresses: &[],
    },
    PoolDef {
        id: 20,
        name: "simplecoin.us",
        link: "https://simplecoin.us",
        slug: "simplecoinus",
        tags: &["simplecoin"],
        addresses: &[],
    },
    PoolDef {
        id: 21,
        name: "BTC Guild",
        link: "https://www.btcguild.com",
        slug: "btcguild",
        tags: &["BTC Guild"],
        addresses: &[],
    },
    PoolDef {
        id: 22,
        name: "Eligius",
        link: "https://eligius.st",
        slug: "eligius",
        tags: &["Eligius"],
        addresses: &[],
    },
    PoolDef {
        id: 23,
        name: "OzCoin",
        link: "https://ozcoin.net",
        slug: "ozcoin",
        tags: &["ozco.in", "ozcoin"],
        addresses: &[],
    },
    PoolDef {
        id: 24,
        name: "EclipseMC",
        link: "https://eclipsemc.com",
        slug: "eclipsemc",
        tags: &["EMC ", "EMC:"],
        addresses: &[
            "15xiShqUqerfjFdyfgBH1K7Gwp6cbYmsTW",
            "18M9o2mXNjNR96yKe7eyY6pfP6Nx4Nso3d",
        ],
    },
    PoolDef {
        id: 25,
        name: "MaxBTC",
        link: "https://maxbtc.com",
        slug: "maxbtc",
        tags: &["MaxBTC"],
        addresses: &[],
    },
    PoolDef {
        id: 26,
        name: "TripleMining",
        link: "https://www.triplemining.com",
        slug: "triplemining",
        tags: &["Triplemining.com", "triplemining"],
        addresses: &[],
    },
    PoolDef {
        id: 27,
        name: "CoinLab",
        link: "https://coinlab.com",
        slug: "coinlab",
        tags: &["CoinLab"],
        addresses: &[],
    },
    PoolDef {
        id: 28,
        name: "50BTC",
        link: "https://www.50btc.com",
        slug: "50btc",
        tags: &["50BTC"],
        addresses: &[],
    },
    PoolDef {
        id: 29,
        name: "GHash.IO",
        link: "https://ghash.io",
        slug: "ghashio",
        tags: &["ghash.io"],
        addresses: &["1CjPR7Z5ZSyWk6WtXvSFgkptmpoi4UM9BC"],
    },
    PoolDef {
        id: 30,
        name: "ST Mining Corp",
        link: "https://bitcointalk.org/index.php?topic=77000.msg3207708#msg3207708",
        slug: "stminingcorp",
        tags: &["st mining corp"],
        addresses: &[],
    },
    PoolDef {
        id: 31,
        name: "Bitparking",
        link: "https://mmpool.bitparking.com",
        slug: "bitparking",
        tags: &["bitparking"],
        addresses: &[],
    },
    PoolDef {
        id: 32,
        name: "mmpool",
        link: "https://mmpool.org/pool",
        slug: "mmpool",
        tags: &["mmpool"],
        addresses: &[],
    },
    PoolDef {
        id: 33,
        name: "Polmine",
        link: "https://polmine.pl",
        slug: "polmine",
        tags: &["by polmine.pl", "bypmneU"],
        addresses: &[
            "13vWXwzNF5Ef9SUXNTdr7de7MqiV4G1gnL",
            "16cv7wyeG6RRqhvJpY21CnsjxuKj2gAoK2",
            "17kkmDx8eSwj2JTTULb3HkJhCmexfysExz",
            "1AajKXkaq2DsnDmP8ZPTrE5gH1HFo1x3AU",
            "1JrYhdhP2jCY6JwuVzdk9jUwc4pctcSes7",
            "1Nsvmnv8VcTMD643xMYAo35Aco3XA5YPpe",
        ],
    },
    PoolDef {
        id: 34,
        name: "KnCMiner",
        link: "https://portal.kncminer.com/pool",
        slug: "kncminer",
        tags: &["KnCMiner"],
        addresses: &[],
    },
    PoolDef {
        id: 35,
        name: "Bitalo",
        link: "https://bitalo.com/mining",
        slug: "bitalo",
        tags: &["Bitalo"],
        addresses: &["1HTejfsPZQGi3afCMEZTn2xdmoNzp13n3F"],
    },
    PoolDef {
        id: 36,
        name: "F2Pool",
        link: "https://www.f2pool.com",
        slug: "f2pool",
        tags: &["七彩神仙鱼", "F2Pool", "🐟"],
        addresses: &[
            "1KFHE7w8BhaENAswwryaoccDb6qcT6DbYY",
            "bc1qf274x7penhcd8hsv3jcmwa5xxzjl2a6pa9pxwm",
        ],
    },
    PoolDef {
        id: 37,
        name: "HHTT",
        link: "https://hhtt.1209k.com",
        slug: "hhtt",
        tags: &["HHTT"],
        addresses: &[],
    },
    PoolDef {
        id: 38,
        name: "MegaBigPower",
        link: "https://megabigpower.com",
        slug: "megabigpower",
        tags: &["megabigpower.com"],
        addresses: &["1K7znxRfkS8R1hcmyMvHDum1hAQreS4VQ4"],
    },
    PoolDef {
        id: 39,
        name: "Mt Red",
        link: "https://mtred.com",
        slug: "mtred",
        tags: &["/mtred/"],
        addresses: &[],
    },
    PoolDef {
        id: 40,
        name: "NMCbit",
        link: "https://nmcbit.com",
        slug: "nmcbit",
        tags: &["nmcbit.com"],
        addresses: &[],
    },
    PoolDef {
        id: 41,
        name: "Yourbtc.net",
        link: "https://yourbtc.net",
        slug: "yourbtcnet",
        tags: &["yourbtc.net"],
        addresses: &[],
    },
    PoolDef {
        id: 42,
        name: "Give Me Coins",
        link: "https://give-me-coins.com",
        slug: "givemecoins",
        tags: &["Give-Me-Coins"],
        addresses: &[],
    },
    PoolDef {
        id: 43,
        name: "Braiins Pool",
        link: "https://braiins.com/pool",
        slug: "braiinspool",
        tags: &["/slush/"],
        addresses: &[
            "1AqTMY7kmHZxBuLUR5wJjPFUvqGs23sesr",
            "1CK6KHY6MHgYvmRQ4PAafKYDrg1ejbH1cE",
        ],
    },
    PoolDef {
        id: 44,
        name: "AntPool",
        link: "https://www.antpool.com",
        slug: "antpool",
        tags: &["/AntPool/", "Mined By AntPool", "Mined by AntPool"],
        addresses: &[
            "12dRugNcdxK39288NjcDV4GX7rMsKCGn6B",
            "15kiNKfDWsq7UsPg87UwxA8rVvWAjzRkYS",
            "16MdTdqmXusauybtXTmFEW4GNFPPgGxQYE",
            "16kUc5B48qnASbxeZTisCqTNx6G3DPXuKn",
            "17gVZssumiJqYMCHozHKXGyaAvyu6NCX6V",
            "1AJQ3jXhUF8WiisEcuVd8Xmfq4QJ7n1SdL",
            "1B7ZBX2C39b26M9chHLURGSFTJA6DDQkZv",
            "1BWW3pg5jb6rxebrNeo9TATarwJ1rthnoe",
            "1CBqo1w3hmm9SCmbu2Yg6Ls4uLfkUqZJsx",
            "1CZHhV67Qos4xXb8uYqvAGjK8Wq52woPi5",
            "1CyB8GJNEsNVXtPutB36nrDY3fMXBTzXSX",
            "1D4UZG4qo8bF1MuZHSEyBHRZaxT8inatXS",
            "1D9jw3QHNankXxtcGVihsDK7Z7THN6j7Pg",
            "1DDXyKUT6q3H9e5QXm2Gv6BNNWgztFG55g",
            "1DQaDTefKPjHz3beLuo8KHRZF9t2Sc6foP",
            "1Dek9ArRHb9tyWb9gaaX8SWmkfi5V7U5Y6",
            "1DyR7HPQWjM6Zrnk7SzHVY2GEpXRGNNH9o",
            "1FdJkPdpXtK3t5utZHJAop3saLZWfPfgak",
            "1FrHkVsW7csAYYaRbUUcrKSmv91hcQnsqQ",
            "1GEG1JR81jvUXs7TMAuo3SPBHZrpJijcjt",
            "1GRcX882sdBYCAWyG99iF2oz7j3nYzXhLM",
            "1GT2N4dCufvbnTKMbS61QrQPN4SexCAFiH",
            "1Gp7iCzDGMZiV55Kt8uKsux6VyoHe1aJaN",
            "1H3u6R813MHGYhmGW6v86EYYriawRtACYD",
            "1H6ckqNWikmVT3wpN3X1BQ6b156Xc9nT2L",
            "1JBVrhSSDrZrRmm4RnoWouqgGGqJMvWHi8",
            "1JwUDWVSbAY5NeCBJhxQk1E8AfETfZuPj4",
            "1K8PNogxBZ6ts532DZnzxdbjgzJLjLdXqz",
            "1KmgBTL7cFmFFYTD7HcdkMcZXRcTkh2WwS",
            "1LTGvTjDxiy5S9YcKEE9Lb7xSpZcPSqinw",
            "1MiQrT5sEKTUGNMbd9WS3yPPkSjWdpYA2r",
            "1NS4gbx1G2D5rc9PnvVsPys12nKxGiQg72",
            "1Nh7uHdvY6fNwtQtM1G5EZAFPLC33B59rB",
            "1Pzf7qT7bBGouvnjRvtRD8VhTyqjX1NrJT",
            "1Sjj2cPC3rTWcSTEYDeu2f3BavLosog4T",
            "1jLVpwtNMfXWaHY4eiLDmGuBxokYLgv1X",
            "3FaYVQF6wCMUB9NCeRe4tUp1zZx8qqM7H1",
        ],
    },
    PoolDef {
        id: 45,
        name: "MultiCoin.co",
        link: "https://multicoin.co",
        slug: "multicoinco",
        tags: &["Mined by MultiCoin.co"],
        addresses: &[],
    },
    PoolDef {
        id: 46,
        name: "bcpool.io",
        link: "https://bcpool.io",
        slug: "bcpoolio",
        tags: &["bcpool.io"],
        addresses: &[],
    },
    PoolDef {
        id: 47,
        name: "Cointerra",
        link: "https://cointerra.com",
        slug: "cointerra",
        tags: &["cointerra"],
        addresses: &["1BX5YoLwvqzvVwSrdD4dC32vbouHQn2tuF"],
    },
    PoolDef {
        id: 48,
        name: "KanoPool",
        link: "https://kano.is",
        slug: "kanopool",
        tags: &["Kano"],
        addresses: &[],
    },
    PoolDef {
        id: 49,
        name: "Solo CK",
        link: "https://solo.ckpool.org",
        slug: "solock",
        tags: &["/solo.ckpool.org/"],
        addresses: &[],
    },
    PoolDef {
        id: 50,
        name: "CKPool",
        link: "https://ckpool.org",
        slug: "ckpool",
        tags: &["/ckpool.org/"],
        addresses: &[],
    },
    PoolDef {
        id: 51,
        name: "NiceHash",
        link: "https://www.nicehash.com",
        slug: "nicehash",
        tags: &["/NiceHashSolo", "/NiceHash/", "/NiceHashMining/"],
        addresses: &[],
    },
    PoolDef {
        id: 52,
        name: "BitClub",
        link: "https://bitclubpool.com",
        slug: "bitclub",
        tags: &["/BitClub Network/"],
        addresses: &["155fzsEBHy9Ri2bMQ8uuuR3tv1YzcDywd4"],
    },
    PoolDef {
        id: 53,
        name: "Bitcoin Affiliate Network",
        link: "https://mining.bitcoinaffiliatenetwork.com",
        slug: "bitcoinaffiliatenetwork",
        tags: &["bitcoinaffiliatenetwork.com"],
        addresses: &[],
    },
    PoolDef {
        id: 54,
        name: "BTCC",
        link: "https://pool.btcc.com",
        slug: "btcc",
        tags: &["/BTCC/", "BTCChina Pool", "BTCChina.com", "btcchina.com"],
        addresses: &["152f1muMCNa7goXYhYAQC61hxEgGacmncB"],
    },
    PoolDef {
        id: 55,
        name: "BWPool",
        link: "https://bwpool.net",
        slug: "bwpool",
        tags: &["BW Pool", "BWPool"],
        addresses: &["1JLRXD8rjRgQtTS9MvfQALfHgGWau9L9ky"],
    },
    PoolDef {
        id: 56,
        name: "EXX&BW",
        link: "https://xbtc.exx.com",
        slug: "exxbw",
        tags: &["xbtc.exx.com&bw.com"],
        addresses: &[],
    },
    PoolDef {
        id: 57,
        name: "Bitsolo",
        link: "https://bitsolo.net",
        slug: "bitsolo",
        tags: &["Bitsolo Pool"],
        addresses: &["18zRehBcA2YkYvsC7dfQiFJNyjmWvXsvon"],
    },
    PoolDef {
        id: 58,
        name: "BitFury",
        link: "https://bitfury.com",
        slug: "bitfury",
        tags: &["/BitFury/", "/Bitfury/"],
        addresses: &[
            "14yfxkcpHnju97pecpM7fjuTkVdtbkcfE6",
            "1AcAj9p6zJn4xLXdvmdiuPCtY7YkBPTAJo",
        ],
    },
    PoolDef {
        id: 59,
        name: "21 Inc.",
        link: "https://21.co",
        slug: "21inc",
        tags: &["/pool34/"],
        addresses: &[
            "15rQXUSBQRubShPpiJfDLxmwS8ze2RUm4z",
            "1CdJi2xRTXJF6CEJqNHYyQDNEcM3X7fUhD",
            "1GC6HxDvnchDdb5cGkFXsJMZBFRsKAXfwi",
        ],
    },
    PoolDef {
        id: 60,
        name: "digitalBTC",
        link: "https://digitalbtc.com",
        slug: "digitalbtc",
        tags: &["/agentD/"],
        addresses: &["1MimPd6LrPKGftPRHWdfk8S3KYBfN4ELnD"],
    },
    PoolDef {
        id: 61,
        name: "8baochi",
        link: "https://8baochi.com",
        slug: "8baochi",
        tags: &["/八宝池 8baochi.com/"],
        addresses: &["1Hk9gD8xMo2XBUhE73y5zXEM8xqgffTB5f"],
    },
    PoolDef {
        id: 62,
        name: "myBTCcoin Pool",
        link: "https://mybtccoin.com",
        slug: "mybtccoinpool",
        tags: &["myBTCcoin Pool"],
        addresses: &["151T7r1MhizzJV6dskzzUkUdr7V8JxV2Dx"],
    },
    PoolDef {
        id: 63,
        name: "TBDice",
        link: "https://tbdice.org",
        slug: "tbdice",
        tags: &["TBDice"],
        addresses: &["1BUiW44WuJ2jiJgXiyxJVFMN8bc1GLdXRk"],
    },
    PoolDef {
        id: 64,
        name: "HASHPOOL",
        link: "https://hashpool.com",
        slug: "hashpool",
        tags: &["HASHPOOL"],
        addresses: &[],
    },
    PoolDef {
        id: 65,
        name: "Nexious",
        link: "https://nexious.com",
        slug: "nexious",
        tags: &["/Nexious/"],
        addresses: &["1GBo1f2tzVx5jScV9kJXPUP9RjvYXuNzV7"],
    },
    PoolDef {
        id: 66,
        name: "Bravo Mining",
        link: "https://www.bravo-mining.com",
        slug: "bravomining",
        tags: &["/bravo-mining/"],
        addresses: &[],
    },
    PoolDef {
        id: 67,
        name: "HotPool",
        link: "https://hotpool.co",
        slug: "hotpool",
        tags: &["/HotPool/"],
        addresses: &["17judvK4AC2M6KhaBbAEGw8CTKc9Pg8wup"],
    },
    PoolDef {
        id: 68,
        name: "OKExPool",
        link: "https://www.okex.com",
        slug: "okexpool",
        tags: &["/www.okex.com/"],
        addresses: &[],
    },
    PoolDef {
        id: 69,
        name: "BCMonster",
        link: "https://www.bcmonster.com",
        slug: "bcmonster",
        tags: &["/BCMonster/"],
        addresses: &["1E18BNyobcoiejcDYAz5SjbrzifNDEpM88"],
    },
    PoolDef {
        id: 70,
        name: "1Hash",
        link: "https://www.1hash.com",
        slug: "1hash",
        tags: &["Mined by 1hash.com"],
        addresses: &["1F1xcRt8H8Wa623KqmkEontwAAVqDSAWCV"],
    },
    PoolDef {
        id: 71,
        name: "Bixin",
        link: "https://haopool.com",
        slug: "bixin",
        tags: &["/Bixin/", "/HaoBTC/", "HAOBTC"],
        addresses: &[
            "13hQVEstgo4iPQZv9C7VELnLWF7UWtF4Q3",
            "1KsFhYKLs8qb1GHqrPxHoywNQpet2CtP9t",
        ],
    },
    PoolDef {
        id: 72,
        name: "TATMAS Pool",
        link: "https://tmsminer.com",
        slug: "tatmaspool",
        tags: &["/ViaBTC/TATMAS Pool/"],
        addresses: &[],
    },
    PoolDef {
        id: 73,
        name: "ViaBTC",
        link: "https://viabtc.com",
        slug: "viabtc",
        tags: &["/ViaBTC/", "viabtc.com deploy"],
        addresses: &[],
    },
    PoolDef {
        id: 74,
        name: "ConnectBTC",
        link: "https://www.connectbtc.com",
        slug: "connectbtc",
        tags: &["/ConnectBTC - Home for Miners/"],
        addresses: &["1KPQkehgYAqwiC6UCcbojM3mbGjURrQJF2"],
    },
    PoolDef {
        id: 75,
        name: "BATPOOL",
        link: "https://www.batpool.com",
        slug: "batpool",
        tags: &["/BATPOOL/"],
        addresses: &["167ApWWxUSFQmz2jdz9xop3oAKdLejvMML"],
    },
    PoolDef {
        id: 76,
        name: "Waterhole",
        link: "https://btc.waterhole.io",
        slug: "waterhole",
        tags: &["/WATERHOLE.IO/"],
        addresses: &["1FLH1SoLv4U68yUERhDiWzrJn5TggMqkaZ"],
    },
    PoolDef {
        id: 77,
        name: "DCExploration",
        link: "https://dcexploration.cn",
        slug: "dcexploration",
        tags: &["/DCExploration/"],
        addresses: &[],
    },
    PoolDef {
        id: 78,
        name: "DCEX",
        link: "https://dcexploration.cn",
        slug: "dcex",
        tags: &["/DCEX/"],
        addresses: &[],
    },
    PoolDef {
        id: 79,
        name: "BTPOOL",
        link: "",
        slug: "btpool",
        tags: &["/BTPOOL/"],
        addresses: &[],
    },
    PoolDef {
        id: 80,
        name: "58COIN",
        link: "https://www.58coin.com",
        slug: "58coin",
        tags: &["/58coin.com/"],
        addresses: &["199EDJoCpqV672qESEkfFgEqNT1iR2gj3t"],
    },
    PoolDef {
        id: 81,
        name: "Bitcoin India",
        link: "https://bitcoin-india.org",
        slug: "bitcoinindia",
        tags: &["/Bitcoin-India/"],
        addresses: &[],
    },
    PoolDef {
        id: 82,
        name: "shawnp0wers",
        link: "https://www.brainofshawn.com",
        slug: "shawnp0wers",
        tags: &["--Nug--"],
        addresses: &[
            "12znnESiJ3bgCLftwwrg9wzQKN8fJtoBDa",
            "18HEMWFXM9UGPVZHUMdBPD3CMFWYn2NPRX",
        ],
    },
    PoolDef {
        id: 83,
        name: "PHash.IO",
        link: "https://phash.io",
        slug: "phashio",
        tags: &["/phash.cn/", "/phash.io/"],
        addresses: &[],
    },
    PoolDef {
        id: 84,
        name: "RigPool",
        link: "https://www.rigpool.com",
        slug: "rigpool",
        tags: &["/RigPool.com/"],
        addresses: &["1JpKmtspBJQVXK67DJP64eBJcAPhDvJ9Er"],
    },
    PoolDef {
        id: 85,
        name: "HAOZHUZHU",
        link: "https://haozhuzhu.com",
        slug: "haozhuzhu",
        tags: &["/haozhuzhu/"],
        addresses: &["19qa95rTbDziNCS9EexUbh2hVY4viUU9tt"],
    },
    PoolDef {
        id: 86,
        name: "7pool",
        link: "https://7pool.com",
        slug: "7pool",
        tags: &["/$Mined by 7pool.com/"],
        addresses: &["1JLc3JxvpdL1g5zoX8sKLP4BkJQiwnJftU"],
    },
    PoolDef {
        id: 87,
        name: "MiningKings",
        link: "https://miningkings.com",
        slug: "miningkings",
        tags: &["/mined by poopbut/"],
        addresses: &[
            "1ApE99VM5RJzMRRtwd2JMgmkGabtJqoMEz",
            "1EowSPumj9D9AMTpE64Jr7vT3PJDNopVcz",
            "1KGbsDDAgJN2HDNBjmMHp9828qATo5B9c9",
        ],
    },
    PoolDef {
        id: 88,
        name: "HashBX",
        link: "https://hashbx.io",
        slug: "hashbx",
        tags: &["/Mined by HashBX.io/"],
        addresses: &[],
    },
    PoolDef {
        id: 89,
        name: "DPOOL",
        link: "https://www.dpool.top",
        slug: "dpool",
        tags: &["/DPOOL.TOP/"],
        addresses: &["1ACAgPuFFidYzPMXbiKptSrwT74Dg8hq2v"],
    },
    PoolDef {
        id: 90,
        name: "Rawpool",
        link: "https://www.rawpool.com",
        slug: "rawpool",
        tags: &["/Rawpool.com/"],
        addresses: &[
            "1FbBbv5oYqFKwiPm4CAqvAy8345n8AQ74b",
            "35y82tEPDa2wm6tzkEacMG8GPPW7zbMj83",
            "3CLigLYNkrtoNgNcUwTaKoUSHCwr9W851W",
            "3QYvfQoG9Gs9Vfvbpw6947muSqhoGagvF6",
            "bc1q8ej2g5uxdsg0jwl0mpl606qfjxgkyv3p29yf37",
            "bc1qnnl503n04cqacpwvhr89qr70metxr79ht3n380",
            "bc1qru8mtv3e3u7ms6ecjmwgeakdakclemvhnw00q9",
            "bc1qwlrsvgtn99rqp3fgaxq6f6jkgms80rnej0a8tc",
        ],
    },
    PoolDef {
        id: 91,
        name: "haominer",
        link: "https://haominer.com",
        slug: "haominer",
        tags: &["/haominer/"],
        addresses: &[],
    },
    PoolDef {
        id: 92,
        name: "Helix",
        link: "",
        slug: "helix",
        tags: &["/Helix/"],
        addresses: &[],
    },
    PoolDef {
        id: 93,
        name: "Bitcoin-Ukraine",
        link: "https://bitcoin-ukraine.com.ua",
        slug: "bitcoinukraine",
        tags: &["/Bitcoin-Ukraine.com.ua/"],
        addresses: &[],
    },
    PoolDef {
        id: 94,
        name: "Poolin",
        link: "https://www.poolin.com",
        slug: "poolin",
        tags: &["/poolin.com", "/poolin/"],
        addresses: &[
            "14sA8jqYQgMRQV9zUtGFvpeMEw7YDn77SK",
            "17tUZLvy3X2557JGhceXRiij2TNYuhRr4r",
            "1E8CZo2S3CqWg1VZSJNFCTbtT8hZPuQ2kB",
            "1GNgwA8JfG7Kc8akJ8opdNWJUihqUztfPe",
            "36n452uGq1x4mK7bfyZR8wgE47AnBb2pzi",
            "3JQSigWTCHyBLRD979JWgEtWP5YiiFwcQB",
            "3KJrsjfg1dD6CrsTeHdHVH3KqMpvL2XWQn",
        ],
    },
    PoolDef {
        id: 95,
        name: "SecretSuperstar",
        link: "",
        slug: "secretsuperstar",
        tags: &["/SecretSuperstar/"],
        addresses: &[],
    },
    PoolDef {
        id: 96,
        name: "tigerpool.net",
        link: "",
        slug: "tigerpoolnet",
        tags: &["/tigerpool.net"],
        addresses: &[],
    },
    PoolDef {
        id: 97,
        name: "Sigmapool.com",
        link: "https://sigmapool.com",
        slug: "sigmapoolcom",
        tags: &["/Sigmapool.com/"],
        addresses: &["12cKiMNhCtBhZRUBCnYXo8A4WQzMUtYjmR"],
    },
    PoolDef {
        id: 98,
        name: "okpool.top",
        link: "https://www.okpool.top",
        slug: "okpooltop",
        tags: &["/www.okpool.top/"],
        addresses: &[],
    },
    PoolDef {
        id: 99,
        name: "Hummerpool",
        link: "https://www.hummerpool.com",
        slug: "hummerpool",
        tags: &["HummerPool", "Hummerpool"],
        addresses: &[],
    },
    PoolDef {
        id: 100,
        name: "Tangpool",
        link: "https://www.tangpool.com",
        slug: "tangpool",
        tags: &["/Tangpool/"],
        addresses: &["12Taz8FFXQ3E2AGn3ZW1SZM5bLnYGX4xR6"],
    },
    PoolDef {
        id: 101,
        name: "BytePool",
        link: "https://www.bytepool.com",
        slug: "bytepool",
        tags: &["/bytepool.com/"],
        addresses: &["39m5Wvn9ZqyhYmCYpsyHuGMt5YYw4Vmh1Z"],
    },
    PoolDef {
        id: 102,
        name: "SpiderPool",
        link: "https://www.spiderpool.com",
        slug: "spiderpool",
        tags: &["SpiderPool"],
        addresses: &[
            "125m2H43pwKpSZjLhMQHneuTwTJN5qRyYu",
            "38u1srayb1oybVB43UWKBJsrwJbdHGtPx2",
            "1BM1sAcrfV6d4zPKytzziu4McLQDsFC2Qc",
        ],
    },
    PoolDef {
        id: 103,
        name: "NovaBlock",
        link: "https://novablock.com",
        slug: "novablock",
        tags: &["/NovaBlock/"],
        addresses: &["3Bmb9Jig8A5kHdDSxvDZ6eryj3AXd3swuJ"],
    },
    PoolDef {
        id: 104,
        name: "MiningCity",
        link: "https://www.miningcity.com",
        slug: "miningcity",
        tags: &["MiningCity"],
        addresses: &["11wC5KcbgrWRBb43cwADdVrxgyF8mndVC"],
    },
    PoolDef {
        id: 105,
        name: "Binance Pool",
        link: "https://pool.binance.com",
        slug: "binancepool",
        tags: &["/Binance/", "binance"],
        addresses: &[
            "122pN8zvqTxJaA8fRY1PDBu4QYodqE5m2X",
            "16moWjUJVRnDQKqhoCdcszfJg9wzBdoTHw",
            "1DSh7vX6ed2cgTeKPwufV5i4hSi4pp373h",
            "1JvXhnHCi6XqcanvrZJ5s2Qiv4tsmm2UMy",
            "3L8Ck6bm3sve1vJGKo6Ht2k167YKSKi8TZ",
            "bc1qx9t2l3pyny2spqpqlye8svce70nppwtaxwdrp4",
            "3G7jcEELKh38L6kaSV8K35pTqsh5bgZW2D",
        ],
    },
    PoolDef {
        id: 106,
        name: "Minerium",
        link: "https://www.minerium.com",
        slug: "minerium",
        tags: &["/Mined in the USA by: /Minerium.com/", "/Minerium.com/"],
        addresses: &[],
    },
    PoolDef {
        id: 107,
        name: "Lubian.com",
        link: "https://www.lubian.com",
        slug: "lubiancom",
        tags: &["/Buffett/", "/lubian.com/"],
        addresses: &["34Jpa4Eu3ApoPVUKNTN2WeuXVVq1jzxgPi"],
    },
    PoolDef {
        id: 108,
        name: "OKKONG",
        link: "https://hash.okkong.com",
        slug: "okkong",
        tags: &["/hash.okkong.com/"],
        addresses: &["16JHXJ7M2MubWNX9grnqbjUqJ5PHwcCWw2"],
    },
    PoolDef {
        id: 109,
        name: "AAO Pool",
        link: "https://btc.tmspool.top",
        slug: "aaopool",
        tags: &["/AAOPOOL/"],
        addresses: &["12QVFmJH2b4455YUHkMpEnWLeRY3eJ4Jb5"],
    },
    PoolDef {
        id: 110,
        name: "EMCDPool",
        link: "https://pool.emcd.io",
        slug: "emcdpool",
        tags: &["/EMCD/", "/one_more_mcd/", "get___emcd", "emcd"],
        addresses: &["1BDbsWi3Mrcjp1wdop3PWFNCNZtu4R7Hjy"],
    },
    PoolDef {
        id: 111,
        name: "Foundry USA",
        link: "https://foundrydigital.com",
        slug: "foundryusa",
        tags: &["/2cDw/", "Foundry USA Pool"],
        addresses: &[
            "12KKDt4Mj7N5UAkQMN7LtPZMayenXHa8KL",
            "1FFxkVijzvUPUeHgkFjBk2Qw8j3wQY2cDw",
            "bc1qxhmdufsvnuaaaer4ynz88fspdsxq2h9e9cetdj",
            "bc1p8k4v4xuz55dv49svzjg43qjxq2whur7ync9tm0xgl5t4wjl9ca9snxgmlt",
            "bc1qtm7ye0wm085hhv88japwkalmwkt3amec5z9c7a3unv05tfg6y2pstr3xfz",
        ],
    },
    PoolDef {
        id: 112,
        name: "SBI Crypto",
        link: "https://sbicrypto.com",
        slug: "sbicrypto",
        tags: &["/SBICrypto.com Pool/", "SBI Crypto", "SBICrypto"],
        addresses: &[],
    },
    PoolDef {
        id: 113,
        name: "ArkPool",
        link: "https://www.arkpool.com",
        slug: "arkpool",
        tags: &["/ArkPool/"],
        addresses: &["1QEiAhdHdMhBgVbDM7zUXWGkNhgEEJ6uLd"],
    },
    PoolDef {
        id: 114,
        name: "PureBTC.COM",
        link: "https://purebtc.com",
        slug: "purebtccom",
        tags: &["/PureBTC.COM/"],
        addresses: &[],
    },
    PoolDef {
        id: 115,
        name: "MARA Pool",
        link: "https://marapool.com",
        slug: "marapool",
        tags: &[
            "MARA Pool",
            "MARA Made in USA",
            "mara_pool_sv2",
            "mara-pool-sv2",
            "mara_jdc_sv2",
            "Sv2/MARA",
        ],
        addresses: &[
            "15MdAHnkxt9TMC2Rj595hsg8Hnv693pPBB",
            "1A32KFEX7JNPmU1PVjrtiXRrTQcesT3Nf1",
            "32i1m6gNcSHwiPX9nfTNXVjme9j5DU8y5g",
        ],
    },
    PoolDef {
        id: 116,
        name: "KuCoinPool",
        link: "https://www.kucoin.com/mining-pool",
        slug: "kucoinpool",
        tags: &["KuCoinPool"],
        addresses: &["1ArTPjj6pV3aNRhLPjJVPYoxB98VLBzUmb"],
    },
    PoolDef {
        id: 117,
        name: "Entrust Charity Pool",
        link: "pool.entustus.org",
        slug: "entrustcharitypool",
        tags: &["Entrustus"],
        addresses: &[],
    },
    PoolDef {
        id: 118,
        name: "OKMINER",
        link: "https://okminer.com",
        slug: "okminer",
        tags: &["okminer.com/euz"],
        addresses: &["15xcAZ2HfaSwYbCV6GGbasBSAekBRRC5Q2"],
    },
    PoolDef {
        id: 119,
        name: "Titan",
        link: "https://titan.io",
        slug: "titan",
        tags: &["Titan.io"],
        addresses: &["14hLEtxozmmih6Gg5xrGZLfx51bEMj21NW"],
    },
    PoolDef {
        id: 120,
        name: "PEGA Pool",
        link: "https://www.pega-pool.com",
        slug: "pegapool",
        tags: &["/pegapool/"],
        addresses: &["1BGFwRzjCfRR7EvRHnzfHyFjGR8XiBDFKa"],
    },
    PoolDef {
        id: 121,
        name: "BTC Nuggets",
        link: "https://104.197.8.250",
        slug: "btcnuggets",
        tags: &[],
        addresses: &["1BwZeHJo7b7M2op7VDfYnsmcpXsUYEcVHm"],
    },
    PoolDef {
        id: 122,
        name: "CloudHashing",
        link: "https://cloudhashing.com",
        slug: "cloudhashing",
        tags: &[],
        addresses: &["1ALA5v7h49QT7WYLcRsxcXqXUqEqaWmkvw"],
    },
    PoolDef {
        id: 123,
        name: "digitalX Mintsy",
        link: "https://www.mintsy.co",
        slug: "digitalxmintsy",
        tags: &[],
        addresses: &["1NY15MK947MLzmPUa2gL7UgyR8prLh2xfu"],
    },
    PoolDef {
        id: 124,
        name: "Telco 214",
        link: "https://www.telco214.com",
        slug: "telco214",
        tags: &[],
        addresses: &[
            "13Sd8Y7nUao3z4bJFkZvCRXpFqHvLy49YY",
            "14M1pQ5KKeqmDrmqKyZEnaxAGJfBPrfWvQ",
            "18hvMLisvfc58PvA5rHH7NsLN9CV5ddB2x",
            "18ikmzPqk721ZNvWhDos1UL4H29w352Kj5",
            "1AsEJU4ht5wR7BzV6xsNQpwi5qRx4qH1ac",
            "1BUhwvF9oo3qkaSjjPpWrUzQxXNjkHdMZF",
            "1CNq2FAw6S5JfBiDkjkYJUVNQwjoeY4Zfi",
            "1DXRoTT67mCbhdHHL1it4J1xsSZHHnFxYR",
            "1GaKSh2t396nfSg5Ku2J3Yn1vfVsXrGuH5",
            "1LXWA3EEEwPixQcyFWXKX2hWHpkDoLknZW",
            "1MoYfV4U61wqTPTHCyedzFmvf2o3uys2Ua",
            "1P4B6rx1js8TaEDXvZvtrkiEb9XrJgMQ19",
        ],
    },
    PoolDef {
        id: 125,
        name: "BTC Pool Party",
        link: "https://btcpoolparty.com",
        slug: "btcpoolparty",
        tags: &[],
        addresses: &["1PmRrdp1YSkp1LxPyCfcmBHDEipG5X4eJB"],
    },
    PoolDef {
        id: 126,
        name: "Multipool",
        link: "https://www.multipool.us",
        slug: "multipool",
        tags: &[],
        addresses: &["1MeffGLauEj2CZ18hRQqUauTXb9JAuLbGw"],
    },
    PoolDef {
        id: 127,
        name: "transactioncoinmining",
        link: "https://sha256.transactioncoinmining.com",
        slug: "transactioncoinmining",
        tags: &[],
        addresses: &["1qtKetXKgqa7j1KrB19HbvfRiNUncmakk"],
    },
    PoolDef {
        id: 128,
        name: "BTCDig",
        link: "https://btcdig.com",
        slug: "btcdig",
        tags: &[],
        addresses: &["15MxzsutVroEE9XiDckLxUHTCDAEZgPZJi"],
    },
    PoolDef {
        id: 129,
        name: "Tricky's BTC Pool",
        link: "https://pool.wemine.uk",
        slug: "trickysbtcpool",
        tags: &[],
        addresses: &["1AePMyovoijxvHuKhTqWvpaAkRCF4QswC6"],
    },
    PoolDef {
        id: 130,
        name: "BTCMP",
        link: "https://www.btcmp.com",
        slug: "btcmp",
        tags: &[],
        addresses: &["1jKSjMLnDNup6NPgCjveeP9tUn4YpT94Y"],
    },
    PoolDef {
        id: 131,
        name: "Eobot",
        link: "https://eobot.com",
        slug: "eobot",
        tags: &[],
        addresses: &[
            "16GsNC3q6KgVXkUX7j7aPxSUdHrt1sN2yN",
            "1MPxhNkSzeTNTHSZAibMaS8HS1esmUL1ne",
        ],
    },
    PoolDef {
        id: 132,
        name: "UNOMP",
        link: "https://199.115.116.7:8925",
        slug: "unomp",
        tags: &[],
        addresses: &["1BRY8AD7vSNUEE75NjzfgiG18mWjGQSRuJ"],
    },
    PoolDef {
        id: 133,
        name: "Patels",
        link: "https://patelsminingpool.com",
        slug: "patels",
        tags: &[],
        addresses: &[
            "197miJmttpCt2ubVs6DDtGBYFDroxHmvVB",
            "19RE4mz2UbDxDVougc6GGdoT4x5yXxwFq2",
        ],
    },
    PoolDef {
        id: 134,
        name: "GoGreenLight",
        link: "https://www.gogreenlight.se",
        slug: "gogreenlight",
        tags: &[],
        addresses: &["18EPLvrs2UE11kWBB3ABS7Crwj5tTBYPoa"],
    },
    PoolDef {
        id: 135,
        name: "BitcoinIndia",
        link: "https://pool.bitcoin-india.org",
        slug: "bitcoinindia135",
        tags: &[],
        addresses: &["1AZ6BkCo4zgTuuLpRStJH8iNsehXTMp456"],
    },
    PoolDef {
        id: 136,
        name: "EkanemBTC",
        link: "https://ekanembtc.com",
        slug: "ekanembtc",
        tags: &[],
        addresses: &["1Cs5RT9SRk1hxsdzivAfkjesNmVVJqfqkw"],
    },
    PoolDef {
        id: 137,
        name: "CANOE",
        link: "https://www.canoepool.com",
        slug: "canoe",
        tags: &[],
        addresses: &["1Afcpc2FpPnREU6i52K3cicmHdvYRAH9Wo"],
    },
    PoolDef {
        id: 138,
        name: "tiger",
        link: "",
        slug: "tiger",
        tags: &[],
        addresses: &["1LsFmhnne74EmU4q4aobfxfrWY4wfMVd8w"],
    },
    PoolDef {
        id: 139,
        name: "1M1X",
        link: "",
        slug: "1m1x",
        tags: &[],
        addresses: &["1M1Xw2rczxkF3p3wiNHaTmxvbpZZ7M6vaa"],
    },
    PoolDef {
        id: 140,
        name: "Zulupool",
        link: "https://beta.zulupool.com/",
        slug: "zulupool",
        tags: &["ZULUPooL", "ZU_test"],
        addresses: &["1ZULUPooLEQfkrTgynLV4uHyMgQYx71ip"],
    },
    PoolDef {
        id: 141,
        name: "SECPOOL",
        link: "https://www.secpool.com",
        slug: "secpool",
        tags: &["SecPool"],
        addresses: &["3Awm3FNpmwrbvAFVThRUFqgpbVuqWisni9"],
    },
    PoolDef {
        id: 142,
        name: "OCEAN",
        link: "https://ocean.xyz/",
        slug: "ocean",
        tags: &["OCEAN.XYZ"],
        addresses: &["37dvwZZoT3D7RXpTCpN2yKzMmNs2i2Fd1n"],
    },
    PoolDef {
        id: 143,
        name: "WhitePool",
        link: "https://whitebit.com/mining-pool",
        slug: "whitepool",
        tags: &["WhitePool"],
        addresses: &["14VkxDwSAUWrzYTxV49HnYhKLWTJ3pCoUS"],
    },
    PoolDef {
        id: 144,
        name: "wiz",
        link: "https://wiz.biz/",
        slug: "wiz",
        tags: &["/@wiz/"],
        addresses: &[
            "1wizSAYSbuyXbt9d8JV8ytm5acqq2TorC",
            "tb1q548z58kqvwyjqwy8vc2ntmg33d7s2wyfv7ukq4",
        ],
    },
    PoolDef {
        id: 145,
        name: "mononaut",
        link: "https://twitter.com/mononautical",
        slug: "mononaut",
        tags: &["🐵🚀"],
        addresses: &["mjP97q5BWtdpdsJLkEJvQWgLe9zw4MMVU6"],
    },
    PoolDef {
        id: 146,
        name: "rijndael",
        link: "https://twitter.com/rot13maxi",
        slug: "rijndael",
        tags: &["rijndael's toaster"],
        addresses: &["tb1qg8zlznrvns9u46muxamxjh7sa8wry3vutzaujm"],
    },
    PoolDef {
        id: 147,
        name: "wk057",
        link: "",
        slug: "wk057",
        tags: &["wizkid057's block"],
        addresses: &["1WizkidqARMLvjGUpfDQFRcEbnHpL55kK"],
    },
    PoolDef {
        id: 148,
        name: "FutureBit Apollo Solo",
        link: "https://www.futurebit.io",
        slug: "futurebitapollosolo",
        tags: &["Apollo", "FutureBit", "/mined by a Solo FutureBit Apollo/"],
        addresses: &[],
    },
    PoolDef {
        id: 149,
        name: "emzy",
        link: "https://twitter.com/emzy",
        slug: "emzy",
        tags: &["Emzy was here."],
        addresses: &["tb1qmf7xdqc5nvzhturuzc46qtq5kywdf3p76cpq53"],
    },
    PoolDef {
        id: 150,
        name: "knorrium",
        link: "https://twitter.com/knorrium",
        slug: "knorrium",
        tags: &["knorrium"],
        addresses: &["tb1qtfqp4g7n7wc3sr6c2cuzsq62px4pfsxgsv2krx"],
    },
    PoolDef {
        id: 151,
        name: "Carbon Negative",
        link: "https://github.com/bitcoin-data/mining-pools/issues/48",
        slug: "carbonnegative",
        tags: &[],
        addresses: &[
            "33SAB6pzbhEGPbfY6NVgRDV7jVfspZ3A3Z",
            "3KZDwmJHB6QJ13QPXHaW7SS3yTESFPZoxb",
        ],
    },
    PoolDef {
        id: 152,
        name: "Portland.HODL",
        link: "",
        slug: "portlandhodl",
        tags: &["Portland.HODL"],
        addresses: &[],
    },
    PoolDef {
        id: 153,
        name: "Phoenix",
        link: "https://phoenixpool.com",
        slug: "phoenix",
        tags: &["/Phoenix/"],
        addresses: &[
            "37cGvBD4qufoZQHopGS7XstxRUzx5cNuy1",
            "bc1q2zcenaujmmdv8sqgf723cug4vjnphkvvf8zpst",
            "1Ld6okoaLNDbSnougAyQTrchxRn9ELnTJg",
        ],
    },
    PoolDef {
        id: 154,
        name: "Neopool",
        link: "https://neopool.com/",
        slug: "neopool",
        tags: &["/Neopool/"],
        addresses: &["1HCAb2h89bUinm6QZrAPpfbk4ySBrT2V4w"],
    },
    PoolDef {
        id: 155,
        name: "MaxiPool",
        link: "https://maxipool.org/",
        slug: "maxipool",
        tags: &["/MaxiPool/"],
        addresses: &["36r3YqAXWpyqNcczjCBdHrYZ3m8X56WDzx"],
    },
    PoolDef {
        id: 156,
        name: "DrDetroit",
        link: "https://x.com/bankhatin",
        slug: "drdetroit",
        tags: &["DrDetroit"],
        addresses: &["tb1qtcruplnz89xw5f86kw8sj7x9r23d5yffrysx2p"],
    },
    PoolDef {
        id: 157,
        name: "BitFuFuPool",
        link: "https://www.bitfufu.com/pool",
        slug: "bitfufupool",
        tags: &["/BitFuFu/"],
        addresses: &["3JP3zF7LoeoAotqkNGdvX5szUyNPwd937d"],
    },
    PoolDef {
        id: 158,
        name: "GDPool",
        link: "",
        slug: "gdpool",
        tags: &["Lucky pool", "GDPool"],
        addresses: &["1DnPPFQPrfyNTiHPXhDFyqNnW9T62GEhB1"],
    },
    PoolDef {
        id: 159,
        name: "Mining-Dutch",
        link: "https://www.mining-dutch.nl/",
        slug: "miningdutch",
        tags: &["/Mining-Dutch/"],
        addresses: &["1AfPSq5ZbqBaxU5QAayLQJMcXV8HZt92eq"],
    },
    PoolDef {
        id: 160,
        name: "Public Pool",
        link: "https://web.public-pool.io/",
        slug: "publicpool",
        tags: &["Public-Pool", "Public Pool on Umbrel"],
        addresses: &[],
    },
    PoolDef {
        id: 161,
        name: "Mining Squared",
        link: "https://pool.bsquared.network/",
        slug: "miningsquared",
        tags: &["MiningSquared", "BSquared Network", "/bsquared/"],
        addresses: &[
            "3GdjWJdkJhtkxRZ3Ns1LstaoHNMBW8XsvU",
            "3AvXzTUat4p6Qf6ZLnRNvB3mDLjp3fNmjJ",
        ],
    },
    PoolDef {
        id: 162,
        name: "Innopolis Tech",
        link: "https://innopolis.tech/",
        slug: "innopolistech",
        tags: &["Innopolis", "Innopolis.tech"],
        addresses: &["bc1q75t4wewkmf3l9qg097zvtlh05v5pdz6699kv8k"],
    },
    PoolDef {
        id: 163,
        name: "nymkappa",
        link: "https://github.com/nymkappa",
        slug: "nymkappa",
        tags: &["/@nymkappa/"],
        addresses: &["tb1qdyy39724wqnqqqduv6zxsf56s2ec9lgypxs59h"],
    },
    PoolDef {
        id: 164,
        name: "BTCLab",
        link: "https://btclab.dev/",
        slug: "btclab",
        tags: &["BTCLab", "BTCLab.dev"],
        addresses: &[],
    },
    PoolDef {
        id: 165,
        name: "Parasite",
        link: "https://parasite.space",
        slug: "parasite",
        tags: &["parasite"],
        addresses: &[],
    },
    PoolDef {
        id: 166,
        name: "RedRock Pool",
        link: "https://redrock.pro/",
        slug: "redrockpool",
        tags: &["RedRock"],
        addresses: &["3554kSaWNnP3B49Xyybert7gmxq2YSnfnx"],
    },
    PoolDef {
        id: 167,
        name: "Est3lar",
        link: "https://est3lar.io",
        slug: "est3lar",
        tags: &["/Est3lar/", "est3lar", "Est3lar", "EST3LAR"],
        addresses: &["34qGNFx6uQv6SzjYPbYVWtjvuy5DSGugt8"],
    },
    PoolDef {
        id: 168,
        name: "Braiins Solo",
        link: "https://solo.braiins.com",
        slug: "braiinssolo",
        tags: &["/braiinssolo/"],
        addresses: &[],
    },
    PoolDef {
        id: 169,
        name: "SoloPool.com",
        link: "https://solopool.com",
        slug: "solopoolcom",
        tags: &["/Mined @ SoloPool.Com/"],
        addresses: &["bc1qreaftg3lr53nv84dnxhcvchmswevzlp9tdj2jd"],
    },
    PoolDef {
        id: 170,
        name: "Noderunners",
        link: "https://pool.noderunners.network",
        slug: "noderunners",
        tags: &["/Noderunners/"],
        addresses: &[],
    },
    PoolDef {
        id: 171,
        name: "DMND",
        link: "https://www.dmnd.work/",
        slug: "dmnd",
        tags: &["/DMND/"],
        addresses: &[],
    },
    PoolDef {
        id: 172,
        name: "TrustPool",
        link: "https://trustpool.cc",
        slug: "trustpool",
        tags: &["/trustpool/"],
        addresses: &[],
    },
    PoolDef {
        id: 173,
        name: "2Miners",
        link: "https://2miners.com",
        slug: "2miners",
        tags: &["2Miners"],
        addresses: &[],
    },
];

/// Lookup by URL slug (`foundryusa`, `antpool`, …). `"unknown"` is not in the table.
pub fn pool_by_slug(slug: &str) -> Option<&'static PoolDef> {
    POOLS.iter().find(|p| p.slug == slug)
}

/// All known slugs, stable order (table order).
pub fn known_slugs() -> Vec<&'static str> {
    POOLS.iter().map(|p| p.slug).collect()
}

/// Match ASCII/UTF-8 coinbase script against pool tags (longest tag wins).
pub fn match_coinbase(script_sig: &[u8]) -> Option<&'static PoolDef> {
    match_haystack(&String::from_utf8_lossy(script_sig))
}

/// Match coinbase script tags, then exact payout addresses (base58/bech32 strings).
pub fn match_pool(script_sig: &[u8], payout_addresses: &[&str]) -> Option<&'static PoolDef> {
    if let Some(p) = match_coinbase(script_sig) {
        return Some(p);
    }
    for addr in payout_addresses {
        if addr.is_empty() {
            continue;
        }
        if let Some(p) = POOLS.iter().find(|p| p.addresses.contains(addr)) {
            return Some(p);
        }
    }
    None
}

fn match_haystack(hay: &str) -> Option<&'static PoolDef> {
    let hay_l = hay.to_ascii_lowercase();
    let mut best: Option<(&'static PoolDef, usize)> = None;
    for pool in POOLS {
        for tag in pool.tags {
            if tag.is_empty() {
                continue;
            }
            let hit = if tag.bytes().all(|b| b.is_ascii()) {
                hay_l.contains(&tag.to_ascii_lowercase())
            } else {
                hay.contains(tag)
            };
            if hit {
                let len = tag.len();
                if best.map(|(_, l)| len > l).unwrap_or(true) {
                    best = Some((pool, len));
                }
            }
        }
    }
    best.map(|(p, _)| p)
}

/// Catalog row for GET /v1/mining/pools (no interval).
pub fn catalog_json() -> Vec<serde_json::Value> {
    POOLS
        .iter()
        .map(|p| {
            serde_json::json!({
                "name": p.name,
                "slug": p.slug,
                "unique_id": p.id,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foundry_tag_matches() {
        let p = match_coinbase(b"/Foundry USA Pool #dropgold/").expect("foundry");
        assert_eq!(p.slug, "foundryusa");
        assert_eq!(p.name, "Foundry USA");
    }

    #[test]
    fn unknown_script_is_none() {
        assert!(match_coinbase(b"just a random miner script").is_none());
    }

    #[test]
    fn longest_tag_wins_tatmas_over_viabtc() {
        let p = match_coinbase(b"/ViaBTC/TATMAS Pool/").expect("tatmas");
        assert_eq!(p.slug, "tatmaspool");
    }

    #[test]
    fn f2pool_unicode_tag() {
        let p = match_coinbase("七彩神仙鱼".as_bytes());
        assert!(p.is_some());
        assert_eq!(p.unwrap().slug, "f2pool");
    }

    #[test]
    fn address_match() {
        let p = match_pool(b"", &["bc1qxhmdufsvnuaaaer4ynz88fspdsxq2h9e9cetdj"]);
        assert!(p.is_some());
        assert_eq!(p.unwrap().slug, "foundryusa");
    }

    #[test]
    fn slug_lookup() {
        assert!(pool_by_slug("antpool").is_some());
        assert!(pool_by_slug("not-a-real-pool-slug").is_none());
    }

    #[test]
    fn catalog_nonempty() {
        let c = catalog_json();
        assert!(!c.is_empty());
        assert!(c[0].get("unique_id").is_some());
        assert!(c[0].get("slug").is_some());
    }
}
