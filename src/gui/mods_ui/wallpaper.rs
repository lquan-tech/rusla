//! The active view and the editor share one decoder per account.
use super::*;
use crate::mods::{video, wallpaper_engine, Background};
use egui::emath::RectTransform;
use egui::epaint::RectShape;
use std::path::PathBuf;

const GLASS_OPACITY: f32 = 0.84;

#[derive(Clone)]
struct Source {
    path: PathBuf,
    blur: u8,
    fps: u8,
}

impl Source {
    fn matches(&self, settings: &Background) -> bool {
        Some(&self.path) == settings.file.as_ref()
            && self.blur == settings.blur
            && (self.fps == 0 || self.fps == settings.fps())
    }
}

struct Player {
    source: Source,
    frames: video::Frames<egui::ColorImage>,
}

#[derive(Default)]
pub(super) struct Playback {
    player: Option<Player>,
    decoder: video::Decoder,
    watcher: Option<wallpaper_engine::Watcher>,
    latest: Option<Result<wallpaper_engine::Source, String>>,
}

impl Playback {
    pub(super) fn stop_watching(&mut self) {
        self.watcher = None;
        self.latest = None;
    }

    fn follow(&mut self, ctx: &egui::Context, settings: &mut Background) {
        if !settings.follow_engine || !cfg!(windows) {
            self.stop_watching();
            return;
        }
        if self.watcher.is_none() && self.latest.is_none() {
            let wake = ctx.clone();
            match wallpaper_engine::Watcher::start(move || wake.request_repaint()) {
                Ok(watcher) => self.watcher = Some(watcher),
                Err(reason) => self.latest = Some(Err(reason)),
            }
        }
        if let Some(change) = self
            .watcher
            .as_ref()
            .and_then(wallpaper_engine::Watcher::try_next)
        {
            self.latest = Some(change);
        }
        if let Some(Ok(source)) = &self.latest {
            if settings.file.as_ref() != Some(&source.file) {
                settings.file = Some(source.file.clone());
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Wallpaper {
    source: Option<Source>,
    texture: Option<TextureHandle>,
    previous: Option<TextureHandle>,
    loading: Option<Receiver<Result<egui::ColorImage, String>>>,
    error: Option<String>,
}

impl Wallpaper {
    fn displayed(&self) -> Option<&TextureHandle> {
        self.texture.as_ref().or(self.previous.as_ref())
    }

    /// Keep the last frame visible across playlist changes, but only allow
    /// saving once the replacement has produced its own texture.
    fn begin(&mut self, path: PathBuf, settings: &Background) {
        *self = Self {
            source: Some(Source {
                path,
                blur: settings.blur,
                fps: if settings.is_video() {
                    settings.fps()
                } else {
                    0
                },
            }),
            previous: self.texture.take().or(self.previous.take()),
            ..Self::default()
        };
    }

    fn sync(&mut self, ctx: &egui::Context, settings: &Background, playback: &mut Playback) {
        if settings.is_video() {
            self.sync_video(ctx, settings, playback);
            return;
        }
        playback.player = None;
        let Some(path) = &settings.file else {
            if self.source.is_some() {
                *self = Self::default();
            }
            return;
        };
        let current = self
            .source
            .as_ref()
            .is_some_and(|source| source.matches(settings));
        if let Some(job) = &self.loading {
            let result = match job.try_recv() {
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Err("Tác vụ xử lý ảnh nền đã dừng.".into()),
                Ok(result) => result,
            };
            self.loading = None;
            if current {
                ctx.request_repaint();
                match result {
                    Ok(image) => {
                        self.previous = None;
                        self.texture = Some(ctx.load_texture(
                            "theme_background",
                            image,
                            TextureOptions::LINEAR,
                        ))
                    }
                    Err(reason) => self.error = Some(reason),
                }
            }
        }
        if current {
            return;
        }
        let (tx, rx) = channel();
        let (file, blur) = (path.clone(), settings.blur);
        let wake = ctx.clone();
        self.begin(file.clone(), settings);
        match std::thread::Builder::new()
            .name("rusla-wallpaper".into())
            .spawn(move || {
                let result = crate::mods::images::load_background(&file, blur).map(|rgba| {
                    egui::ColorImage::from_rgba_unmultiplied(
                        [rgba.width() as usize, rgba.height() as usize],
                        rgba.as_raw(),
                    )
                });
                let _ = tx.send(result);
                wake.request_repaint();
            }) {
            Ok(_) => self.loading = Some(rx),
            Err(_) => self.error = Some("Không thể mở tác vụ đọc ảnh nền.".into()),
        }
    }

    fn sync_video(&mut self, ctx: &egui::Context, settings: &Background, playback: &mut Playback) {
        let player = &mut playback.player;
        let Some(path) = &settings.file else { return };
        if !self.source.as_ref().is_some_and(|s| s.matches(settings)) {
            self.begin(path.clone(), settings);
        }
        if self.error.is_some() || (settings.opacity == 0 && self.texture.is_some()) {
            *player = None;
            return;
        }
        if !player.as_ref().is_some_and(|p| p.source.matches(settings)) {
            *player = None;
            let Some(source) = self.source.clone() else {
                return;
            };
            let wake = ctx.clone();
            match video::start_with_decoder(
                source.path.clone(),
                source.fps,
                source.blur,
                playback.decoder,
                |image| {
                    egui::ColorImage::from_rgb(
                        [image.width() as usize, image.height() as usize],
                        image.as_raw(),
                    )
                },
                // A nonzero delay requests one egui pass instead of two.
                move || wake.request_repaint_after(Duration::from_millis(1)),
            ) {
                Ok(frames) => *player = Some(Player { source, frames }),
                Err(reason) => self.error = Some(reason),
            }
        }
        let Some(active) = player else { return };
        match active.frames.try_recv() {
            Ok(Ok(frame)) => {
                self.previous = None;
                if let Some(texture) = self.texture.as_mut().filter(|t| t.size() == frame.size) {
                    texture.set_partial([0, 0], frame, TextureOptions::LINEAR);
                } else {
                    self.texture =
                        Some(ctx.load_texture("theme_video", frame, TextureOptions::LINEAR));
                }
            }
            Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {}
            other => {
                self.error = Some(match other {
                    Ok(Err(reason)) => reason,
                    _ => "Tác vụ phát video nền đã dừng.".into(),
                });
                *player = None;
            }
        }
    }

    pub(super) fn paint(
        &self,
        painter: &egui::Painter,
        bounds: Rect,
        settings: &Background,
    ) -> Option<WallpaperFrame> {
        let texture = self.displayed()?;
        if !bounds.is_positive() || settings.opacity == 0 {
            return None;
        }
        let size = texture.size_vec2();
        let (rect, uv) = if settings.fit {
            let scale = (bounds.width() / size.x).min(bounds.height() / size.y);
            (
                Rect::from_center_size(bounds.center(), size * scale),
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            )
        } else {
            (
                bounds,
                cover_uv_for(size.x, size.y, bounds.width() / bounds.height()),
            )
        };
        let tint = Color32::WHITE.gamma_multiply(f32::from(settings.opacity.min(100)) / 100.0);
        painter.image(texture.id(), rect, uv, tint);
        Some(WallpaperFrame {
            texture: texture.id(),
            screen_to_uv: RectTransform::from_to(rect, uv),
            tint,
        })
    }
}

/// Screen-to-image mapping shared by the wallpaper and its hover blur.
pub(in crate::gui) struct WallpaperFrame {
    texture: egui::TextureId,
    screen_to_uv: RectTransform,
    tint: Color32,
}

impl WallpaperFrame {
    /// Reuse the visible text layout for a one-pixel shadow. Skip decorated runs
    /// so selections, code backgrounds and underlines are never drawn twice.
    pub(in crate::gui) fn shadow_text(
        &self,
        painter: &egui::Painter,
        slot: egui::layers::ShapeIdx,
        bounds: Rect,
        dark: bool,
    ) {
        let clip = painter.clip_rect().intersect(*self.screen_to_uv.from());
        let visible = clip.intersect(bounds);
        if !visible.is_positive() {
            return;
        }
        let offset = Vec2::new(0.0, 1.0 / painter.ctx().pixels_per_point());
        let color = if dark { Color32::BLACK } else { Color32::WHITE };
        let color = color.gamma_multiply(0.7 * f32::from(self.tint.a()) / 255.0);
        painter.ctx().graphics_mut(|layers| {
            let list = layers.entry(painter.layer_id());
            let mut shadows = Vec::new();
            for entry in list.all_entries().skip(slot.0 + 1) {
                let egui::Shape::Text(text) = &entry.shape else {
                    continue;
                };
                if !visible.intersects(text.visual_bounding_rect())
                    || entry.clip_rect != painter.clip_rect()
                    || text.galley.rows.iter().any(|row| {
                        row.visuals.glyph_vertex_range.len() != row.visuals.mesh.vertices.len()
                    })
                {
                    continue;
                }
                shadows.push(egui::Shape::galley_with_override_text_color(
                    text.pos + offset,
                    text.galley.clone(),
                    color,
                ));
            }
            list.set(slot, clip, egui::Shape::Vec(shadows));
        });
    }

    pub(in crate::gui) fn hover_blur(&self, bounds: Rect, canvas: Color32) -> egui::Shape {
        let patch = bounds.intersect(*self.screen_to_uv.from()).shrink(1.0);
        if patch.size().min_elem() < 1.0 {
            return egui::Shape::Noop;
        }

        let uv = self.screen_to_uv.transform_rect(patch);
        let delta = self.screen_to_uv.scale() * 1.5;
        let offsets = [
            delta,
            -delta,
            Vec2::new(delta.x, -delta.y),
            Vec2::new(-delta.x, delta.y),
        ];
        // Keep half the center and give each neighbor 1/8 of the wallpaper.
        // Account for the opacity of later layers in source-over blending.
        let opacity = f32::from(self.tint.a()) / 255.0;
        let base = canvas.gamma_multiply((1.0 - opacity) / (2.0 - opacity));
        let mut samples = Vec::with_capacity(5);
        samples.push(egui::Shape::rect_filled(patch, 8.0, base));
        for (offset, later) in offsets.into_iter().zip([3.0, 2.0, 1.0, 0.0]) {
            let tint = self.tint.gamma_multiply(1.0 / (8.0 - later * opacity));
            samples.push(egui::Shape::Rect(RectShape {
                fill_texture_id: self.texture,
                uv: uv.translate(offset),
                ..RectShape::filled(patch, 8.0, tint)
            }));
        }
        egui::Shape::Vec(samples)
    }
}

impl ModsUi {
    pub(super) fn sync_wallpapers(&mut self, ctx: &egui::Context, visible: bool, editing: bool) {
        let active = self.profile.on(Builtin::ThemeEngine);
        if !active {
            self.wallpaper = Wallpaper::default();
        }
        let editor = if editing {
            self.panel.background_editor()
        } else {
            None
        };
        if !active && editor.is_none() {
            self.playback = Playback::default();
            return;
        }
        let saving = self.profile.on(Builtin::MemorySaver);
        let decoder = if cfg!(windows) && saving {
            video::Decoder::LowMemory
        } else {
            video::Decoder::Auto
        };
        if self.playback.decoder != decoder || (saving && !visible) {
            self.playback.player = None;
            self.playback.decoder = decoder;
        }
        if !visible {
            self.playback.stop_watching();
            return;
        }
        if let Some(editor) = editor {
            if !editor.dragging {
                self.playback.follow(ctx, &mut editor.settings);
                match &self.playback.latest {
                    Some(Err(reason)) => {
                        editor.sync_error.get_or_insert_default().clone_from(reason);
                    }
                    Some(Ok(source)) => {
                        editor.preview_only = source.preview_only;
                        editor.sync_error = None;
                    }
                    None => editor.sync_error = None,
                }
                editor
                    .preview
                    .sync(ctx, &editor.settings, &mut self.playback);
            }
            return;
        }
        let settings = &mut self.profile.background;
        if settings.opacity == 0 {
            self.playback = Playback::default();
        } else {
            self.playback.follow(ctx, settings);
            if self.playback.watcher.is_some()
                && self.playback.latest.is_none()
                && self.wallpaper.texture.is_none()
            {
                return;
            }
            self.wallpaper.sync(ctx, settings, &mut self.playback);
        }
    }

    pub(in crate::gui) fn has_wallpaper(&self) -> bool {
        self.wallpaper.displayed().is_some() && self.profile.background.opacity > 0
    }

    pub(in crate::gui) fn paint_background(
        &self,
        ui: &egui::Ui,
        rect: Rect,
        workspace: bool,
    ) -> Option<WallpaperFrame> {
        let bg = &self.profile.background;
        if bg.workspace != workspace {
            return None;
        }
        let bounds = if workspace {
            ui.ctx().screen_rect()
        } else {
            rect
        };
        self.wallpaper.paint(&ui.painter_at(rect), bounds, bg)
    }

    pub(in crate::gui) fn glass(&self, color: Color32) -> Color32 {
        if self.has_wallpaper() && self.profile.background.workspace {
            color.gamma_multiply(GLASS_OPACITY)
        } else {
            color
        }
    }
}

pub(super) struct Editor {
    pub(super) settings: Background,
    pub(super) preview: Wallpaper,
    dragging: bool,
    linked: bool,
    preview_only: bool,
    sync_error: Option<String>,
}

impl Editor {
    pub(super) fn new(settings: &Background, active: &Wallpaper) -> Self {
        let mut preview = Wallpaper::default();
        if active.texture.is_some() && active.error.is_none() {
            preview.source.clone_from(&active.source);
            preview.texture.clone_from(&active.texture);
        }
        Self {
            settings: settings.clone(),
            preview,
            dragging: false,
            linked: settings.follow_engine,
            preview_only: false,
            sync_error: None,
        }
    }

    pub(super) fn select(&mut self, source: wallpaper_engine::Source, linked: bool) {
        self.settings.file = Some(source.file);
        if !linked {
            self.settings.follow_engine = false;
        }
        self.linked = linked;
        self.preview_only = source.preview_only;
        self.sync_error = None;
        self.dragging = false;
        self.preview = Wallpaper::default();
    }

    pub(super) fn ready(&self) -> bool {
        self.settings.file.is_none()
            || (self.preview.error.is_none()
                && self.preview.texture.is_some()
                && self
                    .preview
                    .source
                    .as_ref()
                    .is_some_and(|source| source.matches(&self.settings)))
    }

    pub(super) fn controls(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
    ) -> Option<tools::ThemeFile> {
        let mut pick = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong("Hình nền");
            let selected = self.settings.file.is_some();
            if ui
                .button(if selected {
                    "Đổi tệp…"
                } else {
                    "Chọn tệp…"
                })
                .clicked()
            {
                pick = Some(tools::ThemeFile::PickBackground);
            }
            if cfg!(windows)
                && ui
                    .button("Nhập từ Wallpaper Engine")
                    .on_hover_text("Dùng nền đang phát trên màn hình chính")
                    .clicked()
            {
                pick = Some(tools::ThemeFile::FromEngine);
            }
            if selected && ui.button("Bỏ nền").clicked() {
                *self = Self::new(&Background::default(), &Wallpaper::default());
            }
        });
        let Some(file) = &self.settings.file else {
            ui.small("Ảnh đến 16 MiB · MP4 đến 1 GiB · project.json của Wallpaper Engine");
            return pick;
        };
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        ui.add(egui::Label::new(RichText::new(name.as_ref()).small()).truncate());
        if self.linked {
            if ui
                .checkbox(
                    &mut self.settings.follow_engine,
                    "Tự đổi nền theo Wallpaper Engine",
                )
                .on_hover_text(
                    "Kiểm tra mỗi 10 giây khi Rusla đang hiển thị. Bỏ chọn để giữ riêng nền này.",
                )
                .changed()
            {
                ui.ctx().request_repaint();
            }
            if let Some(error) = &self.sync_error {
                ui.colored_label(pal.warning, error);
            }
        }
        if self.preview_only {
            ui.small("Dự án này chỉ dùng ảnh xem trước tĩnh.");
        }
        if self.settings.is_video() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Phát lặp · Tắt tiếng");
                for fps in [24, 30] {
                    if ui
                        .selectable_value(&mut self.settings.video_fps, fps, format!("{fps} FPS"))
                        .changed()
                    {
                        ui.ctx().request_repaint();
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.settings.workspace, true, "Toàn khung chat");
            ui.selectable_value(&mut self.settings.workspace, false, "Chỉ vùng tin nhắn");
        });
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.settings.fit, false, "Lấp đầy");
            ui.selectable_value(&mut self.settings.fit, true, "Vừa ảnh");
        });
        tools::theme_slider(ui, pal, "Độ rõ", &mut self.settings.opacity, 100, "%");
        let dragging = tools::theme_slider(ui, pal, "Làm mờ", &mut self.settings.blur, 24, " px");
        if !dragging
            && (self.dragging
                || self
                    .preview
                    .source
                    .as_ref()
                    .is_some_and(|s| !s.matches(&self.settings)))
        {
            ui.ctx().request_repaint();
        }
        self.dragging = dragging;
        if let Some(error) = &self.preview.error {
            ui.colored_label(pal.danger_text, error);
        } else if !self.ready() {
            ui.small("Đang chuẩn bị hình nền…");
        } else if self.settings.is_video() {
            ui.small("Tự dừng khi thu nhỏ hoặc ẩn Rusla. Video chỉ dùng trên máy này.");
        } else {
            ui.small("Tệp nền chỉ dùng trên máy này, không kèm trong .ruslatheme.");
        }
        pick
    }
}
