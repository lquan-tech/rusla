//! Bounded local images for QuickCommands and ThemeEngine. Decode off the UI thread.
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

const LIMIT: usize = crate::media_resources::PREVIEW_LIMIT;
const INVALID: &str = "Không đọc được ảnh. Hãy chọn ảnh PNG, JPEG hoặc WebP hợp lệ.";

// A wallpaper belongs to one account on this machine, never to a portable theme.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Background {
    pub file: Option<PathBuf>,
    pub opacity: u8,
    pub blur: u8,
    pub fit: bool,
    pub workspace: bool,
    pub video_fps: u8,
    pub follow_engine: bool,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            file: None,
            opacity: 32,
            blur: 0,
            fit: false,
            workspace: true,
            video_fps: 24,
            follow_engine: false,
        }
    }
}

impl Background {
    pub fn fps(&self) -> u8 {
        if self.video_fps == 30 {
            30
        } else {
            24
        }
    }

    pub fn is_video(&self) -> bool {
        self.file.as_deref().is_some_and(super::video::is_mp4)
    }
}

fn read_image(path: &Path) -> Result<Vec<u8>, String> {
    let file = std::fs::File::open(path).map_err(|_| "Không mở được ảnh. Hãy chọn lại tệp.")?;
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err(INVALID.into());
    }
    let mut bytes = Vec::new();
    file.take((LIMIT + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| INVALID)?;
    if bytes.len() > LIMIT {
        return Err("Ảnh không được vượt quá 16 MiB.".into());
    }
    Ok(bytes)
}

fn decode(bytes: &[u8], max_edge: u32, allow_gif_preview: bool) -> Result<DynamicImage, String> {
    if bytes.len() > LIMIT {
        return Err(INVALID.into());
    }
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| INVALID)?;
    if !matches!(
        reader.format(),
        Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)
    ) && !(allow_gif_preview && reader.format() == Some(ImageFormat::Gif))
    {
        return Err(INVALID.into());
    }
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|_| INVALID)?;
    let (w, h) = decoder.dimensions();
    if w == 0
        || h == 0
        || u64::from(w) * u64::from(h) > 25_000_000
        || decoder.total_bytes() > 100_000_000
    {
        return Err("Ảnh quá lớn. Hãy dùng ảnh tối đa 25 megapixel.".into());
    }
    let orientation = decoder.orientation().ok();
    let mut image = DynamicImage::from_decoder(decoder).map_err(|_| INVALID)?;
    if w.max(h) > max_edge {
        image = image.thumbnail(max_edge, max_edge);
    }
    if let Some(orientation) = orientation {
        image.apply_orientation(orientation);
    }
    Ok(image)
}

pub(super) fn require_local(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let local = matches!(path.components().next(), Some(std::path::Component::Prefix(p))
        if matches!(p.kind(), std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)));
    #[cfg(not(windows))]
    let local = !path.as_os_str().as_encoded_bytes().starts_with(b"//");
    if !local || !path.is_absolute() {
        return Err("Hãy chọn tệp nền từ ổ đĩa trên máy.".into());
    }
    Ok(())
}

pub fn load_background(path: &Path, blur: u8) -> Result<image::RgbaImage, String> {
    require_local(path)?;
    let mut image = decode(&read_image(path)?, 2048, true)?;
    if blur > 0 {
        image = image.fast_blur(f32::from(blur.min(24)));
    }
    Ok(image.into_rgba8())
}

pub struct AvatarImage {
    pub path: PathBuf,
    pub dimensions: (u32, u32),
    pub thumbnail: image::RgbaImage,
}

/// Cache entries may be JPEG/WebP despite a .png extension. Re-encode only the
/// visible pixels to a real PNG, dropping metadata before offering it for upload.
pub fn prepare_avatar(bytes: &[u8], dir: &Path) -> Result<AvatarImage, String> {
    let image = decode(bytes, 2048, false)?;
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|_| INVALID)?;
    let bytes = png.into_inner();
    let hash = Sha256::digest(&bytes);
    let path = dir.join(format!("avatar-{hash:x}.png"));
    std::fs::create_dir_all(dir).map_err(|_| "Không thể tạo thư mục ảnh.")?;
    crate::data_dir::write_private_atomic(&path, &bytes)
        .map_err(|_| "Không thể lưu ảnh đại diện để đính kèm.")?;
    Ok(AvatarImage {
        path,
        dimensions: (image.width(), image.height()),
        thumbnail: image.thumbnail(128, 128).into_rgba8(),
    })
}

pub(crate) fn cached_avatar(path: &Path, dir: &Path) -> Option<AvatarImage> {
    prepare_avatar(&read_image(path).ok()?, dir).ok()
}
