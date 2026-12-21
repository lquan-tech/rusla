use std::path::Path;
use std::sync::mpsc::channel;
use std::time::Duration;
use zalo_rust::chat::ChatMessage;
use zalo_rust::mods::{
    calculate, chat_key, preview, split_bill, Builtin, Command, CounterUnit, Event, Output,
    Permission, Plugin, Profile, Runtime, TextCount, Theme,
};

fn sample(id: &str) -> Plugin {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/plugins");
    Plugin::read_file(&dir.join(format!("{id}.ruslaplugin"))).unwrap()
}

#[test]
fn old_settings_and_new_accounts_do_not_activate_plugins_or_share_notes() {
    let mut profile = Profile::default();
    assert!(profile.command("/chao", false).is_none());
    assert!(profile.command("/avatar", false).is_none());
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
fn upgrading_a_030_profile_preserves_prior_choices_and_isolates_theme_and_tools() {
    let old = serde_json::json!({
        "enabled": ["personal-notes", "quick-commands"],
        "notes": {"u:17": "riêng"},
        "commands": {"ok": "Đã nhận!"}
    });
    let mut a: Profile = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(a.enabled.len(), 2);
    assert_eq!(a.command("/ok", true), Some(Command::Template("Đã nhận!")));
    assert_eq!(a.notes["u:17"], "riêng");
    assert_eq!(a.tools, Profile::default().tools);
    a.enabled.extend([
        Builtin::ThemeEngine,
        Builtin::CharacterCounter,
        Builtin::MemorySaver,
    ]);
    a.tools.theme = Theme::PRESETS[1].1;
    a.tools.counter = CounterUnit::Words;
    a.tools.warn_at = 150;
    a.background.file = Some("anh-rieng.png".into());
    a.background.blur = 7;
    let settings = serde_json::json!({"mods_by_uin": {"111": a, "222": old}});
    let switched = zalo_rust::gui::switch_account_settings_json(
        &settings.to_string(),
        Some("111"),
        "222",
        1000,
    )
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&switched).unwrap();
    let account =
        |id: &str| serde_json::from_value::<Profile>(value["mods_by_uin"][id].clone()).unwrap();
    assert_eq!(account("111").tools, a.tools);
    assert_eq!(account("111").background, a.background);
    assert!(account("222").background.file.is_none());
    assert!(account("111").on(Builtin::ThemeEngine));
    assert!(!account("222").on(Builtin::ThemeEngine));
    assert!(account("111").on(Builtin::MemorySaver));
    assert!(!account("222").on(Builtin::MemorySaver));
    assert_eq!(account("222").tools, Profile::default().tools);
}

#[test]
fn a_preexisting_command_named_like_a_new_native_tool_still_works() {
    let mut plugin = sample("viet-hoa");
    plugin.id = "clean-links".into();
    let mut profile = Profile::default();
    profile.install(plugin, None).unwrap();
    profile.plugins[0].enabled = true;
    profile.enabled.insert(Builtin::CleanLinks);
    assert!(matches!(
        profile.command("/hoa giữ lại", false),
        Some(Command::Script {
            id: "clean-links",
            ..
        })
    ));
    assert_eq!(
        preview(&profile.plugins[0].plugin, "giữ lại").unwrap(),
        "Bản nháp: GIỮ LẠI"
    );
}

#[test]
fn portable_themes_round_trip_and_reject_scripts_invalid_colors_and_large_files() {
    let dir = tempfile::tempdir().unwrap();
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/themes/bien-dem.ruslatheme");
    let imported = Theme::read_file(&example).unwrap();
    assert_eq!(imported.accent, [21, 164, 190]);
    for (_, theme) in Theme::PRESETS {
        let path = theme.export(dir.path()).unwrap();
        assert_eq!(Theme::read_file(&path).unwrap(), theme);
        assert!(theme.export(dir.path()).is_err());
        assert!(Plugin::read_file(&path).is_err());
    }
    let path = dir.path().join("invalid.ruslatheme");
    for (key, bad) in [
        ("strength", serde_json::json!(101)),
        ("accent", serde_json::json!([10, -1, 999])),
        ("surface", serde_json::json!([242, 10])),
        ("background", serde_json::json!({"file": "private.png"})),
        ("code", serde_json::json!("fn on_command(args) {args}")),
    ] {
        let mut theme = serde_json::to_value(Theme::default()).unwrap();
        theme[key] = bad;
        std::fs::write(&path, theme.to_string()).unwrap();
        assert!(Theme::read_file(&path).is_err());
    }
    let mut padded = serde_json::to_string(&Theme::default()).unwrap();
    padded.push_str(&" ".repeat(4096));
    std::fs::write(&path, padded).unwrap();
    assert!(Theme::read_file(&path).is_err());
}

