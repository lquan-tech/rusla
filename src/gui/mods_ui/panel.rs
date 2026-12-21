//! Plugin catalogue, settings, per-chat tools and the Rhai editor.

use super::*;
use crate::mods::{wallpaper_engine, Theme, ToolOptions};

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Filter {
    #[default]
    All,
    New,
    Enabled,
    Disabled,
    Local,
}

enum Editor {
    Options(Builtin, String),
    Tools {
        kind: Builtin,
        options: ToolOptions,
        dark: bool,
        background: Option<Box<wallpaper::Editor>>,
    },
    Note {
        key: String,
        text: String,
    },
    Script {
        original: Option<String>,
        plugin: Plugin,
        sample: String,
    },
}

enum PanelResult {
    Imported(Plugin),
    ThemeImported(Theme),
    ThemeExported(String),
    BackgroundPicked(wallpaper_engine::Source, bool),
    Validated(Plugin, Option<String>),
    Preview(String),
    Exported,
    Cancelled,
}

struct Job {
    label: &'static str,
    result: Receiver<Result<PanelResult, String>>,
}

#[derive(Default)]
pub(super) struct Panel {
    filter: Filter,
    query: String,
    editor: Option<Editor>,
    status: Option<(bool, String)>,
    job: Option<Job>,
    reveal_result: bool,
    remove: Option<String>,
}

impl Panel {
    pub(super) fn background_editor(&mut self) -> Option<&mut wallpaper::Editor> {
        match self.editor.as_mut()? {
            Editor::Tools { background, .. } => background.as_deref_mut(),
            _ => None,
        }
    }

    pub(super) fn error(&mut self, reason: String) {
        self.status = Some((true, reason));
    }

    fn info(&mut self, text: impl Into<String>) {
        self.status = Some((false, text.into()));
    }

    fn edit_script(&mut self, plugin: Plugin, editing: bool) {
        self.job = None;
        self.editor = Some(Editor::Script {
            original: editing.then(|| plugin.id.clone()),
            plugin,
            sample: "Lịch họp lúc 9 giờ".into(),
        });
        self.status = None;
    }

    fn template(&mut self, message: bool) {
        let json = if message {
            include_str!("../../../examples/plugins/nhac-hop.ruslaplugin")
        } else {
            include_str!("../../../examples/plugins/viet-hoa.ruslaplugin")
        };
        if let Ok(plugin) = serde_json::from_str(json) {
            self.edit_script(plugin, false);
        }
    }

    fn run(
        &mut self,
        ctx: &egui::Context,
        label: &'static str,
        work: impl FnOnce() -> Result<PanelResult, String> + Send + 'static,
    ) {
        if self.job.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        match std::thread::Builder::new()
            .name("rusla-plugin-editor".into())
            .stack_size(4 * 1024 * 1024)
            .spawn(move || {
                let _ = tx.send(work());
                ctx.request_repaint();
            }) {
            Ok(_) => self.job = Some(Job { label, result: rx }),
            Err(_) => self.error("Không mở được tác vụ plugin.".into()),
        }
    }

    fn pick(&mut self, ctx: &egui::Context, export: Option<Plugin>) {
        self.run(ctx, "Đang chọn tệp hoặc thư mục…", move || {
            let result = if let Some(plugin) = export {
                pick_native_folder_dialog("Chọn thư mục để xuất plugin")
                    .map(|dir| plugin.export(&dir).map(|_| PanelResult::Exported))
            } else {
                attachments::pick_single_file()
                    .map(|path| Plugin::read_file(&path).map(PanelResult::Imported))
            };
            result.unwrap_or(Ok(PanelResult::Cancelled))
        });
    }

    fn pick_theme(&mut self, ctx: &egui::Context, action: tools::ThemeFile) {
        if matches!(action, tools::ThemeFile::FromEngine) {
            self.run(
                ctx,
                "Đang đọc nền hiện tại của Wallpaper Engine…",
                || {
                    wallpaper_engine::current()
                        .map(|source| PanelResult::BackgroundPicked(source, true))
                },
            );
            return;
        }
        self.run(ctx, "Đang chọn giao diện…", move || {
            if matches!(action, tools::ThemeFile::PickBackground) {
                let Some(path) = attachments::pick_wallpaper() else {
                    return Ok(PanelResult::Cancelled);
                };
                wallpaper_engine::resolve(&path)
                    .map(|source| PanelResult::BackgroundPicked(source, false))
            } else if let tools::ThemeFile::Export(theme) = action {
                let Some(dir) = pick_native_folder_dialog("Chọn thư mục để xuất giao diện")
                else {
                    return Ok(PanelResult::Cancelled);
                };
                let path = theme.export(&dir)?;
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                Ok(PanelResult::ThemeExported(name.into_owned()))
            } else {
                let Some(file) = attachments::pick_single_file() else {
                    return Ok(PanelResult::Cancelled);
                };
                Theme::read_file(&file).map(PanelResult::ThemeImported)
            }
        });
    }
}

