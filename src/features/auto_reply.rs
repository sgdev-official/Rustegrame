//! Smart local auto-reply engine.
//!
//! Rules live entirely on-device. The engine enforces a global minimum gap
//! between automatic replies *and* a per-chat cooldown so a misconfigured rule
//! cannot hammer Telegram and trigger `FLOOD_WAIT`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use regex::Regex;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoReplyRule {
    pub name: String,
    pub enabled: bool,
    /// Plain substring, or a regex when `regex` is true.
    pub pattern: String,
    pub reply: String,
    /// Empty string means "any chat". Otherwise a chat key from the sidebar.
    pub chat_id: String,
    pub regex: bool,
    pub case_sensitive: bool,
    pub cooldown_secs: u64,
}

impl Default for AutoReplyRule {
    fn default() -> Self {
        Self {
            name: "New rule".to_string(),
            enabled: false,
            pattern: String::new(),
            reply: String::new(),
            chat_id: String::new(),
            regex: false,
            case_sensitive: false,
            cooldown_secs: 120,
        }
    }
}

struct CompiledRule {
    rule: AutoReplyRule,
    regex: Option<Regex>,
    cooldown: Duration,
}

pub struct AutoReplyEngine {
    rules: Vec<CompiledRule>,
    last_reply_per_chat: HashMap<String, Instant>,
    last_reply_global: Option<Instant>,
    min_global_gap: Duration,
}

impl AutoReplyEngine {
    pub fn new(rules: &[AutoReplyRule]) -> Self {
        Self {
            rules: compile(rules),
            last_reply_per_chat: HashMap::new(),
            last_reply_global: None,
            // Conservative global pacing. Per-chat cooldowns layer on top.
            min_global_gap: Duration::from_secs(12),
        }
    }

    pub fn reload(&mut self, rules: &[AutoReplyRule]) {
        self.rules = compile(rules);
    }

    /// Returns `(rule_name, reply_text)` and records a send slot if a rule
    /// matches and all rate limits allow it.
    pub fn reply_for(&mut self, chat_id: &str, text: &str) -> Option<(String, String)> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }

        let now = Instant::now();
        if let Some(last) = self.last_reply_global {
            if now.saturating_duration_since(last) < self.min_global_gap {
                return None;
            }
        }

        for compiled in &self.rules {
            let rule = &compiled.rule;
            if !rule.enabled || rule.reply.trim().is_empty() || rule.pattern.trim().is_empty() {
                continue;
            }
            if !rule.chat_id.trim().is_empty() && rule.chat_id != chat_id {
                continue;
            }

            let matched = if rule.regex {
                compiled.regex.as_ref().is_some_and(|re| re.is_match(text))
            } else if rule.case_sensitive {
                text.contains(&rule.pattern)
            } else {
                text.to_lowercase()
                    .contains(&rule.pattern.to_lowercase())
            };
            if !matched {
                continue;
            }

            if let Some(last) = self.last_reply_per_chat.get(chat_id) {
                if now.saturating_duration_since(*last) < compiled.cooldown {
                    continue;
                }
            }

            // Telegram's message limit is 4096 UTF-16 code units. Be generous
            // but safe; truncate on a character boundary.
            let reply: String = rule.reply.chars().take(4000).collect();
            self.last_reply_per_chat.insert(chat_id.to_string(), now);
            self.last_reply_global = Some(now);
            return Some((rule.name.clone(), reply));
        }

        None
    }
}

fn compile(rules: &[AutoReplyRule]) -> Vec<CompiledRule> {
    rules
        .iter()
        .map(|rule| {
            let regex = if rule.regex {
                let pattern = if rule.case_sensitive {
                    rule.pattern.clone()
                } else {
                    format!("(?i){}", rule.pattern)
                };
                Regex::new(&pattern).ok()
            } else {
                None
            };
            CompiledRule {
                rule: rule.clone(),
                regex,
                cooldown: Duration::from_secs(rule.cooldown_secs.max(10)),
            }
        })
        .collect()
}
