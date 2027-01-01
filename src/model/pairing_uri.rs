use url::Url;

/// The QR code the web page shows under Settings › Apps › Pair a phone:
/// `downtify://pair?url=<base URL>&sid=<server_id>&code=<code>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairingPayload {
    pub base_url: String,
    pub server_id: String,
    pub code: String,
}

impl PairingPayload {
    /// The payload in `text`, or None when it isn't a Downtify pairing code.
    pub fn parse(text: &str) -> Option<PairingPayload> {
        let url = Url::parse(text.trim()).ok()?;
        if !url.scheme().eq_ignore_ascii_case("downtify") || !url.host_str()?.eq_ignore_ascii_case("pair") {
            return None;
        }
        let mut raw_url = None;
        let mut sid = String::new();
        let mut code = String::new();
        for (k, v) in url.query_pairs() {
            match k.as_ref() {
                "url" => raw_url = Some(v.into_owned()),
                "sid" => sid = v.trim().to_string(),
                "code" => code = v.trim().to_string(),
                _ => {}
            }
        }
        let base_url = crate::model::server_address::normalize(&raw_url?)?;
        if sid.is_empty() || code.is_empty() {
            return None;
        }
        Some(PairingPayload { base_url, server_id: sid, code })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pairing_uri() {
        let p = PairingPayload::parse("downtify://pair?url=http%3A%2F%2F192.168.1.5%3A8000&sid=abc&code=ABCD1234").unwrap();
        assert_eq!(p.base_url, "http://192.168.1.5:8000");
        assert_eq!(p.server_id, "abc");
        assert_eq!(p.code, "ABCD1234");
        assert!(PairingPayload::parse("https://example.com").is_none());
    }
}