impl ZaloGuiApp {
    pub(super) fn receive_mod_editor_result(&mut self, ctx: &egui::Context) {
        let panel = &mut self.mods.panel;
        let Some(job) = &panel.job else { return };
        let result = match job.result.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("Không hoàn tất được tác vụ plugin.".into()),
            Ok(result) => result,
        };
        panel.job = None;
        panel.reveal_result = panel.editor.is_some();
        match result {
            Ok(PanelResult::Imported(plugin)) => {
                panel.edit_script(plugin, false);
                panel.info(
                    "Kiểm tra mã và quyền trước khi cài. Plugin mới cài sẽ ở trạng thái tắt.",
                );
            }
            Ok(PanelResult::Exported) => panel.info("Đã xuất tệp .ruslaplugin."),
            Ok(PanelResult::BackgroundPicked(source, linked)) => {
                if let Some(editor) = panel.background_editor() {
                    self.mods.playback.stop_watching();
                    editor.select(source, linked);
                    panel.reveal_result = false;
                }
            }
            Ok(PanelResult::ThemeImported(theme)) => {
                if let Some(Editor::Tools {
                    kind: Builtin::ThemeEngine,
                    options,
                    ..
                }) = &mut panel.editor
                {
                    options.theme = theme;
                    panel.reveal_result = false;
                    panel.info("Đã nhập giao diện. Xem trước rồi lưu để áp dụng.");
                }
            }
            Ok(PanelResult::ThemeExported(name)) => panel.info(format!("Đã xuất {name}.")),
            Ok(PanelResult::Preview(msg)) => panel.info(msg),
            Ok(PanelResult::Validated(plugin, original)) => {
                let id = plugin.id.clone();
                let updated = original.is_some();
                match self
                    .mods
                    .profile
                    .install_validated(plugin, original.as_deref())
                {
                    Ok(()) => {
                        self.mods.errors.remove(&id);
                        panel.editor = None;
                        panel.reveal_result = false;
                        panel.filter = Filter::Local;
                        panel.query.clear();
                        panel.info(if updated {
                            "Đã lưu plugin. Nếu đổi quyền, hãy bật lại để sử dụng."
                        } else {
                            "Đã cài plugin. Bật công tắc để sử dụng."
                        });
                        self.mods.reload(ctx);
                        self.save_mods();
                    }
                    Err(reason) => panel.error(reason),
                }
            }
            Ok(PanelResult::Cancelled) => {}
            Err(reason) => panel.error(reason),
        }
        ctx.request_repaint();
    }
}

fn builtin_info(kind: Builtin) -> (&'static str, &'static str, &'static str) {
    match kind {
        Builtin::QuickCommands => (
            "QuickCommands",
            "Gõ /avatar, /math, /chia hoặc điền nhanh mẫu câu của bạn.",
            lucide::MESSAGE_SQUARE,
        ),
        Builtin::MemorySaver => (
            "Tiết kiệm RAM",
            "Thu gọn bộ nhớ đệm ảnh và tin nhắn cũ. Tắt trình phát video nền khi thu nhỏ.",
            lucide::MEMORY_STICK,
        ),
        Builtin::PersonalNotes => (
            "PersonalNotes",
            "Ghi chú riêng trên máy cho từng người hoặc nhóm.",
            lucide::FILE_TEXT,
        ),
        Builtin::StreamerMode => (
            "StreamerMode",
            "Che cửa sổ chat và nội dung thông báo. Ctrl + Shift + S.",
            lucide::SHIELD_CHECK,
        ),
        Builtin::ThemeEngine => (
            "ThemeEngine",
            "Ảnh, video MP4 và Wallpaper Engine. Chỉnh độ mờ, phối màu và chia sẻ giao diện.",
            lucide::SPARKLES,
        ),
        Builtin::BetterTimestamps => (
            "BetterTimestamps",
            "Hiện giờ gửi đến từng giây, kèm ngày tháng nếu cần.",
            lucide::CLOCK,
        ),
        Builtin::CharacterCounter => (
            "CharacterCounter",
            "Đếm ký tự, từ và byte khi soạn tin. Đổi màu khi chạm ngưỡng.",
            lucide::SLIDERS,
        ),
        Builtin::CleanLinks => (
            "CleanLinks",
            "Gỡ tham số theo dõi khỏi liên kết trước khi gửi hoặc sao chép.",
            lucide::LINK,
        ),
        Builtin::CopyQuote => (
            "CopyQuote",
            "Sao chép trích dẫn kèm người gửi và thời gian từ menu chuột phải.",
            lucide::QUOTE,
        ),
    }
}

fn is_new_tool(kind: Builtin) -> bool {
    matches!(
        kind,
        Builtin::QuickCommands | Builtin::ThemeEngine | Builtin::MemorySaver
    )
}

