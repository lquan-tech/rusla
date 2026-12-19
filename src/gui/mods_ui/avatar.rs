//! Resolve only participants in the current chat. A result is an attachment, never a send.
use super::*;
use crate::mods::images::{self, AvatarImage};
use workspace::MentionCandidate;

/// Only a unique full name can be used without explicitly choosing a suggestion.
pub fn avatar_match<'a>(
    query: &str,
    names: impl Iterator<Item = &'a str>,
) -> Result<usize, &'static str> {
    let full = query.trim().to_lowercase();
    let folded = fold_vn_search(&full);
    let mut best = None;
    let mut exact = false;
    let mut duplicate = false;
    for (i, name) in names.enumerate() {
        let name = name.trim();
        if name.is_empty() || fold_vn_search(name) != folded {
            continue;
        }
        let same = name.to_lowercase() == full;
        if best.is_none() || (same && !exact) {
            best = Some(i);
            exact = same;
            duplicate = false;
        } else if same == exact {
            duplicate = true;
        }
    }
    if duplicate {
        return Err("Có nhiều người trùng tên. Chọn đúng ảnh trong danh sách gợi ý.");
    }
    best.ok_or("Chưa tìm thấy người này trong hội thoại. Gõ @ rồi chọn từ danh sách.")
}

pub(super) struct Job {
    composer: Id,
    original: String,
    name: String,
    result: Receiver<Result<AvatarImage, String>>,
}

pub(in crate::gui) async fn prepare(
    client: reqwest::Client,
    account: String,
    url: String,
) -> Result<AvatarImage, String> {
    let url = url.trim();
    let key = avatar_cache_key(url).ok_or("Người này chưa có ảnh đại diện.")?;
    let mut download = crate::store::jxl_to_jpg_url(url);
    if download.starts_with("http://") {
        download.insert(4, 's');
    }
    if !crate::endpoints::is_trusted_zalo_download_url(&download) {
        return Err("Liên kết ảnh đại diện không hợp lệ.".into());
    }
    let cache = crate::account_manager::media_cache_dir_for(&account);
    let dir = cache.join("quick-avatars");
    let output = dir.clone();
    if let Ok(Some(image)) = tokio::task::spawn_blocking(move || {
        let hash = key.strip_prefix("avt_")?;
        ["avt", "ava"].iter().find_map(|prefix| {
            images::cached_avatar(&cache.join(format!("{prefix}_{hash}.png")), &output)
        })
    })
    .await
    {
        return Ok(image);
    }
    let response = client
        .get(download)
        .header("Referer", crate::endpoints::CHAT_REFERER)
        .timeout(Duration::from_secs(12))
        .send()
        .await
        .map_err(|_| "Không tải được ảnh đại diện. Hãy thử lại.")?;
    let bytes = crate::media_resources::read_bounded_response(
        response,
        crate::media_resources::PREVIEW_LIMIT,
    )
    .await
    .map_err(|_| "Ảnh đại diện quá lớn hoặc không còn khả dụng.")?;
    tokio::task::spawn_blocking(move || images::prepare_avatar(&bytes, &dir))
        .await
        .map_err(|_| "Không xử lý được ảnh đại diện.")?
}

impl ZaloGuiApp {
    pub(in crate::gui) fn avatar_query(&self) -> Option<&str> {
        if self.mods.avatar_job.is_some() {
            return None;
        }
        match self
            .mods
            .profile
            .command(&self.input_message, self.mods.safe_mode)?
        {
            Command::Avatar(args) => args.strip_prefix('@').map(str::trim),
            _ => None,
        }
    }

    pub(in crate::gui) fn avatar_candidates(&self, query: &str) -> Vec<MentionCandidate> {
        let Some(thread) = self.threads.get(self.selected_thread_index) else {
            return Vec::new();
        };
        let folded = fold_vn_search(query);
        let matches = |name: &str| {
            !name.trim().is_empty() && (folded.is_empty() || fold_vn_search(name).contains(&folded))
        };
        if !thread.is_group {
            return matches(&thread.name)
                .then(|| MentionCandidate {
                    name: thread.name.clone(),
                    avatar: thread.avatar.clone(),
                    role: "Đang trò chuyện".into(),
                    is_all: false,
                })
                .into_iter()
                .collect();
        }
        let members = self
            .group_members_map
            .get(&thread.id)
            .filter(|list| !list.is_empty())
            .unwrap_or(&thread.presentation.members);
        let mut seen = HashSet::new();
        members
            .iter()
            .filter(|m| matches(&m.name) && (m.id.is_empty() || seen.insert(&m.id)))
            .map(|m| MentionCandidate {
                name: m.name.clone(),
                avatar: m.avatar.clone(),
                role: m.role.clone(),
                is_all: false,
            })
            .collect()
    }

