//! Settings previews and inline composer controls for the native tools.

use super::*;
use crate::mods::{CounterUnit, TextCount, Theme, ToolOptions};

pub(super) enum ThemeFile {
    Import,
    Export(Theme),
    PickBackground,
    FromEngine,
}

pub(super) fn edit_options(
    ui: &mut egui::Ui,
    kind: Builtin,
    options: &mut ToolOptions,
    dark: &mut bool,
    background: Option<&mut wallpaper::Editor>,
    pal: &ThemePalette,
) -> Option<ThemeFile> {
    match kind {
        Builtin::ThemeEngine => {
            return theme_editor(ui, &mut options.theme, dark, background?, pal)
        }
        Builtin::BetterTimestamps => {
            ui.label("Dùng giờ địa phương trên máy. Tin nhắn gốc vẫn giữ nguyên thời gian gửi.");
            ui.checkbox(&mut options.show_date, "Hiện ngày tháng cạnh tên người gửi");
            ui.checkbox(
                &mut options.show_grouped_time,
                "Luôn hiện giờ ở các tin liên tiếp của cùng người gửi",
            );
            let sample = if options.show_date {
                "19/12/2026 · 09:15:26"
            } else {
                "09:15:26"
            };
            ui.colored_label(pal.primary_hover, format!("Mai Chi    {sample}"));
        }
        Builtin::CharacterCounter => {
            ui.label("Đơn vị hiện trong ô soạn tin");
            ui.horizontal_wrapped(|ui| {
                for (unit, label) in [
                    (CounterUnit::Characters, "Ký tự"),
                    (CounterUnit::Words, "Từ"),
                    (CounterUnit::Bytes, "Byte UTF-8"),
                ] {
                    ui.selectable_value(&mut options.counter, unit, label);
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Đổi màu khi đạt");
                ui.add(egui::DragValue::new(&mut options.warn_at).range(0..=1_000_000));
                ui.small("0 = không cảnh báo");
            });
            ui.label("Rê chuột lên số đếm để xem cả ba đơn vị. Ngưỡng này không chặn gửi tin.");
        }
        Builtin::CleanLinks => {
            ui.label("Bấm biểu tượng chổi ở ô soạn tin để bỏ tham số utm_*. Bạn có thể xem lại trước khi gửi.");
            ui.checkbox(
                &mut options.strip_click_ids,
                "Bỏ cả mã theo dõi lượt nhấp và chia sẻ",
            );
            ui.small("Ví dụ: fbclid, gclid, mã si trên YouTube và Spotify.");
            ui.label("Nhấp phải vào tin có liên kết để sao chép bản đã làm sạch.");
            ui.colored_label(pal.text_muted, "https://example.org/?id=42&utm_source=chat");
            ui.colored_label(pal.primary_hover, "→ https://example.org/?id=42");
        }
        Builtin::CopyQuote => {
            ui.label("Nhấp phải vào tin văn bản → Sao chép trích dẫn.");
            ui.checkbox(
                &mut options.markdown_quote,
                "Thêm dấu > đầu mỗi dòng (Markdown)",
            );
            let prefix = if options.markdown_quote { "> " } else { "" };
            ui.colored_label(
                pal.primary_hover,
                format!("{prefix}Mai Chi · 19/12/2026 09:15\n{prefix}Mình hẹn lúc 10 giờ nhé!"),
            );
        }
        _ => {}
    }
    None
}

fn theme_editor(
    ui: &mut egui::Ui,
    theme: &mut Theme,
    dark: &mut bool,
    background: &mut wallpaper::Editor,
    pal: &ThemePalette,
) -> Option<ThemeFile> {
    ui.horizontal_wrapped(|ui| {
        ui.strong("Xem trước");
        ui.selectable_value(dark, true, "Tối");
        ui.selectable_value(dark, false, "Sáng");
    });
    let preview = ThemePalette::mod_theme(*dark, *theme);
    preview_chat(ui, &preview, background);
    ui.add_space(3.0);
    if let Some(action) = background.controls(ui, pal) {
        return Some(action);
    }
    ui.add_space(3.0);
    ui.strong("Bảng màu");
    let columns = if ui.available_width() >= 336.0 {
        3.0
    } else {
        2.0
    };
    let swatch_width = ((ui.available_width() + 6.0) / columns).floor() - 6.0;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for (name, preset) in Theme::PRESETS {
            let [r, g, b] = preset.accent;
            let (rect, resp) =
                ui.allocate_exact_size(Vec2::new(swatch_width, 29.0), Sense::click());
            let selected = preset.accent == theme.accent && preset.surface == theme.surface;
            let fill = if selected {
                pal.bg_selected
            } else if resp.hovered() {
                pal.bg_hover
            } else {
                pal.bg_elevated
            };
            ui.painter().rect_filled(rect, 8.0, fill);
            let dot = rect.left_center() + Vec2::new(15.0, 0.0);
            ui.painter()
                .circle_filled(dot, 8.0, Color32::from_rgb(r, g, b));
            if selected {
                ui.painter()
                    .circle_stroke(dot, 10.0, Stroke::new(1.0_f32, pal.text_primary));
            }
            ui.painter().text(
                dot + Vec2::new(15.0, 0.0),
                egui::Align2::LEFT_CENTER,
                name,
                FontId::proportional(12.0),
                pal.text_primary,
            );
            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                theme.accent = preset.accent;
                theme.surface = preset.surface;
            }
        }
    });
    let color_field = |ui: &mut egui::Ui, label: &str, rgb: &mut [u8; 3]| {
        ui.label(label);
        ui.color_edit_button_srgb(rgb);
        ui.small(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]));
    };
    if ui.available_width() < 385.0 {
        ui.horizontal(|ui| color_field(ui, "Màu nhấn", &mut theme.accent));
        ui.horizontal(|ui| color_field(ui, "Màu nền", &mut theme.surface));
    } else {
        ui.horizontal(|ui| {
            color_field(ui, "Màu nhấn", &mut theme.accent);
            ui.add_space(12.0);
            color_field(ui, "Màu nền", &mut theme.surface);
        });
    }
    theme_slider(ui, pal, "Độ đậm nền", &mut theme.strength, 100, "%");
    ui.checkbox(&mut theme.bubbles, "Tô nền tin nhắn của tôi");
    ui.small("Tự điều chỉnh độ tương phản theo chế độ sáng/tối. Tắt plugin để dùng lại màu trong Giao diện.");
    ui.horizontal_wrapped(|ui| {
        if ui.button("Nhập .ruslatheme").clicked() {
            return Some(ThemeFile::Import);
        }
        if ui.button("Xuất giao diện").clicked() {
            return Some(ThemeFile::Export(*theme));
        }
        if ui.button("Đặt lại màu").clicked() {
            *theme = Theme::default();
        }
        None
    })
    .inner
}

