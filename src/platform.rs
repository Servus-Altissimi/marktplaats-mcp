use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Which site to search.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum Platform {
    /// marktplaats.nl (Netherlands)
    #[default]
    #[serde(rename = "marktplaats")]
    Marktplaats,
    /// 2dehands.be (Belgium)
    #[serde(rename = "2dehands")]
    Tweedehands,
}

impl Platform {
    pub const ALL: [Platform; 2] = [Platform::Marktplaats, Platform::Tweedehands];

    pub fn host(self) -> &'static str {
        match self {
            Platform::Marktplaats => "www.marktplaats.nl",
            Platform::Tweedehands => "www.2dehands.be",
        }
    }

    pub fn from_host(host: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.host() == host)
    }

    pub fn name(self) -> &'static str {
        match self {
            Platform::Marktplaats => "marktplaats",
            Platform::Tweedehands => "2dehands",
        }
    }

    /// Normalises a postcode for this site: NL `1234AB` (space optional, any
    /// case), BE `1000`. The API silently ignores a malformed one and searches
    /// the whole country, so it must be caught here.
    pub fn postcode(self, raw: &str) -> Result<String, String> {
        let code: String = raw.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase();
        // Byte split below is only char-safe on ASCII.
        let (digits, letters) = if code.is_ascii() { code.split_at(code.len().min(4)) } else { ("", "") };
        let ok = digits.len() == 4
            && digits.bytes().all(|b| b.is_ascii_digit())
            && match self {
                Platform::Marktplaats => letters.len() == 2 && letters.bytes().all(|b| b.is_ascii_uppercase()),
                Platform::Tweedehands => letters.is_empty(),
            };
        if ok {
            Ok(code)
        } else {
            let form = match self {
                Platform::Marktplaats => "a Dutch postcode like 1234AB",
                Platform::Tweedehands => "a Belgian postcode like 1000",
            };
            Err(format!("{raw:?} is not {form}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalises_nl() {
        assert_eq!(Platform::Marktplaats.postcode("1012 js"), Ok("1012JS".into()));
    }

    #[test]
    fn rejects_wrong_country() {
        assert!(Platform::Marktplaats.postcode("1000").is_err());
        assert!(Platform::Tweedehands.postcode("1012JS").is_err());
        assert!(Platform::Marktplaats.postcode("10A2JS").is_err());
        assert!(Platform::Marktplaats.postcode("").is_err());
        assert!(Platform::Marktplaats.postcode("é123AB").is_err());
    }

    #[test]
    fn accepts_be() {
        assert_eq!(Platform::Tweedehands.postcode(" 1000 "), Ok("1000".into()));
    }
}
