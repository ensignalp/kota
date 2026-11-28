//! Yerel loglardaki token'ların API liste fiyatıyla tahmini maliyeti.
//!
//! Abonelik (Pro/Max/Plus) kullanıcıları token başına ödemez; buradaki tutar
//! "aynı işi API ile yapsaydın ne öderdin" tahminidir ve arayüzde böyle
//! etiketlenir. Fiyatı bilinmeyen modeller `None` döner (uydurma yapılmaz);
//! kullanıcı `config.toml`'da `[pricing."model-öneki"]` ile ekleyebilir.

use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use crate::model::TokenTotals;

/// Milyon token başına USD.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Price {
    pub input: f64,
    pub output: f64,
    /// 5 dakikalık önbellek yazımı.
    #[serde(default)]
    pub cache_write: Option<f64>,
    #[serde(default)]
    pub cache_read: Option<f64>,
}

impl Price {
    const fn new(input: f64, output: f64, cache_write: f64, cache_read: f64) -> Self {
        Self {
            input,
            output,
            cache_write: Some(cache_write),
            cache_read: Some(cache_read),
        }
    }

    /// Bu fiyatla token toplamının tutarı (USD).
    pub fn cost(&self, t: &TokenTotals) -> f64 {
        let cw = self.cache_write.unwrap_or(self.input * 1.25);
        let cr = self.cache_read.unwrap_or(self.input * 0.1);
        (t.input as f64 * self.input
            + t.output as f64 * self.output
            + t.cache_write as f64 * cw
            + t.cache_read as f64 * cr)
            / 1_000_000.0
    }
}

/// Öneke göre fiyat tablosu; en uzun eşleşen önek kazanır. Anthropic
/// fiyatları Kasım 2026 liste fiyatları (5 dk önbellek yazımı 1,25×; önbellek
/// okuma modele göre değişir). Claude Haiku 5.5 için ≤100K token istem fiyatı.
const TABLE: &[(&str, Price)] = &[
    // Claude — Fable / Mythos
    ("claude-fable-5-2", Price::new(8.0, 40.0, 10.0, 0.20)),
    ("claude-mythos-5-2", Price::new(8.0, 40.0, 10.0, 0.20)),
    ("claude-fable-5-1", Price::new(10.0, 50.0, 12.5, 0.25)),
    ("claude-mythos-5-1", Price::new(10.0, 50.0, 12.5, 0.25)),
    ("claude-fable-5", Price::new(10.0, 50.0, 12.5, 1.0)),
    ("claude-mythos-5", Price::new(10.0, 50.0, 12.5, 1.0)),
    // Claude — Opus
    ("claude-opus-5-5", Price::new(4.0, 20.0, 5.0, 0.20)),
    ("claude-opus-5", Price::new(5.0, 25.0, 6.25, 0.50)),
    ("claude-opus-4-8", Price::new(5.0, 25.0, 6.25, 0.50)),
    ("claude-opus-4-7", Price::new(5.0, 25.0, 6.25, 0.50)),
    ("claude-opus-4-6", Price::new(5.0, 25.0, 6.25, 0.50)),
    ("claude-opus-4-5", Price::new(5.0, 25.0, 6.25, 0.50)),
    ("claude-opus-4-1", Price::new(15.0, 75.0, 18.75, 1.50)),
    ("claude-opus-4", Price::new(15.0, 75.0, 18.75, 1.50)),
    // Claude — Sonnet
    ("claude-sonnet-5-5", Price::new(2.0, 10.0, 2.5, 0.10)),
    ("claude-sonnet-5", Price::new(2.0, 10.0, 2.5, 0.20)),
    ("claude-sonnet-4-6", Price::new(3.0, 15.0, 3.75, 0.30)),
    ("claude-sonnet-4-5", Price::new(3.0, 15.0, 3.75, 0.30)),
    ("claude-sonnet-4", Price::new(3.0, 15.0, 3.75, 0.30)),
    ("claude-3-7-sonnet", Price::new(3.0, 15.0, 3.75, 0.30)),
    // Claude — Haiku
    ("claude-haiku-5-5", Price::new(0.10, 0.50, 0.125, 0.01)),
    ("claude-haiku-4-5", Price::new(1.0, 5.0, 1.25, 0.10)),
    ("claude-3-5-haiku", Price::new(0.80, 4.0, 1.0, 0.08)),
    // OpenAI (Codex) — önbellek yazımı ayrıca ücretlenmez
    ("gpt-5-nano", Price::new(0.05, 0.40, 0.05, 0.005)),
    ("gpt-5-mini", Price::new(0.25, 2.0, 0.25, 0.025)),
    ("gpt-5.1-codex-mini", Price::new(0.25, 2.0, 0.25, 0.025)),
    ("gpt-5-codex", Price::new(1.25, 10.0, 1.25, 0.125)),
    ("gpt-5.1", Price::new(1.25, 10.0, 1.25, 0.125)),
];

/// `gpt-5` tam adı (öneki `gpt-5.6-…` gibi bilinmeyen sürümleri yakalamasın diye ayrı).
const GPT5: Price = Price::new(1.25, 10.0, 1.25, 0.125);

static OVERRIDES: RwLock<Vec<(String, Price)>> = RwLock::new(Vec::new());

