use rayon::prelude::*;

#[cfg(not(feature = "liquid"))]
use bitcoin::consensus::encode::Decodable;
#[cfg(feature = "liquid")]
use elements::encode::{Decodable, deserialize};

use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;
use std::thread;

use crate::chain::{Block, BlockHash, BlockSizeCompat, Network};
use crate::daemon::Daemon;
use crate::errors::*;
use crate::util::{HeaderEntry, SyncChannel, spawn_thread};
use crate::xbt_header::XBT_EXTRA_BYTES;

/// Extra 84 bytes after the 80-byte prefix of an XBT v2 header.
type XbtExtra = [u8; XBT_EXTRA_BYTES];

/// One parsed blk.dat row: block, recorded size, optional XBT v2 extra bytes.
type FetchedBlockRow = (Block, u32, Option<XbtExtra>);

#[derive(Clone, Copy, Debug)]
pub enum FetchFrom {
    Bitcoind,
    BlkFiles,
}

pub fn start_fetcher(
    from: FetchFrom,
    daemon: &Daemon,
    new_headers: Vec<HeaderEntry>,
) -> Result<Fetcher<Vec<BlockEntry>>> {
    let fetcher = match from {
        FetchFrom::Bitcoind => bitcoind_fetcher,
        FetchFrom::BlkFiles => blkfiles_fetcher,
    };
    fetcher(daemon, new_headers)
}

pub struct BlockEntry {
    pub block: Block,
    pub entry: HeaderEntry,
    pub size: u32,
}

pub struct SequentialFetcher<T> {
    fetcher: Box<dyn FnOnce() -> Vec<Vec<T>>>,
}

impl<T> SequentialFetcher<T> {
    fn from<F: FnOnce() -> Vec<Vec<T>> + 'static>(pre_func: F) -> Self {
        SequentialFetcher {
            fetcher: Box::new(pre_func),
        }
    }

    pub fn map<FN>(self, mut func: FN)
    where
        FN: FnMut(Vec<T>),
    {
        for item in (self.fetcher)() {
            func(item);
        }
    }
}

pub fn bitcoind_sequential_fetcher(
    daemon: &Daemon,
    new_headers: Vec<HeaderEntry>,
) -> Result<SequentialFetcher<BlockEntry>> {
    let daemon = daemon.reconnect()?;
    Ok(SequentialFetcher::from(move || {
        new_headers
            .chunks(100)
            .map(|entries| {
                let blockhashes: Vec<BlockHash> = entries.iter().map(|e| *e.hash()).collect();
                let blocks = daemon
                    .getblocks(&blockhashes)
                    .expect("failed to get blocks from bitcoind");
                assert_eq!(blocks.len(), entries.len());
                let block_entries: Vec<BlockEntry> = blocks
                    .into_iter()
                    .zip(entries)
                    .map(|(block, entry)| BlockEntry {
                        entry: entry.clone(), // TODO: remove this clone()
                        size: indexed_block_size(&block, entry.xbt_extra()),
                        block,
                    })
                    .collect();
                assert_eq!(block_entries.len(), entries.len());
                block_entries
            })
            .collect()
    }))
}

pub struct Fetcher<T> {
    receiver: crossbeam_channel::Receiver<T>,
    thread: thread::JoinHandle<()>,
}

impl<T> Fetcher<T> {
    fn from(receiver: crossbeam_channel::Receiver<T>, thread: thread::JoinHandle<()>) -> Self {
        Fetcher { receiver, thread }
    }

    pub fn map<F>(self, mut func: F)
    where
        F: FnMut(T),
    {
        for item in self.receiver {
            func(item);
        }
        self.thread.join().expect("fetcher thread panicked")
    }
}

fn bitcoind_fetcher(
    daemon: &Daemon,
    new_headers: Vec<HeaderEntry>,
) -> Result<Fetcher<Vec<BlockEntry>>> {
    if let Some(tip) = new_headers.last() {
        debug!("{:?} ({} left to index)", tip, new_headers.len());
    };
    let daemon = daemon.reconnect()?;
    let chan = SyncChannel::new(1);
    let sender = chan.sender();
    Ok(Fetcher::from(
        chan.into_receiver(),
        spawn_thread("bitcoind_fetcher", move || {
            for entries in new_headers.chunks(100) {
                let blockhashes: Vec<BlockHash> = entries.iter().map(|e| *e.hash()).collect();
                let blocks = daemon
                    .getblocks(&blockhashes)
                    .expect("failed to get blocks from bitcoind");
                assert_eq!(blocks.len(), entries.len());
                let block_entries: Vec<BlockEntry> = blocks
                    .into_iter()
                    .zip(entries)
                    .map(|(block, entry)| BlockEntry {
                        entry: entry.clone(), // TODO: remove this clone()
                        size: indexed_block_size(&block, entry.xbt_extra()),
                        block,
                    })
                    .collect();
                assert_eq!(block_entries.len(), entries.len());
                sender
                    .send(block_entries)
                    .expect("failed to send fetched blocks");
            }
        }),
    ))
}

