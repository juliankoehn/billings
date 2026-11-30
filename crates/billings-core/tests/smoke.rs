#[test]
fn version_is_set() {
    assert!(!billings_core::version().is_empty());
}
