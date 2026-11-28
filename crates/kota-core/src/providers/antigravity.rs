//! Antigravity (Google): `agy` CLI / Antigravity IDE kotaları.
//!
//! Bu makinede doğrulanan akış (Antigravity CLI 1.5.2, 2026-11-28):
//! - Giriş, anahtarlıkta `service=gemini username=antigravity` girdisinde JSON
//!   (`token.{access_token, refresh_token, expiry}`, `id_token_email`).
//!   Token tüketici (consumer) istemcisine ait; Code Assist uç noktaları
//!   `UNSUPPORTED_CLIENT` / 403 döner, istemci kimliği ikilide açık değil.
//!   Bu yüzden Kota token'ı kendisi kullanmaz.
//! - Kota verisi, `agy`nin yerel dil sunucusundaki
//!   `exa.language_server_pb.LanguageServerService/GetUserStatus` (Connect,
//!   JSON, `X-Codeium-Csrf-Token`) çağrısından gelir:
//!   `userStatus.userTier.name`, `planStatus`, ve model başına
//!   `cascadeModelConfigData.clientModelConfigs[].quotaInfo.{remainingFraction, resetTime}`.
//! - Sunucu kaynağı: (1) çalışan bir `agy --hub --hub-port=N --csrf_token=T`
//!   (IDE eklentisi böyle başlatır); yoksa (2) Kota kısa ömürlü özel bir hub
//!   başlatır: boş bir `--gemini_dir` (yalnız kullanıcının arayüz ayarları
//!   kopyalanır; MCP sunucuları ve eklentiler yüklenmez), yaklaşık 20 sn'de
//!   giriş yapar, veri okunur, süreç grubu kapatılır. En fazla 15 dakikada bir.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};

use super::common::pretty_plan;
use super::{FetchContext, KeyStore, Provider};
use crate::jsonx::{f64_of, str_of, time_of};
use crate::model::{Detail, ProviderReport, Source, Status, UsageWindow};
use crate::paths;

pub const LOGIN_COMMAND: &[&str] = &["agy"];
/// `agy`nin anahtarlık girdisi (go-keyring: `service`, `username`).
pub const KEYRING_SERVICE: &str = "gemini";
pub const KEYRING_USER: &str = "antigravity";
const RPC: &str = "exa.language_server_pb.LanguageServerService/GetUserStatus";
/// Özel hub en fazla bu sıklıkla başlatılır (kotalar haftalık yenilenir).
const SPAWN_EVERY: Duration = Duration::minutes(15);
const MAX_WINDOWS: usize = 6;

/// `agy` ikilisi: `~/.gemini/bin/agy` (kurucunun yeri), sonra PATH.
pub fn agy_binary() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "agy.exe" } else { "agy" };
    let own = paths::home_dir().join(".gemini").join("bin").join(exe);
    if own.is_file() {
        return Some(own);
    }
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(exe))
        .find(|p| p.is_file())
}

/// Anahtarlıktaki giriş kaydı (JSON).
fn stored_login(keys: &dyn KeyStore) -> Option<Value> {
    let s = keys.external(KEYRING_SERVICE, KEYRING_USER)?;
    serde_json::from_str(s.expose()).ok()
}

/// Giriş yapılmış hesabın e-postası (profil adı önerisi).
pub fn signed_in_email(keys: &dyn KeyStore) -> Option<String> {
    stored_login(keys)?
        .get("id_token_email")
        .and_then(str_of)
        .filter(|e| !e.is_empty())
        .map(str::to_string)
}

#[derive(Default)]
struct State {
    /// Son başarılı `userStatus` ve okunduğu an.
    last: Option<(DateTime<Utc>, Value)>,
    last_spawn: Option<DateTime<Utc>>,
}

pub struct AntigravityProvider {
    keys: Arc<dyn KeyStore>,
    state: Mutex<State>,
    /// Testler: sabit bir sunucu adresi (port, csrf) kullan, süreç arama/başlatma yapma.
    fixed_server: Option<(String, String)>,
}

impl AntigravityProvider {
    pub fn new(keys: Arc<dyn KeyStore>) -> Self {
        Self {
            keys,
            state: Mutex::new(State::default()),
            fixed_server: None,
        }
    }

