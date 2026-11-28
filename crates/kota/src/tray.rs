//! `kota tray`: StatusNotifierItem tepsi simgesi (KDE Plasma, XFCE, Cinnamon,
//! MATE, Budgie; GNOME'da AppIndicator eklentisiyle). Veri `kota daemon`dan
//! D-Bus ile gelir; simge iki çubuklu bir göstergedir (üstte oturum, altta
//! haftalık ya da ikinci pencere).

use std::time::Duration;

use ksni::menu::StandardItem;
use ksni::{Icon, MenuItem, ToolTip, Tray, TrayMethods};
use kota_core::model::{ProviderReport, Snapshot, UsageWindow};

use crate::dbus;
use crate::i18n::Lang;

struct KotaTray {
    snap: Option<Snapshot>,
    lang: Lang,
}

/// Doluluğa göre renk (yeşil → sarı → turuncu → kırmızı); eski veride gri.
fn usage_rgb(pct: f64, stale: bool) -> [u8; 3] {
    if stale {
        return [125, 133, 144];
    }
    const STOPS: [(f64, [u8; 3]); 5] = [
        (0.0, [63, 185, 80]),
        (50.0, [63, 185, 80]),
        (70.0, [227, 179, 65]),
        (85.0, [240, 136, 62]),
        (95.0, [255, 90, 79]),
    ];
    let v = pct.clamp(0.0, 100.0);
    for i in 1..STOPS.len() {
        let (p1, c1) = STOPS[i];
        if v <= p1 {
            let (p0, c0) = STOPS[i - 1];
            let t = if p1 > p0 { (v - p0) / (p1 - p0) } else { 1.0 };
            let mix = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t).round() as u8;
            return [mix(c0[0], c1[0]), mix(c0[1], c1[1]), mix(c0[2], c1[2])];
        }
    }
    STOPS[STOPS.len() - 1].1
}

/// Yuvarlatılmış dikdörtgene işaretli uzaklık (kenar yumuşatma için).
fn rounded_rect_dist(px: f64, py: f64, x: f64, y: f64, w: f64, h: f64) -> f64 {
    let r = h / 2.0;
    let cx = px.clamp(x + r, x + w - r);
    let cy = y + r;
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() - r
}