pub(super) fn theme_slider(
    ui: &mut egui::Ui,
    pal: &ThemePalette,
    label: &str,
    value: &mut u8,
    max: u8,
    suffix: &str,
) -> bool {
    ui.horizontal(|ui| {
        ui.add_sized([78.0, 20.0], egui::Label::new(label));
        ui.spacing_mut().slider_width = (ui.available_width() - 65.0).clamp(50.0, 180.0);
        let visuals = ui.visuals_mut();
        visuals.widgets.inactive.bg_fill = pal.border;
        visuals.selection.bg_fill = pal.primary;
        ui.add(
            egui::Slider::new(value, 0..=max)
                .trailing_fill(true)
                .suffix(suffix),
        )
        .dragged()
    })
    .inner
}

fn preview_chat(ui: &mut egui::Ui, pal: &ThemePalette, bg: &wallpaper::Editor) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 116.0), Sense::hover());
    let painter = ui.painter_at(rect);
    let at = |x, y| rect.min + Vec2::new(x, y);
    painter.rect_filled(rect, 10.0, pal.bg_chat_canvas);
    let area = if bg.settings.workspace {
        rect
    } else {
        Rect::from_min_max(at(38.0, 0.0), at(rect.width(), 80.0))
    };
    let wallpaper = bg.preview.paint(&painter, area, &bg.settings);
    painter.rect_filled(
        Rect::from_min_max(rect.min, at(38.0, rect.height())),
        9.0,
        pal.bg_app
            .gamma_multiply(if bg.settings.workspace { 0.84 } else { 1.0 }),
    );
    painter.circle_filled(at(19.0, 21.0), 12.0, pal.primary);
    painter.text(
        at(19.0, 21.0),
        egui::Align2::CENTER_CENTER,
        "R",
        FontId::new(14.0, font_family_semibold()),
        pal.primary_fg,
    );
    for y in [52.0, 81.0] {
        painter.circle_filled(at(19.0, y), 11.0, pal.bg_selected);
    }
    let label = |x, y, text: &str, color| {
        painter.text(
            at(x, y),
            egui::Align2::LEFT_CENTER,
            text,
            FontId::proportional(12.0),
            color,
        );
    };
    let incoming = Rect::from_min_max(at(46.0, 6.0), at(190.0, 48.0));
    let outgoing = Rect::from_min_max(at(46.0, 51.0), at(175.0, 75.0));
    if let Some(wallpaper) = &wallpaper {
        for bounds in [incoming, outgoing] {
            if ui.rect_contains_pointer(bounds) {
                painter.add(wallpaper.hover_blur(bounds, pal.bg_chat_canvas));
            }
        }
    }
    let shadow = wallpaper.map(|wp| (wp, painter.add(egui::Shape::Noop)));
    label(51.0, 18.0, "Mai Chi", pal.primary_hover);
    label(104.0, 18.0, "09:15", pal.text_muted);
    label(51.0, 37.0, "Hẹn bạn lúc 10 giờ nhé!", pal.bubble_in_text);
    let bubbles = pal.bubble_out_bg != pal.bg_chat_canvas;
    if bubbles {
        painter.rect_filled(outgoing, 7.0, pal.bubble_out_bg);
    }
    label(51.0, 63.0, "Được, hẹn gặp bạn!", pal.bubble_out_text);
    if let Some((wallpaper, slot)) = shadow {
        let exposed = if bubbles {
            incoming
        } else {
            incoming.union(outgoing)
        };
        wallpaper.shadow_text(&painter, slot, exposed, pal.is_dark);
    }
    let right = rect.width() - 10.0;
    painter.rect_filled(
        Rect::from_min_max(at(46.0, 82.0), at(right, 108.0)),
        7.0,
        pal.bg_hover,
    );
    label(56.0, 95.0, "Nhắn tin…", pal.text_muted);
    painter.rect_filled(
        Rect::from_min_max(at(right - 32.0, 85.0), at(right - 3.0, 105.0)),
        6.0,
        pal.primary,
    );
    draw_icon_send(&painter, at(right - 17.5, 95.0), 12.0, pal.primary_fg);
    painter.rect_stroke(rect, 10.0, Stroke::new(1.0_f32, pal.border));
}