fn has_tool_options(kind: Builtin) -> bool {
    matches!(
        kind,
        Builtin::ThemeEngine
            | Builtin::BetterTimestamps
            | Builtin::CharacterCounter
            | Builtin::CleanLinks
            | Builtin::CopyQuote
    )
}

fn primary(ui: &mut egui::Ui, label: &str, pal: &ThemePalette) -> bool {
    ui.add(
        egui::Button::new(
            RichText::new(label)
                .size(12.5)
                .strong()
                .color(pal.primary_fg),
        )
        .fill(pal.primary)
        .rounding(8.0),
    )
    .on_hover_cursor(CursorIcon::PointingHand)
    .clicked()
}

fn status(ui: &mut egui::Ui, pal: &ThemePalette, message: &Option<(bool, String)>) {
    if let Some((error, msg)) = message {
        let color = if *error {
            pal.danger_text
        } else {
            pal.text_primary
        };
        let tint = if *error {
            pal.danger
        } else {
            pal.accent_online
        };
        egui::Frame::none()
            .fill(pal.soft_tint(tint))
            .rounding(8.0)
            .inner_margin(Margin::symmetric(10.0, 7.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(RichText::new(msg).size(12.5).color(color));
            });
    }
}

fn script_permissions(plugin: &Plugin) -> String {
    let mut grants = Vec::new();
    if plugin.permissions.contains(&Permission::Messages) {
        grants.push("Đọc tin mới · Hiện thông báo".to_owned());
    }
    if plugin.permissions.contains(&Permission::Composer) {
        grants.push(format!("Tạo bản nháp /{}", plugin.command));
    }
    grants.join(" · ")
}

struct Card<'a> {
    builtin: Option<Builtin>,
    id: &'a str,
    name: &'a str,
    icon: &'a str,
    description: &'a str,
    author: String,
    permissions: String,
    active: bool,
}

enum Action {
    Toggle(Builtin, bool),
    Configure(Builtin),
    ToggleLocal(String, bool),
    Edit(String),
    Export(String),
    Remove(String),
}

impl Card<'_> {
    fn render(&self, ui: &mut egui::Ui, pal: &ThemePalette, mods: &ModsUi) -> Option<Action> {
        let mut action = None;
        let color = match self.builtin {
            Some(Builtin::ThemeEngine) => {
                if pal.is_dark {
                    Color32::from_rgb(187, 148, 255)
                } else {
                    Color32::from_rgb(133, 68, 205)
                }
            }
            Some(Builtin::CharacterCounter) => pal.warning,
            Some(Builtin::StreamerMode) => pal.danger_text,
            Some(Builtin::PersonalNotes | Builtin::CleanLinks | Builtin::MemorySaver) => {
                pal.accent_online
            }
            Some(Builtin::BetterTimestamps) => pal.link_text,
            _ => pal.primary_hover,
        };
        let border = if self.active {
            pal.soft_stroke(pal.primary)
        } else {
            pal.border
        };
        egui::Frame::none()
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, border))
            .rounding(12.0)
            .inner_margin(Margin::same(12.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.spacing_mut().item_spacing = Vec2::new(7.0, 6.0);
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(32.0), Sense::hover());
                    ui.painter().rect_filled(rect, 9.0, pal.soft_tint(color));
                    draw_lucide_icon(ui.painter(), rect.center(), self.icon, 17.0, color);
                    let w = (ui.available_width() - 45.0).max(48.0);
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.add(
                            egui::Label::new(
                                RichText::new(self.name)
                                    .font(FontId::new(13.5, font_family_semibold()))
                                    .color(pal.text_primary),
                            )
                            .truncate(),
                        )
                        .on_hover_text(self.name);
                        ui.add(
                            egui::Label::new(
                                RichText::new(&self.author).size(11.0).color(pal.text_muted),
                            )
                            .truncate(),
                        );
                    });
                    let mut active = self.active;
                    let locked = self.builtin.is_none() && mods.safe_mode && !active;
                    ui.add_enabled_ui(!locked, |ui| {
                        let switch = render_toggle_switch(ui, &mut active, pal);
                        if switch
                            .on_hover_text(if active {
                                "Tắt plugin"
                            } else {
                                "Bật plugin"
                            })
                            .changed()
                        {
                            action = Some(match self.builtin {
                                Some(b) => Action::Toggle(b, active),
                                None => Action::ToggleLocal(self.id.to_owned(), active),
                            });
                        }
                    });
                });
                ui.vertical(|ui| {
                    ui.set_min_height(33.0);
                    ui.label(
                        RichText::new(self.description)
                            .size(12.3)
                            .color(pal.text_secondary),
                    );
                });
                if !self.permissions.is_empty() {
                    ui.label(
                        RichText::new(&self.permissions)
                            .size(11.3)
                            .color(pal.text_secondary),
                    );
                }
                if let Some(reason) = mods.errors.get(self.id) {
                    ui.label(RichText::new(reason).size(11.5).color(pal.danger_text));
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().interact_size.y = 23.0;
                    ui.spacing_mut().button_padding = Vec2::new(7.0, 3.0);
                    if let Some(b) = self.builtin {
                        let label = match b {
                            Builtin::PersonalNotes => "Theo hội thoại",
                            Builtin::StreamerMode => "Cách dùng",
                            Builtin::MemorySaver => "Xem bộ nhớ",
                            _ => "Tùy chỉnh",
                        };
                        if ui
                            .button(RichText::new(label).size(11.7).color(pal.text_primary))
                            .clicked()
                        {
                            action = Some(Action::Configure(b));
                        }
                    } else if mods.panel.remove.as_deref() == Some(self.id) {
                        if ui
                            .button(RichText::new("Gỡ plugin này").color(pal.danger_text))
                            .clicked()
                        {
                            action = Some(Action::Remove(self.id.into()));
                        }
                        if ui.button("Hủy").clicked() {
                            action = Some(Action::Remove(String::new()));
                        }
                    } else {
                        for (label, cmd) in [
                            ("Sửa", Action::Edit as fn(String) -> Action),
                            ("Xuất", Action::Export),
                            ("Gỡ", Action::Remove),
                        ] {
                            if ui.button(RichText::new(label).size(11.7)).clicked() {
                                action = Some(cmd(self.id.to_owned()));
                            }
                        }
                    }
                });
            });
        action
    }
}

