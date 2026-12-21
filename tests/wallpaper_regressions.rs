use serde_json::json;
use std::fs;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;
use zalo_rust::mods::wallpaper_engine::{configured_source, resolve};
use zalo_rust::mods::{images, video, Background, Profile};

#[test]
fn old_wallpapers_keep_their_settings_and_video_options_are_account_local() {
    let old = json!({
        "enabled": ["theme-engine"],
        "background": { "file": "clouds.webp", "opacity": 54, "blur": 3, "fit": true, "workspace": false }
    });
    let mut profile: Profile = serde_json::from_value(old.clone()).unwrap();
    let background = &mut profile.background;
    assert_eq!(background.opacity, 54);
    assert!(background.fit && !background.workspace && !background.follow_engine);
    assert!(!background.is_video());
    assert_eq!(background.fps(), 24);
    background.file = Some("biển riêng.MP4".into());
    background.follow_engine = true;
    background.video_fps = 30;
    let settings = json!({ "mods_by_uin": { "11": profile, "22": old } });
    let switched =
        zalo_rust::gui::switch_account_settings_json(&settings.to_string(), Some("11"), "22", 1000)
            .unwrap();
    let saved: serde_json::Value = serde_json::from_str(&switched).unwrap();
    let account =
        |id: &str| serde_json::from_value::<Profile>(saved["mods_by_uin"][id].clone()).unwrap();
    assert_eq!(account("11").background, profile.background);
    assert!(account("11").background.is_video());
    assert!(!account("22").background.follow_engine);
    assert_eq!(account("22").background.fps(), 24);
    let dir = tempfile::tempdir().unwrap();
    let export = fs::read_to_string(profile.tools.theme.export(dir.path()).unwrap()).unwrap();
    for private in ["biển riêng", "follow_engine", "video_fps"] {
        assert!(!export.contains(private));
    }
    let invalid: Background = serde_json::from_value(json!({"video_fps": 240})).unwrap();
    assert_eq!(invalid.fps(), 24);
}

#[test]
fn engine_project_prefers_video_and_resolves_unicode_subdirectories() {
    let dir = tempfile::tempdir().unwrap();
    let assets = dir.path().join("bầu trời");
    fs::create_dir(&assets).unwrap();
    let video = assets.join("ban đêm.MP4");
    fs::write(&video, []).unwrap();
    let project = dir.path().join("project.json");
    let data = json!({"type":"Video", "file":r"bầu trời\ban đêm.MP4", "preview":"preview.gif"});
    fs::write(&project, format!("\u{feff}{data}")).unwrap();
    assert_eq!(resolve(&project).unwrap(), resolve(&video).unwrap());
    assert_eq!(resolve(dir.path()).unwrap().file, video);
}

#[test]
fn interactive_wallpapers_only_use_local_still_previews() {
    let dir = tempfile::tempdir().unwrap();
    let preview = dir.path().join("preview.gif");
    let gif = image::RgbaImage::from_pixel(16, 9, image::Rgba([120, 40, 50, 255]));
    gif.save(&preview).unwrap();
    let project = dir.path().join("project.json");
    for (kind, asset) in [
        ("Scene", "scene.pkg"),
        ("Scene", "scene.json"),
        ("Web", "index.html"),
        ("application", "run.exe"),
    ] {
        fs::write(
            &project,
            json!({"type":kind, "file":asset, "preview":"preview.gif"}).to_string(),
        )
        .unwrap();
        let source = resolve(&dir.path().join(asset)).unwrap();
        assert!(source.preview_only);
        assert_eq!(source.file, preview);
        assert_eq!(images::load_background(&source.file, 0).unwrap(), gif);
    }
    fs::write(&project, r#"{"type":"web","file":"index.html"}"#).unwrap();
    assert!(resolve(&project).is_err());
    assert!(images::prepare_avatar(&fs::read(&preview).unwrap(), dir.path()).is_err());
}

#[test]
fn project_paths_cannot_escape_the_folder_or_open_remote_content() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("scene");
    fs::create_dir(&root).unwrap();
    let outside = dir.path().join("private.jpg");
    fs::write(&outside, []).unwrap();
    let project = root.join("project.json");
    for name in [
        "../private.jpg",
        r"..\private.jpg",
        "https://example.invalid/a.jpg",
        r"\\host\share\a.jpg",
        outside.to_str().unwrap(),
    ] {
        fs::write(&project, json!({"type":"Scene","preview":name}).to_string()).unwrap();
        assert!(resolve(&project).is_err());
    }
    fs::write(&project, vec![b' '; 256 * 1024 + 1]).unwrap();
    assert!(resolve(&project).is_err());
    assert!(resolve(Path::new("relative.mp4")).is_err());
}

