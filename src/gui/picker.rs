//! Shared results for the global conversation picker and the rail folder popup.

use super::{fold_vn_search, matches_vn_query, Thread, ZaloGuiApp};
use crate::chat::{self, InboxTabFilter};
use std::cmp::Reverse;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

const MESSAGE_LIMIT: usize = 25;

pub(super) struct ChatPicker {
    /// Only folders are anchored next to a shortcut.
    pub folder_y: Option<f32>,
    pub cursor: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum ThreadFilter {
    All,
    Other,
    Direct,
    Groups,
    Pinned,
    Strangers,
}

pub(super) struct MessageHit {
    pub thread: usize,
    pub text: String,
    pub time: String,
}

#[derive(Default)]
pub(super) struct PickerResults {
    pub threads: Vec<usize>,
    pub messages: Vec<MessageHit>,
}

/// Avoid re-reading local history on repaints such as cursor blinks and hover changes.
pub(super) struct ThreadListCache {
    fingerprint: u64,
    results: Arc<PickerResults>,
    at: Instant,
}

impl ZaloGuiApp {
    fn matches_picker_filter(&self, t: &Thread, searching: bool) -> bool {
        let hidden = self.is_thread_hidden(&t.id, t.presentation.hidden);
        if (hidden && !searching) || !self.thread_passes_active_folder(t) {
            return false;
        }
        let archived = self.is_thread_archived(&t.id, t.is_group);
        let split = self.settings.split_priority_inbox;
        let tab = match self.thread_filter {
            ThreadFilter::Pinned => return self.thread_is_pinned(t),
            ThreadFilter::Strangers => {
                return self.is_thread_stranger(t) && (!split || searching || !archived);
            }
            ThreadFilter::All => InboxTabFilter::AllOrPriority,
            ThreadFilter::Other => InboxTabFilter::Other,
            ThreadFilter::Direct => InboxTabFilter::Direct,
            ThreadFilter::Groups => InboxTabFilter::Groups,
        };
        if !searching
            && matches!(self.thread_filter, ThreadFilter::All | ThreadFilter::Direct)
            && chat::is_in_stranger_box(
                t,
                &self.friend_ids,
                &self.send2me_id,
                &self.user_uin,
                hidden,
            )
        {
            return false;
        }
        chat::thread_matches_inbox_filter(tab, split, !searching, t.is_group, archived, hidden)
    }

    fn picker_fingerprint(&self, query: &str, pin_matched: bool) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.user_uin.hash(&mut h);
        self.thread_filter.hash(&mut h);
        query.hash(&mut h);
        pin_matched.hash(&mut h);
        self.selected_thread_index.hash(&mut h);
        self.settings.split_priority_inbox.hash(&mut h);
        self.settings.show_all_contacts.hash(&mut h);
        self.settings.active_chat_folder.hash(&mut h);
        self.settings.pinned_threads.hash(&mut h);
        self.settings.has_hidden_chat_pin().hash(&mut h);
        self.friend_ids.len().hash(&mut h);
        self.archived_ui_rev.hash(&mut h);
        // Results use indices. Reordering or locking any conversation must invalidate them.
        for t in &self.threads {
            t.id.hash(&mut h);
            t.is_group.hash(&mut h);
            t.presentation.pinned.hash(&mut h);
            t.presentation.last_message_ts.hash(&mut h);
            t.messages.len().hash(&mut h);
            t.messages.last().map(|m| m.ts).hash(&mut h);
            self.is_thread_hidden(&t.id, t.presentation.hidden)
                .hash(&mut h);
            self.unlocked_hidden_threads.contains(&t.id).hash(&mut h);
        }
        h.finish()
    }

    pub(super) fn picker_results(&mut self, query: &str, pin_matched: bool) -> Arc<PickerResults> {
        let fingerprint = self.picker_fingerprint(query, pin_matched);
        if let Some(cache) = &self.thread_list_cache {
            if cache.fingerprint == fingerprint && cache.at.elapsed() < Duration::from_millis(500) {
                return cache.results.clone();
            }
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.search_picker(query, pin_matched)
        }));
        let Ok(results) = result else {
            self.search_query.clear();
            self.show_toast("Đã đặt lại bộ lọc tìm kiếm");
            return Arc::default();
        };
        let results = Arc::new(results);
        self.thread_list_cache = Some(ThreadListCache {
            fingerprint,
            results: results.clone(),
            at: Instant::now(),
        });
        results
    }

    fn search_picker(&self, query: &str, pin_matched: bool) -> PickerResults {
        let folded = fold_vn_search(query);
        let show_empty = !query.is_empty()
            || self.settings.show_all_contacts
            || self.active_rail_folder().is_some()
            || matches!(
                self.thread_filter,
                ThreadFilter::Pinned | ThreadFilter::Other
            );
        let mut results = PickerResults::default();
        for (i, t) in self.threads.iter().enumerate() {
            if pin_matched {
                if self.is_thread_hidden(&t.id, t.presentation.hidden) {
                    results.threads.push(i);
                }
                continue;
            }
            if !self.matches_picker_filter(t, !query.is_empty()) {
                continue;
            }
            let has_content = !t.messages.is_empty()
                || !t.preview.trim().is_empty()
                || t.presentation.last_message_ts > 0
                || chat::is_cloud_thread(t, &self.send2me_id);
            if (show_empty || has_content || i == self.selected_thread_index)
                && (query.is_empty()
                    || matches_vn_query(&t.name, query, &folded)
                    || t.id.contains(query))
            {
                results.threads.push(i);
            }
        }
        results.threads.sort_by_cached_key(|&i| {
            let t = &self.threads[i];
            Reverse((self.thread_is_pinned(t), t.sidebar_activity_ts()))
        });
        if !pin_matched && query.chars().nth(1).is_some() {
            results.messages = self.picker_message_hits(query, &folded);
        }
        results
    }

    fn picker_message_hits(&self, query: &str, folded: &str) -> Vec<MessageHit> {
        let visible = |t: &Thread| {
            !self.is_thread_hidden_locked(&t.id, t.presentation.hidden)
                && self.matches_picker_filter(t, true)
        };
        let mut hits = Vec::new();
        for (i, t) in self.threads.iter().enumerate() {
            if !visible(t) {
                continue;
            }
            for msg in t.messages.iter().rev() {
                if matches_vn_query(&msg.text, query, folded) {
                    hits.push(MessageHit {
                        thread: i,
                        text: msg.text.clone(),
                        time: msg.time.clone(),
                    });
                    if hits.len() == MESSAGE_LIMIT {
                        return hits;
                    }
                }
            }
        }
        // Include older messages and advanced search operators from the account's local store.
        let parsed = crate::store::parse_search_query(&self.search_query);
        let db = crate::store::db_path_for_account(&self.user_uin);
        let Ok(store) = crate::store::MessageStore::open_no_migrate(&db) else {
            return hits;
        };
        let Ok(stored) = store.search_messages_advanced(&parsed, MESSAGE_LIMIT) else {
            return hits;
        };
        for msg in stored {
            let Some(i) = self.threads.iter().position(|t| t.id == msg.thread_id) else {
                continue;
            };
            if !visible(&self.threads[i])
                || hits.iter().any(|h| h.thread == i && h.text == msg.text)
            {
                continue;
            }
            hits.push(MessageHit {
                thread: i,
                text: msg.text,
                time: crate::clock::message_time(msg.ts),
            });
            if hits.len() == MESSAGE_LIMIT {
                break;
            }
        }
        hits
    }
}