impl ModsUi {
    fn catalog(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) -> Option<Action> {
        let enabled = self.profile.enabled.len() + self.profile.enabled_scripts(false).count();
        let wide = ui.available_width() >= 385.0;
        let compact = ui.available_width() < 278.0;
        ui.horizontal(|ui| {
            if wide {
                ui.label(
                    RichText::new("Plugin")
                        .size(18.0)
                        .strong()
                        .color(pal.text_primary),
                );
            }
            if !compact {
                let (dot, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                ui.painter().circle_filled(
                    dot.center(),
                    3.5,
                    if enabled > 0 {
                        pal.accent_online
                    } else {
                        pal.text_muted
                    },
                );
                ui.label(
                    RichText::new(format!("{enabled} đã bật"))
                        .size(12.0)
                        .color(pal.text_secondary),
                );
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if primary(ui, "+ Tạo plugin", pal) {
                    self.panel.template(false);
                }
                if ui
                    .button("Cài từ tệp")
                    .on_hover_text("Chọn tệp .ruslaplugin")
                    .clicked()
                {
                    self.panel.pick(ui.ctx(), None);
                }
            });
        });
        ui.add_space(3.0);
        ui.add(
            egui::TextEdit::singleline(&mut self.panel.query)
                .hint_text(if compact {
                    "Tìm plugin…"
                } else {
                    "Tìm plugin, tác giả hoặc chức năng…"
                })
                .desired_width(f32::INFINITY)
                .margin(Margin::symmetric(10.0, 8.0)),
        );
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            for (filter, label) in [
                (Filter::All, "Tất cả"),
                (Filter::New, "Mới"),
                (Filter::Enabled, "Đang bật"),
                (Filter::Disabled, "Đã tắt"),
                (Filter::Local, "Tự tạo"),
            ] {
                ui.selectable_value(
                    &mut self.panel.filter,
                    filter,
                    RichText::new(label).size(12.3),
                );
            }
        });
        ui.add_space(3.0);
        if self.safe_mode {
            ui.colored_label(pal.warning, "Chế độ an toàn · Plugin tự tạo đang tạm dừng.");
        }
        status(ui, pal, &self.panel.status);
        let query = fold_vn_search(self.panel.query.trim());
        let cards: Vec<_> = Builtin::ALL
            .iter()
            .map(|&b| {
                let (name, description, icon) = builtin_info(b);
                Card {
                    builtin: Some(b),
                    name,
                    description,
                    icon,
                    id: b.id(),
                    active: self.profile.on(b),
                    author: if is_new_tool(b) {
                        "Rusla  ·  Tích hợp  ·  Mới".into()
                    } else {
                        "Rusla  ·  Tích hợp".into()
                    },
                    permissions: String::new(),
                }
            })
            .chain(self.profile.plugins.iter().map(|item| {
                let p = &item.plugin;
                Card {
                    builtin: None,
                    name: &p.name,
                    description: &p.description,
                    id: &p.id,
                    icon: lucide::STORE,
                    active: item.enabled,
                    author: format!("Cục bộ  ·  {}  ·  v{}", p.author, p.version),
                    permissions: script_permissions(p),
                }
            }))
            .filter(|c| {
                let visible = match self.panel.filter {
                    Filter::All => true,
                    Filter::New => c.builtin.is_some_and(is_new_tool),
                    Filter::Enabled => c.active,
                    Filter::Disabled => !c.active,
                    Filter::Local => c.builtin.is_none(),
                };
                visible
                    && (query.is_empty()
                        || [c.name, c.description, c.id, &c.author, &c.permissions]
                            .iter()
                            .any(|s| fold_vn_search(s).contains(&query)))
            })
            .collect();
        if cards.is_empty() {
            ui.add_space(18.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Không có plugin phù hợp.").color(pal.text_secondary));
                if self.panel.filter == Filter::Local && query.is_empty() {
                    ui.small("Chọn Tạo plugin để bắt đầu với một mẫu Rhai.");
                }
            });
        }
        let cols = if ui.available_width() >= 514.0 { 2 } else { 1 };
        let mut action = None;
        for row in cards.chunks(cols) {
            ui.columns(cols, |columns| {
                for (card, column) in row.iter().zip(columns) {
                    if let Some(act) = column
                        .push_id(card.id, |ui| card.render(ui, pal, self))
                        .inner
                    {
                        action = Some(act);
                    }
                }
            });
            ui.add_space(4.0);
        }
        action
    }
}

