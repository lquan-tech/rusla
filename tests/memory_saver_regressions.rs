use std::collections::HashMap;
use zalo_rust::chat::{merge_thread_into, ChatMessage, Thread};
use zalo_rust::mem_compact::{trim_stored_history, INACTIVE_MESSAGES, SAVER_MESSAGES};
use zalo_rust::message_model::DeliveryState;
use zalo_rust::store::{persist_threads, MessageStore};

fn stored_thread(store: &mut MessageStore, id: usize) -> Thread {
    let input = Thread {
        id: id.to_string(),
        name: format!("Hội thoại {id}"),
        messages: (0..INACTIVE_MESSAGES)
            .map(|i| ChatMessage {
                id: (1_000_000 + id * 1000 + i).to_string(),
                sender: "Mai Chi".into(),
                text: format!("Nội dung thử nghiệm {i}"),
                ts: 1_700_000_000_000 + i as i64 * 10_000,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    persist_threads(store, &[input]).unwrap();
    let mut page = Thread {
        id: id.to_string(),
        ..Default::default()
    };
    store
        .hydrate_thread_page(&mut page, INACTIVE_MESSAGES)
        .unwrap();
    assert_eq!(page.messages.len(), INACTIVE_MESSAGES);
    page
}

#[test]
fn saver_releases_cold_storage_and_restores_the_local_page_without_gaps() {
    let mut store = MessageStore::open(":memory:").unwrap();
    let mut threads: Vec<_> = (1..=5).map(|i| stored_thread(&mut store, i)).collect();
    threads[2].unread.marked_unread = true;
    let unread = HashMap::from([("4".into(), 12)]);
    let loading = |thread: &Thread| thread.id == "5";
    let original = threads.clone();
    let before = threads[1].messages.capacity();
    let trimmed = trim_stored_history(&mut threads, 0, &unread, loading);
    assert_eq!(trimmed, [("2".into(), INACTIVE_MESSAGES)]);
    assert!(threads[1].messages.capacity() < before);
    assert_eq!(threads[1].messages.len(), SAVER_MESSAGES);
    assert_eq!(threads[1].preview, original[1].preview);
    assert_eq!(
        threads[1].messages[0].id,
        original[1].messages[INACTIVE_MESSAGES - SAVER_MESSAGES].id
    );
    assert!(trim_stored_history(&mut threads, 0, &unread, loading).is_empty());
    let mut page = Thread {
        id: threads[1].id.clone(),
        ..Default::default()
    };
    store
        .hydrate_thread_page(&mut page, INACTIVE_MESSAGES)
        .unwrap();
    merge_thread_into(&mut threads[1], page, true);
    let rows = |t: &Thread| {
        t.messages
            .iter()
            .map(|m| (m.id.clone(), m.text.clone(), m.ts))
            .collect::<Vec<_>>()
    };
    for (thread, expected) in threads.iter().zip(&original) {
        assert_eq!(rows(thread), rows(expected));
    }
}

#[test]
fn saver_stops_before_unsaved_or_session_only_content_and_ignores_imported_tags() {
    let mut store = MessageStore::open(":memory:").unwrap();
    let stored = stored_thread(&mut store, 42);
    let trim = |thread: &mut Thread| {
        trim_stored_history(
            std::slice::from_mut(thread),
            usize::MAX,
            &HashMap::new(),
            |_| false,
        )
    };
    let protected: [fn(&mut ChatMessage); 11] = [
        |m| m.translation = Some("Bản dịch".into()),
        |m| m.is_pinned = true,
        |m| m.is_starred = true,
        |m| m.text.push_str(" chưa lưu"),
        |m| m.link_url = Some("https://example.invalid".into()),
        |m| m.reply_to_id = Some("ref".into()),
        |m| m.reaction_summaries.push(Default::default()),
        |m| m.delivery = DeliveryState::Pending,
        |m| m.delivery = DeliveryState::Failed,
        |m| m.delivery = DeliveryState::DeliveryUnknown,
        |m| *m = ChatMessage::default(),
    ];
    for protect in protected {
        let mut thread = stored.clone();
        protect(&mut thread.messages[3]);
        trim(&mut thread);
        assert_eq!(thread.messages.len(), INACTIVE_MESSAGES - 3);
        assert!(trim(&mut thread).is_empty());
    }
    let mut ephemeral = stored.clone();
    ephemeral.vanish = Some(zalo_rust::chat::VanishSetting {
        duration_sec: 3600,
        started_at_sec: 1_700_000_000,
    });
    assert!(trim(&mut ephemeral).is_empty());
    let mut moved = stored.clone();
    moved.id = "another-thread".into();
    assert!(trim(&mut moved).is_empty());
    let mut json = serde_json::to_value(&stored).unwrap();
    assert!(json["messages"][0].get("local_row").is_none());
    json["messages"][0]["local_row"] = serde_json::to_value(stored.messages[0].local_row).unwrap();
    let mut imported: Thread = serde_json::from_value(json).unwrap();
    assert!(imported.messages[0].local_row.is_none());
    assert!(trim(&mut imported).is_empty());
}

#[test]
fn live_updates_stay_resident_until_the_same_content_is_loaded_from_sqlite() {
    let mut store = MessageStore::open(":memory:").unwrap();
    let mut thread = stored_thread(&mut store, 51);
    let stale = thread.clone();
    let mut update = thread.messages[0].clone();
    update.local_row = None;
    update.link_thumb = Some("https://example.invalid/thumb".into());
    let incoming = Thread {
        id: thread.id.clone(),
        messages: vec![update],
        ..Default::default()
    };
    merge_thread_into(&mut thread, incoming, true);
    let mut threads = [thread];
    let trim = |threads: &mut [Thread]| {
        trim_stored_history(threads, usize::MAX, &HashMap::new(), |_| false)
    };
    assert!(trim(&mut threads).is_empty());
    merge_thread_into(&mut threads[0], stale, true);
    assert!(trim(&mut threads).is_empty());
    assert_eq!(
        threads[0].messages[0].link_thumb.as_deref(),
        Some("https://example.invalid/thumb")
    );
    persist_threads(&mut store, &threads).unwrap();
    let mut page = Thread {
        id: threads[0].id.clone(),
        ..Default::default()
    };
    store
        .hydrate_thread_page(&mut page, INACTIVE_MESSAGES)
        .unwrap();
    assert_eq!(
        page.messages[0].link_thumb,
        threads[0].messages[0].link_thumb
    );
    merge_thread_into(&mut threads[0], page, true);
    assert_eq!(trim(&mut threads).len(), 1);
    assert_eq!(threads[0].messages.len(), SAVER_MESSAGES);
}
