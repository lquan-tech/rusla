use serde_json::{json, Value};
use zalo_rust::chat::Thread;
use zalo_rust::gui::folders::{
    group_people, rail_folder_for, set_membership, shortcuts, ChatFolder, Shortcut,
};
use zalo_rust::gui::switch_account_settings_json;

fn person(id: &str) -> Thread {
    Thread {
        id: id.to_owned(),
        name: "Minh Anh".into(),
        ..Default::default()
    }
}

#[test]
fn grouping_follows_ids_across_inbox_reorders_and_visibility_changes() {
    let mut folders = Vec::new();
    let group = Thread {
        is_group: true,
        ..person("group")
    };
    let mut inbox = [person("a"), group, person("b"), person("c")];
    assert_eq!(shortcuts(&folders, inbox.iter().enumerate()).len(), 4);
    group_people(&mut folders, "b", "a").unwrap();
    inbox.swap(0, 3);
    assert_eq!(
        shortcuts(&folders, inbox.iter().enumerate()),
        [
            Shortcut::Folder {
                index: 0,
                members: vec![2, 3]
            },
            Shortcut::Chat(0),
            Shortcut::Chat(1)
        ]
    );
    let visible = inbox.iter().enumerate().filter(|(_, t)| t.id != "a");
    assert_eq!(
        shortcuts(&folders, visible)[0],
        Shortcut::Folder {
            index: 0,
            members: vec![2]
        }
    );
    assert_eq!(
        shortcuts(&folders, inbox[..2].iter().enumerate()),
        [Shortcut::Chat(0), Shortcut::Chat(1)]
    );
    assert_eq!(folders[0].thread_ids.len(), 2);
}

#[test]
fn short_rail_keeps_folders_then_pins_and_surfaces_new_activity_from_summaries() {
    let mut folders = vec![];
    group_people(&mut folders, "a", "b").unwrap();
    let mut inbox = [
        person("old"),
        person("a"),
        person("pin"),
        person("b"),
        person("new"),
    ];
    inbox[0].messages.push(zalo_rust::chat::ChatMessage {
        ts: 1_800_000_000_000,
        ..Default::default()
    });
    inbox[2].presentation.pinned = true;
    inbox[4].presentation.last_message_ts = 1_800_000_001;
    assert_eq!(
        shortcuts(&folders, inbox.iter().enumerate()),
        [
            Shortcut::Folder {
                index: 0,
                members: vec![1, 3]
            },
            Shortcut::Chat(2),
            Shortcut::Chat(4),
            Shortcut::Chat(0),
        ]
    );
}

#[test]
fn moving_between_folders_releases_the_last_person_and_preserves_legacy_tabs() {
    let tab: ChatFolder = serde_json::from_value(json!({
        "name": "Thư mục 1",
        "thread_ids": ["a", "c"],
        "only_unread": true
    }))
    .unwrap();
    let mut folders = vec![tab.clone()];
    let first = group_people(&mut folders, "a", "b").unwrap();
    folders[0].expanded = true;
    assert_ne!(first, tab.name);
    let second = group_people(&mut folders, "c", "d").unwrap();
    assert!(!rail_folder_for(&folders, "c").unwrap().expanded);
    assert!(set_membership(&mut folders, &first, "c", true));
    assert!(rail_folder_for(&folders, "d").is_none());
    assert!(!folders.iter().any(|f| f.name == second));
    let destination = rail_folder_for(&folders, "c").unwrap();
    assert_eq!(destination.name, first);
    assert!(destination.expanded);
    assert!(set_membership(&mut folders, &first, "c", false));
    assert!(set_membership(&mut folders, &first, "b", false));
    assert_eq!(folders, [tab]);
}

#[test]
fn repeated_drops_are_idempotent_and_invalid_targets_do_not_detach_people() {
    let mut folders = Vec::new();
    let name = group_people(&mut folders, "a", "b").unwrap();
    assert_eq!(group_people(&mut folders, "c", "a"), Some(name.clone()));
    let before = folders.clone();
    assert!(group_people(&mut folders, "a", "a").is_none());
    assert!(group_people(&mut folders, "a", "c").is_none());
    assert!(group_people(&mut folders, "a", "").is_none());
    assert!(!set_membership(&mut folders, &name, "c", true));
    assert!(!set_membership(&mut folders, "missing", "a", true));
    assert_eq!(folders, before);
}

#[test]
fn rail_folders_filter_only_explicit_people_while_tabs_keep_their_rules() {
    let mut folders = vec![ChatFolder {
        name: "Ưu tiên".into(),
        labels: vec!["Công việc".into()],
        only_unread: true,
        thread_ids: vec!["manual".into()],
        ..Default::default()
    }];
    group_people(&mut folders, "a", "b").unwrap();
    let labels = [("c".into(), "Công việc".into())].into_iter().collect();
    let personal = rail_folder_for(&folders, "a").unwrap();
    assert!(personal.matches("a", false, 0, &labels));
    assert!(!personal.matches("a", true, 0, &labels));
    assert!(!personal.matches("c", false, 3, &labels));
    let tab = folders.iter().find(|f| !f.on_rail).unwrap();
    assert!(tab.matches("manual", true, 0, &labels));
    assert!(tab.matches("c", false, 3, &labels));
    assert!(!tab.matches("c", false, 0, &labels));
    assert!(!tab.matches("b", false, 2, &labels));
}

#[test]
fn personal_folders_and_selected_view_round_trip_per_account() {
    let mut folders = Vec::new();
    group_people(&mut folders, "a", "b").unwrap();
    folders[0].name = "Bạn thân".into();
    folders[0].expanded = true;
    let initial = json!({"chat_folders": folders, "active_chat_folder": "Bạn thân"}).to_string();
    let a = switch_account_settings_json(&initial, None, "111000111", 1_795_977_678).unwrap();
    let b =
        switch_account_settings_json(&a, Some("111000111"), "222000222", 1_795_977_678).unwrap();
    let other: Value = serde_json::from_str(&b).unwrap();
    assert_eq!(other["chat_folders"], json!([]));
    assert_eq!(other["active_chat_folder"], "");
    let a =
        switch_account_settings_json(&b, Some("222000222"), "111000111", 1_795_977_678).unwrap();
    let restored: Value = serde_json::from_str(&a).unwrap();
    assert_eq!(restored["chat_folders"], json!(folders));
    let reopened: Vec<ChatFolder> =
        serde_json::from_value(restored["chat_folders"].clone()).unwrap();
    assert!(
        !reopened[0].expanded,
        "Reopening the app should start with folders collapsed"
    );
    assert_eq!(restored["active_chat_folder"], "Bạn thân");
}
