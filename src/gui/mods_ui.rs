//! Desktop adapter for Rusla Mods. All script callbacks run outside the UI thread.

mod panel;
mod tools;

use super::*;
use crate::mods::{
    chat_key, Builtin, Command, Event, Output, Permission, Plugin, Profile, Runtime,
};
use std::sync::mpsc::TryRecvError;

#[derive(Default)]
pub(super) struct ModsUi {
    account: String,
    epoch: u64,
    pub(super) profile: Profile,
    safe_mode: bool,
    runtime: Option<Runtime>,
    live_since_ms: Option<i64>,
    pending: Option<PendingDraft>,
    command_finished: bool,
    local_drafts: HashMap<Id, Id>,
    errors: HashMap<String, String>,
    panel: panel::Panel,
}

struct PendingDraft {
    id: String,
    chat: String,
    original: String,
}

impl ModsUi {
    pub(super) fn suspend(&mut self) {
        self.runtime = None;
        self.pending = None;
        self.live_since_ms = None;
        self.panel = panel::Panel::default();
    }

    pub(super) fn streaming(&self) -> bool {
        self.profile.on(Builtin::StreamerMode)
    }

    fn reload(&mut self, ctx: &egui::Context) {
        self.pending = None;
        self.runtime = None;
        self.live_since_ms = Some(crate::login::unix_now().saturating_mul(1000));
        if self.streaming() || self.safe_mode {
            return;
        }
        let plugins: Vec<_> = self.profile.enabled_scripts(false).cloned().collect();
        if !plugins.is_empty() {
            let wake = ctx.clone();
            match Runtime::start(plugins, move || wake.request_repaint()) {
                Ok(runtime) => self.runtime = Some(runtime),
                Err(reason) => self.panel.error(reason),
            }
        }
    }

    pub(super) fn on_live(
        &self,
        incoming: &Thread,
        previous: Option<(&Thread, &HashSet<String>)>,
        settings: &AppSettings,
        alerts: &mut Vec<String>,
    ) {
        let Some(since) = self.live_since_ms else {
            return;
        };
        if self.streaming()
            || !settings.enable_notifications
            || (!self.profile.on(Builtin::KeywordAlert) && self.runtime.is_none())
            || incoming.presentation.hidden
            || settings.hidden_threads.contains(&incoming.id)
            || previous.is_some_and(|(t, _)| t.presentation.hidden)
        {
            return;
        }
        let notices = self.runtime.as_ref().filter(|_| {
            self.profile
                .enabled_scripts(self.safe_mode)
                .any(|p| p.permissions.contains(&Permission::Messages))
        });
        if notices.is_none() && !self.profile.on(Builtin::KeywordAlert) {
            return;
        }
        let thread = previous.map_or(incoming, |(t, _)| t);
        let seen = thread.unread.last_seen_id.as_deref().unwrap_or("");
        let mut delivered = HashSet::new();
        // The live poll may contain an initial snapshot or repeat a WebSocket delivery.
        for msg in incoming.messages.iter().rev().take(32).rev() {
            if msg.text.is_empty()
                || crate::clock::normalize_ts_ms(msg.ts) < since
                || !tray_unread_message(msg, seen)
                || previous.is_some_and(|(_, ids)| ids.contains(&msg.id))
                || !delivered.insert(&msg.id)
            {
                continue;
            }
            if let Some(word) = self.profile.keyword(&msg.text) {
                alerts.push(format!(
                    "Từ khóa “{word}” · {}",
                    truncate_chars(&thread.name, 48)
                ));
            }
            if let Some(runtime) = notices {
                runtime.submit(Event::Message {
                    chat: chat_key(&thread.id, thread.is_group),
                    text: msg.text.chars().take(4096).collect(),
                });
            }
        }
    }

    pub(super) fn chat_color(&self, id: &str, group: bool, pal: &ThemePalette) -> Option<Color32> {
        if !self.profile.on(Builtin::CustomColors) {
            return None;
        }
        let &[r, g, b] = self.profile.colors.get(&chat_key(id, group))?;
        let mut color = Color32::from_rgb(r, g, b);
        for _ in 0..6 {
            if contrast_ratio(color, pal.bg_elevated) >= 4.0 {
                break;
            }
            color = color.lerp_to_gamma(pal.text_primary, 0.25);
        }
        Some(color)
    }

