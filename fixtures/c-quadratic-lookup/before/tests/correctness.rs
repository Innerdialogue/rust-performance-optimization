use perf_c_missing_skus::{missing_skus, Sku};

fn skus(ids: &[u32]) -> Vec<Sku> {
    ids.iter().copied().map(Sku).collect()
}

#[test]
fn empty_inputs_return_nothing() {
    assert!(missing_skus(&[], &[]).is_empty());
    assert!(missing_skus(&[], &skus(&[1, 2])).is_empty());
}

#[test]
fn everything_is_missing_when_nothing_is_stocked() {
    assert_eq!(missing_skus(&skus(&[3, 1, 2]), &[]), skus(&[3, 1, 2]));
}

#[test]
fn nothing_is_missing_when_all_requested_are_stocked() {
    assert!(missing_skus(&skus(&[2, 1]), &skus(&[1, 2, 3])).is_empty());
}

#[test]
fn keeps_request_order_not_sorted_order() {
    let requested = skus(&[9, 4, 7, 1]);
    let stocked = skus(&[4, 1]);
    assert_eq!(missing_skus(&requested, &stocked), skus(&[9, 7]));
}

#[test]
fn reports_repeated_missing_requests_once_at_first_position() {
    let requested = skus(&[5, 8, 5, 6, 8, 5]);
    let stocked = skus(&[6]);
    assert_eq!(missing_skus(&requested, &stocked), skus(&[5, 8]));
}

#[test]
fn duplicate_stock_entries_do_not_change_the_result() {
    let requested = skus(&[1, 2, 3]);
    let stocked = skus(&[2, 2, 2]);
    assert_eq!(missing_skus(&requested, &stocked), skus(&[1, 3]));
}
