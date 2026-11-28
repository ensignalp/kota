//! Hesap profilleri: her sağlayıcıda birden fazla hesap arasında geçiş.
//!
//! Profil = sağlayıcının giriş bilgisinin tam kopyası:
//! - Claude: `~/.claude/.credentials.json` (+ `~/.claude.json` → `oauthAccount`)
//! - Codex: `~/.codex/auth.json`
//! - Gemini: `~/.gemini/oauth_creds.json` (+ `google_accounts.json`)
//! - Antigravity: anahtarlıktaki `service=gemini username=antigravity` girdisi
//! - Copilot: Kota'daki GitHub token'ı ya da `~/.config/github-copilot/{apps,hosts}.json`
//! - API anahtarlı sağlayıcılar: Kota'nın anahtarlıktaki anahtarı
//!
//! Kopyalar anahtarlıkta saklanır; diskte yalnızca hangi profilin etkin olduğu
//! (`~/.config/kota/accounts.json`, gizli bilgi içermez) tutulur.
//!
//! Geçişte önce etkin profil, giriş bilgisinin *güncel* hâliyle yeniden
//! kaydedilir: CLI'ler token'ları yenileyip yazdığından eski kopya bayatlamış
//! olabilir. Claude dosyası, Claude Code'un yenileme kilidi alınarak yazılır.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use base64::Engine as _;
use kota_core::paths;
use kota_core::providers::antigravity;
use kota_core::providers::claude::auth::{self, DirLock};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::keyring;

/// Profil desteklenen sağlayıcılar (ayarlar penceresi bu sırayla gösterir).
pub const PROVIDERS: &[&str] = &[
    "claude",
    "codex",
    "gemini",
    "antigravity",
    "copilot",
    "zai",
    "openrouter",
    "deepseek",
    "moonshot",
    "siliconflow",
    "openai",
    "anthropic",
];

/// Giriş bilgisinin nerede durduğu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Claude,
    Codex,
    Gemini,
    Antigravity,
    Copilot,
    ApiKey,
}

