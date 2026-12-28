//! Empty graphs child redirects through the shared mempool target.

#[test]
fn graphs_empty_child_redirects_to_mempool() {
    assert_eq!(
        splora_web::paint_graphs_empty_child_redirects_to_mempool(),
        splora_frontend_shared::graphs_empty_child_redirects_to_mempool()
    );
}