/// İki çubuklu simge (ARGB32, ağ bayt sırası). `bars`: (doluluk 0–1, renk).
pub fn meter_icon(size: i32, bars: &[(Option<f64>, [u8; 3])]) -> Icon {
    let n = size as usize;
    let mut data = vec![0u8; n * n * 4];
    let s = size as f64;
    let pad = (s * 0.1).round();
    let bar_h = (s * 0.28).round().max(3.0);
    let gap = (s * 0.14).round().max(2.0);
    let total = bar_h * bars.len() as f64 + gap * (bars.len().saturating_sub(1)) as f64;
    let top = ((s - total) / 2.0).round();
    let width = s - 2.0 * pad;
    for (i, (frac, rgb)) in bars.iter().enumerate() {
        let y = top + i as f64 * (bar_h + gap);
        for py in 0..n {
            for px in 0..n {
                let (fx, fy) = (px as f64 + 0.5, py as f64 + 0.5);
                let d = rounded_rect_dist(fx, fy, pad, y, width, bar_h);
                let cover = (0.5 - d).clamp(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let filled = frac.is_some_and(|f| fx <= pad + width * f.clamp(0.0, 1.0).max(bar_h / width));
                let (rgb, alpha) = if filled {
                    (*rgb, 1.0)
                } else {
                    ([160, 160, 160], if frac.is_some() { 0.45 } else { 0.3 })
                };
                let a = (cover * alpha * 255.0).round() as u8;
                let o = (py * n + px) * 4;
                if a > data[o] {
                    data[o..o + 4].copy_from_slice(&[a, rgb[0], rgb[1], rgb[2]]);
                }
            }
        }
    }
    Icon {
        width: size,
        height: size,
        data,
    }
}

/// Simgede gösterilecek sağlayıcı: en dolu limiti olan.
fn headline_provider(snap: &Snapshot) -> Option<&ProviderReport> {
    snap.providers.iter().filter(|p| p.headline().is_some()).max_by(|a, b| {
        let pa = a.headline().map(|w| w.used_percent).unwrap_or(0.0);
        let pb = b.headline().map(|w| w.used_percent).unwrap_or(0.0);
        pa.total_cmp(&pb)
    })
}

/// Oturum + haftalık (yoksa ilk iki pencere).
fn two_windows(p: &ProviderReport) -> Vec<&UsageWindow> {
    let mut ws: Vec<&UsageWindow> = p.windows.iter().collect();
    ws.sort_by_key(|w| match w.id.as_str() {
        "session" => 0,
        "weekly" => 1,
        _ => 2,
    });
    ws.truncate(2);
    ws
}

impl KotaTray {
    fn provider_line(&self, p: &ProviderReport) -> String {
        let lang = self.lang;
        crate::i18n::set_fx(self.snap.as_ref().and_then(|s| s.fx.as_ref()));
        let mut bits: Vec<String> = two_windows(p)
            .iter()
            .map(|w| format!("{} {}", lang.window_short(w), lang.percent(w.used_percent, w.estimated)))
            .collect();
        if p.windows.is_empty() {
            match &p.balance {
                Some(b) => bits.push(lang.money(b.amount, &b.currency)),
                None => bits.push(lang.status(p)),
            }
        }
        if let Some(c) = p.local.as_ref().and_then(|l| l.cost_today) {
            let today = if lang == Lang::Tr { "bugün" } else { "today" };
            bits.push(format!("{} {today}", lang.usd(c)));
        }
        if p.service.as_ref().is_some_and(kota_core::status::is_incident) {
            bits.push(if lang == Lang::Tr { "⚠ kesinti".into() } else { "⚠ outage".into() });
        }
        format!("{} — {}", p.name, bits.join(" · "))
    }

    fn t(&self, tr: &'static str, en: &'static str) -> String {
        if self.lang == Lang::Tr { tr.into() } else { en.into() }
    }
}

impl Tray for KotaTray {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "kota".into()
    }

    fn title(&self) -> String {
        "Kota".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        let bars: Vec<(Option<f64>, [u8; 3])> = match self.snap.as_ref().and_then(headline_provider) {
            Some(p) => {
                let mut v: Vec<_> = two_windows(p)
                    .iter()
                    .map(|w| (Some(w.used_percent / 100.0), usage_rgb(w.used_percent, p.stale || w.estimated)))
                    .collect();
                if v.len() == 1 {
                    v.push((None, [0, 0, 0]));
                }
                v
            }
            None => vec![(None, [0, 0, 0]), (None, [0, 0, 0])],
        };
        [16, 22, 24, 32, 48, 64].iter().map(|&s| meter_icon(s, &bars)).collect()
    }

    fn tool_tip(&self) -> ToolTip {
        let description = match &self.snap {
            Some(s) if !s.providers.is_empty() => s
                .providers
                .iter()
                .map(|p| self.provider_line(p))
                .collect::<Vec<_>>()
                .join("\n"),
            Some(_) => self.t("Etkin sağlayıcı yok", "No providers enabled"),
            None => self.t("Kota servisi bekleniyor…", "Waiting for the Kota service…"),
        };
        ToolTip {
            title: "Kota".into(),
            description,
            icon_name: String::new(),
            icon_pixmap: Vec::new(),
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let mut items: Vec<MenuItem<Self>> = Vec::new();
        match &self.snap {
            Some(s) => {
                for p in &s.providers {
                    items.push(
                        StandardItem {
                            label: self.provider_line(p).replace('_', "__"),
                            enabled: false,
                            ..Default::default()
                        }
                        .into(),
                    );
                }
                if let Some(act) = &s.activity {
                    let cost: f64 = act.daily_cost.iter().sum();
                    let tokens: u64 = act.daily.iter().sum();
                    if tokens > 0 {
                        items.push(
                            StandardItem {
                                label: self.lang.history_line(
                                    act.daily.len(),
                                    tokens,
                                    (cost > 0.0).then_some(cost),
                                    act.unpriced_tokens,
                                ),
                                enabled: false,
                                ..Default::default()
                            }
                            .into(),
                        );
                    }
                }
            }
            None => items.push(
                StandardItem {
                    label: self.t("Kota servisi çalışmıyor", "Kota service is not running"),
                    enabled: false,
                    ..Default::default()
                }
                .into(),
            ),
        }
        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: self.t("Şimdi yenile", "Refresh now"),
                icon_name: "view-refresh".into(),
                activate: Box::new(|_: &mut Self| {
                    tokio::spawn(async {
                        let _ = dbus::fetch(true).await;
                    });
                }),
                ..Default::default()
            }
            .into(),
        );
        let paused = self.snap.as_ref().is_some_and(|s| s.paused);
        items.push(
            StandardItem {
                label: if paused {
                    self.t("Sürdür", "Resume")
                } else {
                    self.t("Duraklat", "Pause")
                },
                icon_name: if paused { "media-playback-start" } else { "media-playback-pause" }.into(),
                activate: Box::new(move |_: &mut Self| {
                    tokio::spawn(async move {
                        if let Some(p) = dbus::proxy().await {
                            let _ = p.set_settings(&format!("{{\"paused\":{}}}", !paused)).await;
                        }
                    });
                }),
                ..Default::default()
            }
            .into(),
        );
        items.push(
            StandardItem {
                label: self.t("Ayar dosyasını aç", "Open config file"),
                icon_name: "document-edit".into(),
                activate: Box::new(|_: &mut Self| {
                    let path = kota_core::paths::config_file();
                    if !path.exists() {
                        if let Some(dir) = path.parent() {
                            let _ = std::fs::create_dir_all(dir);
                        }
                        let _ = std::fs::write(&path, kota_core::config::Config::example());
                    }
                    let _ = std::process::Command::new("xdg-open").arg(&path).spawn();
                }),
                ..Default::default()
            }
            .into(),
        );
        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: self.t("Çık", "Quit"),
                icon_name: "application-exit".into(),
                activate: Box::new(|_: &mut Self| std::process::exit(0)),
                ..Default::default()
            }
            .into(),
        );
        items
    }
}

