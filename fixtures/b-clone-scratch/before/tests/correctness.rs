use perf_b_request_filter::{failing_paths, Request};

fn req(method: &str, path: &str, status: u16) -> Request {
    Request {
        method: method.to_string(),
        path: path.to_string(),
        status,
    }
}

#[test]
fn empty_input_returns_no_paths() {
    assert!(failing_paths(&[]).is_empty());
}

#[test]
fn reports_only_5xx_paths_in_input_order() {
    let requests = [
        req("GET", "/a", 200),
        req("POST", "/b", 500),
        req("GET", "/c", 404),
        req("PUT", "/d", 503),
        req("GET", "/e", 599),
        req("GET", "/f", 499),
    ];
    assert_eq!(failing_paths(&requests), vec!["/b", "/d", "/e"]);
}

#[test]
fn skips_options_requests_even_when_failing() {
    let requests = [
        req("OPTIONS", "/preflight", 500),
        req("options", "/lower", 500),
        req("DELETE", "/gone", 502),
    ];
    assert_eq!(failing_paths(&requests), vec!["/lower", "/gone"]);
}

#[test]
fn keeps_repeated_paths_and_unicode_paths() {
    let requests = [
        req("GET", "/dup", 500),
        req("GET", "/dup", 500),
        req("GET", "/café/東京", 504),
    ];
    assert_eq!(failing_paths(&requests), vec!["/dup", "/dup", "/café/東京"]);
}

#[test]
fn does_not_modify_the_input() {
    let requests = vec![req("GET", "/a", 500), req("GET", "/b", 200)];
    let snapshot = requests.clone();
    let _ = failing_paths(&requests);
    assert_eq!(requests, snapshot);
}
