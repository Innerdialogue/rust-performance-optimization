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
    let mut failures = Vec::new();
    for request in requests {
        // Avoidable clones: both owned copies are dropped at the end of the
        // loop iteration, and `path` is cloned even for requests that pass.
        let method = request.method.clone();
        let path = request.path.clone();
        if request.status >= 500 && method != "OPTIONS" {
            failures.push(path);
        }
    }
    failures
}