    pub fn with_server(mut self, base_url: impl Into<String>, csrf: impl Into<String>) -> Self {
        self.fixed_server = Some((base_url.into(), csrf.into()));
        self
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Yerel sunucudan `userStatus`. Model listesi boşsa (giriş sürüyor) `None`.
    async fn query(ctx: &FetchContext, base: &str, csrf: &str) -> Result<Value, String> {
        let resp = ctx
            .http
            .post(format!("{base}/{RPC}"))
            .header("Content-Type", "application/json")
            .header("Connect-Protocol-Version", "1")
            .header("X-Codeium-Csrf-Token", csrf)
            .body("{}")
            .timeout(std::time::Duration::from_secs(8))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let v: Value = resp.json().await.map_err(|e| e.to_string())?;
        let us = v.get("userStatus").cloned().ok_or("no userStatus")?;
        if us
            .pointer("/cascadeModelConfigData/clientModelConfigs")
            .and_then(Value::as_array)
            .is_none_or(|a| a.is_empty())
        {
            return Err("not signed in yet".into());
        }
        Ok(us)
    }

    async fn obtain(&self, ctx: &FetchContext) -> Result<(DateTime<Utc>, Value, bool), String> {
        if let Some((base, csrf)) = &self.fixed_server {
            return Self::query(ctx, base, csrf).await.map(|v| (ctx.now, v, false));
        }
        // 1) Çalışan bir hub (IDE eklentisi ya da kullanıcının başlattığı).
        for (port, csrf) in hub::running() {
            if let Ok(v) = Self::query(ctx, &format!("http://127.0.0.1:{port}"), &csrf).await {
                return Ok((ctx.now, v, true));
            }
        }
        // 2) Taze önbellek.
        {
            let st = self.lock();
            if let (Some((at, v)), Some(spawned)) = (&st.last, st.last_spawn)
                && ctx.now - spawned < SPAWN_EVERY
            {
                return Ok((*at, v.clone(), false));
            }
            if st.last_spawn.is_some_and(|t| ctx.now - t < SPAWN_EVERY) {
                return Err("waiting before the next Antigravity read".into());
            }
        }
        // 3) Kısa ömürlü özel hub.
        self.lock().last_spawn = Some(ctx.now);
        let bin = agy_binary().ok_or("agy not found")?;
        let v = hub::read_once(ctx, &bin).await?;
        Ok((ctx.now, v, true))
    }
}

#[async_trait]
impl Provider for AntigravityProvider {
    fn id(&self) -> &'static str {
        "antigravity"
    }

    fn name(&self) -> &'static str {
        "Antigravity"
    }

    async fn fetch(&self, ctx: &FetchContext) -> ProviderReport {
        let mut report = ProviderReport::new(self.id(), self.name());
        report.login_command = Some(LOGIN_COMMAND.iter().map(|s| s.to_string()).collect());
        if self.fixed_server.is_none() {
            if agy_binary().is_none() {
                report.set_status(Status::NotConnected, "not_installed", "Antigravity CLI (agy) is not installed");
                return report;
            }
            if stored_login(self.keys.as_ref()).is_none() {
                report.set_status(Status::NotConnected, "no_credentials", "Antigravity is not signed in; run `agy`");
                return report;
            }
        }
        match self.obtain(ctx).await {
            Ok((at, us, fresh)) => {
                if fresh {
                    self.lock().last = Some((at, us.clone()));
                }
                apply_status(&mut report, &us, ctx);
                report.fetched_at = Some(at);
                report.source = Some(Source::Api);
            }
            Err(e) => {
                // Önceki pencereler motor tarafından "eski veri" olarak korunur.
                report.set_status(Status::Error, "local_server", e);
            }
        }
        report
    }
}

