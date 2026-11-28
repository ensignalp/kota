//! `kota statusline`: Claude Code durum satırı (ve benzeri istemler) için tek satır.
//!
//! Claude Code `~/.claude/settings.json` içinde:
//! `"statusLine": {"type": "command", "command": "kota statusline"}`
//! Claude Code stdin'e oturum JSON'u yazar (`model.display_name`, `workspace`, …);
//! varsa model adı başa eklenir ve Claude sağlayıcısı gösterilir.
//!
//! Hız önemli (her istemde çalışır): önce servisin önbellek dosyası okunur,
//! eskiyse D-Bus'a kısa zaman aşımıyla sorulur.

use std::io::Read;
use std::time::Duration;

use chrono::{DateTime, FixedOffset, Utc};
use kota_core::model::{ProviderReport, Severity, Snapshot, UsageWindow};
use serde_json::Value;

use crate::i18n::Lang;

/// Önbellek bundan yeniyse D-Bus'a hiç sorulmaz.
const CACHE_FRESH: chrono::Duration = chrono::Duration::minutes(15);
const DBUS_TIMEOUT: Duration = Duration::from_secs(3);
const SEP: &str = " │ ";

/// stdin'deki JSON (terminal değilse ve kısa sürede gelirse).
pub fn read_stdin_json() -> Option<Value> {
    use std::io::IsTerminal;
    if std::io::stdin().is_terminal() {
        return None;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut s = String::new();
        let _ = std::io::stdin().take(1 << 20).read_to_string(&mut s);
        let _ = tx.send(s);
    });
    let text = rx.recv_timeout(Duration::from_millis(300)).ok()?;
    serde_json::from_str(text.trim()).ok()
}

/// Anlık görüntü: taze önbellek → servis → eski önbellek.
pub async fn obtain() -> Option<Snapshot> {
    let cached = kota_core::engine::load_cache(&kota_core::engine::default_cache_path());
    if let Some(s) = &cached
        && Utc::now() - s.generated_at < CACHE_FRESH
    {
        return cached;
    }
    match tokio::time::timeout(DBUS_TIMEOUT, crate::dbus::fetch(false)).await {
        Ok(Ok(s)) => Some(s),
        _ => cached,
    }
}

fn paint(color: bool, code: &str, s: &str) -> String {
    if color {
        format!("\x1b[{code}m{s}\x1b[0m")
    } else {
        s.to_string()
    }
}

fn sev_code(w: &UsageWindow, stale: bool) -> &'static str {
    match (stale || w.estimated, w.severity) {
        (true, _) => "90",
        (false, Severity::Normal) => "32",
        (false, Severity::Warning) => "33",
        (false, Severity::Critical) => "31",
    }
}

/// Gösterilecek sağlayıcı: istenen, yoksa Claude Code içindeysek Claude,
/// yoksa en dolu limiti olan.
fn pick<'a>(snap: &'a Snapshot, provider: Option<&str>, from_claude_code: bool) -> Option<&'a ProviderReport> {
    if let Some(id) = provider {
        return snap.provider(id);
    }
    if from_claude_code && let Some(p) = snap.provider("claude") {
        return Some(p);
    }
    snap.providers
        .iter()
        .filter(|p| p.headline().is_some())
        .max_by(|a, b| {
            let pa = a.headline().map(|w| w.used_percent).unwrap_or(0.0);
            let pb = b.headline().map(|w| w.used_percent).unwrap_or(0.0);
            pa.total_cmp(&pb)
        })
        .or_else(|| snap.providers.first())
}