fn kind(provider: &str) -> Option<Kind> {
    Some(match provider {
        "claude" => Kind::Claude,
        "codex" => Kind::Codex,
        "gemini" => Kind::Gemini,
        "antigravity" => Kind::Antigravity,
        "copilot" => Kind::Copilot,
        p if PROVIDERS.contains(&p) => Kind::ApiKey,
        _ => return None,
    })
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Stored {
    /// Ana giriş bilgisi (dosya içeriği, anahtarlık değeri ya da API anahtarı).
    file: String,
    /// Claude: `~/.claude.json` → `oauthAccount`.
    #[serde(default)]
    account: Option<Value>,
    /// Yan dosyalar (dosya adı → içerik) ve Copilot için `key`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    extra: BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
pub struct Profile {
    pub provider: String,
    pub name: String,
    pub active: bool,
}

fn state_path() -> PathBuf {
    paths::config_file().with_file_name("accounts.json")
}

fn load_state() -> BTreeMap<String, String> {
    fs::read_to_string(state_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_state(state: &BTreeMap<String, String>) -> Result<(), String> {
    let p = state_path();
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::write(&p, serde_json::to_string_pretty(state).unwrap_or_default()).map_err(|e| e.to_string())
}

fn check_provider(provider: &str) -> Result<Kind, String> {
    kind(provider).ok_or_else(|| format!("accounts are supported for: {}", PROVIDERS.join(", ")))
}

fn check_name(name: &str) -> Result<(), String> {
    let ok = !name.trim().is_empty() && name.len() <= 64 && !name.chars().any(|c| c.is_control());
    if ok { Ok(()) } else { Err("invalid profile name".into()) }
}

fn gemini_dir() -> PathBuf {
    paths::home_dir().join(".gemini")
}

fn copilot_dir() -> PathBuf {
    dirs_config().join("github-copilot")
}

fn dirs_config() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| paths::home_dir().join(".config"))
}

const COPILOT_FILES: &[&str] = &["apps.json", "hosts.json"];
const GEMINI_SIDE: &str = "google_accounts.json";

fn claude_cred_path() -> PathBuf {
    paths::claude_config_dir().join(auth::CREDENTIALS_FILE)
}

/// `~/.claude.json` (CLAUDE_CONFIG_DIR verilmişse onun içinde).
fn claude_json_path() -> PathBuf {
    match std::env::var_os("CLAUDE_CONFIG_DIR").filter(|v| !v.is_empty()) {
        Some(dir) => PathBuf::from(dir).join(".claude.json"),
        None => paths::home_dir().join(".claude.json"),
    }
}

fn read_json_file(path: &std::path::Path, what: &str) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{what} is not logged in ({}): {e}", path.display()))?;
    serde_json::from_str::<Value>(&text).map_err(|e| format!("{} is not JSON: {e}", path.display()))?;
    Ok(text)
}

fn read_current(provider: &str) -> Result<Stored, String> {
    let mut st = Stored::default();
    match check_provider(provider)? {
        Kind::Claude => {
            st.file = read_json_file(&claude_cred_path(), "claude")?;
            st.account = fs::read_to_string(claude_json_path())
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .and_then(|v| v.get("oauthAccount").cloned());
        }
        Kind::Codex => st.file = read_json_file(&paths::codex_home().join("auth.json"), "codex")?,
        Kind::Gemini => {
            st.file = read_json_file(&gemini_dir().join("oauth_creds.json"), "gemini")?;
            if let Ok(side) = fs::read_to_string(gemini_dir().join(GEMINI_SIDE)) {
                st.extra.insert(GEMINI_SIDE.into(), side);
            }
        }
        Kind::Antigravity => {
            st.file = keyring::external_get(antigravity::KEYRING_SERVICE, antigravity::KEYRING_USER)
                .ok_or("Antigravity is not signed in (run `agy`)")?;
        }
        Kind::Copilot => {
            if let Some(k) = keyring::key_get("copilot") {
                st.extra.insert("key".into(), k);
            }
            for f in COPILOT_FILES {
                if let Ok(t) = fs::read_to_string(copilot_dir().join(f)) {
                    st.extra.insert((*f).into(), t);
                }
            }
            if st.extra.is_empty() {
                return Err("GitHub Copilot is not signed in".into());
            }
        }
        Kind::ApiKey => {
            st.file = keyring::key_get(provider).ok_or_else(|| format!("{provider} has no API key saved in Kota"))?;
        }
    }
    Ok(st)
}

fn jwt_email(jwt: &str) -> Option<String> {
    let payload = jwt.split('.').nth(1)?;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    let claims: Value = serde_json::from_slice(&bytes).ok()?;
    claims.get("email")?.as_str().map(String::from)
}

/// Etkin hesabın e-postası ya da kullanıcı adı (profil adı önerisi).
pub fn current_email(provider: &str) -> Option<String> {
    let cur = read_current(provider).ok()?;
    match kind(provider)? {
        Kind::Claude => cur.account?.get("emailAddress")?.as_str().map(String::from),
        Kind::Codex => {
            let v: Value = serde_json::from_str(&cur.file).ok()?;
            jwt_email(v.pointer("/tokens/id_token")?.as_str()?)
        }
        Kind::Gemini => {
            let side: Value = serde_json::from_str(cur.extra.get(GEMINI_SIDE)?).ok()?;
            side.get("active")?.as_str().map(String::from).or_else(|| {
                let v: Value = serde_json::from_str(&cur.file).ok()?;
                jwt_email(v.get("id_token")?.as_str()?)
            })
        }
        Kind::Antigravity => {
            let v: Value = serde_json::from_str(&cur.file).ok()?;
            v.get("id_token_email")?.as_str().filter(|e| !e.is_empty()).map(String::from)
        }
        Kind::Copilot => COPILOT_FILES.iter().find_map(|f| {
            let v: Value = serde_json::from_str(cur.extra.get(*f)?).ok()?;
            v.as_object()?
                .values()
                .find_map(|e| e.get("user").and_then(Value::as_str).map(String::from))
        }),
        Kind::ApiKey => None,
    }
}

pub fn list() -> Vec<Profile> {
    let state = load_state();
    let mut v: Vec<Profile> = keyring::profile_list()
        .into_iter()
        .map(|(provider, name)| Profile {
            active: state.get(&provider) == Some(&name),
            provider,
            name,
        })
        .collect();
    v.sort_by(|a, b| a.provider.cmp(&b.provider).then(a.name.cmp(&b.name)));
    v
}

/// Etkin giriş bilgisini `name` adıyla kaydeder ve onu etkin profil yapar.
pub fn save(provider: &str, name: Option<&str>) -> Result<String, String> {
    check_provider(provider)?;
    let name = match name {
        Some(n) => n.trim().to_string(),
        None => current_email(provider).ok_or("give a profile name")?,
    };
    check_name(&name)?;
    let cur = read_current(provider)?;
    let data = serde_json::to_string(&cur).map_err(|e| e.to_string())?;
    keyring::profile_store(provider, &name, &data)?;
    let mut state = load_state();
    state.insert(provider.to_string(), name.clone());
    save_state(&state)?;
    Ok(name)
}

pub fn remove(provider: &str, name: &str) -> Result<(), String> {
    check_provider(provider)?;
    keyring::profile_clear(provider, name)?;
    let mut state = load_state();
    if state.get(provider).map(String::as_str) == Some(name) {
        state.remove(provider);
        save_state(&state)?;
    }
    Ok(())
}

fn write_private(path: &std::path::Path, data: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    auth::write_atomic(path, data.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

/// `name` profiline geçer.
pub fn switch(provider: &str, name: &str) -> Result<(), String> {
    let k = check_provider(provider)?;
    let raw = keyring::profile_get(provider, name).ok_or_else(|| format!("no profile {provider}/{name}"))?;
    let target: Stored = serde_json::from_str(&raw).map_err(|e| format!("damaged profile: {e}"))?;
    let mut state = load_state();
    // Etkin profilin güncel token'larını kaybetme.
    if let Some(active) = state.get(provider).cloned()
        && active != name
        && let Ok(cur) = read_current(provider)
    {
        let data = serde_json::to_string(&cur).map_err(|e| e.to_string())?;
        keyring::profile_store(provider, &active, &data)?;
    }
    match k {
        Kind::Claude => {
            let dir = paths::claude_config_dir();
            let lock = acquire(&dir.join(auth::LOCK_DIR))?;
            let legacy = acquire(&auth::legacy_lock_path(&dir))?;
            auth::write_atomic(&claude_cred_path(), target.file.as_bytes()).map_err(|e| e.to_string())?;
            drop((lock, legacy));
            if let Some(account) = target.account {
                set_oauth_account(account)?;
            }
        }
        Kind::Codex => write_private(&paths::codex_home().join("auth.json"), &target.file)?,
        Kind::Gemini => {
            write_private(&gemini_dir().join("oauth_creds.json"), &target.file)?;
            if let Some(side) = target.extra.get(GEMINI_SIDE) {
                write_private(&gemini_dir().join(GEMINI_SIDE), side)?;
            }
        }
        Kind::Antigravity => {
            serde_json::from_str::<Value>(&target.file).map_err(|e| format!("damaged profile: {e}"))?;
            keyring::external_store(antigravity::KEYRING_SERVICE, antigravity::KEYRING_USER, &target.file)?;
        }
        Kind::Copilot => {
            match target.extra.get("key") {
                Some(key) => keyring::store("copilot", key)?,
                None => {
                    let _ = keyring::clear("copilot");
                }
            }
            for f in COPILOT_FILES {
                if let Some(t) = target.extra.get(*f) {
                    write_private(&copilot_dir().join(f), t)?;
                }
            }
        }
        Kind::ApiKey => keyring::store(provider, &target.file)?,
    }
    state.insert(provider.to_string(), name.to_string());
    save_state(&state)
}

/// Claude Code'un kilidini birkaç kez dener (o sırada token yeniliyor olabilir).
fn acquire(path: &std::path::Path) -> Result<DirLock, String> {
    for _ in 0..20 {
        match DirLock::try_acquire(path, auth::LOCK_STALE) {
            Ok(Some(l)) => return Ok(l),
            Ok(None) => std::thread::sleep(Duration::from_millis(250)),
            Err(e) => return Err(format!("lock {}: {e}", path.display())),
        }
    }
    Err("Claude Code is refreshing its token; try again in a few seconds".into())
}

/// `~/.claude.json` içinde yalnızca `oauthAccount` alanını değiştirir.
fn set_oauth_account(account: Value) -> Result<(), String> {
    let p = claude_json_path();
    let Ok(text) = fs::read_to_string(&p) else {
        return Ok(()); // dosya yoksa Claude Code ilk açılışta oluşturur
    };
    let mut v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", p.display()))?;
    let Some(obj) = v.as_object_mut() else { return Ok(()) };
    obj.insert("oauthAccount".into(), account);
    let out = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
    auth::write_atomic(&p, out.as_bytes()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_catalog_provider_has_a_kind() {
        for e in kota_core::providers::catalog() {
            assert!(kind(e.id).is_some(), "{} has no account source", e.id);
            assert!(PROVIDERS.contains(&e.id), "{} missing from PROVIDERS", e.id);
        }
        assert!(kind("nope").is_none());
    }

    #[test]
    fn old_profiles_without_extra_still_parse() {
        let s: Stored = serde_json::from_str(r#"{"file":"{}","account":null}"#).unwrap();
        assert!(s.extra.is_empty());
        let out = serde_json::to_string(&s).unwrap();
        assert!(!out.contains("extra"));
        assert_eq!(
            jwt_email("x.eyJlbWFpbCI6ImFAYi5jIn0.y").as_deref(),
            Some("a@b.c")
        );
    }
}