/// `userStatus` → plan, pencereler (model başına kota) ve ayrıntılar.
pub fn apply_status(report: &mut ProviderReport, us: &Value, ctx: &FetchContext) {
    let tier = us.pointer("/userTier/name").and_then(str_of);
    let plan = us.pointer("/planStatus/planInfo/planName").and_then(str_of);
    report.plan = tier
        .map(|t| t.trim_start_matches("Antigravity ").to_string())
        .or_else(|| plan.map(|p| pretty_plan(p, None)));
    let mut windows: Vec<UsageWindow> = Vec::new();
    for c in us
        .pointer("/cascadeModelConfigData/clientModelConfigs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(q) = c.get("quotaInfo") else { continue };
        let Some(frac) = q.get("remainingFraction").and_then(f64_of) else {
            continue;
        };
        let label = c
            .get("label")
            .and_then(str_of)
            .or_else(|| c.pointer("/modelOrAlias/model").and_then(str_of))
            .unwrap_or("model");
        let used = ((1.0 - frac) * 100.0).clamp(0.0, 100.0);
        let resets = q.get("resetTime").and_then(time_of);
        windows.push(UsageWindow::new(
            format!("model:{label}"),
            label,
            used,
            resets,
            None,
            &ctx.thresholds,
        ));
    }
    windows.sort_by(|a, b| b.used_percent.total_cmp(&a.used_percent).then_with(|| a.id.cmp(&b.id)));
    // Aynı kota havuzunu paylaşan modeller (aynı yüzde ve sıfırlanma) tek satıra iner.
    let mut seen: Vec<(i64, Option<DateTime<Utc>>)> = Vec::new();
    let mut grouped: Vec<UsageWindow> = Vec::new();
    for w in windows {
        let key = ((w.used_percent * 10.0).round() as i64, w.resets_at);
        if let Some(i) = seen.iter().position(|k| *k == key) {
            let g = &mut grouped[i];
            if !g.label.ends_with('…') && g.label.len() < 40 {
                g.label = format!("{} +", g.label.trim_end_matches(" +"));
            }
            continue;
        }
        seen.push(key);
        grouped.push(w);
    }
    grouped.truncate(MAX_WINDOWS);
    report.windows = grouped;
    let ps = us.get("planStatus");
    let credits = |k: &str| ps.and_then(|p| p.get(k)).and_then(f64_of);
    if let Some(prompt) = credits("availablePromptCredits") {
        let flow = credits("availableFlowCredits");
        let value = match flow {
            Some(f) => format!("{prompt:.0} prompt · {f:.0} flow"),
            None => format!("{prompt:.0} prompt"),
        };
        report.details.push(Detail {
            id: "credits".into(),
            label: "Credits".into(),
            value,
        });
    }
    if let Some(email) = us.get("email").and_then(str_of).filter(|e| !e.is_empty()) {
        report.details.push(Detail {
            id: "account".into(),
            label: "Account".into(),
            value: email.to_string(),
        });
    }
}

/// Yerel `agy` hub süreçleri: bulma ve kısa ömürlü başlatma.
mod hub {
    use super::*;

    /// Çalışan hub'lar: `--hub-port=N` ve `--csrf_token=T` argümanları olan `agy` süreçleri.
    #[cfg(target_os = "linux")]
    pub fn running() -> Vec<(u16, String)> {
        let mut out = Vec::new();
        let Ok(dir) = std::fs::read_dir("/proc") else { return out };
        for e in dir.flatten() {
            let name = e.file_name();
            if !name.to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let Ok(exe) = std::fs::read_link(e.path().join("exe")) else { continue };
            if exe.file_name().is_none_or(|n| n != "agy") {
                continue;
            }
            let Ok(cmd) = std::fs::read(e.path().join("cmdline")) else { continue };
            let args: Vec<String> = cmd
                .split(|b| *b == 0)
                .map(|a| String::from_utf8_lossy(a).into_owned())
                .collect();
            let get = |k: &str| args.iter().find_map(|a| a.strip_prefix(k).map(str::to_string));
            if let (Some(port), Some(csrf)) = (get("--hub-port="), get("--csrf_token="))
                && let Ok(p) = port.parse()
            {
                out.push((p, csrf));
            }
        }
        out
    }

    #[cfg(not(target_os = "linux"))]
    pub fn running() -> Vec<(u16, String)> {
        Vec::new()
    }

