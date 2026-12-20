//! Read-only Wallpaper Engine integration. Only local media and project previews
//! are imported; executable paths never come from a wallpaper or its metadata.
use super::images::require_local;
use super::video::is_mp4;
use serde_json::Value;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

const INVALID: &str = "Không đọc được dự án Wallpaper Engine. Hãy chọn project.json hoặc tệp nền.";
const UNSUPPORTED: &str = "Nền này không có MP4 hoặc ảnh xem trước phù hợp. Hãy chọn nền khác.";
const NO_CURRENT: &str =
    "Không xác định được nền hiện tại. Hãy chọn project.json trong thư mục nền.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub file: PathBuf,
    pub preview_only: bool,
}

fn json(path: &Path, limit: u64) -> Result<Value, String> {
    require_local(path)?;
    let file = std::fs::File::open(path).map_err(|_| INVALID)?;
    if !file
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() <= limit)
    {
        return Err(INVALID.into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| INVALID)?;
    if bytes.len() as u64 > limit {
        return Err(INVALID.into());
    }
    serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))
        .map_err(|_| INVALID.into())
}

fn is_picture(path: &Path) -> bool {
    path.extension().is_some_and(|ext| {
        ["png", "jpg", "jpeg", "webp", "gif"]
            .iter()
            .any(|s| ext.eq_ignore_ascii_case(s))
    })
}

fn project_asset(root: &Path, name: &str) -> Result<PathBuf, String> {
    let normalized = name.replace('\\', "/");
    let child = Path::new(&normalized);
    if name.is_empty()
        || name.contains([':', '\0'])
        || child
            .components()
            .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
    {
        return Err(INVALID.into());
    }
    let path = root.join(child);
    let base = root.canonicalize().map_err(|_| INVALID)?;
    let target = path.canonicalize().map_err(|_| UNSUPPORTED)?;
    require_local(&target)?;
    if !target.starts_with(base) || !target.is_file() {
        return Err(INVALID.into());
    }
    Ok(path)
}

/// Resolve a direct local selection, project.json, or the current engine path.
pub fn resolve(path: &Path) -> Result<Source, String> {
    require_local(path)?;
    if is_mp4(path) || is_picture(path) {
        if !path.is_file() {
            return Err("Không tìm thấy tệp nền trên máy.".into());
        }
        return Ok(Source {
            file: path.to_owned(),
            preview_only: false,
        });
    }
    let filename = path.file_name().ok_or(INVALID)?;
    let project = if filename.eq_ignore_ascii_case("project.json") {
        path.to_owned()
    } else if path.is_dir() {
        path.join("project.json")
    } else if filename.eq_ignore_ascii_case("scene.json")
        || path.extension().is_some_and(|ext| {
            ["pkg", "html", "htm", "exe"]
                .iter()
                .any(|s| ext.eq_ignore_ascii_case(s))
        })
    {
        path.with_file_name("project.json")
    } else {
        return Err(UNSUPPORTED.into());
    };
    let root = project.parent().ok_or(INVALID)?;
    let data = json(&project, 256 * 1024)?;
    let kind = data["type"].as_str().unwrap_or_default();
    if kind.eq_ignore_ascii_case("video") || kind.eq_ignore_ascii_case("image") {
        let name = data["file"].as_str().ok_or(INVALID)?;
        if is_mp4(Path::new(name)) || is_picture(Path::new(name)) {
            return Ok(Source {
                file: project_asset(root, name)?,
                preview_only: false,
            });
        }
    }
    let name = data["preview"].as_str().ok_or(UNSUPPORTED)?;
    if !is_picture(Path::new(name)) {
        return Err(UNSUPPORTED.into());
    }
    Ok(Source {
        file: project_asset(root, name)?,
        preview_only: true,
    })
}

/// Some releases return empty stdout for getWallpaper when the caller has no console.
pub fn configured_source(config: &Path) -> Result<Source, String> {
    let data = json(config, 4 * 1024 * 1024).map_err(|_| NO_CURRENT)?;
    let mut paths = data
        .as_object()
        .ok_or(NO_CURRENT)?
        .values()
        .filter_map(|profile| {
            let selected = profile
                .pointer("/general/wallpaperconfig/selectedwallpapers")?
                .as_object()?;
            let main = selected.get("Monitor0").or_else(|| {
                if selected.len() == 1 {
                    selected.values().next()
                } else {
                    None
                }
            })?;
            main.get("file")?.as_str().filter(|name| !name.is_empty())
        });
    let file = paths.next().ok_or(NO_CURRENT)?;
    if paths.any(|other| other != file) {
        return Err(NO_CURRENT.into());
    }
    resolve(Path::new(file))
}

