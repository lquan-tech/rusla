//! Shared conversation actions for avatar shortcuts and search results.

use super::workspace::fit_text_to_width;
use super::*;

pub(super) enum ThreadCtxAction {
    TogglePin(String, bool, bool),
    ToggleArchive(String, bool, bool),
    SetLabel(String, Option<String>),
    ToggleUnread(String, bool, bool),
    SetMute(String, bool, Option<i64>, String),
    ToggleHide(String, bool, bool),
    OpenSchedule(usize),
    ChatMod(usize, bool),
    DeleteConv(usize, String, String, bool, String),
    LeaveGroup(usize, String, String),
    ReportConv(String),
    AssignFolder(String, String, bool),
}

impl ZaloGuiApp {
    pub(super) fn thread_is_pinned(&self, t: &Thread) -> bool {
        t.presentation.pinned
            || crate::chat::is_pinned_in_list(&t.id, t.is_group, &self.settings.pinned_threads)
    }

    pub(super) fn thread_context_menu(
        &self,
        row_resp: &egui::Response,
        i: usize,
        pal: &ThemePalette,
    ) -> Option<ThreadCtxAction> {
        let mut pending_ctx_action = None;
        row_resp.context_menu(|ui| {
            let t = &self.threads[i];
            let tid_cl = &t.id;
            let tname_cl = &t.name;
            let tgroup_cl = t.is_group;
            let now_unix = crate::login::unix_now() as i64;
            let is_user_pinned = self.thread_is_pinned(t);
            let is_muted =
                crate::unread::is_thread_muted(&self.settings.muted_threads, t, now_unix);
            let is_hidden = self.is_thread_hidden(tid_cl, t.presentation.hidden);
            let is_archived_now = self.is_thread_archived(tid_cl, tgroup_cl);
            let unread_now = self.unread_counts.get(tid_cl).copied().unwrap_or(0) > 0;
            let cur_label = self.settings.thread_labels.get(tid_cl);
            let can_group = self.can_group_person(t);
            style_context_menu(ui, pal, 224.0);

            let pin_label = if is_user_pinned {
                "Bỏ ghim hội thoại"
            } else {
                "Ghim hội thoại"
            };
            if context_menu_item(ui, Some(lucide::PIN), pin_label, pal, false).clicked() {
                pending_ctx_action = Some(ThreadCtxAction::TogglePin(
                    tid_cl.clone(),
                    tgroup_cl,
                    !is_user_pinned,
                ));
                ui.close_menu();
            }

            if !self.is_thread_hidden_locked(tid_cl, t.presentation.hidden) {
                for (kind, notes, icon, label) in [
                    (
                        crate::mods::Builtin::PersonalNotes,
                        true,
                        lucide::FILE_TEXT,
                        "Ghi chú riêng",
                    ),
                    (
                        crate::mods::Builtin::CustomColors,
                        false,
                        lucide::PAINTBRUSH,
                        "Màu hội thoại",
                    ),
                ] {
                    if self.mods.profile.on(kind)
                        && context_menu_item(ui, Some(icon), label, pal, false).clicked()
                    {
                        pending_ctx_action = Some(ThreadCtxAction::ChatMod(i, notes));
                        ui.close_menu();
                    }
                }
            }
            if self.settings.split_priority_inbox && !is_hidden {
                let archive_label = if is_archived_now {
                    "Chuyển sang mục Ưu tiên"
                } else {
                    "Chuyển sang mục Khác"
                };
                if context_menu_item(ui, Some(lucide::FOLDER_OPEN), archive_label, pal, false)
                    .clicked()
                {
                    pending_ctx_action = Some(ThreadCtxAction::ToggleArchive(
                        tid_cl.clone(),
                        tgroup_cl,
                        !is_archived_now,
                    ));
                    ui.close_menu();
                }
            }

            context_menu_divider(ui, pal);

            ui.menu_button(
                RichText::new(format!("{}  Phân loại", lucide::SLIDERS))
                    .size(12.5)
                    .color(pal.text_primary),
                |ui| {
                    style_context_menu(ui, pal, 156.0);
                    let categories = [
                        ("Khách hàng", Color32::from_rgb(239, 68, 68)),
                        ("Gia đình", Color32::from_rgb(34, 197, 94)),
                        ("Công việc", Color32::from_rgb(249, 115, 22)),
                        ("Bạn bè", Color32::from_rgb(168, 85, 247)),
                        ("Trả lời sau", Color32::from_rgb(234, 179, 8)),
                        ("Đồng nghiệp", Color32::from_rgb(59, 130, 246)),
                    ];
                    for (cat_name, dot_col) in categories {
                        let is_cur = cur_label.map(String::as_str) == Some(cat_name);
                        if context_menu_color_dot_item(ui, cat_name, dot_col, is_cur, pal).clicked()
                        {
                            let next_lbl = if is_cur {
                                None
                            } else {
                                Some(cat_name.to_string())
                            };
                            pending_ctx_action =
                                Some(ThreadCtxAction::SetLabel(tid_cl.clone(), next_lbl));
                            ui.close_menu();
                        }
                    }
                    if cur_label.is_some() {
                        context_menu_divider(ui, pal);
                        if context_menu_item(ui, Some(lucide::X), "Bỏ phân loại", pal, false)
                            .clicked()
                        {
                            pending_ctx_action =
                                Some(ThreadCtxAction::SetLabel(tid_cl.clone(), None));
                            ui.close_menu();
                        }
                    }
                },
            );

            if self
                .settings
                .chat_folders
                .iter()
                .any(|f| can_group || !f.on_rail)
            {
                ui.menu_button(
                    RichText::new(format!("{}  Sắp xếp thư mục", lucide::FOLDER_OPEN))
                        .size(12.5)
                        .color(pal.text_primary),
                    |ui| {
                        style_context_menu(ui, pal, 168.0);
                        for folder in self
                            .settings
                            .chat_folders
                            .iter()
                            .filter(|f| can_group || !f.on_rail)
                        {
                            let has = folder.contains(tid_cl);
                            let name = fit_text_to_width(
                                ui,
                                &folder.name,
                                &FontId::proportional(12.5),
                                133.0,
                            );
                            let txt = if has { format!("{name}  ✓") } else { name };
                            if context_menu_item(ui, None, &txt, pal, false)
                                .on_hover_text(if has {
                                    "Tách khỏi thư mục"
                                } else {
                                    "Thêm vào thư mục"
                                })
                                .clicked()
                            {
                                pending_ctx_action = Some(ThreadCtxAction::AssignFolder(
                                    tid_cl.clone(),
                                    folder.name.clone(),
                                    !has,
                                ));
                                ui.close_menu();
                            }
                        }
                    },
                );
            }
            let unread_label = if unread_now {
                "Đánh dấu đã đọc"
            } else {
                "Đánh dấu chưa đọc"
            };
            if context_menu_item(ui, Some(lucide::MESSAGE_SQUARE), unread_label, pal, false)
                .clicked()
            {
                pending_ctx_action = Some(ThreadCtxAction::ToggleUnread(
                    tid_cl.clone(),
                    tgroup_cl,
                    !unread_now,
                ));
                ui.close_menu();
            }

            context_menu_divider(ui, pal);

            if is_muted {
                if context_menu_item(ui, Some(lucide::BELL), "Mở lại thông báo", pal, false)
                    .clicked()
                {
                    pending_ctx_action = Some(ThreadCtxAction::SetMute(
                        tid_cl.clone(),
                        tgroup_cl,
                        None,
                        "Đã mở lại thông báo hội thoại".into(),
                    ));
                    ui.close_menu();
                }
            } else {
                ui.menu_button(
                    RichText::new(format!("{}  Tắt thông báo", lucide::BELL))
                        .size(12.5)
                        .color(pal.text_primary),
                    |ui| {
                        style_context_menu(ui, pal, 184.0);
                        let rem_today = 86_400 - (now_unix % 86_400);
                        let dur_8am = (rem_today + 8 * 3600) % 86_400;
                        let dur_8am = if dur_8am < 600 {
                            dur_8am + 86_400
                        } else {
                            dur_8am
                        };
                        let opts: [(&str, i64); 4] = [
                            ("Trong 1 giờ", 3600),
                            ("Trong 4 giờ", 14_400),
                            ("Cho đến 8:00 AM", dur_8am),
                            ("Cho đến khi được mở lại", -1),
                        ];
                        for (opt_label, dur_s) in opts {
                            if context_menu_item(ui, None, opt_label, pal, false).clicked() {
                                pending_ctx_action = Some(ThreadCtxAction::SetMute(
                                    tid_cl.clone(),
                                    tgroup_cl,
                                    Some(dur_s),
                                    format!("🔕 Đã tắt thông báo ({opt_label})"),
                                ));
                                ui.close_menu();
                            }
                        }
                    },
                );
            }

            let hide_label = if is_hidden {
                "Bỏ ẩn trò chuyện"
            } else {
                "Ẩn trò chuyện"
            };
            if context_menu_item(ui, Some(lucide::LOCK), hide_label, pal, false).clicked() {
                pending_ctx_action = Some(ThreadCtxAction::ToggleHide(
                    tid_cl.clone(),
                    tgroup_cl,
                    !is_hidden,
                ));
                ui.close_menu();
            }

            if !self.is_thread_hidden_locked(tid_cl, t.presentation.hidden)
                && context_menu_item(
                    ui,
                    Some(lucide::CLOCK),
                    "Hẹn giờ gửi tin nhắn / Nhắc hẹn",
                    pal,
                    false,
                )
                .clicked()
            {
                pending_ctx_action = Some(ThreadCtxAction::OpenSchedule(i));
                ui.close_menu();
            }

            context_menu_divider(ui, pal);

            if context_menu_item(ui, Some(lucide::TRASH_2), "Xóa hội thoại", pal, true).clicked()
            {
                pending_ctx_action = Some(ThreadCtxAction::DeleteConv(
                    i,
                    tid_cl.clone(),
                    tname_cl.clone(),
                    tgroup_cl,
                    t.messages.last().map(|m| m.id.clone()).unwrap_or_default(),
                ));
                ui.close_menu();
            }

            if tgroup_cl
                && context_menu_item(ui, Some(lucide::LOG_OUT), "Rời nhóm", pal, true).clicked()
            {
                pending_ctx_action = Some(ThreadCtxAction::LeaveGroup(
                    i,
                    tid_cl.clone(),
                    tname_cl.clone(),
                ));
                ui.close_menu();
            }

            context_menu_divider(ui, pal);

            if context_menu_item(ui, Some(lucide::BAN), "Báo xấu", pal, false).clicked() {
                pending_ctx_action = Some(ThreadCtxAction::ReportConv(tname_cl.clone()));
                ui.close_menu();
            }
        });
        pending_ctx_action
    }

