//! Sağlayıcı durum sayfaları (Atlassian Statuspage uyumlu `/api/v2/status.json`).
//!
//! Yavaşlığın limitten mi yoksa bir kesintiden mi kaynaklandığını ayırmak
//! için genel durum okunur. İstek kimlik bilgisi taşımaz; kapatmak için
//! `config.toml`'da `service_status = false`.

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::model::ServiceStatus;

/// Sağlayıcı → durum sayfası kökü. Sayfası olmayanlar `None`.
pub fn page_for(provider: &str) -> Option<&'static str> {
    match provider {
        "claude" | "anthropic" => Some("https://status.claude.com"),
        "codex" | "openai" => Some("https://status.openai.com"),
        "copilot" => Some("https://www.githubstatus.com"),
        _ => None,
    }
}

/// `status.json` yanıtını çözer.
pub fn parse(body: &Value, url: &str, now: DateTime<Utc>) -> Option<ServiceStatus> {
    let st = body.get("status")?;
    let indicator = st.get("indicator")?.as_str()?.to_string();
    let description = st
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    Some(ServiceStatus {
        indicator,
        description,
        url: url.to_string(),
        checked_at: Some(now),
    })
}

/// Durum sayfasını okur; her hata `None` (durum bilgisi isteğe bağlıdır).
pub async fn fetch(http: &reqwest::Client, page: &str, now: DateTime<Utc>) -> Option<ServiceStatus> {
    let resp = http
        .get(format!("{page}/api/v2/status.json"))
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        log::debug!("status page {page}: HTTP {}", resp.status());
        return None;
    }
    let body: Value = resp.json().await.ok()?;
    parse(&body, page, now)
}

/// Kesinti var mı (bakım dahil değil).
pub fn is_incident(s: &ServiceStatus) -> bool {
    matches!(s.indicator.as_str(), "minor" | "major" | "critical")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_statuspage_json() {
        let v: Value = serde_json::from_str(
            r#"{"page":{"id":"x","name":"Claude","url":"https://status.claude.com"},"status":{"indicator":"major","description":"Partial System Outage"}}"#,
        )
        .unwrap();
        let now = Utc::now();
        let s = parse(&v, "https://status.claude.com", now).unwrap();
        assert_eq!(s.indicator, "major");
        assert_eq!(s.description, "Partial System Outage");
        assert!(is_incident(&s));
        assert!(parse(&serde_json::json!({"page": {}}), "u", now).is_none());
        assert_eq!(page_for("codex"), Some("https://status.openai.com"));
        assert_eq!(page_for("deepseek"), None);
    }
}