fn field(ui: &mut egui::Ui, label: &str, text: &mut String, limit: usize) {
    ui.small(label);
    ui.add(
        egui::TextEdit::singleline(text)
            .char_limit(limit)
            .desired_width(f32::INFINITY),
    );
}

fn edit_script(ui: &mut egui::Ui, plugin: &mut Plugin, sample: &mut String, editing: bool) {
    for fields in [
        [
            ("Tên plugin", &mut plugin.name, 48),
            ("ID", &mut plugin.id, 32),
        ],
        [
            ("Tác giả", &mut plugin.author, 40),
            ("Phiên bản", &mut plugin.version, 20),
        ],
    ] {
        ui.columns(2, |columns| {
            for ((name, value, max), column) in fields.into_iter().zip(columns) {
                column.add_enabled_ui(!editing || name != "ID", |ui| field(ui, name, value, max));
            }
        });
    }
    field(ui, "Mô tả", &mut plugin.description, 200);
    ui.add_space(4.0);
    ui.strong("Quyền và chức năng");
    let mut alerts = plugin.permissions.contains(&Permission::Messages);
    if ui
        .checkbox(&mut alerts, "Đọc nội dung tin mới và báo trong Rusla")
        .changed()
    {
        for permission in [Permission::Messages, Permission::Notify] {
            if alerts {
                plugin.permissions.insert(permission);
            } else {
                plugin.permissions.remove(&permission);
            }
        }
    }
    let mut command = plugin.permissions.contains(&Permission::Composer);
    if ui
        .checkbox(&mut command, "Tạo bản nháp khi gọi lệnh")
        .changed()
    {
        if command {
            plugin.permissions.insert(Permission::Composer);
        } else {
            plugin.permissions.remove(&Permission::Composer);
            plugin.command.clear();
        }
    }
    if command {
        field(ui, "Tên lệnh (không kèm /)", &mut plugin.command, 32);
    }
    ui.small("Mã Rhai  ·  API 1");
    ui.add(
        egui::TextEdit::multiline(&mut plugin.code)
            .code_editor()
            .desired_rows(6)
            .char_limit(12 * 1024)
            .desired_width(f32::INFINITY),
    );
    field(ui, "Dữ liệu chạy thử (không gửi tin)", sample, 512);
}

impl ZaloGuiApp {
    pub(in crate::gui) fn open_personal_note(&mut self, idx: usize) {
        let Some(t) = self.threads.get(idx) else {
            return;
        };
        if self.is_thread_hidden_locked(&t.id, t.presentation.hidden) {
            return;
        }
        self.mods.panel.job = None;
        let key = chat_key(&t.id, t.is_group);
        let profile = &self.mods.profile;
        self.mods.panel.editor = Some(Editor::Note {
            text: profile.notes.get(&key).cloned().unwrap_or_default(),
            key,
        });
        self.mods.panel.status = None;
        self.settings_tab = SettingsTab::Mods;
        self.settings_modal_open = true;
    }

    pub(in crate::gui) fn mods_editing(&self) -> bool {
        self.mods.panel.editor.is_some()
    }

    pub(in crate::gui) fn back_from_mod_editor(&mut self) {
        self.mods.panel.editor = None;
        self.mods.panel.job = None;
        self.mods.panel.reveal_result = false;
        self.mods.panel.status = None;
    }

    pub(in crate::gui) fn open_mod_tool(&mut self, kind: Builtin, dark: bool) {
        self.settings_tab = SettingsTab::Mods;
        if self.mods.panel.editor.is_some() || self.mods.panel.job.is_some() {
            return;
        }
        self.mods.panel.status = None;
        self.mods.panel.editor = Some(Editor::Tools {
            kind,
            options: self.mods.profile.tools,
            dark,
            background: (kind == Builtin::ThemeEngine).then(|| {
                Box::new(wallpaper::Editor::new(
                    &self.mods.profile.background,
                    &self.mods.wallpaper,
                ))
            }),
        });
    }

