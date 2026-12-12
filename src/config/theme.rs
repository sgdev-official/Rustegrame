//! Client-side theme engine.
//!
//! Every colour is stored as a hex string so the UI can expose live text fields.
//! Unknown / malformed values fall back to the pure-black + orange defaults
//! instead of panicking.

use egui::Color32;
use serde::{Deserialize, Serialize};

use crate::config::paths;

pub const DEFAULT_THEME_NAME: &str = "Pure Black & Orange Doodle";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub name: String,
    pub bg: String,
    pub surface: String,
    pub surface_alt: String,
    pub border: String,
    pub accent: String,
    pub accent_alt: String,
    pub text: String,
    pub text_muted: String,
    pub bubble_in: String,
    pub bubble_out: String,
    pub wallpaper: String,
    pub doodle: String,
    pub doodle_opacity: u8,
    pub font_size: f32,
    pub bubble_radius: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            name: DEFAULT_THEME_NAME.to_string(),
            bg: "#000000".to_string(),
            surface: "#0A0A0A".to_string(),
            surface_alt: "#111111".to_string(),
            border: "#1A1A1A".to_string(),
            accent: "#FF6B00".to_string(),
            accent_alt: "#FF8800".to_string(),
            text: "#F7F7F7".to_string(),
            text_muted: "#8C8C8C".to_string(),
            bubble_in: "#101010".to_string(),
            bubble_out: "#2A1402".to_string(),
            wallpaper: "#000000".to_string(),
            doodle: "#FF6B00".to_string(),
            doodle_opacity: 22,
            font_size: 15.0,
            bubble_radius: 14.0,
        }
    }
}

