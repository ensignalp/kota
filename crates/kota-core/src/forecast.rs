//! "Bu hızla X'te dolar" tahmini. Her başarılı sorgudan sonra pencere
//! yüzdeleri örneklenir; aynı dönemdeki son 90 dakikanın eğiminden pencerenin
//! %100'e ne zaman ulaşacağı hesaplanır.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

use crate::model::{ProviderReport, Status, Trend, UsageWindow};

const KEEP: Duration = Duration::hours(6);
const LOOKBACK: Duration = Duration::minutes(90);
const MIN_SPAN: Duration = Duration::minutes(10);
/// Bundan küçük artışlar gürültü sayılır (yüzde puanı).
const MIN_DELTA: f64 = 1.0;
const SAME_PERIOD: Duration = Duration::minutes(30);
const MAX_PER_KEY: usize = 400;
/// Yüzde geçmişi: dilim uzunluğu ve saklama süresi.
pub const TREND_STEP_SECS: i64 = 3 * 3600;
pub const TREND_DAYS: i64 = 30;
const TREND_POINTS: usize = (TREND_DAYS * 86_400 / TREND_STEP_SECS) as usize;

/// Bir dilimde görülen en yüksek yüzde.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct TrendPoint {
    pub at: DateTime<Utc>,
    pub pct: f64,
}