    pub(in crate::gui) fn render_mods_settings(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        if self.mods.account != self.user_uin
            || self.mods.account.is_empty()
            || self.account_switch_in_flight
        {
            ui.label("Hãy đăng nhập để quản lý plugin theo tài khoản.");
            return;
        }
        let id = Id::new((&self.mods.account, self.mods.epoch, "rusla_mods"));
        ui.push_id(id, |ui| {
            if let Some(job) = &self.mods.panel.job {
                ui.label(job.label);
                return;
            }
            if self.mods.panel.editor.is_some() {
                self.render_mod_editor(ui, pal);
                return;
            }
            let Some(action) = self.mods.catalog(ui, pal) else {
                return;
            };
            self.mods.panel.status = None;
            match action {
                Action::Toggle(Builtin::StreamerMode, active) => {
                    self.set_streaming(ui.ctx(), active);
                    return;
                }
                Action::Toggle(b, active) => {
                    self.theme_dirty |= b == Builtin::ThemeEngine;
                    ui.ctx().request_repaint();
                    if active {
                        self.mods.profile.enabled.insert(b);
                    } else {
                        self.mods.profile.enabled.remove(&b);
                    }
                }
                Action::ToggleLocal(id, active) => {
                    if let Some(p) = self
                        .mods
                        .profile
                        .plugins
                        .iter_mut()
                        .find(|p| p.plugin.id == id)
                    {
                        p.enabled = active;
                        self.mods.errors.remove(&id);
                    }
                    self.mods.reload(ui.ctx());
                }
                Action::Configure(kind) if has_tool_options(kind) => {
                    self.open_mod_tool(kind, pal.is_dark);
                    return;
                }
                Action::Configure(kind) => {
                    let text = match kind {
                        Builtin::QuickCommands => self
                            .mods
                            .profile
                            .commands
                            .iter()
                            .map(|(k, v)| format!("/{k} = {v}"))
                            .collect::<Vec<_>>()
                            .join("\n"),
                        _ => String::new(),
                    };
                    self.mods.panel.editor = Some(Editor::Options(kind, text));
                    return;
                }
                Action::Edit(id) => {
                    if let Some(p) = self.mods.profile.plugins.iter().find(|p| p.plugin.id == id) {
                        self.mods.panel.edit_script(p.plugin.clone(), true);
                    }
                    return;
                }
                Action::Export(id) => {
                    if let Some(p) = self.mods.profile.plugins.iter().find(|p| p.plugin.id == id) {
                        self.mods.panel.pick(ui.ctx(), Some(p.plugin.clone()));
                    }
                    return;
                }
                Action::Remove(id) => {
                    if id.is_empty() {
                        self.mods.panel.remove = None;
                        return;
                    }
                    if self.mods.panel.remove.as_ref() != Some(&id) {
                        self.mods.panel.remove = Some(id);
                        return;
                    }
                    self.mods.panel.remove = None;
                    self.mods.profile.plugins.retain(|p| p.plugin.id != id);
                    self.mods.errors.remove(&id);
                    self.mods.reload(ui.ctx());
                }
            }
            self.save_mods();
        });
    }

