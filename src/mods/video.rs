//! Silent local MP4 playback. A full one-frame mailbox backpressures FFmpeg
//! when the window is hidden; dropping the receiver cancels even a blocked read.
use super::images::require_local;
use image::RgbImage;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, BufReader};
use tokio::sync::mpsc;
use tokio::time::timeout;

const INVALID: &str = "Không đọc được video. Hãy chọn tệp MP4 có hình ảnh hợp lệ.";
const MISSING: &str = "Cần FFmpeg để phát MP4. Cài bằng «winget install Gyan.FFmpeg» hoặc đặt ffmpeg.exe cạnh Rusla.exe.";
const MAX_SIZE: u64 = 1024 * 1024 * 1024;
/// A replacement waits on its worker until the previous decoder frees its GPU surfaces.
static DECODER: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);

pub fn is_mp4(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mp4"))
}

fn validate(path: &Path) -> Result<(), String> {
    require_local(path)?;
    if !is_mp4(path) {
        return Err(INVALID.into());
    }
    let mut file =
        std::fs::File::open(path).map_err(|_| "Không mở được video. Hãy chọn lại tệp.")?;
    let info = file.metadata().map_err(|_| INVALID)?;
    if info.len() > MAX_SIZE {
        return Err("Video nền không được vượt quá 1 GiB.".into());
    }
    let mut header = [0; 12];
    if !info.is_file() || file.read_exact(&mut header).is_err() || &header[4..8] != b"ftyp" {
        return Err(INVALID.into());
    }
    Ok(())
}

fn command(exe: &Path, path: &Path, fps: u8, blur: u8, hardware: bool) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(exe);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    if hardware {
        cmd.args(["-hwaccel", "d3d11va"]);
    }
    let mut filter = format!(
        "fps={fps},scale=w='min(iw,1280)':h='min(ih,720)':force_original_aspect_ratio=decrease:force_divisible_by=2:flags=fast_bilinear"
    );
    if blur > 0 {
        filter.push_str(&format!(",gblur=sigma={}", blur.min(24)));
    }
    cmd.args([
        "-nostdin",
        "-hide_banner",
        "-loglevel",
        "error",
        "-max_alloc",
        "134217728",
    ])
    .args([
        "-protocol_whitelist",
        "file",
        "-f",
        "mov",
        "-enable_drefs",
        "0",
        "-use_absolute_path",
        "0",
    ])
    .args([
        "-max_pixels",
        "16777216",
        "-threads",
        if hardware { "1" } else { "2" },
        "-stream_loop",
        "-1",
        "-i",
    ])
    .arg(path)
    .args([
        "-map",
        "0:V:0",
        "-an",
        "-sn",
        "-dn",
        "-filter_threads",
        "1",
        "-vf",
        &filter,
    ])
    .args([
        "-threads",
        "1",
        "-c:v",
        "ppm",
        "-pix_fmt",
        "rgb24",
        "-f",
        "image2pipe",
        "pipe:1",
    ])
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null())
    .kill_on_drop(true);
    cmd
}

/// Ensure the decoder also exits if Windows terminates the app before async cleanup.
#[cfg(windows)]
fn decoder_job(child: &tokio::process::Child) -> Option<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
        SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    let process = child.raw_handle()?;
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    // The new job handle is uniquely owned; the child and limits outlive both calls.
    unsafe {
        let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if raw.is_null() {
            return None;
        }
        let job = OwnedHandle::from_raw_handle(raw);
        if SetInformationJobObject(
            raw,
            JobObjectExtendedLimitInformation,
            std::ptr::from_ref(&limits).cast(),
            std::mem::size_of_val(&limits) as u32,
        ) == 0
            || AssignProcessToJobObject(raw, process) == 0
        {
            return None;
        }
        Some(job)
    }
}

/// FFmpeg emits a small P6 header on every frame. No second probe process
/// or assumption about orientation is needed.
async fn read_frame(input: &mut (impl AsyncRead + Unpin)) -> Option<RgbImage> {
    let mut header = [0; 64];
    let mut lines = 0;
    for i in 0..header.len() {
        header[i] = input.read_u8().await.ok()?;
        if header[i] != b'\n' {
            continue;
        }
        lines += 1;
        if lines != 3 {
            continue;
        }
        let mut tokens = std::str::from_utf8(&header[..i])
            .ok()?
            .split_ascii_whitespace();
        if tokens.next()? != "P6" {
            return None;
        }
        let w: u32 = tokens.next()?.parse().ok()?;
        let h: u32 = tokens.next()?.parse().ok()?;
        if !(1..=1280).contains(&w) || !(1..=720).contains(&h) || tokens.next()? != "255" {
            return None;
        }
        let mut image = RgbImage::new(w, h);
        input.read_exact(image.as_mut()).await.ok()?;
        return Some(image);
    }
    None
}

