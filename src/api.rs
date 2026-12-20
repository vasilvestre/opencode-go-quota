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

/// Fetch the current Go allowance meters. The key must be the personal or service account Go key.
pub fn fetch(key: &str) -> Result<Usage, String> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .new_agent();
    let mut response = agent
        .get(USAGE_URL)
        .header("Authorization", format!("Bearer {key}"))
        .header("User-Agent", USER_AGENT)
        .call()
        .map_err(|err| format!("Requête échouée : {err}"))?;
    let status = response.status().as_u16();
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|err| format!("Lecture de la réponse échouée : {err}"))?;
    if status != 200 {
        let reason = match status {
            401 => "clé API refusée (401)",
            403 => "cette clé n'a pas d'abonnement OpenCode Go actif (403)",
            _ => "réponse inattendue du serveur",
        };
        return Err(format!("{reason} : HTTP {status}"));
    }
    let envelope: Envelope =
        serde_json::from_str(&body).map_err(|err| format!("Réponse JSON invalide : {err}"))?;
    Ok(envelope.usage)
}