    fn render_memory_saver(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        use crate::mem_compact::{SAVER_MESSAGES, SAVER_TEXTURE_BYTES};

        let active = self.mods.profile.on(Builtin::MemorySaver);
        let counters = |app: &Self| {
            let messages = app
                .threads
                .iter()
                .enumerate()
                .filter(|(index, _)| *index != app.selected_thread_index)
                .map(|(_, t)| t.messages.len())
                .sum::<usize>();
            let images = app.texture_lru.used() + app.doc_preview_thumbs.used_bytes() as u64;
            let docs = app.doc_previews.used_bytes() + app.doc_preview_blobs.used_bytes();
            (messages, images, docs as u64)
        };
        let (messages, images, docs) = counters(self);
        let mib = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
        egui::Frame::none()
            .fill(pal.bg_elevated)
            .stroke(Stroke::new(1.0_f32, pal.border))
            .rounding(10.0)
            .inner_margin(Margin::same(12.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Bộ nhớ đệm hiện tại");
                    if active {
                        ui.colored_label(pal.accent_online, "• Đang bật");
                    }
                });
                egui::Grid::new("memory_caches")
                    .spacing(Vec2::new(18.0, 5.0))
                    .max_col_width((ui.available_width() - 112.0).max(90.0))
                    .show(ui, |ui| {
                        for (label, value) in [
                            ("Hội thoại khác", format!("{messages} tin")),
                            ("Ảnh và nhãn dán", format!("{:.1} MiB", mib(images))),
                            ("Xem trước tài liệu", format!("{:.1} MiB", mib(docs))),
                        ] {
                            ui.label(label);
                            ui.colored_label(pal.primary_hover, value);
                            ui.end_row();
                        }
                    });
                ui.small("Số liệu gồm cả bộ nhớ đồ họa, không phải tổng RAM của Rusla.");
            });
        ui.add_space(3.0);
        ui.label(format!(
            "Với hội thoại đã đọc, Rusla giữ {SAVER_MESSAGES} tin gần nhất và tải lại tin cũ từ máy khi bạn mở chat. Hội thoại đang xem và bản nháp được giữ nguyên."
        ));
        ui.label(format!(
            "Bộ đệm ảnh có thể vượt mức {:.0} MiB để giữ ảnh đang hiển thị.",
            mib(SAVER_TEXTURE_BYTES)
        ));
        ui.label("Video nền dùng ít RAM hơn nhưng có thể tốn thêm CPU. Khi thu nhỏ, Rusla đóng trình phát. Mở lại cửa sổ sẽ phát từ đầu.");
        ui.add_space(3.0);
        let label = if active {
            "Dọn ngay"
        } else {
            "Bật và dọn ngay"
        };
        if primary(ui, label, pal) {
            if !active {
                self.mods.profile.enabled.insert(Builtin::MemorySaver);
                self.save_mods();
            }
            self.clear_idle_caches();
            let (kept, kept_images, kept_docs) = counters(self);
            let bytes = images + docs - kept_images - kept_docs;
            self.mods.panel.info(if kept == messages && bytes == 0 {
                "Không có bộ nhớ đệm nào cần dọn thêm.".to_owned()
            } else {
                format!(
                    "Đã dọn {} tin đã lưu và {:.1} MiB ảnh, tài liệu khỏi bộ đệm.",
                    messages - kept,
                    mib(bytes)
                )
            });
            ui.ctx().request_repaint();
        }
    }

    fn render_mod_editor(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let Some(mut editor) = self.mods.panel.editor.take() else {
            return;
        };
        let heading = match &editor {
            Editor::Options(kind, _) | Editor::Tools { kind, .. } => builtin_info(*kind).0,
            Editor::Note { .. } => "Ghi chú riêng",
            Editor::Script {
                original: Some(_), ..
            } => "Sửa plugin",
            Editor::Script { .. } => "Tạo hoặc cài plugin",
        };
        let back = ui
            .horizontal_wrapped(|ui| {
                let back = ui.button("‹  Tất cả plugin").clicked();
                ui.label(
                    RichText::new(heading)
                        .size(16.0)
                        .strong()
                        .color(pal.text_primary),
                );
                back
            })
            .inner;
        if back {
            self.back_from_mod_editor();
            return;
        }
        let mut saved = false;
        match &mut editor {
            Editor::Tools {
                kind,
                options,
                dark,
                background,
            } => {
                if let Some(action) =
                    tools::edit_options(ui, *kind, options, dark, background.as_deref_mut(), pal)
                {
                    self.mods.panel.status = None;
                    self.mods.panel.pick_theme(ui.ctx(), action);
                }
                ui.add_space(6.0);
                let active = self.mods.profile.on(*kind);
                let ready = background.as_ref().is_none_or(|bg| bg.ready());
                ui.add_enabled_ui(ready, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if !active && primary(ui, "Lưu và bật", pal) {
                            self.mods.profile.enabled.insert(*kind);
                            saved = true;
                        }
                        saved |= if active {
                            primary(ui, "Lưu thay đổi", pal)
                        } else {
                            ui.button("Lưu khi đang tắt").clicked()
                        };
                    })
                });
                if saved {
                    self.mods.profile.tools = *options;
                    if let Some(bg) = background.take() {
                        self.mods.profile.background = bg.settings;
                        self.mods.wallpaper = bg.preview;
                    }
                    self.theme_dirty |= *kind == Builtin::ThemeEngine;
                    ui.ctx().request_repaint();
                }
            }
            Editor::Options(kind, text) => {
                if *kind == Builtin::QuickCommands {
                    ui.label(
                        "Nhấn phím gửi một lần để xem kết quả trong bản nháp, lần nữa để gửi.",
                    );
                    for (example, help) in [
                        ("/avatar", "Đính kèm ảnh đại diện của bạn"),
                        ("/avatar @tên", "Chọn người trong hội thoại"),
                        ("/math (120 + 30) × 15%", "Tính toán: + − × ÷ ^ %"),
                        ("/chia 350000 3", "Chia tiền cho 3 người"),
                    ] {
                        ui.horizontal_wrapped(|ui| {
                            ui.colored_label(pal.primary_hover, example);
                            ui.small(help);
                        });
                    }
                    ui.add_space(5.0);
                    ui.strong("Mẫu câu của bạn");
                    ui.small(
                        "Mỗi dòng một mẫu: /lenh = Nội dung. Để trống nếu chỉ dùng lệnh có sẵn.",
                    );
                    ui.add(
                        egui::TextEdit::multiline(text)
                            .id_salt(kind.id())
                            .desired_rows(7)
                            .char_limit(16_384)
                            .desired_width(f32::INFINITY),
                    );
                    let active = self.mods.profile.on(*kind);
                    let mut enable = false;
                    let save = ui
                        .horizontal_wrapped(|ui| {
                            if active {
                                primary(ui, "Lưu thay đổi", pal)
                            } else {
                                enable = primary(ui, "Lưu và bật", pal);
                                ui.button("Lưu khi đang tắt").clicked() || enable
                            }
                        })
                        .inner;
                    if save {
                        match self.mods.profile.set_commands(text) {
                            Ok(()) => {
                                if enable {
                                    self.mods.profile.enabled.insert(*kind);
                                }
                                saved = true;
                            }
                            Err(reason) => self.mods.panel.error(reason),
                        }
                    }
                } else if *kind == Builtin::MemorySaver {
                    self.render_memory_saver(ui, pal);
                } else if *kind == Builtin::StreamerMode {
                    ui.label("Nhấn Ctrl + Shift + S để che hoặc hiện lại cửa sổ Rusla. Khi đang che, tin đến vẫn được tính là chưa đọc và plugin tự tạo tạm dừng.");
                    if primary(ui, "Che ngay", pal) {
                        self.set_streaming(ui.ctx(), true);
                        return;
                    }
                } else {
                    ui.label("Bật plugin, nhấp phải vào ảnh đại diện và chọn Ghi chú riêng. Chỉ bạn thấy nội dung này trên máy.");
                    if self.mods.profile.on(*kind) {
                        if ui.button("Mở cho hội thoại đang chọn").clicked() {
                            self.open_personal_note(self.selected_thread_index);
                            if self.mods.panel.editor.is_some() {
                                return;
                            }
                            self.mods
                                .panel
                                .error("Hãy chọn một hội thoại đã mở khóa.".into());
                        }
                    } else if primary(ui, "Bật plugin", pal) {
                        self.mods.profile.enabled.insert(*kind);
                        self.save_mods();
                    }
                }
            }
            Editor::Note { key, text } => {
                let Some(t) = self.threads.iter().find(|t| {
                    chat_key(&t.id, t.is_group) == *key
                        && !self.is_thread_hidden_locked(&t.id, t.presentation.hidden)
                }) else {
                    self.back_from_mod_editor();
                    return;
                };
                ui.label(RichText::new(&t.name).color(pal.primary_hover).strong());
                ui.small("Chỉ lưu trên máy này. Xóa hết nội dung rồi lưu để bỏ ghi chú.");
                ui.add(
                    egui::TextEdit::multiline(text)
                        .id_salt(("note", &*key))
                        .desired_width(f32::INFINITY)
                        .desired_rows(7)
                        .char_limit(2048)
                        .hint_text("Nhập ghi chú…"),
                );
                if primary(ui, "Lưu", pal) {
                    if text.trim().is_empty() {
                        self.mods.profile.notes.remove(key);
                    } else {
                        self.mods
                            .profile
                            .notes
                            .insert(key.clone(), text.trim().to_owned());
                    }
                    self.save_mods();
                    self.settings_modal_open = false;
                    self.mods.panel.status = None;
                    return;
                }
            }
            Editor::Script {
                original,
                plugin,
                sample,
            } => {
                let editing = original.is_some();
                ui.spacing_mut().item_spacing.y = 4.0;
                if !editing {
                    let mut template = None;
                    ui.horizontal_wrapped(|ui| {
                        ui.small("Thay bằng mẫu:");
                        if ui.button("Viết hoa").clicked() {
                            template = Some(false);
                        }
                        if ui.button("Nhắc họp").clicked() {
                            template = Some(true);
                        }
                    });
                    if let Some(message) = template {
                        self.mods.panel.template(message);
                        return;
                    }
                }
                ui.push_id(("script", &*original), |ui| {
                    edit_script(ui, plugin, sample, editing)
                });
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!self.mods.safe_mode, egui::Button::new("Chạy thử"))
                        .clicked()
                    {
                        let (plugin, sample) = (plugin.clone(), sample.clone());
                        self.mods.panel.run(ui.ctx(), "Đang chạy thử…", move || {
                            crate::mods::preview(&plugin, &sample).map(PanelResult::Preview)
                        });
                    }
                    if primary(
                        ui,
                        if editing {
                            "Lưu plugin"
                        } else {
                            "Cài plugin"
                        },
                        pal,
                    ) {
                        let (plugin, original) = (plugin.clone(), original.clone());
                        self.mods
                            .panel
                            .run(ui.ctx(), "Đang kiểm tra plugin…", move || {
                                plugin.validate()?;
                                Ok(PanelResult::Validated(plugin, original))
                            });
                    }
                });
            }
        }
        if saved {
            self.save_mods();
            self.mods.panel.info("Đã lưu thay đổi.");
        } else {
            status(ui, pal, &self.mods.panel.status);
            if std::mem::take(&mut self.mods.panel.reveal_result) {
                ui.scroll_to_cursor(Some(Align::Max));
            }
            self.mods.panel.editor = Some(editor);
        }
    }
}
