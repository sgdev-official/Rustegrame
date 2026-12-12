//! Ghost / stealth mode.
//!
//! Rustegrams never automatically marks messages as read and never emits a
//! typing action unless a future feature explicitly asks for it. Ghost mode
//! adds an account-wide offline status on top:
//!
//! * global ghost mode -> `account.updateStatus(offline: true)` is refreshed
//!   periodically by the MTProto worker;
//! * per-chat ghost mode -> automatic read receipts and typing are suppressed
//!   for that chat. Rustegrams already requires an explicit "Mark read" click,
//!   so this remains true even if auto-read is enabled in settings.

use grammers_client::tl;

use crate::config::settings::Settings;

#[derive(Clone, Debug, Default)]
pub struct GhostMode {
    pub global: bool,
    pub chats: std::collections::HashSet<String>,
}

impl GhostMode {
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            global: settings.ghost_mode,
            chats: settings.ghost_chats.iter().cloned().collect(),
        }
    }

    pub fn active_for(&self, chat_id: &str) -> bool {
        self.global || self.chats.contains(chat_id)
    }
}

/// Force the account offline (or restore online presence).
pub async fn apply_offline_status(
    client: &grammers_client::Client,
    offline: bool,
) -> Result<(), String> {
    client
        .invoke(&tl::functions::account::UpdateStatus { offline })
        .await
        .map(|_| ())
        .map_err(|e| format!("account.updateStatus failed: {e}"))
}