    /// Özel hub'ın veri dizini; kullanıcının yalnız arayüz ayarları kopyalanır
    /// (ilk açılış sorusu atlanır; MCP sunucuları ve eklentiler yüklenmez).
    fn prepare_dir() -> std::io::Result<PathBuf> {
        let dir = paths::cache_dir().join("antigravity-hub");
        std::fs::create_dir_all(dir.join("config"))?;
        let user = std::fs::read_to_string(paths::home_dir().join(".gemini/config/config.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            .and_then(|v| v.get("userSettings").cloned())
            .unwrap_or_else(|| json!({}));
        std::fs::write(
            dir.join("config/config.json"),
            serde_json::to_vec(&json!({ "userSettings": user })).unwrap_or_default(),
        )?;
        Ok(dir)
    }

    #[cfg(unix)]
    pub async fn read_once(ctx: &FetchContext, bin: &std::path::Path) -> Result<Value, String> {
        let dir = prepare_dir().map_err(|e| e.to_string())?;
        let hub = spawn(bin, &dir).map_err(|e| format!("could not start agy: {e}"))?;
        let base = format!("http://127.0.0.1:{}", hub.port);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(45);
        let mut last = String::from("no answer");
        while std::time::Instant::now() < deadline {
            tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
            match AntigravityProvider::query(ctx, &base, &hub.csrf).await {
                Ok(v) => return Ok(v),
                Err(e) => last = e,
            }
        }
        Err(format!("Antigravity did not answer: {last}"))
    }

    #[cfg(not(unix))]
    pub async fn read_once(_ctx: &FetchContext, _bin: &std::path::Path) -> Result<Value, String> {
        Err("open Antigravity to read its quota".into())
    }

    /// Sahte terminalde çalışan hub; düşürülünce süreç grubu kapatılır.
    #[cfg(unix)]
    pub struct Hub {
        child: std::process::Child,
        pub port: u16,
        pub csrf: String,
        /// `--gemini_dir=…` argümanı (artık süreçleri bulmak için).
        dir_arg: String,
    }

    /// Özel dizinimizi kullanan artık `agy` süreçleri (ör. kendi oturumunu açan
    /// `--bg-updater`). Dizin Kota'ya özgü olduğundan kullanıcının `agy`sine dokunulmaz.
    #[cfg(target_os = "linux")]
    fn leftovers(dir_arg: &str) -> Vec<libc::pid_t> {
        let mut out = Vec::new();
        let Ok(dir) = std::fs::read_dir("/proc") else { return out };
        for e in dir.flatten() {
            let Ok(pid) = e.file_name().to_string_lossy().parse::<libc::pid_t>() else { continue };
            let Ok(cmd) = std::fs::read(e.path().join("cmdline")) else { continue };
            if cmd.split(|b| *b == 0).any(|a| a == dir_arg.as_bytes()) {
                out.push(pid);
            }
        }
        out
    }

    #[cfg(not(target_os = "linux"))]
    fn leftovers(_dir_arg: &str) -> Vec<libc::pid_t> {
        Vec::new()
    }

    #[cfg(unix)]
    impl Drop for Hub {
        fn drop(&mut self) {
            let stray = leftovers(&self.dir_arg);
            for pid in &stray {
                // SAFETY: yalnız Kota'nın özel dizinini kullanan süreçler.
                unsafe {
                    libc::kill(*pid, libc::SIGTERM);
                }
            }
            let pid = self.child.id() as libc::pid_t;
            // SAFETY: kendi başlattığımız süreç grubuna sinyal.
            unsafe {
                libc::kill(-pid, libc::SIGTERM);
            }
            for _ in 0..20 {
                if matches!(self.child.try_wait(), Ok(Some(_))) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            unsafe {
                libc::kill(-pid, libc::SIGKILL);
            }
            let _ = self.child.wait();
        }
    }

    #[cfg(unix)]
    fn random_hex(n: usize) -> String {
        use std::io::Read;
        let mut buf = vec![0u8; n];
        if std::fs::File::open("/dev/urandom")
            .and_then(|mut f| f.read_exact(&mut buf))
            .is_err()
        {
            let t = Utc::now().timestamp_nanos_opt().unwrap_or_default() as u64;
            buf.iter_mut().enumerate().for_each(|(i, b)| *b = (t >> ((i % 8) * 8)) as u8);
        }
        buf.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[cfg(unix)]
    pub fn spawn(bin: &std::path::Path, dir: &std::path::Path) -> std::io::Result<Hub> {
        use std::os::fd::{FromRawFd, OwnedFd};
        use std::os::unix::process::CommandExt;
        use std::process::{Command, Stdio};

        let port = std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let csrf = random_hex(16);
        let (mut master, mut slave) = (0, 0);
        let ws = libc::winsize {
            ws_row: 40,
            ws_col: 120,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        // SAFETY: openpty iki geçerli tanıtıcı yazar ya da -1 döner.
        if unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null(), &ws) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // SAFETY: openpty'nin döndürdüğü tanıtıcıların sahipliği bize geçer.
        let master = unsafe { OwnedFd::from_raw_fd(master) };
        let slave = unsafe { OwnedFd::from_raw_fd(slave) };
        let dir_arg = format!("--gemini_dir={}", dir.display());
        // Önceki turdan kalanlar varsa kapat.
        for pid in leftovers(&dir_arg) {
            // SAFETY: yalnız Kota'nın özel dizinini kullanan süreçler.
            unsafe {
                libc::kill(pid, libc::SIGTERM);
            }
        }
        let mut cmd = Command::new(bin);
        cmd.arg("--hub")
            .arg(format!("--hub-port={port}"))
            .arg("--app_data_dir=kota")
            .arg(&dir_arg)
            .arg(format!("--csrf_token={csrf}"))
            .env("TERM", "xterm-256color")
            .stdin(Stdio::from(slave.try_clone()?))
            .stdout(Stdio::from(slave.try_clone()?))
            .stderr(Stdio::from(slave));
        // SAFETY: fork sonrası yalnız async-signal-safe çağrılar (setsid, ioctl).
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                libc::ioctl(0, libc::TIOCSCTTY as _, 0);
                Ok(())
            });
        }
        let child = cmd.spawn()?;
        // Arayüz çıktısını boşalt (tampon dolarsa süreç durur).
        std::thread::spawn(move || {
            use std::io::Read;
            let mut f = std::fs::File::from(master);
            let mut buf = [0u8; 8192];
            while matches!(f.read(&mut buf), Ok(n) if n > 0) {}
        });
        Ok(Hub {
            child,
            port,
            csrf,
            dir_arg,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::StaticKeys;
    use crate::testutil::{FakeServer, ctx};
    use std::collections::HashMap;

    fn fixture() -> Value {
        serde_json::from_str(include_str!("../../tests/fixtures/antigravity_user_status_2026-11-28.json")).unwrap()
    }

    #[test]
    fn parses_user_status() {
        let c = ctx(Utc::now());
        let mut r = ProviderReport::new("antigravity", "Antigravity");
        apply_status(&mut r, &fixture()["userStatus"], &c);
        assert_eq!(r.plan.as_deref(), Some("Starter Quota"));
        // Sonnet %65 kullanıldı ve ayrı satır; geri kalan %0'lar tek havuz satırı.
        assert_eq!(r.windows[0].label, "Claude Sonnet 4.6 (Thinking)");
        assert!((r.windows[0].used_percent - 65.0).abs() < 1e-9);
        assert_eq!(r.windows.len(), 2);
        assert!(r.windows[1].label.ends_with(" +"));
        assert_eq!(r.windows[1].used_percent, 0.0);
        assert!(r.windows[0].resets_at.is_some());
        assert!(r.details.iter().any(|d| d.id == "credits" && d.value == "500 prompt · 100 flow"));
        assert!(r.details.iter().any(|d| d.id == "account" && d.value == "user@example.com"));
    }

    #[tokio::test]
    async fn reads_from_local_server_with_csrf() {
        let body = serde_json::to_string(&fixture()).unwrap();
        let server = FakeServer::start(move |_| (200, body.clone()));
        let p = AntigravityProvider::new(Arc::new(StaticKeys(HashMap::new()))).with_server(server.url(""), "tok123");
        let r = p.fetch(&ctx(Utc::now())).await;
        assert_eq!(r.status, Status::Ok, "{:?}", r.message);
        assert_eq!(r.windows.len(), 2);
        let req = &server.requests()[0];
        assert!(req.path.ends_with("/GetUserStatus"));
        assert_eq!(req.header("x-codeium-csrf-token"), Some("tok123"));
    }

    #[tokio::test]
    async fn not_signed_in_server_is_error() {
        let server = FakeServer::start(|_| (200, r#"{"userStatus":{"cascadeModelConfigData":{"errorMessage":"x"}}}"#.into()));
        let p = AntigravityProvider::new(Arc::new(StaticKeys(HashMap::new()))).with_server(server.url(""), "t");
        let r = p.fetch(&ctx(Utc::now())).await;
        assert_eq!(r.status, Status::Error);
        assert!(r.windows.is_empty());
    }
}
