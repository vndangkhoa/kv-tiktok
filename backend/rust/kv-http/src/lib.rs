//! Shared HTTP client facade for `kv-tiktok`.

#![forbid(unsafe_code)]

pub use reqwest;

#[cfg(test)]
mod tests {
    #[test]
    fn client_builds() {
        let client = reqwest::Client::builder().build();
        assert!(client.is_ok());
    }
}
