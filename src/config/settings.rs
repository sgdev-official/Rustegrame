use serde::{Deserialize, Serialize};

use crate::features::auto_reply::AutoReplyRule;
use crate::config::paths;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Telegram application credentials from https://my.telegram.org.
    pub api_id: i32,
    pub api_hash: String,
    pub phone: String,

    // Privacy / stealth
    pub ghost_mode: bool,
    pub ghost_chats: Vec<String>,
    pub send_read_receipts: bool,
    pub hide_sponsored: bool,
    pub mute_keywords: Vec<String>,
    pub mute_regexes: Vec<String>,

    // Local automation
    pub auto_reply_enabled: bool,
    pub auto_reply_rules: Vec<AutoReplyRule>,

    // Memory & bandwidth optimizer
    pub auto_download_media: bool,
    pub max_auto_download_mb: u64,
    pub ram_cache_mb: u64,
    pub history_page_size: usize,

    // UX
    pub confirm_delete: bool,
    pub show_doodle_wallpaper: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            api_id: 0,
            api_hash: String::new(),
            phone: String::new(),
            ghost_mode: false,
            ghost_chats: Vec::new(),
            send_read_receipts: true,
            hide_sponsored: true,
            mute_keywords: Vec::new(),
            mute_regexes: Vec::new(),
            auto_reply_enabled: false,
            auto_reply_rules: Vec::new(),
            auto_download_media: false,
            max_auto_download_mb: 5,
            ram_cache_mb: 64,
            history_page_size: 60,
            confirm_delete: true,
            show_doodle_wallpaper: true,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let path = paths::settings_path();
        if !path.exists() {
            return Self::default();
        }
        match std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|s| toml::from_str::<Self>(&s).map_err(|e| e.to_string()))
        {
            Ok(mut settings) => {
                settings.sanitize();
                settings
            }
            Err(err) => {
                eprintln!("[rustegrams] could not parse settings.toml: {err}");
                Self::default()
            }
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        paths::ensure_dirs();
        let path = paths::settings_path();
        let text = toml::to_string_pretty(self)?;
        std::fs::write(&path, text)?;
        restrict_permissions(&path);
        Ok(())
    }

    pub fn api_configured(&self) -> bool {
        self.api_id > 0 && !self.api_hash.trim().is_empty()
    }

    pub fn sanitize(&mut self) {
        self.api_id = self.api_id.max(0);
        self.api_hash = self.api_hash.trim().to_string();
        self.phone = self.phone.trim().to_string();
        self.max_auto_download_mb = self.max_auto_download_mb.min(2048);
        self.ram_cache_mb = self.ram_cache_mb.clamp(16, 180);
        self.history_page_size = self.history_page_size.clamp(10, 200);
        self.mute_keywords.retain(|k| !k.trim().is_empty());
        self.mute_regexes.retain(|r| !r.trim().is_empty());
        self.ghost_chats.sort();
        self.ghost_chats.dedup();
    }
}

#[cfg(unix)]
fn restrict_permissions(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &std::path::Path) {
    // On Windows the file lives under %APPDATA%, protected by the user's ACL.
}