pub type Frames<T> = mpsc::Receiver<Result<T, String>>;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Decoder {
    #[default]
    Auto,
    /// Skip D3D11 device and surface allocations, using the bounded software decoder.
    LowMemory,
}

enum End {
    Closed,
    NoFrames,
}

async fn play<T>(
    mut input: BufReader<tokio::process::ChildStdout>,
    tx: &mpsc::Sender<Result<T, String>>,
    period: Duration,
    convert: &impl Fn(RgbImage) -> T,
    wake: &impl Fn(),
) -> Result<End, String> {
    let mut next = None;
    while let Ok(slot) = tx.reserve().await {
        let image = timeout(Duration::from_secs(12), read_frame(&mut input))
            .await
            .map_err(|_| "Video nền không phản hồi. Hãy chọn tệp khác.")?;
        let Some(image) = image else {
            return if next.is_none() {
                Ok(End::NoFrames)
            } else {
                Err(INVALID.into())
            };
        };
        let frame = convert(image);
        // Only this worker uses the runtime. A high-resolution sleep and absolute
        // deadlines avoid rounding every frame to three Windows timer ticks.
        let now = Instant::now();
        let deadline = next.unwrap_or(now);
        if now < deadline {
            std::thread::sleep(deadline - now);
        }
        next = Some(if now.saturating_duration_since(deadline) > period / 2 {
            now + period
        } else {
            deadline + period
        });
        if tx.is_closed() {
            break;
        }
        slot.send(Ok(frame));
        wake();
    }
    Ok(End::Closed)
}

fn run<T>(
    path: &Path,
    fps: u8,
    blur: u8,
    decoder: Decoder,
    tx: &mpsc::Sender<Result<T, String>>,
    convert: &impl Fn(RgbImage) -> T,
    wake: &impl Fn(),
) -> Result<(), String> {
    validate(path)?;
    let exe = crate::media::resolve_ffmpeg_exe().ok_or(MISSING)?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Không thể tạo tác vụ phát video.")?;
    runtime.block_on(async {
        let _decoder = tokio::select! {
            _ = tx.closed() => return Ok(()),
            acquired = DECODER.acquire() => acquired.map_err(|_| INVALID)?,
        };
        let period = Duration::from_secs_f64(1.0 / f64::from(fps));
        let mut hardware = cfg!(windows) && decoder == Decoder::Auto;
        while !tx.is_closed() {
            let mut child = command(&exe, path, fps, blur, hardware)
                .spawn()
                .map_err(|_| MISSING)?;
            #[cfg(windows)]
            let _job = decoder_job(&child);
            let input = BufReader::new(child.stdout.take().ok_or(INVALID)?);
            let result = tokio::select! {
                _ = tx.closed() => Ok(End::Closed),
                result = play(input, tx, period, convert, wake) => result,
            };
            let _ = child.kill().await;
            match result? {
                End::Closed => break,
                End::NoFrames if hardware => hardware = false,
                End::NoFrames => return Err(INVALID.into()),
            }
        }
        Ok(())
    })
}

/// Conversion runs off the UI thread. Drop the old receiver to release the
/// app's single wallpaper decoder before consuming a replacement.
pub fn start<T: Send + 'static>(
    path: PathBuf,
    fps: u8,
    blur: u8,
    convert: impl Fn(RgbImage) -> T + Send + 'static,
    wake: impl Fn() + Send + 'static,
) -> Result<Frames<T>, String> {
    start_with_decoder(path, fps, blur, Decoder::Auto, convert, wake)
}

pub fn start_with_decoder<T: Send + 'static>(
    path: PathBuf,
    fps: u8,
    blur: u8,
    decoder: Decoder,
    convert: impl Fn(RgbImage) -> T + Send + 'static,
    wake: impl Fn() + Send + 'static,
) -> Result<Frames<T>, String> {
    let (tx, rx) = mpsc::channel(1);
    let fps = if fps == 30 { 30 } else { 24 };
    std::thread::Builder::new()
        .name("rusla-video-wallpaper".into())
        .spawn(move || {
            if let Err(reason) = run(&path, fps, blur, decoder, &tx, &convert, &wake) {
                if tx.blocking_send(Err(reason)).is_ok() {
                    wake();
                }
            }
        })
        .map_err(|_| "Không thể mở tác vụ phát video.")?;
    Ok(rx)
}
