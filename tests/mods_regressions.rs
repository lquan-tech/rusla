use std::path::Path;
use std::sync::mpsc::channel;
use std::time::Duration;
use zalo_rust::mods::{
    chat_key, preview, Builtin, Command, Event, Output, Permission, Plugin, Profile, Runtime,
};

fn sample(id: &str) -> Plugin {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/plugins");
    Plugin::read_file(&dir.join(format!("{id}.ruslaplugin"))).unwrap()
}

#[test]
fn old_settings_and_new_accounts_do_not_activate_plugins_or_share_notes() {
    let mut profile = Profile::default();
    assert!(profile.command("/chao", false).is_none());
    assert!(profile.keyword("DEADLINE").is_none());
    profile.enabled.insert(Builtin::PersonalNotes);
    profile.notes.insert(chat_key("17", false), "riêng".into());
    assert!(!profile.notes.contains_key(&chat_key("17", true)));
    profile.install(sample("nhac-hop"), None).unwrap();
    profile.plugins[0].enabled = true;
    let settings = serde_json::json!({"mods_by_uin": {"123": profile}});
    let switched = zalo_rust::gui::switch_account_settings_json(
        &settings.to_string(),
        Some("123"),
        "456",
        1000,
    )
    .unwrap();
    let val: serde_json::Value = serde_json::from_str(&switched).unwrap();
    assert_eq!(val["mods_by_uin"]["123"], settings["mods_by_uin"]["123"]);
    assert!(val["mods_by_uin"].get("456").is_none());
    assert!(Profile::default().enabled.is_empty());
}

#[test]
fn quick_commands_are_exact_and_invalid_edits_are_atomic() {
    let mut profile = Profile::default();
    profile.enabled.insert(Builtin::QuickCommands);
    profile.set_commands("/hi = Xin chào 👋\n/x = a=b").unwrap();
    for invalid in ["/hi = a\n/hi = b", "bad", "/x = /hi", "/ = text", "/x = "] {
        assert!(profile.set_commands(invalid).is_err());
    }
    assert_eq!(
        profile.command(" /hi ", false),
        Some(Command::Template("Xin chào 👋"))
    );
    assert_eq!(profile.command("/x", false), Some(Command::Template("a=b")));
    for literal in ["/", "/hit", "hi", "x /hi", "/hi nguyên văn"] {
        assert_eq!(profile.command(literal, false), None);
    }
}

#[test]
fn keywords_are_unicode_aware_and_ignoring_duplicates_is_stable() {
    let mut profile = Profile::default();
    profile.enabled.insert(Builtin::KeywordAlert);
    profile.set_keywords("  KHẨN, \n Khẩn, Họp   nhóm").unwrap();
    assert_eq!(profile.keyword("Tin khẨn nè"), Some("khẩn"));
    assert_eq!(profile.keywords.len(), 2);
    assert!(profile.set_keywords(" ,\n").is_err());
    assert_eq!(profile.keyword("họp   NHÓM"), Some("họp   nhóm"));
    profile.enabled.clear();
    assert!(profile.keyword("khẩn").is_none());
}

#[test]
fn exported_code_has_no_grants_and_cannot_overwrite_files() {
    let dir = tempfile::tempdir().unwrap();
    let plugin = sample("viet-hoa");
    let path = plugin.export(dir.path()).unwrap();
    assert_eq!(Plugin::read_file(&path).unwrap(), plugin);
    assert!(plugin.export(dir.path()).is_err());
    let mut payload = serde_json::to_value(&plugin).unwrap();
    payload["enabled"] = true.into();
    std::fs::write(&path, payload.to_string()).unwrap();
    assert!(Plugin::read_file(&path).is_err());
    let mut payload = serde_json::to_value(&plugin).unwrap();
    payload["permissions"] = serde_json::json!(["network", "composer.write"]);
    std::fs::write(&path, payload.to_string()).unwrap();
    assert!(Plugin::read_file(&path).is_err());
    std::fs::write(&path, vec![b' '; 65_537]).unwrap();
    assert!(Plugin::read_file(&path).is_err());
    for id in ["../outside", ".", "Z", "a/b", "a:b", "quick-commands"] {
        let mut invalid = plugin.clone();
        invalid.id = id.into();
        assert!(invalid.export(dir.path()).is_err());
    }
}

#[test]
fn installing_is_opt_in_and_changing_permissions_revokes_activation() {
    let mut profile = Profile::default();
    let mut plugin = sample("viet-hoa");
    profile.install(plugin.clone(), None).unwrap();
    assert_eq!(profile.command("/hoa Việt Nam", false), None);
    profile.plugins[0].enabled = true;
    assert_eq!(
        profile.command("/hoa Việt Nam", false),
        Some(Command::Script {
            id: "viet-hoa",
            args: "Việt Nam"
        })
    );
    assert_eq!(profile.command("/hoa Việt Nam", true), None);
    assert!(profile.enabled_scripts(true).next().is_none());
    assert!(profile.set_commands("/hoa = Xin chào").is_err());
    assert!(profile.install(plugin.clone(), None).is_err());
    plugin.code = "fn on_command(args) { args.trim() }".into();
    profile.install(plugin.clone(), Some("viet-hoa")).unwrap();
    assert!(profile.plugins[0].enabled);
    let mut other = sample("nhac-hop");
    other.id = plugin.id;
    profile.install(other, Some("viet-hoa")).unwrap();
    assert!(!profile.plugins[0].enabled);
}