#[cfg(windows)]
fn running_engine() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
                TH32CS_SNAPPROCESS,
            },
            Threading::{
                OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
            },
        },
    };

    // Query only the two engine processes so custom Steam libraries also work.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = None;
        let mut ok = Process32FirstW(snapshot, &mut entry);
        while ok != 0 {
            let name = entry
                .szExeFile
                .split(|c| *c == 0)
                .next()
                .unwrap_or_default();
            if ["wallpaper32.exe", "wallpaper64.exe"]
                .iter()
                .any(|n| name.iter().copied().eq(n.encode_utf16()))
            {
                let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
                if !handle.is_null() {
                    let mut buf = vec![0; 32768];
                    let mut len = buf.len() as u32;
                    let read = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
                    CloseHandle(handle);
                    if read != 0 {
                        let path =
                            PathBuf::from(std::ffi::OsString::from_wide(&buf[..len as usize]));
                        if path
                            .file_name()
                            .is_some_and(|n| n == std::ffi::OsString::from_wide(name))
                            && path
                                .parent()
                                .and_then(Path::file_name)
                                .is_some_and(|n| n.eq_ignore_ascii_case("wallpaper_engine"))
                            && require_local(&path).is_ok()
                        {
                            found = Some(path);
                            break;
                        }
                    }
                }
            }
            ok = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
        found
    }
}

#[cfg(windows)]
fn query(no_stdout: &mut Option<PathBuf>) -> Result<Source, String> {
    use std::os::windows::process::CommandExt;
    let exe =
        running_engine().ok_or("Hãy mở Wallpaper Engine rồi thử lại hoặc chọn project.json.")?;
    let root = exe.parent().ok_or(NO_CURRENT)?;
    if no_stdout.as_ref() != Some(&exe) {
        let mut cmd = std::process::Command::new(&exe);
        cmd.current_dir(root)
            .creation_flags(0x0800_0000)
            .args(["-control", "getWallpaper"]);
        if let Some(bytes) =
            crate::media::run_bounded_pipe_command(&mut cmd, None, Duration::from_secs(3), 32768)
        {
            if let Ok(text) = std::str::from_utf8(&bytes) {
                let path = Path::new(text.trim_start_matches('\u{feff}').trim().trim_matches('"'));
                if !text.trim().contains(['\r', '\n', '\0']) && require_local(path).is_ok() {
                    return resolve(path);
                }
            }
        }
        *no_stdout = Some(exe.clone());
    }
    configured_source(&root.join("config.json"))
}

#[cfg(not(windows))]
fn query(_: &mut Option<PathBuf>) -> Result<Source, String> {
    Err("Đồng bộ Wallpaper Engine chỉ dùng được trên Windows. Hãy chọn tệp nền.".into())
}

pub fn current() -> Result<Source, String> {
    query(&mut None)
}

pub struct Watcher {
    _stop: mpsc::Sender<()>,
    updates: mpsc::Receiver<Result<Source, String>>,
}

impl Watcher {
    pub fn start(wake: impl Fn() + Send + 'static) -> Result<Self, String> {
        let (stop, quit) = mpsc::channel();
        let (tx, updates) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("rusla-wallpaper-engine".into())
            .spawn(move || {
                let mut previous = None;
                let mut no_stdout = None;
                loop {
                    let result = query(&mut no_stdout);
                    if previous.as_ref() != Some(&result) && tx.try_send(result.clone()).is_ok() {
                        previous = Some(result);
                        wake();
                    }
                    if !matches!(
                        quit.recv_timeout(Duration::from_secs(10)),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    ) {
                        break;
                    }
                }
            })
            .map_err(|_| "Không thể mở tác vụ đồng bộ hình nền.")?;
        Ok(Self {
            _stop: stop,
            updates,
        })
    }

    pub fn try_next(&self) -> Option<Result<Source, String>> {
        self.updates.try_recv().ok()
    }
}