pub fn render(
    snap: Option<&Snapshot>,
    input: Option<&Value>,
    provider: Option<&str>,
    lang: Lang,
    color: bool,
    now: DateTime<FixedOffset>,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(model) = input
        .and_then(|v| v.get("model"))
        .and_then(|m| m.get("display_name").or_else(|| m.get("id")))
        .and_then(Value::as_str)
    {
        parts.push(paint(color, "1", model));
    }
    let Some(snap) = snap else {
        parts.push(paint(color, "90", if lang == Lang::Tr { "Kota: servis yok" } else { "Kota: no service" }));
        return parts.join(SEP);
    };
    crate::i18n::set_fx(snap.fx.as_ref());
    let Some(p) = pick(snap, provider, input.is_some()) else {
        parts.push(paint(color, "90", "Kota –"));
        return parts.join(SEP);
    };
    if input.is_none() || provider.is_some() {
        parts.push(p.name.clone());
    }
    // En fazla iki pencere: oturum ve haftalık önce, sonra en dolu olanlar.
    let mut ws: Vec<&UsageWindow> = p.windows.iter().collect();
    ws.sort_by_key(|w| match w.id.as_str() {
        "session" => 0,
        "weekly" => 1,
        _ => 2,
    });
    for w in ws.into_iter().take(2) {
        let mut s = format!("{} {}", lang.window_short(w), lang.percent(w.used_percent, w.estimated));
        if w.id == "session"
            && let Some(reset) = w.resets_at
        {
            let left = reset - now.with_timezone(&Utc);
            if left > chrono::Duration::zero() {
                s.push_str(&format!(" ({})", lang.duration(left + chrono::Duration::seconds(30))));
            }
        }
        parts.push(paint(color, sev_code(w, p.stale), &s));
    }
    if p.windows.is_empty() {
        if let Some(b) = &p.balance {
            parts.push(lang.money(b.amount, &b.currency));
        } else {
            parts.push(paint(color, "90", &lang.status(p)));
        }
    }
    if let Some(l) = &p.local {
        if let Some(c) = l.cost_today {
            let today = if lang == Lang::Tr { "bugün" } else { "today" };
            parts.push(format!("{} {today}", lang.usd(c)));
        }
        if let Some(b) = &l.burn {
            let unit = if lang == Lang::Tr { "/dk" } else { "/min" };
            parts.push(paint(
                color,
                "90",
                &format!("{}{unit}", lang.tokens(b.tokens_per_minute.round() as u64)),
            ));
        }
    }
    if let Some(sv) = p.service.as_ref().filter(|s| kota_core::status::is_incident(s)) {
        let t = if lang == Lang::Tr { "kesinti" } else { "outage" };
        parts.push(paint(color, "33", &format!("⚠ {t}: {}", sv.description)));
    }
    parts.join(SEP)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use kota_core::config::Thresholds;
    use kota_core::model::{Burn, LocalUsage, ServiceStatus};

    fn snap(now: DateTime<Utc>) -> Snapshot {
        let th = Thresholds::default();
        let mut c = ProviderReport::new("claude", "Claude");
        c.windows.push(UsageWindow::new(
            "weekly",
            "Weekly",
            31.0,
            Some(now + chrono::Duration::days(3)),
            None,
            &th,
        ));
        c.windows.push(UsageWindow::new(
            "session",
            "Session",
            85.0,
            Some(now + chrono::Duration::minutes(90)),
            Some(18_000),
            &th,
        ));
        c.local = Some(LocalUsage {
            cost_today: Some(12.3),
            burn: Some(Burn {
                tokens_per_minute: 120_000.0,
                cost_per_hour: Some(4.2),
                minutes: 15,
            }),
            ..Default::default()
        });
        c.service = Some(ServiceStatus {
            indicator: "major".into(),
            description: "Partial System Outage".into(),
            url: "https://status.claude.com".into(),
            checked_at: None,
        });
        let mut x = ProviderReport::new("codex", "Codex");
        x.windows
            .push(UsageWindow::new("monthly", "Monthly", 95.0, None, None, &th));
        Snapshot::new(vec![c, x], now)
    }

    #[test]
    fn claude_code_line() {
        let now = Utc.with_ymd_and_hms(2026, 11, 20, 10, 0, 0).unwrap();
        let s = snap(now);
        let input: Value = serde_json::json!({"model": {"display_name": "Opus 5.5"}});
        let line = render(Some(&s), Some(&input), None, Lang::Tr, false, now.fixed_offset());
        assert_eq!(
            line,
            "Opus 5.5 │ 5s %85 (1 sa 30 dk) │ Hft %31 │ ~$12,30 bugün │ 120K/dk │ ⚠ kesinti: Partial System Outage"
        );
    }

    #[test]
    fn cost_follows_snapshot_currency() {
        let now = Utc.with_ymd_and_hms(2026, 11, 20, 10, 0, 0).unwrap();
        let mut s = snap(now);
        s.fx = Some(kota_core::model::Fx {
            currency: "TRY".into(),
            rate: 50.0,
            symbol: "₺".into(),
            prefix: true,
            as_of: None,
        });
        let input: Value = serde_json::json!({"model": {"display_name": "Opus 5.5"}});
        let line = render(Some(&s), Some(&input), None, Lang::Tr, false, now.fixed_offset());
        assert!(line.contains("~₺615,00 bugün"), "{line}");
        s.fx = Some(kota_core::model::Fx {
            currency: "SAR".into(),
            rate: 3.75,
            symbol: "SAR".into(),
            prefix: false,
            as_of: None,
        });
        let line = render(Some(&s), Some(&input), None, Lang::En, false, now.fixed_offset());
        assert!(line.contains("~46.12 SAR today"), "{line}");
        crate::i18n::set_fx(None);
    }

    #[test]
    fn standalone_picks_fullest_and_handles_missing() {
        let now = Utc.with_ymd_and_hms(2026, 11, 20, 10, 0, 0).unwrap();
        let s = snap(now);
        let line = render(Some(&s), None, None, Lang::En, false, now.fixed_offset());
        assert_eq!(line, "Codex │ Mo 95%");
        let colored = render(Some(&s), None, Some("codex"), Lang::En, true, now.fixed_offset());
        assert!(colored.contains("\x1b[31mMo 95%"));
        assert_eq!(render(None, None, None, Lang::En, false, now.fixed_offset()), "Kota: no service");
    }
}
