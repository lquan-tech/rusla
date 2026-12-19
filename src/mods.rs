//! Account-local Rusla Mods preferences and the portable plugin format.

mod builtins;
mod runtime;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub use builtins::{CounterUnit, TextCount, Theme, ToolOptions};
pub use runtime::{preview, Event, Output, Runtime};

const MAX_PLUGINS: usize = 24;
const MAX_PACKAGE: usize = 64 * 1024;
const MAX_SOURCE: usize = 12 * 1024;
pub const MAX_DRAFT: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Builtin {
    CustomColors,
    KeywordAlert,
    QuickCommands,
    PersonalNotes,
    StreamerMode,
    ThemeEngine,
    BetterTimestamps,
    CharacterCounter,
    CleanLinks,
    CopyQuote,
}

impl Builtin {
    pub const ALL: [Self; 10] = [
        Self::CustomColors,
        Self::KeywordAlert,
        Self::QuickCommands,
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
            Self::CustomColors => "custom-colors",
            Self::KeywordAlert => "keyword-alert",
            Self::QuickCommands => "quick-commands",
            Self::PersonalNotes => "personal-notes",
            Self::StreamerMode => "streamer-mode",
            // New native IDs must not invalidate scripts already installed on v0.3.0.
            Self::ThemeEngine => "native:theme-engine",
            Self::BetterTimestamps => "native:better-timestamps",
            Self::CharacterCounter => "native:character-counter",
            Self::CleanLinks => "native:clean-links",
            Self::CopyQuote => "native:copy-quote",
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
    pub enabled: BTreeSet<Builtin>,
    pub tools: ToolOptions,
    pub keywords: Vec<String>,
    pub commands: BTreeMap<String, String>,
    pub colors: BTreeMap<String, [u8; 3]>,
    pub notes: BTreeMap<String, String>,
    pub plugins: Vec<Installed>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            enabled: BTreeSet::new(),
            tools: ToolOptions::default(),
            keywords: vec!["deadline".into(), "khẩn".into()],
            commands: BTreeMap::from([
                (
                    "chao".into(),
                    "Xin chào! Mình có thể giúp gì cho bạn?".into(),
                ),
                ("camon".into(), "Cảm ơn bạn nhé!".into()),
            ]),
            colors: BTreeMap::new(),
            notes: BTreeMap::new(),
            plugins: Vec::new(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Command<'a> {
    Template(&'a str),
    Script { id: &'a str, args: &'a str },
}

pub fn chat_key(id: &str, group: bool) -> String {
    format!("{}:{id}", if group { "g" } else { "u" })
}

impl Profile {
    pub fn on(&self, builtin: Builtin) -> bool {
        self.enabled.contains(&builtin)
    }

    pub fn keyword(&self, text: &str) -> Option<&str> {
        if !self.on(Builtin::KeywordAlert) || text.is_empty() {
            return None;
        }
        let lower = text.to_lowercase();
        self.keywords
            .iter()
            .find(|k| !k.is_empty() && lower.contains(k.as_str()))
            .map(String::as_str)
    }

    pub fn set_keywords(&mut self, text: &str) -> Result<(), String> {
        let mut keywords = Vec::new();
        for word in text
            .split([',', '\n'])
            .map(str::trim)
            .filter(|w| !w.is_empty())
        {
            let word = word.to_lowercase();
            if !keywords.contains(&word) {
                keywords.push(word);
            }
        }
        if keywords.is_empty()
            || keywords.len() > 32
            || keywords.iter().any(|w| w.chars().count() > 64)
        {
            return Err("Nhập từ 1 đến 32 từ khóa, mỗi từ khóa tối đa 64 ký tự.".into());
        }
        self.keywords = keywords;
        Ok(())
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
            if self.plugins.iter().any(|p| p.plugin.command == name)
                || commands.insert(name.to_owned(), body.to_owned()).is_some()
            {
                return Err(format!("Lệnh /{name} đã được dùng."));
            }
        }
        if commands.is_empty() || commands.len() > 64 {
            return Err("Cần từ 1 đến 64 lệnh.".into());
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

    pub fn command_names(&self, safe_mode: bool) -> impl Iterator<Item = &str> {
        self.commands
            .keys()
            .filter(|_| self.on(Builtin::QuickCommands))
            .map(String::as_str)
            .chain(
                self.enabled_scripts(safe_mode)
                    .map(|p| p.command.as_str())
                    .filter(|s| !s.is_empty()),
            )
    }

    pub fn command<'a>(&'a self, text: &'a str, safe_mode: bool) -> Option<Command<'a>> {
        let text = text.trim().strip_prefix('/')?;
        let (name, args) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        if name.is_empty() {
            return None;
        }
        if self.on(Builtin::QuickCommands) && args.trim().is_empty() {
            if let Some(template) = self.commands.get(name) {
                return Some(Command::Template(template));
            }
        }
        self.enabled_scripts(safe_mode)
            .find(|p| p.command == name)
            .map(|p| Command::Script {
                id: &p.id,
                args: args.trim(),
            })
    }
}
