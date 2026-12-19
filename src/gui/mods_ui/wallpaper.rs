//! Each account owns one active texture. The editor borrows it until the image or blur changes.
use super::*;
use crate::mods::Background;
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Wallpaper {
    source: Option<(PathBuf, u8)>,
    texture: Option<TextureHandle>,
    loading: Option<Receiver<Result<egui::ColorImage, String>>>,
    error: Option<String>,
}

impl Wallpaper {
    pub(super) fn sync(&mut self, ctx: &egui::Context, settings: &Background) {
        let Some(path) = &settings.file else {
            if self.source.is_some() {
                *self = Self::default();
            }
            return;
        };
        let current = self
            .source
            .as_ref()
            .is_some_and(|(file, blur)| file == path && *blur == settings.blur);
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
        self.source = Some((file.clone(), blur));
        self.texture = None;
        self.error = None;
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

    pub(super) fn paint(&self, painter: &egui::Painter, bounds: Rect, settings: &Background) {
        let Some(texture) = &self.texture else { return };
        if !bounds.is_positive() || settings.opacity == 0 {
            return;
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
    }
}

impl ModsUi {
    pub(in crate::gui) fn has_wallpaper(&self) -> bool {
        self.wallpaper.texture.is_some() && self.profile.background.opacity > 0
    }

    pub(in crate::gui) fn paint_background(&self, ui: &egui::Ui, rect: Rect, workspace: bool) {
        let bg = &self.profile.background;
        if bg.workspace != workspace || self.wallpaper.texture.is_none() {
            return;
        }
        let bounds = if workspace {
            ui.ctx().screen_rect()
        } else {
            rect
        };
        self.wallpaper.paint(&ui.painter_at(rect), bounds, bg);
    }

    pub(in crate::gui) fn glass(&self, color: Color32) -> Color32 {
        if self.has_wallpaper() && self.profile.background.workspace {
            color.gamma_multiply(0.84)
        } else {
            color
        }
    }
}

pub(super) struct Editor {
    pub(super) settings: Background,
    pub(super) preview: Wallpaper,
}

impl Editor {
    pub(super) fn new(settings: &Background, active: &Wallpaper) -> Self {
        let mut preview = Wallpaper::default();
        if active.texture.is_some() {
            preview.source.clone_from(&active.source);
            preview.texture.clone_from(&active.texture);
        }
        Self {
            settings: settings.clone(),
            preview,
        }
    }

    pub(super) fn select(&mut self, path: PathBuf) {
        self.settings.file = Some(path);
        self.preview = Wallpaper::default();
    }

    pub(super) fn ready(&self) -> bool {
        self.settings.file.is_none()
            || (self.preview.texture.is_some()
                && self
                    .preview
                    .source
                    .as_ref()
                    .is_some_and(|(_, blur)| *blur == self.settings.blur))
    }

    pub(super) fn controls(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) -> bool {
        let mut pick = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong("Ảnh nền");
            let selected = self.settings.file.is_some();
            pick = ui
                .button(if selected {
                    "Đổi ảnh…"
                } else {
                    "Chọn ảnh…"
                })
                .clicked();
            if selected && ui.button("Bỏ ảnh").clicked() {
                *self = Self::new(&Background::default(), &Wallpaper::default());
            }
        });
        let Some(file) = &self.settings.file else {
            ui.small("PNG, JPEG hoặc WebP · Tối đa 16 MiB · Chỉ trên máy này");
            return pick;
        };
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        ui.add(egui::Label::new(RichText::new(name.as_ref()).small()).truncate());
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
        if !dragging {
            self.preview.sync(ui.ctx(), &self.settings);
        }
        if let Some(error) = &self.preview.error {
            ui.colored_label(pal.danger_text, error);
        } else if self.preview.loading.is_some() {
            ui.small("Đang xử lý ảnh nền…");
        } else {
            ui.small("Ảnh được đọc từ máy này và không kèm trong tệp .ruslatheme.");
        }
        pick
    }
}
