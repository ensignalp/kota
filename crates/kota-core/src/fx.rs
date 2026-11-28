//! Maliyet tahminlerini seçilen para birimine çevirmek için döviz kurları.
//!
//! Kaynak: `open.er-api.com/v6/latest/USD` (ücretsiz, anahtarsız, günlük
//! güncellenir; istek hiçbir kişisel bilgi taşımaz). Kurlar 12 saatte bir
//! alınır ve `~/.cache/kota/fx.json`'a yazılır; ağ yoksa son değer kullanılır.

use std::collections::HashMap;
use std::path::PathBuf;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::Fx;
use crate::paths;

pub const RATES_URL: &str = "https://open.er-api.com/v6/latest/USD";
const REFRESH: Duration = Duration::hours(12);

/// Arayüzlerin sunduğu para birimleri (kod, simge, simge önde mi).
pub const CURRENCIES: &[(&str, &str, bool)] = &[
    ("USD", "$", true),
    ("EUR", "€", true),
    ("TRY", "₺", true),
    ("GBP", "£", true),
    ("CHF", "CHF", false),
    ("SAR", "SAR", false),
    ("AED", "AED", false),
    ("QAR", "QAR", false),
    ("OMR", "OMR", false),
    ("KWD", "KWD", false),
    ("BHD", "BHD", false),
    ("IQD", "IQD", false),
    ("JOD", "JOD", false),
    ("DZD", "DZD", false),
    ("TND", "TND", false),
    ("LYD", "LYD", false),
    ("RSD", "RSD", false),
    ("MAD", "MAD", false),
    ("EGP", "EGP", false),
    ("IRR", "IRR", false),
    ("AZN", "₼", true),
    ("RUB", "₽", false),
    ("PKR", "PKR", false),
    ("INR", "₹", true),
    ("IDR", "Rp", true),
    ("MYR", "RM", true),
    ("JPY", "¥", true),
    ("CNY", "CN¥", true),
    ("KRW", "₩", true),
    ("CAD", "C$", true),
    ("AUD", "A$", true),
    ("BRL", "R$", true),
];

pub fn symbol(code: &str) -> (String, bool) {
    CURRENCIES
        .iter()
        .find(|(c, _, _)| c.eq_ignore_ascii_case(code))
        .map(|(_, s, pre)| (s.to_string(), *pre))
        .unwrap_or_else(|| (code.to_uppercase(), false))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Rates {
    pub fetched_at: Option<DateTime<Utc>>,
    /// 1 USD = `rates[code]` birim.
    pub rates: HashMap<String, f64>,
}

impl Rates {
    pub fn path() -> PathBuf {
        paths::cache_dir().join("fx.json")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save(&self) {
        if let Some(dir) = Self::path().parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(data) = serde_json::to_vec(self) {
            let _ = std::fs::write(Self::path(), data);
        }
    }

    pub fn is_stale(&self, now: DateTime<Utc>) -> bool {
        self.fetched_at.is_none_or(|t| now - t >= REFRESH) || self.rates.is_empty()
    }

    /// Seçilen para birimi için çevrim; kur bilinmiyorsa `None` (USD gösterilir).
    pub fn fx_for(&self, currency: &str) -> Option<Fx> {
        let code = currency.trim().to_uppercase();
        if code.is_empty() || code == "USD" {
            return None;
        }
        let rate = *self.rates.get(&code)?;
        let (symbol, prefix) = symbol(&code);
        Some(Fx {
            currency: code,
            rate,
            symbol,
            prefix,
            as_of: self.fetched_at,
        })
    }
}

/// `open.er-api.com` yanıtını çözer.
pub fn parse(v: &Value, now: DateTime<Utc>) -> Option<Rates> {
    if v.get("result").and_then(Value::as_str) != Some("success") {
        return None;
    }
    let rates: HashMap<String, f64> = v
        .get("rates")?
        .as_object()?
        .iter()
        .filter_map(|(k, r)| r.as_f64().filter(|x| *x > 0.0).map(|x| (k.clone(), x)))
        .collect();
    (!rates.is_empty()).then_some(Rates {
        fetched_at: Some(now),
        rates,
    })
}

/// Kurları gerekirse yeniler (hata olursa eldeki değer kalır).
pub async fn refresh(http: &reqwest::Client, current: &mut Rates, now: DateTime<Utc>) {
    if !current.is_stale(now) {
        return;
    }
    let fetched = async {
        let resp = http
            .get(RATES_URL)
            .timeout(std::time::Duration::from_secs(10))
            .send()
            .await
            .ok()?;
        let v: Value = resp.json().await.ok()?;
        parse(&v, now)
    }
    .await;
    match fetched {
        Some(r) => {
            *current = r;
            current.save();
        }
        None => log::debug!("exchange rates unavailable; keeping the last values"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_converts() {
        let v: Value = serde_json::from_str(
            r#"{"result":"success","base_code":"USD","rates":{"USD":1,"TRY":50.74,"SAR":3.75,"KWD":0.312}}"#,
        )
        .unwrap();
        let now = Utc::now();
        let r = parse(&v, now).unwrap();
        let fx = r.fx_for("try").unwrap();
        assert_eq!(fx.currency, "TRY");
        assert_eq!(fx.symbol, "₺");
        assert!(fx.prefix);
        assert!((fx.rate - 50.74).abs() < 1e-9);
        assert_eq!(r.fx_for("KWD").unwrap().symbol, "KWD");
        assert!(r.fx_for("USD").is_none());
        assert!(r.fx_for("XYZ").is_none());
        assert!(!r.is_stale(now));
        assert!(r.is_stale(now + Duration::hours(13)));
        assert!(parse(&serde_json::json!({"result":"error"}), now).is_none());
    }
}