    pub(super) fn has_note(&self, id: &str, group: bool) -> bool {
        self.profile.on(Builtin::PersonalNotes)
            && self.profile.notes.contains_key(&chat_key(id, group))
    }

    pub(super) fn matches_command(&self, text: &str) -> bool {
        self.profile.command(text, self.safe_mode).is_some()
    }

    // Untouched plugin drafts must not trigger link lookups or sticker searches.
    pub(super) fn is_local_draft(&mut self, composer: Id, text: &str) -> bool {
        let Some(mark) = self.local_drafts.get(&composer) else {
            return false;
        };
        if *mark == Id::new(text) {
            return true;
        }
        self.local_drafts.remove(&composer);
        false
    }

    pub(super) fn bubble_palette(&self, msg: &ChatMessage, mut pal: ThemePalette) -> ThemePalette {
        if !msg.is_outgoing && self.profile.keyword(&msg.text).is_some() {
            pal.bubble_in_bg = pal.bg_chat_canvas.lerp_to_gamma(pal.warning, 0.16);
            pal.bubble_in_border = pal.warning;
            pal.bubble_in_text = pal.text_primary;
            pal.bubble_in_meta = pal.text_secondary;
        }
        pal
    }

    pub(super) fn command_hint(&self, text: &str) -> Vec<String> {
        let Some(prefix) = text.trim_start().strip_prefix('/') else {
            return Vec::new();
        };
        if let Some((name, _)) = prefix.split_once(char::is_whitespace) {
            return if self.matches_command(text) {
                vec![name.to_owned()]
            } else {
                Vec::new()
            };
        }
        self.profile
            .command_names(self.safe_mode)
            .filter(|name| name.starts_with(prefix))
            .take(5)
            .map(str::to_owned)
            .collect()
    }
}

impl ZaloGuiApp {
    pub(super) fn sync_mod_account(&mut self, ctx: &egui::Context) {
        let active = if self.is_logged_in && crate::account_manager::is_safe_uin(&self.user_uin) {
            &self.user_uin[..]
        } else {
            ""
        };
        if self.mods.account != active || self.mods.epoch != self.active_account_epoch {
            if !self.mods.account.is_empty() {
                self.toast_notice = None;
                self.toast_reveal_path = None;
            }
            let profile: Profile = self
                .settings
                .mods_by_uin
                .get(active)
                .and_then(|v| serde_json::from_value(v.clone()).ok())
                .unwrap_or_default();
            self.theme_dirty |=
                self.mods.profile.on(Builtin::ThemeEngine) || profile.on(Builtin::ThemeEngine);
            self.mods = ModsUi {
                account: active.to_owned(),
                epoch: self.active_account_epoch,
                safe_mode: std::env::args_os().any(|a| a == "--safe-mode"),
                profile,
                ..Default::default()
            };
        }
        if self.account_switch_in_flight {
            self.mods.suspend();
        } else if self.mods.live_since_ms.is_none() && !self.app_locked && !active.is_empty() {
            self.mods.reload(ctx);
        }
    }

    fn save_mods(&mut self) {
        if self.mods.account.is_empty() || self.mods.account != self.user_uin {
            return;
        }
        if let Ok(profile) = serde_json::to_value(&self.mods.profile) {
            self.settings
                .mods_by_uin
                .insert(self.mods.account.clone(), profile);
            self.settings.save();
        }
    }

