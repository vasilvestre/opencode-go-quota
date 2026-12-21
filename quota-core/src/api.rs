//! OpenCode Go usage API client.

use std::time::Duration;

use chrono::{DateTime, Utc};
use serde::Deserialize;

pub const USAGE_URL: &str = "https://opencode.ai/inference/go/v1/usage";
pub const USER_AGENT: &str = "opencode-go-quota/0.1";

#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Usage {
    pub rolling: Meter,
    pub weekly: Meter,
    pub monthly: Meter,
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Meter {
    pub status: String,
    pub percent: u8,
    pub resets_at: String,
}

impl Meter {
    /// Used share is capped to 0..=100 for display; the API documents a whole number.
    pub fn used(&self) -> u8 {
        self.percent.min(100)
    }

    pub fn remaining(&self) -> u8 {
        100u8.saturating_sub(self.used())
    }

    pub fn rate_limited(&self) -> bool {
        self.status == "rate-limited"
    }

    pub fn resets_at(&self) -> Option<DateTime<Utc>> {
        DateTime::parse_from_rfc3339(&self.resets_at)
            .ok()
            .map(|d| d.with_timezone(&Utc))
    }
}

#[derive(Deserialize)]
struct Envelope {
    usage: Usage,
}

/// Why a usage request failed. Callers format the text in their own language.
#[derive(Debug, Clone, PartialEq)]
pub enum FetchError {
    /// The request failed.
    Network(String),
    /// Reading the response body failed.
    Body(String),
    /// HTTP 401.
    Refused,
    /// HTTP 403.
    NoSubscription,
    /// Any other HTTP status.
    UnexpectedStatus(u16),
    BadJson(String),
}

/// Fetch the current Go allowance meters. The key must be the personal or service account Go key.
pub fn fetch(key: &str) -> Result<Usage, FetchError> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .new_agent();
    let mut response = agent
        .get(USAGE_URL)
        .header("Authorization", format!("Bearer {key}"))
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(|err| FetchError::Network(err.to_string()))?;
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|err| FetchError::Body(err.to_string()))?;
    if status != 200 {
        return Err(match status {
            401 => FetchError::Refused,
            403 => FetchError::NoSubscription,
            code => FetchError::UnexpectedStatus(code),
        });
    }
    let envelope: Envelope =
        serde_json::from_str(&body).map_err(|err| FetchError::BadJson(err.to_string()))?;
    Ok(envelope.usage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn used_is_capped_at_hundred() {
        let meter = Meter { status: "ok".into(), percent: 120, resets_at: String::new() };
        assert_eq!(meter.used(), 100);
        assert_eq!(meter.remaining(), 0);
    }

    #[test]
    fn rate_limited_matches_the_status_string() {
        let mut meter = Meter { status: "rate-limited".into(), percent: 100, resets_at: String::new() };
        assert!(meter.rate_limited());
        meter.status = "ok".into();
        assert!(!meter.rate_limited());
    }
}
