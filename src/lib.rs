#![recursion_limit = "1024"]

extern crate rocksdb;

#[macro_use]
extern crate arrayref;
#[macro_use]
extern crate error_chain;
#[macro_use]
extern crate log;
#[macro_use]
extern crate serde_derive;
#[macro_use]
extern crate serde_json;

#[macro_use]
extern crate lazy_static;

pub mod auth;
pub mod chain;
pub mod checkpoint;
pub mod config;
pub mod daemon;
pub mod electrum;
pub mod errors;
pub mod health;
pub mod host_safety;
pub mod http_front;
pub mod http_types;
pub mod metadata;
pub mod metrics;
pub mod mwck;
pub mod new_index;
pub mod postgres_metadata;
pub mod queue;
pub mod rest;
pub mod signal;
pub mod util;

#[cfg(feature = "liquid")]
pub mod elements;