#[test]
fn templates_run_with_only_the_supplied_input() {
    assert_eq!(
        preview(&sample("viet-hoa"), "đã nhận").unwrap(),
        "Bản nháp: ĐÃ NHẬN"
    );
    assert!(preview(&sample("nhac-hop"), "LỊCH HỌP lúc 10 giờ")
        .unwrap()
        .contains("Lịch họp: LỊCH HỌP lúc 10 giờ"));
    assert!(!preview(&sample("nhac-hop"), "không khớp")
        .unwrap()
        .contains("Lịch họp:"));
    let mut plugin = sample("nhac-hop");
    plugin.permissions.remove(&Permission::Messages);
    assert!(preview(&plugin, "abc").is_err());
}

#[test]
fn sandbox_rejects_ambient_authority_and_limits_resources() {
    let mut plugin = sample("viet-hoa");
    for body in [
        "import \"anything\" as module; args",
        "eval(args)",
        "print(args); args",
        "debug(args); args",
        "get_messages(\"t\", 10); args",
        "send_queued(\"t\", args); args",
        "notify(\"test\", args); args",
        "sleep(0); args",
        "while true {} args",
        "on_command(args)",
        "let s = args; loop { s += s; } s",
        "\"/hoa more\"",
    ] {
        plugin.code = format!("fn on_command(args) {{ {body} }}");
        assert!(preview(&plugin, "sample").is_err(), "{body}");
    }
    plugin.code = "fn on_command(s) { s } fn on_message(m) {}".into();
    assert!(plugin.validate().is_err());
    plugin.code = "fn on_command(s) { s } fn on_command() { \"other\" }".into();
    assert!(plugin.validate().is_err());
}

#[test]
fn callback_inputs_and_outputs_stay_separate_even_with_both_grants() {
    let mut plugin = sample("nhac-hop");
    plugin.permissions.insert(Permission::Composer);
    plugin.command = "chuyen".into();
    plugin.code = r#"
        while true {}
        fn on_command(args) {
            notify("Lệnh", args);
            args.trim().to_upper()
        }
        fn on_message(message) {
            if message.text.starts_with("họp") {
                notify("A", "cũ");
                notify("B", message.text);
            }
        }
    "#
    .into();
    assert_eq!(
        preview(&plugin, "họp\nmai").unwrap(),
        "Bản nháp: HỌP\nMAI\nThông báo: B: họpmai"
    );
    let result = preview(&plugin, "chào").unwrap();
    assert!(result.starts_with("Bản nháp: CHÀO\n"));
    assert!(!result.contains("Lệnh:"));
    assert!(preview(&plugin, &"đ".repeat(2049)).is_err());
    assert!(preview(&plugin, &"a".repeat(4096)).is_ok());
}

#[test]
fn failed_or_conflicting_updates_do_not_replace_an_active_plugin() {
    let mut profile = Profile::default();
    let original = sample("viet-hoa");
    profile.install(original.clone(), None).unwrap();
    profile.plugins[0].enabled = true;
    let mut bad = original.clone();
    bad.command = "chao".into();
    assert!(profile.install(bad, Some(&original.id)).is_err());
    let mut bad = original.clone();
    bad.code = "fn on_command(args) {".into();
    assert!(profile.install(bad, Some(&original.id)).is_err());
    let mut other = original.clone();
    other.id = "khac".into();
    assert!(profile.install(other, None).is_err());
    assert_eq!(
        profile.enabled_scripts(false).collect::<Vec<_>>(),
        vec![&original]
    );
}

#[test]
fn success_resets_the_consecutive_error_counter() {
    let mut plugin = sample("viet-hoa");
    plugin.code = "fn on_command(s) { s }".into();
    let (tx, rx) = channel();
    let worker = Runtime::start(vec![plugin], move || {
        let _ = tx.send(());
    })
    .unwrap();
    for input in ["", "", "ok", "", "", "ok"] {
        assert!(worker.submit(Event::Command {
            id: "viet-hoa".into(),
            args: input.into()
        }));
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let result = worker.try_next().unwrap();
        if input.is_empty() {
            assert!(matches!(
                result,
                Output::Error {
                    disabled: false,
                    command: true,
                    ..
                }
            ));
        } else {
            assert!(matches!(result, Output::Draft { text, .. } if text == input));
        }
    }
}

#[test]
fn background_runtime_quarantines_failing_plugin_without_blocking_others() {
    let mut bad = sample("nhac-hop");
    bad.code = "fn on_message(message) { while true {} }".into();
    let ok = sample("viet-hoa");
    let (tx, rx) = channel();
    let worker = Runtime::start(vec![bad, ok], move || {
        let _ = tx.send(());
    })
    .unwrap();
    for _ in 0..4 {
        assert!(worker.submit(Event::Message {
            chat: "u:2".into(),
            text: "sample".into()
        }));
    }
    assert!(worker.submit(Event::Command {
        id: "viet-hoa".into(),
        args: "chào".into()
    }));
    for n in 1..=3 {
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert!(
            matches!(worker.try_next().unwrap(), Output::Error { disabled, command: false, .. } if disabled == (n==3))
        );
    }
    rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(
        worker.try_next().unwrap(),
        Output::Draft {
            id: "viet-hoa".into(),
            text: "CHÀO".into()
        }
    );
}
