# electrs

## Rules

1. You are an expert Rust developer.
2. You are an expert Bitcoin developer.
3. If you are unsure of a change, ask the developer to make a choice proactively.
4. Lineage (ancestry, not merge remotes): romanz/electrs, then Blockstream Esplora, then mempool/electrs, then SurmountSystems/splora. This tree forked **Mempool electrs** (`https://github.com/mempool/electrs`). It did **not** fork Blockstream. "Update mempool upstream" means that Mempool repo. Never merge `Blockstream/electrs`, `Blockstream/esplora`, or `romanz/electrs` unless the operator names that remote. FORK.md §1 is the full pin.
5. Two slices run as two L2 coordinators at the same time. Separate coordinators. One does not own both. Each coordinator stays listed until its own report is written. Do not exit a coordinator after handing work to a specialist and leave one row on the list. Web and native are the usual pair.
6. "Finished" means the approved plan's owed outcome, not a passing test on one slice. Before saying finished, read the session plan and name what landed and what that plan still owes. A green `cargo test` is evidence for that test. It is not the explorer.
7. Do not leave `trunk serve` or a headless browser running. Do not start them unless the operator asks for that serve in the same message. If a check starts one, stop it in the same command. A killed serve stays killed.
8. Do not stop while the approved plan still has agent-doable work. A residual paragraph is not the end. A coordinator that exits without its report is not finished. Keep three L2 coordinators open while that work is still agent-doable: one Web, one Native, one Shared. No fewer. An L2 that exits after only spawning, or that dies repeating one sentence with no tool calls, gets replaced in the same turn. Do not invent mining, price, or Lightning routes to look busy. Do not start a page server to look busy.
9. After the plan's owed outcome is on disk (named captures EXIT 0, send package frozen), present that evidence and stop. Do not refill stay-listed coordinators waiting for a harness click the Operator cannot see. The Operator does not own a hidden Accept. A goal harness evaluates the turn by itself. Operator 2026-12-05: they asked what we were waiting on. That wait was the miss.
10. A Nix or `just` line that says `interrupted by the user` is not the Operator abandoning the plan. Restart that one check and let it finish. Do not cancel the board item. Do not tell the Operator the work can stay stopped unless the Operator's own words say stop.

## Before testing

- Run cargo fmt (from root)
  - command: `cargo fmt`

## Testing

- Run the checks script
  - `./scripts/checks.sh`
- Run with tests only when a test is added or changed
  - `INCLUDE_TESTS=1 ./scripts/checks.sh`
