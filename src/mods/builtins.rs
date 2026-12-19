//! Local presentation and text tools. No message or network state is stored here.

use super::{Builtin, Profile};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub accent: [u8; 3],
    pub surface: [u8; 3],
    pub strength: u8,
    pub bubbles: bool,
}

impl Theme {
    pub const PRESETS: [(&'static str, Self); 6] = [
        ("Tử đằng", Self::new([139, 92, 246], [95, 54, 156])),
        ("Bạc hà", Self::new([17, 167, 133], [24, 117, 105])),
        ("Đại dương", Self::new([37, 136, 235], [24, 98, 171])),
        ("Hoàng hôn", Self::new([242, 118, 58], [160, 76, 43])),
        ("Hồng trà", Self::new([219, 64, 126], [156, 54, 103])),
        ("Than chì", Self::new([102, 120, 147], [31, 39, 52])),
    ];

    const fn new(accent: [u8; 3], surface: [u8; 3]) -> Self {
        Self {
            accent,
            surface,
            strength: 70,
            bubbles: true,
        }
    }

    pub fn read_file(path: &Path) -> Result<Self, String> {
        if path.extension().and_then(|s| s.to_str()) != Some("ruslatheme") {
            return Err("Hãy chọn một tệp .ruslatheme.".into());
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(4097).read_to_end(&mut bytes))
            .map_err(|_| "Không đọc được tệp giao diện.")?;
        if bytes.len() > 4096 {
            return Err("Tệp giao diện vượt quá 4 KiB.".into());
        }
        let theme: Self = serde_json::from_slice(&bytes)
            .map_err(|_| "Tệp giao diện không đúng định dạng Rusla.")?;
        if theme.strength > 100 {
            return Err("Độ đậm màu nền phải từ 0 đến 100.".into());
        }
        Ok(theme)
    }

    pub fn export(&self, dir: &Path) -> Result<PathBuf, String> {
        let [r, g, b] = self.accent;
        let path = dir.join(format!("rusla-{r:02x}{g:02x}{b:02x}.ruslatheme"));
        let bytes = serde_json::to_vec_pretty(self).map_err(|_| "Không tạo được giao diện.")?;
        let mut file = std::fs::File::create_new(&path)
            .map_err(|_| "Tệp đã tồn tại hoặc không thể ghi vào thư mục này.")?;
        file.write_all(&bytes)
            .map_err(|_| "Không ghi được tệp giao diện.")?;
        Ok(path)
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::PRESETS[0].1
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CounterUnit {
    #[default]
    Characters,
    Words,
    Bytes,
}

#[derive(Debug, PartialEq, Eq)]
pub struct TextCount {
    pub characters: usize,
    pub words: usize,
    pub bytes: usize,
}

impl TextCount {
    pub fn measure(text: &str) -> Self {
        Self {
            characters: text.graphemes(true).count(),
            words: text.unicode_words().count(),
            bytes: text.len(),
        }
    }

    pub fn value(&self, unit: CounterUnit) -> usize {
        match unit {
            CounterUnit::Characters => self.characters,
            CounterUnit::Words => self.words,
            CounterUnit::Bytes => self.bytes,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ToolOptions {
    pub theme: Theme,
    pub show_date: bool,
    pub show_grouped_time: bool,
    pub counter: CounterUnit,
    pub warn_at: usize,
    pub strip_click_ids: bool,
    pub markdown_quote: bool,
}

impl Default for ToolOptions {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            show_date: false,
            show_grouped_time: false,
            counter: CounterUnit::Characters,
            warn_at: 0,
            strip_click_ids: true,
            markdown_quote: false,
        }
    }
}

impl Profile {
    pub fn message_time<'a>(&self, ts: i64, fallback: &'a str, compact: bool) -> Cow<'a, str> {
        if self.on(Builtin::BetterTimestamps) {
            if let Some(date) = crate::clock::local_datetime(ts) {
                let format = if self.tools.show_date && !compact {
                    "%d/%m/%Y · %H:%M:%S"
                } else {
                    "%H:%M:%S"
                };
                return Cow::Owned(date.format(format).to_string());
            }
        }
        Cow::Borrowed(fallback)
    }

    pub fn copy_quote(&self, sender: &str, msg: &crate::chat::ChatMessage) -> Option<String> {
        let text = msg.text.trim();
        if !self.on(Builtin::CopyQuote)
            || text.is_empty()
            || text == crate::chat::VANISH_EXPIRED_TEXT
            || text == "[Tin nhắn đã thu hồi]"
            || text.starts_with("[Đã thu hồi]")
        {
            return None;
        }
        let time = crate::clock::local_datetime(msg.ts)
            .map(|date| {
                let format = if self.on(Builtin::BetterTimestamps) {
                    "%d/%m/%Y %H:%M:%S"
                } else {
                    "%d/%m/%Y %H:%M"
                };
                date.format(format).to_string()
            })
            .unwrap_or_else(|| msg.time.clone());
        let mut header = sender.split_whitespace().collect::<Vec<_>>().join(" ");
        if !time.is_empty() {
            header.push_str(" · ");
            header.push_str(&time);
        }
        let prefix = if self.tools.markdown_quote { "> " } else { "" };
        let mut quote = format!("{prefix}{header}");
        for line in text.lines() {
            quote.push('\n');
            quote.push_str(prefix);
            quote.push_str(line);
        }
        Some(quote)
    }

    pub fn clean_links(&self, text: &str) -> Option<String> {
        if !self.on(Builtin::CleanLinks) || !text.contains('?') {
            return None;
        }
        let mut cleaned = String::new();
        let mut cursor = 0;
        let mut end = 0;
        for part in text.split_inclusive(|c: char| c.is_whitespace() || "<>\"“”".contains(c)) {
            end += part.len();
            let Some((prefix, tail)) = part.split_once("://") else {
                continue;
            };
            if tail.contains("://") {
                continue;
            }
            let scheme = prefix
                .rsplit(['(', '[', '\'', '`', '*', ':'])
                .next()
                .unwrap_or("");
            let token = &part[prefix.len() - scheme.len()..];
            let url = token
                .trim_end_matches(|c: char| c.is_whitespace() || ".,;:!)]'`*<>\"“”".contains(c));
            if let Some(replacement) = clean_url(url, self.tools.strip_click_ids) {
                let offset = end - token.len();
                cleaned.push_str(&text[cursor..offset]);
                cleaned.push_str(&replacement);
                cursor = offset + url.len();
            }
        }
        if cursor == 0 {
            return None;
        }
        cleaned.push_str(&text[cursor..]);
        Some(cleaned)
    }
}

fn clean_url(raw: &str, strip_click_ids: bool) -> Option<String> {
    let (base, rest) = raw.split_once('?')?;
    let (scheme, _) = base.split_once("://")?;
    if !(scheme.eq_ignore_ascii_case("https") || scheme.eq_ignore_ascii_case("http"))
        || base.contains(['#', '\\'])
    {
        return None;
    }
    let url = reqwest::Url::parse(raw).ok()?;
    let host = url.host_str()?;
    let on = |domain: &str| {
        host == domain || host.strip_suffix(domain).is_some_and(|s| s.ends_with('.'))
    };
    let (query, fragment) = rest.split_at(rest.find('#').unwrap_or(rest.len()));
    // Decode only parameter names for matching. Keep surviving bytes, order and duplicates intact.
    let mut pairs = url.query_pairs();
    let mut kept = Vec::new();
    let mut removed = false;
    for pair in query.split('&') {
        if pair.is_empty() {
            kept.push(pair);
            continue;
        }
        let key = pairs.next()?.0.to_ascii_lowercase();
        if matches!(
            key.as_str(),
            "sig"
                | "signature"
                | "x-amz-signature"
                | "x-goog-signature"
                | "oauth_signature"
                | "token"
                | "access_token"
                | "expires"
        ) {
            return None;
        }
        let tracking = key.starts_with("utm_")
            || (strip_click_ids
                && (matches!(
                    key.as_str(),
                    "fbclid"
                        | "gclid"
                        | "dclid"
                        | "msclkid"
                        | "ttclid"
                        | "gbraid"
                        | "wbraid"
                        | "mc_cid"
                        | "mc_eid"
                ) || (key == "si"
                    && (on("youtube.com") || on("youtu.be") || on("spotify.com")))
                    || (matches!(key.as_str(), "igsh" | "igshid") && on("instagram.com"))));
        if tracking {
            removed = true;
        } else {
            kept.push(pair);
        }
    }
    if !removed {
        return None;
    }
    let mut result = base.to_owned();
    if kept.iter().any(|part| !part.is_empty()) {
        result.push('?');
        result.push_str(&kept.join("&"));
    }
    result.push_str(fragment);
    Some(result)
}
