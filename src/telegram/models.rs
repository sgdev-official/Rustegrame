//! UI-facing snapshots of Telegram peers and messages.
//!
//! Grammers types are kept inside the MTProto worker. The UI only receives
//! plain, cloneable structs, which keeps rendering fast and avoids leaking
//! protocol details into egui code.

use std::time::{SystemTime, UNIX_EPOCH};

use grammers_client::message::Message;
use grammers_client::peer::{Dialog, Peer};

use crate::features::ad_filter::AdFilter;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatKind {
    Private,
    Group,
    Channel,
    Bot,
    Community,
}

impl ChatKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Group => "group",
            Self::Channel => "channel",
            Self::Bot => "bot",
            Self::Community => "community",
        }
    }

    pub fn is_groupish(self) -> bool {
        matches!(self, Self::Group | Self::Channel | Self::Community)
    }

    pub fn is_bot(self) -> bool {
        matches!(self, Self::Bot)
    }
}

#[derive(Clone, Debug)]
pub struct ChatSummary {
    pub id: String,
    pub title: String,
    pub kind: ChatKind,
    pub last_text: String,
    pub last_secs: i64,
    pub unread: i32,
    pub mentions: i32,
    pub pinned: bool,
    pub muted: bool,
}

impl ChatSummary {
    pub fn from_dialog(dialog: &Dialog, filter: &AdFilter) -> Self {
        let peer = dialog.peer();
        let title = peer
            .name()
            .map(str::to_string)
            .unwrap_or_else(|| "Unnamed chat".to_string());

        let kind = match peer {
            Peer::User(_) => {
                let username = peer.username().unwrap_or("").to_ascii_lowercase();
                if username.ends_with("bot") {
                    ChatKind::Bot
                } else {
                    ChatKind::Private
                }
            }
            Peer::Group(_) => ChatKind::Group,
            Peer::Channel(_) => ChatKind::Channel,
            Peer::Community(_) => ChatKind::Community,
        };

        let (unread, mentions, pinned) = match &dialog.raw {
            grammers_client::tl::enums::Dialog::Dialog(d) => {
                (d.unread_count.max(0), d.unread_mentions_count.max(0), d.pinned)
            }
            _ => (0, 0, false),
        };

        let (last_text, last_secs, muted) = match &dialog.last_message {
            Some(message) => {
                let raw = message.text();
                let hidden = filter.is_hidden(raw);
                let text = if hidden {
                    "Filtered message".to_string()
                } else if raw.trim().is_empty() {
                    media_label(message).unwrap_or_else(|| "No text".to_string())
                } else {
                    truncate(raw, 92)
                };
                (
                    text,
                    message.date().as_second(),
                    message.silent(),
                )
            }
            None => ("No messages yet".to_string(), 0, false),
        };

        Self {
            id: dialog.peer_id().to_string(),
            title,
            kind,
            last_text,
            last_secs,
            unread,
            mentions,
            pinned,
            muted,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MessageSummary {
    pub id: i32,
    pub sender: String,
    pub text: String,
    pub outgoing: bool,
    pub date_secs: i64,
    pub edited: bool,
    pub media: Option<String>,
    pub reply_to: Option<i32>,
    pub reactions: i32,
    pub hidden: bool,
}

impl MessageSummary {
    pub fn from_message(message: &Message, filter: &AdFilter) -> Self {
        let text = message.text().to_string();
        let media = media_label(message);
        let hidden = filter.is_hidden(&text);

        let sender = if message.outgoing() {
            "You".to_string()
        } else {
            message
                .post_author()
                .map(str::to_string)
                .or_else(|| message.sender().and_then(|p| p.name()).map(str::to_string))
                .unwrap_or_else(|| "Telegram".to_string())
        };

        Self {
            id: message.id(),
            sender,
            text,
            outgoing: message.outgoing(),
            date_secs: message.date().as_second(),
            edited: message.edit_date().is_some(),
            media,
            reply_to: message.reply_to_message_id(),
            reactions: message.reaction_count().unwrap_or(0),
            hidden,
        }
    }

    pub fn preview(&self) -> String {
        if !self.text.trim().is_empty() {
            truncate(&self.text, 240)
        } else {
            self.media
                .clone()
                .unwrap_or_else(|| "Message".to_string())
        }
    }
}

fn media_label(message: &Message) -> Option<String> {
    let media = message.media()?;
    let debug = format!("{media:?}");
    let label = if debug.starts_with("Photo") {
        "[Photo]"
    } else if debug.starts_with("Document") {
        if debug.contains("Sticker") {
            "[Sticker]"
        } else if debug.contains("Video") {
            "[Video]"
        } else if debug.contains("Voice") {
            "[Voice note]"
        } else if debug.contains("Audio") {
            "[Audio]"
        } else {
            "[File]"
        }
    } else if debug.starts_with("Poll") {
        "[Poll]"
    } else if debug.starts_with("Contact") {
        "[Contact]"
    } else if debug.starts_with("Geo") || debug.starts_with("Venue") {
        "[Location]"
    } else if debug.starts_with("Dice") {
        "[Dice]"
    } else if debug.starts_with("WebPage") {
        "[Link preview]"
    } else {
        "[Media]"
    };
    Some(label.to_string())
}

pub fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn relative_time(secs: i64) -> String {
    if secs <= 0 {
        return String::new();
    }
    let diff = (now_secs() - secs).max(0);
    if diff < 60 {
        "now".to_string()
    } else if diff < 3_600 {
        format!("{}m", diff / 60)
    } else if diff < 86_400 {
        format!("{}h", diff / 3_600)
    } else if diff < 604_800 {
        format!("{}d", diff / 86_400)
    } else {
        format!("{}w", diff / 604_800)
    }
}

pub fn clock_time(secs: i64) -> String {
    if secs <= 0 {
        return String::new();
    }
    let day = secs.rem_euclid(86_400);
    format!("{:02}:{:02}", day / 3_600, (day % 3_600) / 60)
}

pub fn truncate(input: &str, max_chars: usize) -> String {
    let mut out: String = input.chars().take(max_chars).collect();
    if input.chars().count() > max_chars {
        out.push('…');
    }
    out.replace('\n', " ")
}
