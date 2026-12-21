//! Local conversation folders, persisted with the current account's inbox settings.

use crate::chat::Thread;
use std::cmp::Reverse;
use std::collections::HashMap;

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ChatFolder {
    pub name: String,
    pub labels: Vec<String>,
    pub only_direct: bool,
    pub only_groups: bool,
    pub only_unread: bool,
    pub thread_ids: Vec<String>,
    /// Rail folders contain explicit personal shortcuts. Older rule-based tabs can overlap.
    pub on_rail: bool,
    /// Keep the disclosure state with the folder across renames and inbox reorders.
    #[serde(skip)]
    pub expanded: bool,
}

impl ChatFolder {
    pub fn contains(&self, id: &str) -> bool {
        self.thread_ids.iter().any(|member| member == id)
    }

    pub fn matches(
        &self,
        id: &str,
        is_group: bool,
        unread: usize,
        labels: &HashMap<String, String>,
    ) -> bool {
        if self.on_rail {
            return !is_group && self.contains(id);
        }
        if self.contains(id) {
            return true;
        }
        // A tab with no rules is the full inbox unless it has explicit members.
        if !self.only_direct && !self.only_groups && !self.only_unread && self.labels.is_empty() {
            return self.thread_ids.is_empty();
        }
        (!self.only_direct || !is_group)
            && (!self.only_groups || is_group)
            && (!self.only_unread || unread > 0)
            && (self.labels.is_empty() || labels.get(id).is_some_and(|l| self.labels.contains(l)))
    }
}

pub fn rail_folder_for<'a>(folders: &'a [ChatFolder], id: &str) -> Option<&'a ChatFolder> {
    folders.iter().find(|f| f.on_rail && f.contains(id))
}

#[derive(Debug, PartialEq, Eq)]
pub enum Shortcut {
    Chat(usize),
    Folder { index: usize, members: Vec<usize> },
}

/// Resolve stored IDs after each inbox reorder. Only visible conversations contribute
/// avatars and unread counts, even if a folder also contains a hidden conversation.
pub fn shortcuts<'a>(
    folders: &[ChatFolder],
    visible: impl Iterator<Item = (usize, &'a Thread)>,
) -> Vec<Shortcut> {
    let mut result = Vec::new();
    let mut by_member = HashMap::new();
    for (index, folder) in folders.iter().enumerate().filter(|(_, f)| f.on_rail) {
        for member in &folder.thread_ids {
            by_member.insert(member.as_str(), result.len());
        }
        result.push(Shortcut::Folder {
            index,
            members: Vec::new(),
        });
    }
    let mut chats = Vec::new();
    for (i, thread) in visible {
        if !thread.is_group {
            if let Some(Shortcut::Folder { members, .. }) = by_member
                .get(thread.id.as_str())
                .and_then(|&slot| result.get_mut(slot))
            {
                members.push(i);
                continue;
            }
        }
        // A new conversation may be appended to the inbox, or have only a local summary.
        chats.push((
            Reverse((thread.presentation.pinned, thread.sidebar_activity_ts())),
            i,
        ));
    }
    result.retain(|item| !matches!(item, Shortcut::Folder { members, .. } if members.is_empty()));
    chats.sort_unstable();
    result.extend(chats.into_iter().map(|(_, i)| Shortcut::Chat(i)));
    result
}

/// Dropping onto a member adds to their folder; dropping onto a free avatar creates one.
pub fn group_people(folders: &mut Vec<ChatFolder>, source: &str, target: &str) -> Option<String> {
    if source.is_empty() || target.is_empty() || source == target {
        return None;
    }
    if let Some(folder) = rail_folder_for(folders, target) {
        let name = folder.name.clone();
        return set_membership(folders, &name, source, true).then_some(name);
    }
    let mut number = 1;
    let mut name = format!("Thư mục {number}");
    while folders.iter().any(|f| f.name == name) {
        number += 1;
        name = format!("Thư mục {number}");
    }
    detach_shortcut(folders, source);
    folders.insert(
        0,
        ChatFolder {
            name: name.clone(),
            thread_ids: vec![target.to_owned(), source.to_owned()],
            on_rail: true,
            ..Default::default()
        },
    );
    Some(name)
}

fn detach_shortcut(folders: &mut Vec<ChatFolder>, id: &str) {
    folders.retain_mut(|f| {
        if !f.on_rail || !f.contains(id) {
            return true;
        }
        f.thread_ids.retain(|member| member != id);
        // The last person becomes a standalone shortcut again.
        f.thread_ids.len() >= 2
    });
}

/// A shortcut can occupy one rail folder and any number of independent filter tabs.
pub fn set_membership(folders: &mut Vec<ChatFolder>, name: &str, id: &str, add: bool) -> bool {
    let Some(folder) = folders.iter_mut().find(|f| f.name == name) else {
        return false;
    };
    if id.is_empty() || folder.contains(id) == add {
        return false;
    }
    if !folder.on_rail {
        if add {
            folder.thread_ids.push(id.to_owned());
        } else {
            folder.thread_ids.retain(|member| member != id);
        }
    } else {
        detach_shortcut(folders, id);
        if add {
            // Removing a previous pair can shift the destination's index.
            if let Some(dst) = folders.iter_mut().find(|f| f.name == name) {
                dst.thread_ids.push(id.to_owned());
            }
        }
    }
    true
}