/// `t`nin içinde bulunduğu dilimin başı (UTC'ye göre hizalı).
fn trend_bucket(t: DateTime<Utc>) -> DateTime<Utc> {
    let secs = t.timestamp().div_euclid(TREND_STEP_SECS) * TREND_STEP_SECS;
    DateTime::from_timestamp(secs, 0).unwrap_or(t)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Sample {
    pub at: DateTime<Utc>,
    pub pct: f64,
    #[serde(default)]
    pub resets_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct History {
    samples: HashMap<String, Vec<Sample>>,
    /// Uzun dönem yüzde geçmişi (anahtar: `sağlayıcı|pencere`).
    #[serde(default)]
    trend: HashMap<String, Vec<TrendPoint>>,
}

fn key(provider: &str, window: &str) -> String {
    format!("{provider}|{window}")
}

fn same_period(a: Option<DateTime<Utc>>, b: Option<DateTime<Utc>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() < SAME_PERIOD,
        (None, None) => true,
        _ => false,
    }
}

impl History {
    /// Canlı ölçülen pencereleri kaydeder, sonra hepsine tahmin yazar.
    pub fn observe(&mut self, report: &mut ProviderReport, now: DateTime<Utc>) {
        let live = report.status == Status::Ok && !report.stale;
        for w in &mut report.windows {
            let k = key(&report.id, &w.id);
            if live && !w.estimated {
                let v = self.samples.entry(k.clone()).or_default();
                v.push(Sample {
                    at: now,
                    pct: w.used_percent,
                    resets_at: w.resets_at,
                });
                if v.len() > MAX_PER_KEY {
                    v.drain(..v.len() - MAX_PER_KEY);
                }
                let bucket = trend_bucket(now);
                let tv = self.trend.entry(k.clone()).or_default();
                match tv.last_mut() {
                    Some(last) if last.at == bucket => last.pct = last.pct.max(w.used_percent),
                    _ => tv.push(TrendPoint {
                        at: bucket,
                        pct: w.used_percent,
                    }),
                }
            }
            w.exhausts_at = if w.estimated { None } else { self.forecast(&k, w, now) };
        }
    }

    fn forecast(&self, k: &str, w: &UsageWindow, now: DateTime<Utc>) -> Option<DateTime<Utc>> {
        if w.used_percent >= 100.0 {
            return None;
        }
        let first = self
            .samples
            .get(k)?
            .iter()
            .find(|s| s.at >= now - LOOKBACK && same_period(s.resets_at, w.resets_at))?;
        let span = now - first.at;
        let delta = w.used_percent - first.pct;
        if span < MIN_SPAN || delta < MIN_DELTA {
            return None;
        }
        let per_sec = delta / span.num_seconds() as f64;
        let secs = ((100.0 - w.used_percent) / per_sec).min(30.0 * 86_400.0);
        let eta = now + Duration::seconds(secs as i64);
        match w.resets_at {
            Some(reset) if eta >= reset => None,
            _ => Some(eta),
        }
    }

    pub fn prune(&mut self, now: DateTime<Utc>) {
        for v in self.samples.values_mut() {
            v.retain(|s| s.at >= now - KEEP);
        }
        self.samples.retain(|_, v| !v.is_empty());
        let oldest = trend_bucket(now) - Duration::seconds(TREND_STEP_SECS * (TREND_POINTS as i64 - 1));
        for v in self.trend.values_mut() {
            v.retain(|p| p.at >= oldest);
        }
        self.trend.retain(|_, v| !v.is_empty());
    }

    /// Anlık görüntü için yüzde geçmişleri (en az iki ölçümü olan pencereler).
    pub fn trends(&self, now: DateTime<Utc>, keep: impl Fn(&str, &str) -> bool) -> Vec<Trend> {
        let start = trend_bucket(now) - Duration::seconds(TREND_STEP_SECS * (TREND_POINTS as i64 - 1));
        let mut out: Vec<Trend> = self
            .trend
            .iter()
            .filter(|(_, v)| v.len() >= 2)
            .filter_map(|(k, v)| {
                let (provider, window) = k.split_once('|')?;
                if !keep(provider, window) {
                    return None;
                }
                let mut values = vec![None; TREND_POINTS];
                for p in v {
                    let i = (p.at - start).num_seconds() / TREND_STEP_SECS;
                    if (0..TREND_POINTS as i64).contains(&i) {
                        values[i as usize] = Some((p.pct * 10.0).round() / 10.0);
                    }
                }
                Some(Trend {
                    provider: provider.to_string(),
                    window: window.to_string(),
                    start,
                    step_seconds: TREND_STEP_SECS as u64,
                    values,
                })
            })
            .collect();
        out.sort_by(|a, b| (&a.provider, &a.window).cmp(&(&b.provider, &b.window)));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Thresholds;
    use chrono::TimeZone;

    fn report(pct: f64, reset: DateTime<Utc>) -> ProviderReport {
        let mut r = ProviderReport::new("claude", "Claude");
        r.windows.push(UsageWindow::new(
            "session",
            "s",
            pct,
            Some(reset),
            Some(18_000),
            &Thresholds::default(),
        ));
        r
    }

    #[test]
    fn predicts_exhaustion_before_reset() {
        let t0 = Utc.with_ymd_and_hms(2026, 11, 7, 10, 0, 0).unwrap();
        let reset = t0 + Duration::hours(4);
        let mut h = History::default();
        h.observe(&mut report(20.0, reset), t0);
        // 30 dakikada +20 puan → kalan 60 puan 90 dakikada dolar.
        let mut r = report(40.0, reset);
        h.observe(&mut r, t0 + Duration::minutes(30));
        assert_eq!(r.windows[0].exhausts_at, Some(t0 + Duration::minutes(120)));
    }

    #[test]
    fn no_prediction_when_reset_comes_first_or_flat_or_new_period() {
        let t0 = Utc.with_ymd_and_hms(2026, 11, 7, 10, 0, 0).unwrap();
        let reset = t0 + Duration::minutes(60);
        let mut h = History::default();
        h.observe(&mut report(20.0, reset), t0);
        let mut slow = report(22.0, reset);
        h.observe(&mut slow, t0 + Duration::minutes(30));
        assert_eq!(slow.windows[0].exhausts_at, None, "fills after reset");

        let mut h = History::default();
        h.observe(&mut report(50.0, reset), t0);
        let mut flat = report(50.5, reset);
        h.observe(&mut flat, t0 + Duration::minutes(30));
        assert_eq!(flat.windows[0].exhausts_at, None, "noise");

        let mut h = History::default();
        h.observe(&mut report(90.0, reset), t0);
        let mut fresh = report(30.0, reset + Duration::hours(5));
        h.observe(&mut fresh, t0 + Duration::minutes(30));
        assert_eq!(fresh.windows[0].exhausts_at, None, "previous period ignored");
    }

    #[test]
    fn stale_reports_are_not_sampled_and_prune_works() {
        let t0 = Utc::now();
        let mut h = History::default();
        let mut r = report(10.0, t0 + Duration::hours(1));
        r.stale = true;
        h.observe(&mut r, t0);
        assert!(h.samples.is_empty());
        h.observe(&mut report(10.0, t0 + Duration::hours(1)), t0 - Duration::hours(7));
        h.prune(t0);
        assert!(h.samples.is_empty());
    }

    #[test]
    fn trend_buckets_keep_max_and_expire() {
        let t0 = Utc.with_ymd_and_hms(2026, 11, 6, 9, 10, 0).unwrap();
        let reset = t0 + Duration::days(5);
        let mut h = History::default();
        for (mins, pct) in [(0, 10.0), (30, 14.0), (60, 12.0), (200, 20.0)] {
            let mut r = report(pct, reset);
            h.observe(&mut r, t0 + Duration::minutes(mins));
        }
        let now = t0 + Duration::minutes(200);
        let tr = h.trends(now, |_, _| true);
        assert_eq!(tr.len(), 1);
        let t = &tr[0];
        assert_eq!(t.values.len(), 240);
        // 09:10–10:10 → 09:00 dilimi (en yüksek 14); 12:30 → 12:00 dilimi (son).
        assert_eq!(t.values[239], Some(20.0));
        assert_eq!(t.values[238], Some(14.0));
        assert!(h.trends(now, |p, _| p != "claude").is_empty());
        // 31 gün sonra silinir.
        h.prune(now + Duration::days(31));
        assert!(h.trends(now + Duration::days(31), |_, _| true).is_empty());
    }
}