#[test]
fn engine_fallback_follows_monitor_zero_and_rejects_conflicting_profiles() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.json");
    let first = dir.path().join("one.jpg");
    let second = dir.path().join("two.mp4");
    fs::write(&first, []).unwrap();
    fs::write(&second, []).unwrap();
    let monitor = |file: &Path| {
        json!({"general":{"wallpaperconfig":{"selectedwallpapers":{
            "Monitor1":{"file":second}, "Monitor0":{"file":file}
        }}}})
    };
    for file in [&first, &second] {
        fs::write(
            &config,
            json!({"user":monitor(file), "other":{"general":{}}}).to_string(),
        )
        .unwrap();
        assert_eq!(configured_source(&config).unwrap().file, *file);
    }
    fs::write(
        &config,
        json!({"user":monitor(&first), "other":monitor(&second)}).to_string(),
    )
    .unwrap();
    assert!(configured_source(&config).is_err());
}

#[test]
fn invalid_mp4_is_rejected_before_launching_a_decoder() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("fake.mp4");
    fs::write(&file, b"this is not a movie").unwrap();
    let mut frames = video::start(file, 24, 0, |frame| frame, || {}).unwrap();
    assert!(frames.blocking_recv().unwrap().is_err());
}

#[test]
fn local_mp4_loops_with_bounded_frames_and_stops_when_dropped() {
    let Some(exe) = zalo_rust::media::resolve_ffmpeg_exe() else {
        eprintln!("No local FFmpeg; skipping the decoder integration check");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("phim thử.mp4");
    let status = std::process::Command::new(exe)
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=1920x1080:rate=24",
        ])
        .args([
            "-frames:v",
            "12",
            "-c:v",
            "mpeg4",
            "-g",
            "1",
            "-threads",
            "1",
        ])
        .arg(&file)
        .status()
        .unwrap();
    assert!(status.success());
    let (tx, rx) = mpsc::channel();
    let mut frames = video::start(
        file.clone(),
        24,
        2,
        |frame| frame,
        move || {
            let _ = tx.send(());
        },
    )
    .unwrap();
    let timeout = Duration::from_secs(15);
    rx.recv_timeout(timeout).unwrap();
    assert_eq!(
        rx.recv_timeout(Duration::from_millis(200)),
        Err(mpsc::RecvTimeoutError::Timeout)
    );
    let first = frames.try_recv().unwrap().unwrap();
    assert_eq!(first.dimensions(), (1280, 720));
    let mut changed = false;
    let mut repeated = false;
    for _ in 0..15 {
        rx.recv_timeout(timeout).unwrap();
        let frame = frames.try_recv().unwrap().unwrap();
        if first != frame {
            changed = true;
        } else if changed {
            repeated = true;
        }
    }
    assert!(changed && repeated);
    let (next_tx, next_rx) = mpsc::channel();
    let mut replacement = video::start_with_decoder(
        file,
        30,
        0,
        video::Decoder::LowMemory,
        |frame| frame.dimensions(),
        move || {
            let _ = next_tx.send(());
        },
    )
    .unwrap();
    assert_eq!(
        next_rx.recv_timeout(Duration::from_millis(200)),
        Err(mpsc::RecvTimeoutError::Timeout)
    );
    let stopped = |events: mpsc::Receiver<()>| {
        let mut closed = events.recv_timeout(timeout);
        if closed.is_ok() {
            closed = events.recv_timeout(timeout);
        }
        assert_eq!(closed, Err(mpsc::RecvTimeoutError::Disconnected));
    };
    drop(frames);
    stopped(rx);
    next_rx.recv_timeout(timeout).unwrap();
    assert_eq!(replacement.try_recv().unwrap().unwrap(), (1280, 720));
    drop(replacement);
    stopped(next_rx);
}
