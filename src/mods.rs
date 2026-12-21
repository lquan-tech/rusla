//! Account-local Rusla Mods preferences and the portable plugin format.

mod builtins;
mod commands;
pub mod images;
mod runtime;
pub mod video;
pub mod wallpaper_engine;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub use builtins::{CounterUnit, TextCount, Theme, ToolOptions};
pub use commands::{calculate, split_bill, Command};
pub use images::Background;
pub use runtime::{preview, Event, Output, Runtime};

const MAX_PLUGINS: usize = 24;
const MAX_PACKAGE: usize = 64 * 1024;
const MAX_SOURCE: usize = 12 * 1024;
pub const MAX_DRAFT: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Builtin {
    QuickCommands,
    PersonalNotes,
    StreamerMode,
    ThemeEngine,
    BetterTimestamps,
    CharacterCounter,
    CleanLinks,
    CopyQuote,
    MemorySaver,
}

impl Builtin {
    pub const ALL: [Self; 9] = [
        Self::QuickCommands,
        Self::MemorySaver,
        Self::PersonalNotes,
        Self::StreamerMode,
        Self::ThemeEngine,
        Self::BetterTimestamps,
        Self::CharacterCounter,
        Self::CleanLinks,
        Self::CopyQuote,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::QuickCommands => "quick-commands",
            Self::PersonalNotes => "personal-notes",
            Self::StreamerMode => "streamer-mode",
            // New native IDs must not invalidate scripts already installed on v0.3.0.
            Self::ThemeEngine => "native:theme-engine",
            Self::BetterTimestamps => "native:better-timestamps",
            Self::CharacterCounter => "native:character-counter",
            Self::CleanLinks => "native:clean-links",
            Self::CopyQuote => "native:copy-quote",
            Self::MemorySaver => "native:memory-saver",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Permission {
    #[serde(rename = "messages.read")]
    Messages,
    #[serde(rename = "notifications.show")]
    Notify,
    #[serde(rename = "composer.write")]
    Composer,
}

/// A .ruslaplugin is a single JSON document. Grants and local state are never exported.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Plugin {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: String,
    pub permissions: BTreeSet<Permission>,
    #[serde(default)]
    pub command: String,
    pub code: String,
}

fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 32
        && key.starts_with(|c: char| c.is_ascii_lowercase())
        && key
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"-_".contains(&c))
}

impl Plugin {
    pub fn read_file(path: &Path) -> Result<Self, String> {
        if path.extension().and_then(|v| v.to_str()) != Some("ruslaplugin") {
            return Err("Hãy chọn tệp có đuôi .ruslaplugin.".into());
        }
        let file = std::fs::File::open(path).map_err(|_| "Không thể mở tệp plugin.")?;
        let mut buf = Vec::new();
        file.take((MAX_PACKAGE + 1) as u64)
            .read_to_end(&mut buf)
            .map_err(|_| "Không đọc được plugin.")?;
        if buf.len() > MAX_PACKAGE {
            return Err("Tệp plugin vượt quá 64 KiB.".into());
        }
        let plugin: Self = serde_json::from_slice(&buf)
            .map_err(|e| format!("Gói hoặc quyền không hợp lệ tại dòng {}.", e.line()))?;
        plugin.validate()?;
        Ok(plugin)
    }

    pub fn export(&self, dir: &Path) -> Result<PathBuf, String> {
        self.validate()?;
        let data = serde_json::to_vec_pretty(self).map_err(|_| "Không đóng gói được plugin.")?;
        if data.len() > MAX_PACKAGE {
            return Err("Tệp plugin vượt quá 64 KiB.".into());
        }
        let path = dir.join(format!("rusla-{}.ruslaplugin", self.id));
        let mut file = std::fs::File::create_new(&path)
            .map_err(|_| "Tệp đã tồn tại hoặc không thể ghi vào thư mục này.")?;
        file.write_all(&data)
            .map_err(|_| "Không ghi được tệp plugin.")?;
        Ok(path)
    }

    pub fn validate(&self) -> Result<(), String> {
        self.check_fields()?;
        runtime::validate_code(self)
    }