impl Theme {
    pub fn preset_names() -> &'static [&'static str] {
        &[
            DEFAULT_THEME_NAME,
            "Ember Grid",
            "Midnight Circuit",
            "Amber Terminal",
        ]
    }

    pub fn preset(name: &str) -> Self {
        let mut theme = Self::default();
        match name {
            "Ember Grid" => {
                theme.name = name.into();
                theme.surface = "#0C0805".into();
                theme.surface_alt = "#160E07".into();
                theme.border = "#2A1A0B".into();
                theme.accent = "#FF7A1A".into();
                theme.accent_alt = "#FFA14D".into();
                theme.bubble_out = "#331A05".into();
                theme.doodle = "#FF7A1A".into();
            }
            "Midnight Circuit" => {
                theme.name = name.into();
                theme.bg = "#000000".into();
                theme.surface = "#070A12".into();
                theme.surface_alt = "#0D1422".into();
                theme.border = "#182338".into();
                theme.accent = "#FF6B00".into();
                theme.accent_alt = "#FFB000".into();
                theme.text = "#EAF0FF".into();
                theme.text_muted = "#7E8CA8".into();
                theme.bubble_in = "#0A101C".into();
                theme.bubble_out = "#2A1402".into();
                theme.wallpaper = "#000000".into();
                theme.doodle = "#2E5BFF".into();
                theme.doodle_opacity = 18;
            }
            "Amber Terminal" => {
                theme.name = name.into();
                theme.surface = "#0A0906".into();
                theme.surface_alt = "#141109".into();
                theme.border = "#2A230F".into();
                theme.accent = "#FFB000".into();
                theme.accent_alt = "#FFD166".into();
                theme.text = "#FFF6DC".into();
                theme.text_muted = "#9C8E65".into();
                theme.bubble_in = "#12100A".into();
                theme.bubble_out = "#332804".into();
                theme.doodle = "#FFB000".into();
                theme.doodle_opacity = 16;
            }
            _ => {}
        }
        theme
    }

    pub fn apply_preset(&mut self, name: &str) {
        *self = Self::preset(name);
    }

    pub fn load() -> Self {
        let toml_path = paths::theme_path();
        let json_path = paths::theme_json_path();

        if toml_path.exists() {
            if let Ok(text) = std::fs::read_to_string(&toml_path) {
                if let Ok(theme) = toml::from_str::<Theme>(&text) {
                    return theme.sanitized();
                }
            }
        }
        if json_path.exists() {
            if let Ok(text) = std::fs::read_to_string(&json_path) {
                if let Ok(theme) = serde_json::from_str::<Theme>(&text) {
                    return theme.sanitized();
                }
            }
        }
        Self::default()
    }

    pub fn save(&self) -> anyhow::Result<()> {
        paths::ensure_dirs();
        let theme = self.clone().sanitized();
        std::fs::write(paths::theme_path(), toml::to_string_pretty(&theme)?)?;
        std::fs::write(paths::theme_json_path(), serde_json::to_string_pretty(&theme)?)?;
        Ok(())
    }

    pub fn sanitized(mut self) -> Self {
        fn fix(field: &mut String, default: String) {
            if parse_hex(field).is_none() {
                *field = default;
            }
        }
        let d = Theme::default();
        fix(&mut self.bg, d.bg);
        fix(&mut self.surface, d.surface);
        fix(&mut self.surface_alt, d.surface_alt);
        fix(&mut self.border, d.border);
        fix(&mut self.accent, d.accent);
        fix(&mut self.accent_alt, d.accent_alt);
        fix(&mut self.text, d.text);
        fix(&mut self.text_muted, d.text_muted);
        fix(&mut self.bubble_in, d.bubble_in);
        fix(&mut self.bubble_out, d.bubble_out);
        fix(&mut self.wallpaper, d.wallpaper);
        fix(&mut self.doodle, d.doodle);
        self.doodle_opacity = self.doodle_opacity.min(80);
        self.font_size = self.font_size.clamp(10.0, 26.0);
        self.bubble_radius = self.bubble_radius.clamp(0.0, 30.0);
        self
    }

    pub fn bg(&self) -> Color32 {
        color_or(&self.bg, Color32::BLACK)
    }
    pub fn surface(&self) -> Color32 {
        color_or(&self.surface, Color32::from_rgb(10, 10, 10))
    }
    pub fn surface_alt(&self) -> Color32 {
        color_or(&self.surface_alt, Color32::from_rgb(17, 17, 17))
    }
    pub fn border(&self) -> Color32 {
        color_or(&self.border, Color32::from_rgb(26, 26, 26))
    }
    pub fn accent(&self) -> Color32 {
        color_or(&self.accent, Color32::from_rgb(255, 107, 0))
    }
    pub fn accent_alt(&self) -> Color32 {
        color_or(&self.accent_alt, Color32::from_rgb(255, 136, 0))
    }
    pub fn text(&self) -> Color32 {
        color_or(&self.text, Color32::from_rgb(247, 247, 247))
    }
    pub fn text_muted(&self) -> Color32 {
        color_or(&self.text_muted, Color32::from_rgb(140, 140, 140))
    }
    pub fn bubble_in(&self) -> Color32 {
        color_or(&self.bubble_in, Color32::from_rgb(16, 16, 16))
    }
    pub fn bubble_out(&self) -> Color32 {
        color_or(&self.bubble_out, Color32::from_rgb(42, 20, 2))
    }
    pub fn wallpaper(&self) -> Color32 {
        color_or(&self.wallpaper, Color32::BLACK)
    }
    pub fn doodle(&self) -> Color32 {
        color_or(&self.doodle, self.accent())
    }
    pub fn doodle_rgba(&self) -> Color32 {
        with_alpha(self.doodle(), self.doodle_opacity)
    }
}

pub fn parse_hex(input: &str) -> Option<Color32> {
    let s = input.trim().trim_start_matches('#');
    if s.len() != 6 && s.len() != 8 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    let a = if s.len() == 8 {
        u8::from_str_radix(&s[6..8], 16).ok()?
    } else {
        255
    };
    Some(Color32::from_rgba_unmultiplied(r, g, b, a))
}

pub fn color_or(input: &str, fallback: Color32) -> Color32 {
    parse_hex(input).unwrap_or(fallback)
}

pub fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}