    pub(super) fn apply_thread_action(&mut self, ctx: &egui::Context, act: ThreadCtxAction) {
        let now_unix = crate::login::unix_now() as i64;
        match act {
            ThreadCtxAction::ChatMod(index, notes) => self.open_chat_mod(index, notes),
            ThreadCtxAction::TogglePin(tid, is_group, pin) => {
                let pins = &mut self.settings.pinned_threads;
                if pin {
                    if !crate::chat::is_pinned_in_list(&tid, is_group, pins) {
                        pins.push(tid.clone());
                    }
                    self.show_toast("📌 Đã ghim hội thoại");
                } else {
                    pins.retain(|id| {
                        !crate::chat::is_pinned_in_list(&tid, is_group, std::slice::from_ref(id))
                    });
                    self.show_toast("Đã bỏ ghim hội thoại");
                }
                if let Some(th) = self
                    .threads
                    .iter_mut()
                    .find(|t| t.id == tid && t.is_group == is_group)
                {
                    th.presentation.pinned = pin;
                }
                self.settings.save();
                self.persist_threads_async();
                if let Some(tx) = WORKER_TX.get() {
                    let _ = tx.send(WorkerCmd::PinThread {
                        thread_id: tid,
                        is_group,
                        pin,
                    });
                }
            }
            ThreadCtxAction::ToggleArchive(tid, is_group, archive) => {
                let (previous_archived, op_seq) =
                    self.begin_archived_thread_toggle(&tid, is_group, archive);
                if archive {
                    self.show_toast("Đã chuyển sang mục Khác");
                } else {
                    self.show_toast("Đã chuyển sang mục Ưu tiên");
                }
                if let Some(tx) = WORKER_TX.get() {
                    let _ = tx.send(WorkerCmd::UpdateArchivedThread {
                        uin: self.user_uin.clone(),
                        activation_gen: crate::account_manager::account_epoch(),
                        thread_id: tid,
                        is_group,
                        archive,
                        previous_archived,
                        version: self.archived_state.version,
                        op_seq,
                    });
                }
            }
            ThreadCtxAction::SetLabel(tid, lbl_opt) => {
                if let Some(lbl) = lbl_opt {
                    self.settings.thread_labels.insert(tid, lbl.clone());
                    self.show_toast(format!("🏷️ Đã phân loại: {lbl}"));
                } else {
                    self.settings.thread_labels.remove(&tid);
                    self.show_toast("Đã bỏ thẻ phân loại");
                }
                self.settings.save();
            }
            ThreadCtxAction::AssignFolder(tid, fname, add) => {
                if folders::set_membership(&mut self.settings.chat_folders, &fname, &tid, add) {
                    self.save_folders();
                    let action = if add {
                        "Đã thêm vào"
                    } else {
                        "Đã tách khỏi"
                    };
                    self.show_toast(format!("{action} thư mục “{fname}”"));
                }
            }
            ThreadCtxAction::ToggleUnread(tid, is_group, unread) => {
                if unread {
                    self.unread_counts.insert(tid.clone(), 1);
                    self.show_toast("Đã đánh dấu chưa đọc");
                } else {
                    self.unread_counts.remove(&tid);
                    self.reaction_unread_counts.remove(&tid);
                }
                set_unread_title(ctx, self.unread_counts.values().sum());
                if let Some(tx) = WORKER_TX.get() {
                    let _ = tx.send(WorkerCmd::MarkThreadUnread {
                        thread_id: tid,
                        is_group,
                        unread,
                    });
                }
            }
            ThreadCtxAction::SetMute(tid, is_group, dur_opt, toast_txt) => {
                let (dur_sec, mute) = match dur_opt {
                    Some(-1) => {
                        crate::unread::set_muted_thread(
                            &mut self.settings.muted_threads,
                            &tid,
                            is_group,
                            -1,
                        );
                        (-1, true)
                    }
                    Some(d) => {
                        crate::unread::set_muted_thread(
                            &mut self.settings.muted_threads,
                            &tid,
                            is_group,
                            now_unix + d,
                        );
                        (d, true)
                    }
                    None => {
                        crate::unread::clear_muted_thread(
                            &mut self.settings.muted_threads,
                            &tid,
                            is_group,
                        );
                        (-1, false)
                    }
                };
                for th in self.threads.iter_mut().filter(|t| {
                    t.is_group == is_group && crate::unread::mute_key_matches(&tid, &t.id, is_group)
                }) {
                    th.presentation.muted = mute;
                    th.unread.muted = mute;
                    th.unread.muted_until = if mute && dur_sec > 0 {
                        Some(now_unix + dur_sec)
                    } else {
                        None
                    };
                    th.unread.settings_fresh = true;
                    th.unread.fresh = true;
                }
                self.settings.save();
                self.persist_threads_async();
                self.show_toast(toast_txt);
                if let Some(tx) = WORKER_TX.get() {
                    let _ = tx.send(WorkerCmd::MuteThread {
                        thread_id: tid,
                        is_group,
                        duration_sec: dur_sec,
                        mute,
                    });
                }
            }
            ThreadCtxAction::ToggleHide(tid, is_group, hide) => {
                let is_hidden_now = self
                    .threads
                    .iter()
                    .find(|t| t.id == tid)
                    .map(|t| t.presentation.hidden)
                    .unwrap_or(true);
                if !hide && self.is_thread_hidden_locked(&tid, is_hidden_now) {
                    self.open_hidden_pin_modal(HiddenPinAction::UnhideThread {
                        thread_id: tid,
                        is_group,
                    });
                } else {
                    self.apply_hide_thread(tid, is_group, hide);
                }
            }
            ThreadCtxAction::OpenSchedule(idx) => {
                self.switch_thread_with_draft(idx);
                self.schedule_modal_open = true;
            }
            ThreadCtxAction::DeleteConv(idx, tid, tname, is_group, last_msg_id) => {
                self.pending_delete_thread = Some((idx, tid, tname, is_group, last_msg_id));
            }
            ThreadCtxAction::LeaveGroup(idx, tid, tname) => {
                self.pending_leave_group = Some((idx, tid, tname));
            }
            ThreadCtxAction::ReportConv(tname) => {
                self.show_toast(format!(
                    "🚩 Đã gửi báo xấu hội thoại \"{tname}\" tới hệ thống Zalo"
                ));
            }
        }
    }
}
