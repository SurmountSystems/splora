// Shared indexer body is src/bin/electrs_main.rs (not a [[bin]] path).
#[path = "electrs_main.rs"]
mod electrs_main;

fn main() {
    electrs_main::run();
}