fn blkfiles_fetcher(
    daemon: &Daemon,
    new_headers: Vec<HeaderEntry>,
) -> Result<Fetcher<Vec<BlockEntry>>> {
    let magic = daemon.magic();
    let network = daemon.network();
    let blk_files = daemon.list_blk_files()?;

    let chan = SyncChannel::new(1);
    let sender = chan.sender();

    let mut entry_map: HashMap<BlockHash, HeaderEntry> =
        new_headers.into_iter().map(|h| (*h.hash(), h)).collect();

    let parser = blkfiles_parser(blkfiles_reader(blk_files), magic, network);
    Ok(Fetcher::from(
        chan.into_receiver(),
        spawn_thread("blkfiles_fetcher", move || {
            parser.map(|sizedblocks| {
                let block_entries: Vec<BlockEntry> = sizedblocks
                    .into_iter()
                    .filter_map(|(block, size, extra)| {
                        let blockhash = indexed_block_hash(&block, extra.as_ref());
                        entry_map
                            .remove(&blockhash)
                            .map(|entry| BlockEntry { block, entry, size })
                            .or_else(|| {
                                trace!("skipping block {}", blockhash);
                                None
                            })
                    })
                    .collect();
                trace!("fetched {} blocks", block_entries.len());
                sender
                    .send(block_entries)
                    .expect("failed to send blocks entries from blk*.dat files");
            });
            if !entry_map.is_empty() {
                panic!(
                    "failed to index {} blocks from blk*.dat files",
                    entry_map.len()
                )
            }
        }),
    ))
}

fn blkfiles_reader(blk_files: Vec<PathBuf>) -> Fetcher<Vec<u8>> {
    let chan = SyncChannel::new(1);
    let sender = chan.sender();
    let xor_key = blk_files.first().and_then(|p| {
        let xor_file = p
            .parent()
            .expect("blk.dat files must exist in a directory")
            .join("xor.dat");
        if xor_file.exists() {
            Some(fs::read(xor_file).expect("xor.dat exists"))
        } else {
            None
        }
    });

    Fetcher::from(
        chan.into_receiver(),
        spawn_thread("blkfiles_reader", move || {
            for path in blk_files {
                trace!("reading {:?}", path);
                let mut blob = fs::read(&path)
                    .unwrap_or_else(|e| panic!("failed to read {:?}: {:?}", path, e));

                // If the xor.dat exists. Use it to decrypt the block files.
                if let Some(xor_key) = &xor_key {
                    for (&key, byte) in xor_key.iter().cycle().zip(blob.iter_mut()) {
                        *byte ^= key;
                    }
                }

                sender
                    .send(blob)
                    .unwrap_or_else(|_| panic!("failed to send {:?} contents", path));
            }
        }),
    )
}

fn blkfiles_parser(
    blobs: Fetcher<Vec<u8>>,
    magic: u32,
    network: Network,
) -> Fetcher<Vec<FetchedBlockRow>> {
    let chan = SyncChannel::new(1);
    let sender = chan.sender();

    Fetcher::from(
        chan.into_receiver(),
        spawn_thread("blkfiles_parser", move || {
            blobs.map(|blob| {
                trace!("parsing {} bytes", blob.len());
                let blocks =
                    parse_blocks(blob, magic, network).expect("failed to parse blk*.dat file");
                sender
                    .send(blocks)
                    .expect("failed to send blocks from blk*.dat file");
            });
        }),
    )
}

fn parse_blocks(blob: Vec<u8>, magic: u32, network: Network) -> Result<Vec<FetchedBlockRow>> {
    let mut cursor = Cursor::new(&blob);
    let mut slices = vec![];
    let max_pos = blob.len() as u64;

    while cursor.position() < max_pos {
        let offset = cursor.position();
        match u32::consensus_decode(&mut cursor) {
            Ok(value) => {
                if magic != value {
                    cursor.set_position(offset + 1);
                    continue;
                }
            }
            Err(_) => break, // EOF
        };
        let block_size = u32::consensus_decode(&mut cursor).chain_err(|| "no block size")?;
        let start = cursor.position();
        let end = start + block_size as u64;

        // If Core's WriteBlockToDisk ftell fails, only the magic bytes and size will be written
        // and the block body won't be written to the blk*.dat file.
        // Since the first 4 bytes should contain the block's version, we can skip such blocks
        // by peeking the cursor (and skipping previous `magic` and `block_size`).
        match u32::consensus_decode(&mut cursor) {
            Ok(value) => {
                if magic == value {
                    cursor.set_position(start);
                    continue;
                }
            }
            Err(_) => break, // EOF
        }
        slices.push((&blob[start as usize..end as usize], block_size));
        cursor.set_position(end);
    }

    Ok(super::THREAD_POOL.install(|| {
        slices
            .into_par_iter()
            .map(|(slice, size)| {
                let (block, extra) = decode_blk_slice(network, slice);
                (block, size, extra)
            })
            .collect()
    }))
}

fn indexed_block_size(block: &Block, extra: Option<&XbtExtra>) -> u32 {
    (block.get_block_size() as u32).saturating_add(extra.map(|e| e.len() as u32).unwrap_or(0))
}

fn indexed_block_hash(block: &Block, extra: Option<&XbtExtra>) -> BlockHash {
    #[cfg(not(feature = "liquid"))]
    {
        crate::util::header_hash_with_extra(&block.header, extra)
    }
    #[cfg(feature = "liquid")]
    {
        let _ = extra;
        block.block_hash()
    }
}

fn decode_blk_slice(network: Network, slice: &[u8]) -> (Block, Option<XbtExtra>) {
    #[cfg(not(feature = "liquid"))]
    {
        crate::util::decode_indexed_block(network, slice).expect("failed to parse Block")
    }
    #[cfg(feature = "liquid")]
    {
        let _ = network;
        (deserialize(slice).expect("failed to parse Block"), None)
    }
}