pub async fn run() -> Result<(), String> {
    let tray = KotaTray {
        snap: None,
        lang: Lang::detect(),
    };
    let handle = tray.spawn().await.map_err(|e| {
        format!(
            "{e}\n(Tepsi alanı bulunamadı. GNOME'da Kota eklentisini ya da AppIndicator eklentisini kullanın.)"
        )
    })?;
    // Servis yoksa simge "bekleniyor" der; her 30 sn'de bir göreli zamanlar tazelenir.
    let h = handle.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(30)).await;
            h.update(|_| ()).await;
        }
    });
    dbus::watch(move |snap| {
        let h = handle.clone();
        log::debug!("tray: snapshot {}", snap.generated_at);
        tokio::spawn(async move {
            h.update(|t| t.snap = Some(snap)).await;
        });
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_icon_fills_proportionally() {
        let icon = meter_icon(32, &[(Some(0.5), [255, 0, 0]), (None, [0, 0, 0])]);
        assert_eq!(icon.data.len(), 32 * 32 * 4);
        let px = |x: usize, y: usize| &icon.data[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4];
        // Üst çubuğun ortası (y≈10): sol yarı kırmızı, sağ yarı gri iz.
        let left = px(8, 10);
        let right = px(26, 10);
        assert_eq!(&left[1..], &[255, 0, 0]);
        assert!(left[0] > 200);
        assert_eq!(&right[1..], &[160, 160, 160]);
        // Köşe saydam.
        assert_eq!(px(0, 0)[0], 0);
        assert_eq!(usage_rgb(20.0, false), [63, 185, 80]);
        assert_eq!(usage_rgb(99.0, false), [255, 90, 79]);
        assert_eq!(usage_rgb(99.0, true), [125, 133, 144]);
    }
}