    fn check_fields(&self) -> Result<(), String> {
        if !valid_key(&self.id) || Builtin::ALL.iter().any(|b| self.id == b.id()) {
            return Err("ID phải bắt đầu bằng chữ thường, tối đa 32 ký tự a–z, 0–9, - hoặc _ và khác plugin có sẵn.".into());
        }
        for (field, max) in [
            (&self.name, 48),
            (&self.author, 40),
            (&self.version, 20),
            (&self.description, 200),
        ] {
            if field.trim().is_empty()
                || field.chars().count() > max
                || field.chars().any(char::is_control)
            {
                return Err(
                    "Điền đủ tên, tác giả, phiên bản và mô tả trên từng dòng riêng.".into(),
                );
            }
        }
        if self.code.trim().is_empty() || self.code.len() > MAX_SOURCE {
            return Err("Mã Rhai không được trống hoặc vượt quá 12 KiB.".into());
        }
        if !self.command.is_empty() && !valid_key(&self.command) {
            return Err("Tên lệnh dùng chữ thường a–z, số, - hoặc _, không kèm dấu /.".into());
        }
        if self.permissions.contains(&Permission::Composer) == self.command.is_empty() {
            return Err("Lệnh cần có tên và quyền tạo bản nháp.".into());
        }
        if self.permissions.contains(&Permission::Messages)
            != self.permissions.contains(&Permission::Notify)
        {
            return Err("Để báo tin mới, cần cả quyền đọc tin mới và hiện thông báo.".into());
        }
        if self.permissions.is_empty() {
            return Err("Hãy chọn ít nhất một chức năng cho plugin.".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Installed {
    pub plugin: Plugin,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    #[serde(deserialize_with = "read_enabled")]
    pub enabled: BTreeSet<Builtin>,
    pub tools: ToolOptions,
    pub background: Background,
    pub commands: BTreeMap<String, String>,
    pub notes: BTreeMap<String, String>,
    pub plugins: Vec<Installed>,
}

// Ignore only the two retired IDs, so upgrading does not reset the rest of a profile.
fn read_enabled<'de, D: serde::Deserializer<'de>>(de: D) -> Result<BTreeSet<Builtin>, D::Error> {
    Vec::<String>::deserialize(de)?
        .into_iter()
        .filter(|id| !matches!(id.as_str(), "custom-colors" | "keyword-alert"))
        .map(|id| Builtin::deserialize(serde::de::value::StringDeserializer::new(id)))
        .collect()
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            enabled: BTreeSet::new(),
            tools: ToolOptions::default(),
            background: Background::default(),
            commands: BTreeMap::from([
                (
                    "chao".into(),
                    "Xin chào! Mình có thể giúp gì cho bạn?".into(),
                ),
                ("camon".into(), "Cảm ơn bạn nhé!".into()),
            ]),
            notes: BTreeMap::new(),
            plugins: Vec::new(),
        }
    }
}

pub fn chat_key(id: &str, group: bool) -> String {
    format!("{}:{id}", if group { "g" } else { "u" })
}

impl Profile {
    pub fn on(&self, builtin: Builtin) -> bool {
        self.enabled.contains(&builtin)
    }

    pub fn set_commands(&mut self, text: &str) -> Result<(), String> {
        let mut commands = BTreeMap::new();
        for (i, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let Some((name, body)) = line
                .trim()
                .strip_prefix('/')
                .and_then(|v| v.split_once('='))
            else {
                return Err(format!("Dòng {}: dùng mẫu /lenh = Nội dung.", i + 1));
            };
            let name = name.trim();
            let body = body.trim();
            if !valid_key(name)
                || body.is_empty()
                || body.len() > MAX_DRAFT
                || body.starts_with('/')
            {
                return Err(format!(
                    "Dòng {}: kiểm tra tên lệnh và nội dung (không bắt đầu bằng /).",
                    i + 1
                ));
            }
            if (commands::reserved(name) && !self.commands.contains_key(name))
                || self.plugins.iter().any(|p| p.plugin.command == name)
                || commands.insert(name.to_owned(), body.to_owned()).is_some()
            {
                return Err(format!("Lệnh /{name} đã được dùng."));
            }
        }
        if commands.len() > 64 {
            return Err("Mỗi tài khoản có tối đa 64 mẫu câu.".into());
        }
        self.commands = commands;
        Ok(())
    }

    pub fn install(&mut self, plugin: Plugin, editing: Option<&str>) -> Result<(), String> {
        plugin.validate()?;
        self.install_validated(plugin, editing)
    }

    /// The editor validates the exact owned package on a worker before applying it here.
    pub(crate) fn install_validated(
        &mut self,
        plugin: Plugin,
        editing: Option<&str>,
    ) -> Result<(), String> {
        if editing.is_some_and(|id| id != plugin.id) {
            return Err("Không thể đổi ID khi sửa plugin.".into());
        }
        if !plugin.command.is_empty()
            && (self.commands.contains_key(&plugin.command)
                || (commands::reserved(&plugin.command)
                    && !self.plugins.iter().any(|p| {
                        Some(p.plugin.id.as_str()) == editing && p.plugin.command == plugin.command
                    }))
                || self.plugins.iter().any(|p| {
                    p.plugin.command == plugin.command && Some(p.plugin.id.as_str()) != editing
                }))
        {
            return Err(format!("Lệnh /{} đã được dùng.", plugin.command));
        }
        if let Some(existing) = self.plugins.iter_mut().find(|p| p.plugin.id == plugin.id) {
            if editing.is_none() {
                return Err("ID đã tồn tại. Chọn ID khác hoặc sửa plugin đã cài.".into());
            }
            existing.enabled &= existing.plugin.permissions == plugin.permissions;
            existing.plugin = plugin;
        } else {
            if editing.is_some() || self.plugins.len() >= MAX_PLUGINS {
                return Err(
                    "Không thể lưu plugin. Mỗi tài khoản có tối đa 24 plugin tự tạo.".into(),
                );
            }
            self.plugins.push(Installed {
                plugin,
                enabled: false,
            });
        }
        Ok(())
    }

    pub fn enabled_scripts(&self, safe_mode: bool) -> impl Iterator<Item = &Plugin> {
        self.plugins
            .iter()
            .take(MAX_PLUGINS)
            .filter(move |p| !safe_mode && p.enabled)
            .map(|p| &p.plugin)
    }
}