    pub(super) fn resolve_avatar(&self, args: &str) -> Result<MentionCandidate, &'static str> {
        if args.is_empty() {
            return Ok(MentionCandidate {
                name: self.user_name.clone(),
                avatar: self.user_avatar.clone(),
                role: String::new(),
                is_all: false,
            });
        }
        let name = args
            .strip_prefix('@')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .ok_or("Dùng /avatar cho ảnh của bạn hoặc /avatar @tên để chọn người khác.")?;
        if self
            .threads
            .get(self.selected_thread_index)
            .is_some_and(|t| t.is_group && self.fetching_group_members.contains(&t.id))
        {
            return Err("Đang tải thành viên nhóm. Chọn người từ danh sách hoặc thử lại sau.");
        }
        let candidates = self.avatar_candidates(name);
        let selected = avatar_match(name, candidates.iter().map(|c| c.name.as_str()))?;
        Ok(candidates[selected].clone())
    }

    pub(in crate::gui) fn start_avatar(&mut self, target: Result<MentionCandidate, &'static str>) {
        self.mods.command_finished = true;
        if self.mods.avatar_job.is_some() {
            return;
        }
        if self.editing_message.is_some() || self.replying_to.is_some() {
            self.show_toast("Hãy kết thúc sửa hoặc trả lời tin trước khi đính kèm ảnh.");
            return;
        }
        let target = match target {
            Ok(target) => target,
            Err(reason) => {
                self.show_toast(reason);
                return;
            }
        };
        let Some(url) = target.avatar.filter(|u| avatar_cache_key(u).is_some()) else {
            self.show_toast("Chưa có ảnh đại diện của người này.");
            return;
        };
        let Some(thread) = self.threads.get(self.selected_thread_index) else {
            return;
        };
        let composer = self.composer_input_id(&thread.id, thread.is_group);
        let (reply, result) = channel();
        let cmd = WorkerCmd::PrepareAvatar {
            account: self.mods.account.clone(),
            epoch: self.mods.epoch,
            url,
            reply,
        };
        if WORKER_TX.get().is_some_and(|tx| tx.send(cmd).is_ok()) {
            self.mods.avatar_job = Some(Job {
                composer,
                original: self.input_message.clone(),
                name: target.name,
                result,
            });
        } else {
            self.show_toast("Chưa thể tải ảnh đại diện. Hãy thử lại.");
        }
    }

    pub(super) fn receive_avatar(&mut self, ctx: &egui::Context) {
        let Some(job) = self.mods.avatar_job.take() else {
            return;
        };
        if self.input_message != job.original
            || !self.mods.profile.on(Builtin::QuickCommands)
            || self.editing_message.is_some()
            || self.replying_to.is_some()
            || !self
                .threads
                .get(self.selected_thread_index)
                .is_some_and(|t| {
                    self.composer_input_id(&t.id, t.is_group) == job.composer
                        && !self.is_thread_hidden_locked(&t.id, t.presentation.hidden)
                        && !(t.is_group && t.presentation.posting_restricted == Some(true))
                })
        {
            return;
        }
        let image = match job.result.try_recv() {
            Err(TryRecvError::Empty) => {
                self.mods.avatar_job = Some(job);
                return;
            }
            Err(TryRecvError::Disconnected) => {
                self.show_toast("Tác vụ tải ảnh đã dừng.");
                return;
            }
            Ok(Err(reason)) => {
                self.show_toast(reason);
                return;
            }
            Ok(Ok(image)) => image,
        };
        if self.pending_attachments.len() >= attachments::MAX_PENDING_ATTACHMENTS
            || self
                .pending_attachments
                .iter()
                .any(|a| a.path == image.path)
        {
            self.show_toast("Ảnh đã có trong bản nháp hoặc đã đủ số tệp đính kèm.");
            return;
        }
        let thumb = &image.thumbnail;
        let preview = egui::ColorImage::from_rgba_unmultiplied(
            [thumb.width() as usize, thumb.height() as usize],
            thumb.as_raw(),
        );
        self.pending_attachments
            .push(attachments::PendingAttachment {
                path: image.path,
                thumb: Some(ctx.load_texture("avatar_preview", preview, TextureOptions::LINEAR)),
                dims: Some(image.dimensions),
                avatar_for: Some((job.composer, job.name.clone())),
            });
        self.replace_mod_draft(ctx, String::new());
        self.mods.command_finished = true;
        self.show_toast(format!(
            "Đã đính kèm ảnh của {}. Xem lại trước khi gửi.",
            truncate_chars(&job.name, 40)
        ));
    }
}
