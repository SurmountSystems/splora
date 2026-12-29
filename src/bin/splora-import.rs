// SPDX-License-Identifier: Unlicense
//! Operator-only localhost CLI for the npub approval queue.
//! Never restarts or kills splora. PostgreSQL is the living store.
//!
//! Usage:
//!   splora-import approve --postgres-url <conninfo> <npub>
//!   splora-import reject --postgres-url <conninfo> <npub>
//!   splora-import remove --postgres-url <conninfo> <npub>
//! Files-backend:
//!   splora-import approve --queue <path> --allowlist <path> <npub>
//!   splora-import reject --queue <path> <npub>
//!   splora-import remove --allowlist <path> <npub>

use clap::ArgMatches;
use electrs::postgres_metadata::PostgresMetadata;
use electrs::queue::{
    QueueError, approve, approve_postgres, import_cli_app, reject, reject_postgres, remove_npub,
    remove_postgres,
};
use std::path::Path;
use std::process;

fn main() {
    let matches = import_cli_app().get_matches();
    let result = dispatch(&matches);

    if let Err(e) = result {
        eprintln!("{}", e);
        process::exit(1);
    }
}

fn pg_from(m: &ArgMatches) -> Result<Option<PostgresMetadata>, QueueError> {
    match m.get_one::<String>("postgres-url") {
        Some(url) => PostgresMetadata::connect(url)
            .map(Some)
            .map_err(|e| QueueError::Io(e.to_string())),
        None => Ok(None),
    }
}

fn dispatch(matches: &ArgMatches) -> Result<(), QueueError> {
    if let Some(m) = matches.subcommand_matches("approve") {
        if let Some(pg) = pg_from(m)? {
            approve_postgres(&pg, m.get_one::<String>("npub").unwrap())
        } else {
            approve(
                Path::new(m.get_one::<String>("queue").unwrap()),
                Path::new(m.get_one::<String>("allowlist").unwrap()),
                m.get_one::<String>("npub").unwrap(),
            )
        }
    } else if let Some(m) = matches.subcommand_matches("reject") {
        if let Some(pg) = pg_from(m)? {
            reject_postgres(&pg, m.get_one::<String>("npub").unwrap())
        } else {
            reject(
                Path::new(m.get_one::<String>("queue").unwrap()),
                m.get_one::<String>("npub").unwrap(),
            )
        }
    } else if let Some(m) = matches.subcommand_matches("remove") {
        if let Some(pg) = pg_from(m)? {
            remove_postgres(&pg, m.get_one::<String>("npub").unwrap())
        } else {
            remove_npub(
                Path::new(m.get_one::<String>("allowlist").unwrap()),
                m.get_one::<String>("npub").unwrap(),
            )
        }
    } else {
        eprintln!("usage: splora-import <approve|reject|remove> ...");
        process::exit(2);
    }
}