/// `config.toml`'daki `[pricing]` girdileri (tablodan önce bakılır).
pub fn set_overrides(map: impl IntoIterator<Item = (String, Price)>) {
    let mut v: Vec<(String, Price)> = map.into_iter().map(|(k, p)| (k.to_ascii_lowercase(), p)).collect();
    v.sort_by_key(|(k, _)| std::cmp::Reverse(k.len()));
    *OVERRIDES.write().unwrap_or_else(|e| e.into_inner()) = v;
}

/// Model adı için fiyat (ör. `claude-opus-5-5`, `claude-sonnet-4-5-20250929`, `gpt-5-codex`).
pub fn price_for(model: &str) -> Option<Price> {
    let m = model.trim().to_ascii_lowercase();
    let m = m.strip_prefix("anthropic.").unwrap_or(&m);
    if let Some((_, p)) = OVERRIDES
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|(k, _)| m.starts_with(k.as_str()))
    {
        return Some(*p);
    }
    if m == "gpt-5" || m.starts_with("gpt-5-2025") {
        return Some(GPT5);
    }
    TABLE
        .iter()
        .filter(|(k, _)| m.starts_with(k) && boundary(m, k.len()))
        .max_by_key(|(k, _)| k.len())
        .map(|(_, p)| *p)
}

/// Önek bir sürüm parçasının ortasında bitmesin: `claude-opus-5` `claude-opus-5-5`'i
/// değil, `claude-opus-5` ve `claude-opus-5-20260101`'i yakalar.
fn boundary(m: &str, at: usize) -> bool {
    match m.as_bytes().get(at) {
        None => true,
        Some(b'-') => {
            // Sonraki parça 8 haneli tarih ya da harf ise sürüm değil, ek: kabul.
            let rest = &m[at + 1..];
            let part = rest.split('-').next().unwrap_or("");
            !(part.len() <= 2 && part.chars().all(|c| c.is_ascii_digit()))
        }
        Some(_) => false,
    }
}

/// Token toplamının tutarı; fiyat bilinmiyorsa `None`.
pub fn cost(model: &str, t: &TokenTotals) -> Option<f64> {
    price_for(model).map(|p| p.cost(t))
}

/// Toplanan maliyet: bilinen tutar + fiyatı bilinmeyen token sayısı.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CostSum {
    pub usd: f64,
    pub priced_tokens: u64,
    pub unpriced_tokens: u64,
}

impl CostSum {
    pub fn add(&mut self, model: &str, t: &TokenTotals) {
        match cost(model, t) {
            Some(c) => {
                self.usd += c;
                self.priced_tokens += t.total;
            }
            None => self.unpriced_tokens += t.total,
        }
    }

    /// Hiç fiyatlı token yoksa `None` (arayüz "—" gösterir).
    pub fn usd(&self) -> Option<f64> {
        (self.priced_tokens > 0).then_some(self.usd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longest_prefix_and_version_boundaries() {
        assert_eq!(price_for("claude-opus-5-5").unwrap().input, 4.0);
        assert_eq!(price_for("claude-opus-5").unwrap().input, 5.0);
        assert_eq!(price_for("claude-opus-5-20260301").unwrap().input, 5.0);
        assert_eq!(price_for("claude-sonnet-4-5-20250929").unwrap().input, 3.0);
        assert_eq!(price_for("claude-haiku-5-5").unwrap().output, 0.5);
        assert_eq!(price_for("anthropic.claude-fable-5-2").unwrap().input, 8.0);
        assert_eq!(price_for("gpt-5").unwrap().input, 1.25);
        assert_eq!(price_for("gpt-5-codex").unwrap().output, 10.0);
        // Bilinmeyen sürümler uydurulmaz.
        assert!(price_for("gpt-6-luna").is_none());
        assert!(price_for("gpt-5.6-terra").is_none());
        assert!(price_for("claude-opus-7").is_none());
    }

    #[test]
    fn cost_math_and_sum() {
        // Opus 5.5: 1M girdi $4 + 1M çıktı $20 + 1M yazım $5 + 1M okuma $0,20
        let t = TokenTotals::new(1_000_000, 1_000_000, 1_000_000, 1_000_000);
        assert!((cost("claude-opus-5-5", &t).unwrap() - 29.2).abs() < 1e-9);
        let mut s = CostSum::default();
        s.add("claude-opus-5-5", &TokenTotals::new(1_000_000, 0, 0, 0));
        s.add("gpt-6-luna", &TokenTotals::new(500, 0, 0, 0));
        assert_eq!(s.usd(), Some(4.0));
        assert_eq!(s.unpriced_tokens, 500);
        assert_eq!(CostSum::default().usd(), None);
    }

    #[test]
    fn overrides_win() {
        set_overrides([("zz-test".to_string(), Price { input: 2.0, output: 8.0, cache_write: None, cache_read: None })]);
        let p = price_for("zz-test-model").unwrap();
        assert_eq!(p.input, 2.0);
        // Belirtilmeyen önbellek fiyatları: yazım 1,25×, okuma 0,1×.
        assert!((p.cost(&TokenTotals::new(0, 0, 1_000_000, 1_000_000)) - 2.7).abs() < 1e-9);
        set_overrides([]);
        assert!(price_for("zz-test-model").is_none());
    }
}