#[test]
fn counter_handles_combining_vietnamese_flags_and_joined_emoji_as_seen_on_screen() {
    let text = "Cha\u{300}o bạn 🇻🇳👩‍💻";
    let count = TextCount::measure(text);
    assert_eq!(count.value(CounterUnit::Characters), 11);
    assert_eq!(count.value(CounterUnit::Words), 2);
    assert_eq!(count.value(CounterUnit::Bytes), text.len());
    assert_eq!(TextCount::measure("").characters, 0);
    assert_eq!(TextCount::measure("a\r\nb").characters, 3);
}

#[test]
fn timestamps_use_local_time_accept_both_epoch_units_and_fall_back_to_the_message() {
    let mut profile = Profile::default();
    let ts = 1_690_000_007;
    assert_eq!(profile.message_time(ts, "12:36", false), "12:36");
    profile.enabled.insert(Builtin::BetterTimestamps);
    let local = zalo_rust::clock::local_datetime(ts).unwrap();
    let short = local.format("%H:%M:%S").to_string();
    assert_eq!(profile.message_time(ts, "", false), short);
    profile.tools.show_date = true;
    assert_eq!(profile.message_time(ts * 1000 + 999, "", true), short);
    assert_eq!(
        profile.message_time(ts, "", false),
        local.format("%d/%m/%Y · %H:%M:%S").to_string()
    );
    for invalid in [0, -1, i64::MAX] {
        assert_eq!(profile.message_time(invalid, "12:36", false), "12:36");
    }
}

#[test]
fn quoting_copies_only_visible_text_and_prefixes_every_markdown_line() {
    let mut profile = Profile::default();
    let mut msg = ChatMessage {
        sender: "123456".into(),
        text: "Xin chào\r\n\nHẹn gặp lại".into(),
        time: "09:01".into(),
        ..Default::default()
    };
    assert!(profile.copy_quote("Mai Chi", &msg).is_none());
    profile.enabled.insert(Builtin::CopyQuote);
    assert_eq!(
        profile.copy_quote("Mai\nChi", &msg).unwrap(),
        "Mai Chi · 09:01\nXin chào\n\nHẹn gặp lại"
    );
    profile.tools.markdown_quote = true;
    assert_eq!(
        profile.copy_quote("Mai Chi", &msg).unwrap(),
        "> Mai Chi · 09:01\n> Xin chào\n> \n> Hẹn gặp lại"
    );
    profile.enabled.insert(Builtin::BetterTimestamps);
    msg.ts = 1_690_000_007_123;
    let local = zalo_rust::clock::local_datetime(msg.ts).unwrap();
    assert!(profile
        .copy_quote("Mai Chi", &msg)
        .unwrap()
        .contains(&local.format("%d/%m/%Y %H:%M:%S").to_string()));
    for text in [
        " ",
        "[Tin nhắn đã thu hồi]",
        "[Đã thu hồi] văn bản",
        zalo_rust::chat::VANISH_EXPIRED_TEXT,
    ] {
        msg.text = text.into();
        assert!(profile.copy_quote("Mai Chi", &msg).is_none());
    }
}

#[test]
fn clean_links_keeps_surrounding_prose_fragments_and_query_bytes_exactly() {
    let mut profile = Profile::default();
    let raw = "Xem (https://example.org/p?%75tm_source=app&v=a%2fb+X&v=2&empty=&flag&FBCLID=3#đầu),\n  <http://test.invalid?utm_campaign=a>!";
    assert_eq!(profile.clean_links(raw), None);
    profile.enabled.insert(Builtin::CleanLinks);
    let result = profile.clean_links(raw).unwrap();
    assert_eq!(
        result,
        "Xem (https://example.org/p?v=a%2fb+X&v=2&empty=&flag#đầu),\n  <http://test.invalid>!"
    );
    assert_eq!(profile.clean_links(&result), None);
    assert_eq!(
        profile
            .clean_links("[Chi tiết](https://example.org/?utm_source=post&lang=vi).")
            .as_deref(),
        Some("[Chi tiết](https://example.org/?lang=vi).")
    );
    assert_eq!(
        profile
            .clean_links("https://youtu.be/abc?si=123&t=7s")
            .as_deref(),
        Some("https://youtu.be/abc?t=7s")
    );
    profile.tools.strip_click_ids = false;
    assert_eq!(
        profile
            .clean_links("https://youtu.be/abc?si=123&utm_term=x&gclid=1")
            .as_deref(),
        Some("https://youtu.be/abc?si=123&gclid=1")
    );
}