    fn set_streaming(&mut self, ctx: &egui::Context, active: bool) {
        if active {
            self.mods.profile.enabled.insert(Builtin::StreamerMode);
        } else {
            self.mods.profile.enabled.remove(&Builtin::StreamerMode);
        }
        self.mods.suspend();
        self.settings_modal_open = false;
        self.close_chat_picker();
        self.profile_menu_open = false;
        self.incoming_popup = None;
        self.toast_notice = None;
        self.toast_reveal_path = None;
        ctx.memory_mut(|m| {
            m.close_popup();
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
        self.save_mods();
        ctx.request_repaint();
    }

    pub(super) fn handle_streamer_shortcut(&mut self, ctx: &egui::Context) {
        if !self.app_locked
            && !self.account_switch_in_flight
            && !self.mods.account.is_empty()
            && ctx.input_mut(|i| {
                let pressed = i.events.iter().any(|event| {
                    matches!(
                        event,
                        egui::Event::Key {
                            key: Key::S,
                            pressed: true,
                            repeat: false,
                            ..
                        }
                    )
                });
                pressed && i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, Key::S)
            })
        {
            self.set_streaming(ctx, !self.mods.streaming());
        }
    }

    pub(super) fn render_streamer_screen(&mut self, ctx: &egui::Context, pal: &ThemePalette) {
        self.incoming_popup = None;
        self.toast_notice = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.bg_chat_canvas))
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() * 0.5 - 100.0).max(8.0));
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(60.0), Sense::hover());
                    ui.painter()
                        .circle_filled(r.center(), 30.0, pal.soft_tint(pal.primary));
                    draw_lucide_icon(
                        ui.painter(),
                        r.center(),
                        lucide::SHIELD_CHECK,
                        30.0,
                        pal.primary_hover,
                    );
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new("Đang ẩn trò chuyện")
                            .size(20.0)
                            .strong()
                            .color(pal.text_primary),
                    );
                    ui.label(RichText::new("Rusla Mods  ·  StreamerMode").color(pal.text_muted));
                    ui.add_space(18.0);
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Hiện lại trò chuyện").color(pal.primary_fg),
                            )
                            .min_size(Vec2::new(180.0, 36.0))
                            .fill(pal.primary)
                            .rounding(9.0),
                        )
                        .clicked()
                    {
                        self.set_streaming(ctx, false);
                    }
                    ui.small("Ctrl + Shift + S");
                });
            });
    }

    pub(super) fn receive_mod_outputs(&mut self, ctx: &egui::Context) {
        self.mods.command_finished = false;
        self.receive_mod_editor_result(ctx);
        while let Some(runtime) = &self.mods.runtime {
            match runtime.try_next() {
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.mods.runtime = None;
                    self.mods.pending = None;
                    self.mods
                        .panel
                        .error("Trình chạy đã dừng. Hãy tắt rồi bật lại plugin.".into());
                }
                Ok(Output::Notice { id, chat, text }) => {
                    if self.settings.enable_notifications
                        && self.threads.iter().any(|t| {
                            chat_key(&t.id, t.is_group) == chat
                                && !self.is_thread_hidden(&t.id, t.presentation.hidden)
                                && !crate::unread::is_thread_muted(
                                    &self.settings.muted_threads,
                                    t,
                                    crate::login::unix_now(),
                                )
                        })
                    {
                        self.show_toast(format!("Plugin · {id} — {text}"));
                    }
                }
                Ok(Output::Draft { id, text }) => {
                    let Some(pending) = self.mods.pending.take() else {
                        continue;
                    };
                    if pending.id == id
                        && self.input_message == pending.original
                        && self
                            .threads
                            .get(self.selected_thread_index)
                            .is_some_and(|t| {
                                chat_key(&t.id, t.is_group) == pending.chat
                                    && !self.is_thread_hidden_locked(&t.id, t.presentation.hidden)
                            })
                    {
                        self.replace_mod_draft(ctx, text);
                        self.mods.command_finished = true;
                    }
                }
                Ok(Output::Error {
                    id,
                    reason,
                    disabled,
                    command,
                }) => {
                    if (command || disabled)
                        && self.mods.pending.as_ref().is_some_and(|p| p.id == id)
                    {
                        self.mods.pending = None;
                        self.mods.command_finished = true;
                    }
                    let status = if disabled {
                        if let Some(plugin) = self
                            .mods
                            .profile
                            .plugins
                            .iter_mut()
                            .find(|p| p.plugin.id == id)
                        {
                            plugin.enabled = false;
                            self.save_mods();
                        }
                        format!("Đã tắt plugin {id} do lỗi. {reason}")
                    } else {
                        format!("Lỗi plugin {id}: {reason}")
                    };
                    if disabled || command {
                        self.show_toast(&status);
                    }
                    self.mods.errors.insert(id, status);
                }
            }
        }
    }

    fn replace_mod_draft(&mut self, ctx: &egui::Context, text: String) {
        let Some(thread) = self.threads.get(self.selected_thread_index) else {
            return;
        };
        let id = self.composer_input_id(&thread.id, thread.is_group);
        self.mods.local_drafts.insert(id, Id::new(text.as_str()));
        self.input_message = text;
        ensure_cjk_font(ctx, std::iter::once(self.input_message.as_str()));
        if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
            let cursor = egui::text::CCursor::new(self.input_message.chars().count());
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
            state.store(ctx, id);
        }
        self.composer_focus_pending = !self.chat_dialog_open() && self.chat_picker.is_none();
        ctx.request_repaint();
    }

    pub(super) fn expand_mod_command(
        &mut self,
        ctx: &egui::Context,
        tid: &str,
        group: bool,
    ) -> bool {
        if self.mods.command_finished {
            return true;
        }
        let Some(command) = self
            .mods
            .profile
            .command(&self.input_message, self.mods.safe_mode)
        else {
            return false;
        };
        match command {
            Command::Template(text) => self.replace_mod_draft(ctx, text.to_owned()),
            Command::Script { id, args } => {
                if self.mods.pending.is_some() {
                    return true;
                }
                if args.len() > crate::mods::MAX_DRAFT {
                    self.show_toast("Tham số lệnh tối đa 4096 byte.");
                    return true;
                }
                let event = Event::Command {
                    id: id.to_owned(),
                    args: args.to_owned(),
                };
                if self
                    .mods
                    .runtime
                    .as_ref()
                    .is_some_and(|rt| rt.submit(event))
                {
                    self.mods.pending = Some(PendingDraft {
                        id: id.to_owned(),
                        chat: chat_key(tid, group),
                        original: self.input_message.clone(),
                    });
                } else {
                    self.show_toast("Plugin chưa sẵn sàng. Hãy thử lại.");
                }
            }
        }
        true
    }

    pub(super) fn render_mod_commands(
        &mut self,
        ui: &mut egui::Ui,
        names: &[String],
        pal: &ThemePalette,
    ) {
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), 32.0),
            Layout::left_to_right(Align::Center),
            |ui| {
                ui.add_space(8.0);
                for name in names {
                    let label = format!("/{name}");
                    let font = FontId::new(12.5, font_family_semibold());
                    let width = ui.fonts(|f| {
                        f.layout_no_wrap(label.clone(), font.clone(), pal.primary_hover)
                            .size()
                            .x
                    }) + 20.0;
                    if ui.available_width() < width {
                        break;
                    }
                    let button = egui::Button::new(
                        RichText::new(&label).font(font).color(pal.primary_hover),
                    )
                    .rounding(8.0)
                    .min_size(Vec2::new(width, 25.0))
                    .fill(pal.soft_tint(pal.primary));
                    if ui
                        .add(button)
                        .on_hover_text("Điền lệnh vào ô soạn tin")
                        .clicked()
                    {
                        let args = self
                            .input_message
                            .trim_start()
                            .split_once(char::is_whitespace)
                            .map_or("", |(_, args)| args);
                        let draft = if args.is_empty() {
                            label
                        } else {
                            format!("{label} {args}")
                        };
                        self.replace_mod_draft(ui.ctx(), draft);
                    }
                }
                if ui.available_width() > 175.0 {
                    let hint = if self.mods.pending.is_some() {
                        "Đang tạo bản nháp…"
                    } else if !self.mods.matches_command(&self.input_message) {
                        "Chọn lệnh để điền"
                    } else if self.settings.send_message_key == "cmd_enter" {
                        "Ctrl + Enter để tạo bản nháp"
                    } else {
                        "Enter để tạo bản nháp"
                    };
                    ui.label(RichText::new(hint).size(11.5).color(pal.text_muted));
                }
            },
        );
    }
}
