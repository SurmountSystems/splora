//! Block and transaction lists recover after a failed request.
//!
//! mempool 43745c6 / #7020: a failed block-tx page left `transactionsError`
//! set, so "Error loading data." stayed after later pages loaded. A new
//! request now clears that error. A failed `GET /txs/outspends` is caught
//! inside the inner request so the outer subscription stays alive and a
//! later batch still gets spent/unspent data. This is not an RBF cache
//! lookup. RBF routes stay unserved.

fn later_block_page() -> [&'static str; 2] {
    [
        "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
        "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
    ]
}

fn listed_txids() -> [&'static str; 2] {
    [
        "1111111111111111111111111111111111111111111111111111111111111111",
        "2222222222222222222222222222222222222222222222222222222222222222",
    ]
}

fn later_txids() -> [&'static str; 2] {
    [
        "3333333333333333333333333333333333333333333333333333333333333333",
        "4444444444444444444444444444444444444444444444444444444444444444",
    ]
}

#[test]
fn block_and_transaction_lists_recover_after_a_failed_request() {
    let later_block = later_block_page();
    let listed = listed_txids();
    let later = later_txids();
    let recovered =
        splora_frontend_shared::block_and_transaction_lists_recover_after_a_failed_request(
            &later_block,
            &listed,
            &later,
        );

    assert_eq!(
        recovered.block_error_after_failure,
        Some("Error loading data."),
        "failed GET /block/:hash/txs leaves the block-tx error banner"
    );
    assert!(
        recovered.block_txids_after_failure.is_empty(),
        "catchError on the block-tx request yields an empty list"
    );

    assert_eq!(
        recovered.block_error_after_recovery, None,
        "a later page request clears transactionsError before fetching"
    );
    assert_eq!(
        recovered.block_txids_after_recovery, later_block,
        "the later successful block-tx page is the visible list"
    );

    assert_eq!(
        recovered.tx_list_after_failed_outspends, listed,
        "failed GET /txs/outspends does not drop transactions already on the list"
    );
    assert_eq!(
        recovered.later_txids_with_outspends, later,
        "inner catchError keeps the subscription so a later batch still gets outspends"
    );
}
