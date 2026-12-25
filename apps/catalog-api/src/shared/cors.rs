use axum::http::{HeaderValue, Uri};

/// Parse an explicit comma-separated allowlist; never expand to wildcard origins.
pub fn parse_origins(value: &str) -> Option<Vec<HeaderValue>> {
    value
        .split(',')
        .map(|origin| {
            let origin = origin.trim();
            let uri = origin.parse::<Uri>().ok()?;
            if !matches!(uri.scheme_str(), Some("http" | "https"))
                || uri.authority().is_none()
                || uri.authority()?.as_str().contains('@')
                || !uri.path_and_query().is_none_or(|path| path.as_str() == "/")
            {
                return None;
            }
            HeaderValue::from_str(origin.trim_end_matches('/')).ok()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parse_origins;

    #[test]
    fn parses_explicit_origins_and_normalizes_trailing_slash() {
        let origins =
            parse_origins("http://127.0.0.1:8080, http://localhost:8080/")
                .unwrap();
        assert_eq!(origins.len(), 2);
        assert_eq!(origins[1], "http://localhost:8080");
    }

    #[test]
    fn rejects_invalid_members_including_wildcards() {
        for value in [
            "",
            "*",
            "http://localhost:8080,",
            "http://localhost/path",
            "https://user@example.com",
            "http://localhost:8080,invalid",
        ] {
            assert!(parse_origins(value).is_none(), "{value}");
        }
    }
}