#[test]
fn clean_links_leaves_signed_downloads_and_unrelated_query_fields_alone() {
    let mut profile = Profile::default();
    profile.enabled.insert(Builtin::CleanLinks);
    for url in [
        "https://example.org/a?utm_source=x&X-Amz-Signature=sample",
        "https://example.org/a?%73ig=sample&utm_medium=x",
        "https://example.org/a?token=x&fbclid=1",
        "https://example.org/#q?utm_source=fragment",
        "https://example.org/?url=https%3A%2F%2Ft.invalid%3Futm_source%3D2",
        "https://example.org/?utm_source=a,https://example.org/other",
        "https://notyoutube.com/?si=a&igsh=b&ref=keep",
        "https://youtube.com.example.org/?si=keep",
        "ftp://example.org/?utm_campaign=not_http",
        "utm_campaign=a?fbclid=b",
    ] {
        assert_eq!(profile.clean_links(url), None, "{url}");
    }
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
fn removing_old_plugins_preserves_enabled_tools_scripts_and_templates() {
    let old = serde_json::json!({
        "enabled": ["custom-colors", "keyword-alert", "theme-engine", "quick-commands"],
        "keywords": ["khẩn"], "colors": {"u:17": [1, 20, 30]},
        "notes": {"g:1": "ghi chú"},
        "commands": {"avatar": "Mẫu cũ"},
        "plugins": [{"enabled": true, "plugin": sample("viet-hoa")}]
    });
    let mut profile: Profile = serde_json::from_value(old).unwrap();
    assert!(profile.on(Builtin::ThemeEngine));
    assert_eq!(profile.enabled.len(), 2);
    assert_eq!(profile.notes["g:1"], "ghi chú");
    assert_eq!(
        profile.command("/avatar", false),
        Some(Command::Template("Mẫu cũ"))
    );
    assert_eq!(
        profile.command("/avatar @An", false),
        Some(Command::Avatar("@An"))
    );
    assert!(matches!(
        profile.command("/hoa thử", false),
        Some(Command::Script { .. })
    ));
    let saved = serde_json::to_value(&profile).unwrap();
    assert!(saved.get("colors").is_none() && saved.get("keywords").is_none());
    profile.plugins[0].plugin.command = "math".into();
    assert!(matches!(
        profile.command("/math thử", false),
        Some(Command::Script { .. })
    ));
    assert_eq!(
        profile
            .command_names(false)
            .filter(|n| *n == "math")
            .count(),
        1
    );
    assert_eq!(
        profile.command("/math 2+3", true),
        Some(Command::Math("2+3"))
    );
}

#[test]
fn native_commands_coexist_with_templates_and_reserve_their_names() {
    let mut profile = Profile::default();
    assert_eq!(profile.command_names(false).count(), 0);
    profile.enabled.insert(Builtin::QuickCommands);
    assert_eq!(
        profile.command(" /avatar ", false),
        Some(Command::Avatar(""))
    );
    assert_eq!(
        profile.command("/avatar @Ngọc Anh", true),
        Some(Command::Avatar("@Ngọc Anh"))
    );
    assert_eq!(profile.command("/math", false), Some(Command::Math("")));
    assert_eq!(
        profile.command("/chia 30000 2", false),
        Some(Command::SplitBill("30000 2"))
    );
    assert_eq!(profile.command("/avatars @An", false), None);
    assert!(profile.set_commands("/math = Mẫu").is_err());
    let mut plugin = sample("viet-hoa");
    plugin.command = "avatar".into();
    assert!(profile.install(plugin, None).is_err());
    assert!(matches!(
        profile.command("/chao", false),
        Some(Command::Template(_))
    ));
    profile.set_commands("").unwrap();
    assert_eq!(profile.command_names(false).count(), 3);
    assert_eq!(profile.command("/chao", false), None);
}

#[test]
fn avatar_selection_requires_a_unique_full_name_or_explicit_choice() {
    use zalo_rust::gui::avatar_match;
    let names = ["Hà", "Hạ", "Đỗ Minh", "Nam", "NAM"];
    assert_eq!(avatar_match("Đỗ minh", names.into_iter()), Ok(2));
    assert_eq!(avatar_match("do minh", names.into_iter()), Ok(2));
    assert_eq!(avatar_match("HẠ", names.into_iter()), Ok(1));
    for ambiguous in ["ha", "Nam", "Minh", "", "all"] {
        assert!(avatar_match(ambiguous, names.into_iter()).is_err());
    }
}

#[test]
fn arithmetic_handles_decimal_commas_precedence_and_rejects_invalid_results() {
    for (input, expected) in [
        ("(120 + 30) × 15%", "22.5"),
        ("2^3^2", "512"),
        ("-2^2", "-4"),
        ("2^-2", "0.25"),
        ("0,1 + 0.2", "0.3"),
        ("−7 ÷ 2", "-3.5"),
        ("1 - (2 + 3) * 4", "-19"),
        ("-(5 - 5)", "0"),
    ] {
        assert_eq!(calculate(input), Ok(expected.to_string()), "{input}");
    }
    for bad in [
        "",
        "1/0",
        "2/(1-1)",
        "2 3",
        "1..0",
        "1+",
        "()",
        "((3)",
        "3)",
        "2^1024",
        "(-1)^0.5",
        "2%3",
        "NaN",
        "let a = 1;",
        "💬",
        &"-".repeat(40),
        &format!("1/{}", "9".repeat(320)),
        &"1".repeat(513),
    ] {
        assert!(calculate(bad).is_err(), "{bad}");
    }
}

#[test]
fn splitting_a_bill_accounts_for_every_dong() {
    assert_eq!(
        split_bill("120000 3").unwrap(),
        "120.000 đ chia 3 người: mỗi người 40.000 đ."
    );
    assert_eq!(
        split_bill("350000 3").unwrap(),
        "350.000 đ chia 3 người: 2 người 116.667 đ, 1 người 116.666 đ."
    );
    for bad in ["-1 2", "2 0", "0 1", "10", "200 2 3", "15.000 3"] {
        assert!(split_bill(bad).is_err());
    }
}

#[test]
fn local_wallpaper_and_avatar_use_bounded_real_pixels_not_the_file_extension() {
    use zalo_rust::mods::images::{load_background, prepare_avatar};
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("avt_example.png");
    let mut rgb = image::RgbImage::new(240, 120);
    for (x, _, pixel) in rgb.enumerate_pixels_mut() {
        *pixel = image::Rgb(if x < 120 { [255, 0, 0] } else { [0, 0, 255] });
    }
    rgb.save_with_format(&file, image::ImageFormat::Jpeg)
        .unwrap();
    let bytes = std::fs::read(&file).unwrap();
    let avatar = prepare_avatar(&bytes, dir.path()).unwrap();
    assert_eq!(avatar.dimensions, (240, 120));
    assert_eq!(avatar.thumbnail.dimensions(), (128, 64));
    assert_eq!(
        image::guess_format(&std::fs::read(&avatar.path).unwrap()).unwrap(),
        image::ImageFormat::Png
    );
    assert_eq!(
        prepare_avatar(&bytes, dir.path()).unwrap().path,
        avatar.path
    );
    let plain = load_background(&file, 0).unwrap();
    let blurred = load_background(&file, 8).unwrap();
    assert_eq!(plain.dimensions(), blurred.dimensions());
    assert_ne!(plain, blurred);
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    assert!(prepare_avatar(b"not an image", dir.path()).is_err());
    let mut over_width = std::io::Cursor::new(Vec::new());
    image::DynamicImage::new_rgb8(8193, 1)
        .write_to(&mut over_width, image::ImageFormat::Png)
        .unwrap();
    assert!(prepare_avatar(over_width.get_ref(), dir.path()).is_err());
    assert!(load_background(Path::new("relative.png"), 1).is_err());
    assert!(load_background(&dir.path().join("missing.jpg"), 1).is_err());
    std::fs::File::create(&file)
        .unwrap()
        .set_len(16 * 1024 * 1024 + 1)
        .unwrap();
    assert!(load_background(&file, 0).is_err());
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
