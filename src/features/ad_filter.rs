//! Client-side ad / sponsored-message and keyword filtering.
//!
//! Telegram only delivers sponsored messages when a client explicitly asks for
//! them (`messages.getSponsoredMessages`). Rustegrams never makes that call, so
//! the primary ad channel simply does not exist here. As defence in depth this
//! filter also removes promotional service messages and user-defined keywords
//! or regexes at the rendering layer.

use std::sync::atomic::{AtomicUsize, Ordering};

use regex::Regex;

use crate::config::settings::Settings;

pub struct AdFilter {
    keywords: Vec<String>,
    regexes: Vec<Regex>,
    hide_sponsored: bool,
    blocked: AtomicUsize,
}

impl AdFilter {
    pub fn new(settings: &Settings) -> Self {
        let mut filter = Self {
            keywords: Vec::new(),
            regexes: Vec::new(),
            hide_sponsored: settings.hide_sponsored,
            blocked: AtomicUsize::new(0),
        };
        filter.reload(settings);
        filter
    }

    pub fn reload(&mut self, settings: &Settings) {
        self.hide_sponsored = settings.hide_sponsored;
        self.keywords = settings
            .mute_keywords
            .iter()
            .map(|k| k.trim().to_lowercase())
            .filter(|k| !k.is_empty())
            .collect();
        self.regexes = settings
            .mute_regexes
            .iter()
            .filter_map(|r| Regex::new(r).ok())
            .collect();
    }

    /// True when a message should not be rendered (and, for incoming messages,
    /// should not trigger auto-replies).
    pub fn is_hidden(&self, text: &str) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        let lower = text.to_lowercase();

        if self.hide_sponsored
            && (lower.contains("sponsored")
                || lower.contains("promoted message")
                || lower.contains("#advertisement"))
        {
            self.blocked.fetch_add(1, Ordering::Relaxed);
            return true;
        }

        if self.keywords.iter().any(|kw| lower.contains(kw)) {
            self.blocked.fetch_add(1, Ordering::Relaxed);
            return true;
        }

        if self.regexes.iter().any(|re| re.is_match(text)) {
            self.blocked.fetch_add(1, Ordering::Relaxed);
            return true;
        }

        false
    }

    pub fn blocked_count(&self) -> usize {
        self.blocked.load(Ordering::Relaxed)
    }
}
