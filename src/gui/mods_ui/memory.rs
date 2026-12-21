//! Account-local cache pressure. Reuse normal paging and the renderer's texture pins.
use super::*;
use crate::mem_compact::{trim_stored_history, SAVER_TEXTURE_BYTES};

impl ZaloGuiApp {
    pub(in crate::gui) fn saving_memory(&self) -> bool {
        self.mods.profile.on(Builtin::MemorySaver)
            && self.is_logged_in
            && !self.account_switch_in_flight
            && self.mods.account == self.user_uin
            && self.mods.epoch == self.active_account_epoch
    }

    pub(in crate::gui) fn trim_cached_history(&mut self) {
        let reminders: HashSet<_> = self
            .reminder_items
            .iter()
            .chain(&self.reminder_due_pending)
            .map(|item| item.thread_id.as_str())
            .collect();
        for (id, previous_len) in trim_stored_history(
            &mut self.threads,
            self.selected_thread_index,
            &self.unread_counts,
            |t| {
                self.hydrating_threads.contains(&t.id)
                    || self.draft_reply_map.contains_key(&t.id)
                    || reminders.contains(t.id.as_str())
                    || self.reaction_unread_counts.contains_key(&t.id)
                    || (!self.translate_pending.is_empty()
                        && t.messages.iter().any(|m| {
                            self.translate_pending
                                .contains(&crate::chat::translate_request_key(&t.id, &m.id))
                        }))
            },
        ) {
            self.history_reached_start.remove(&id);
            if previous_len > crate::store::MessageStore::PRELOAD_MSGS {
                self.mods.reduced_history.insert(id);
            }
        }
    }

    pub(super) fn update_memory_saver(&mut self, hidden: bool) {
        if !self.saving_memory() {
            self.mods.saver_hidden = None;
            return;
        }
        if self.is_parked_in_windows_tray() {
            self.clear_pending_texture_uploads();
        }
        if self.mods.saver_hidden.replace(hidden) == Some(hidden) {
            return;
        }
        if hidden {
            self.clear_idle_caches();
        } else {
            self.trim_cached_history();
            self.shrink_idle_textures(SAVER_TEXTURE_BYTES);
        }
    }

    pub(super) fn clear_idle_caches(&mut self) {
        self.trim_cached_history();
        self.shrink_idle_textures(0);
        if self.doc_viewer.is_none() {
            self.doc_viewer_textures = None;
            self.doc_previews.clear();
            self.doc_preview_blobs.clear();
            self.doc_preview_thumbs.clear();
        }
    }
}
