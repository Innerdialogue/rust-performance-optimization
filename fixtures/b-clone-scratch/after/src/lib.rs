//! Selects the paths of failing HTTP requests.

/// One recorded HTTP request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// HTTP method, for example `"GET"`.
    pub method: String,
    /// Request path.
    pub path: String,
    /// Response status code.
    pub status: u16,
}

/// Returns the paths of requests that failed with a `5xx` status, in input
/// order. `OPTIONS` requests are never reported.
pub fn failing_paths(requests: &[Request]) -> Vec<String> {
    // Borrow the fields for inspection; allocate an owned `String` only for
    // each path that is actually reported.
    requests
        .iter()
        .filter(|request| request.status >= 500 && request.method != "OPTIONS")
        .map(|request| request.path.clone())
        .collect()
}