impl ZaloGuiApp {
    pub(in crate::gui) fn clean_composer_links(&mut self, ctx: &egui::Context) {
        if let Some(cleaned) = self.mods.profile.clean_links(&self.input_message) {
            self.replace_mod_draft(ctx, cleaned);
            self.mods.command_finished = true;
            self.composer_sticker_selected = None;
        }
    }
}

impl ModsUi {
    pub(in crate::gui) fn can_clean(&mut self, text: &str) -> bool {
        if !self.profile.on(Builtin::CleanLinks) || !text.contains('?') {
            return false;
        }
        let key = Id::new((text, self.profile.tools.strip_click_ids));
        if let Some((last, available)) = self.cleanable {
            if last == key {
                return available;
            }
        }
        let available = self.profile.clean_links(text).is_some();
        self.cleanable = Some((key, available));
        available
    }

    pub(in crate::gui) fn render_counter(
        &mut self,
        ui: &mut egui::Ui,
        text: &str,
        pal: &ThemePalette,
        width: f32,
    ) {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
        let key = Id::new(text);
        if self.counter.as_ref().is_none_or(|(last, _)| *last != key) {
            self.counter = Some((key, TextCount::measure(text)));
        }
        let Some((_, count)) = self.counter.as_ref() else {
            return;
        };
        let options = &self.profile.tools;
        let value = count.value(options.counter);
        let warn = options.warn_at != 0 && value >= options.warn_at;
        let color = if warn { pal.warning } else { pal.text_muted };
        let font = FontId::proportional(11.5);
        let label = workspace::fit_text_to_width(ui, &value.to_string(), &font, width);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            font,
            color,
        );
        resp.on_hover_ui(|ui| {
            ui.label(format!(
                "{} ký tự · {} từ · {} byte UTF-8",
                count.characters, count.words, count.bytes
            ));
        });
    }
}
