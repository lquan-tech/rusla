//! Conversation shortcuts and local drag-and-drop folders.

use super::folders::Shortcut;
use super::workspace::{fit_text_to_width, rail_indicator};
use super::*;

struct DraggedPerson {
    account: String,
    id: String,
    name: String,
}

pub(super) enum DropTarget<'a> {
    Person(&'a Thread),
    Folder(&'a ChatFolder),
}

pub(super) enum RailDrop {
    Group(String, String),
    Add(String, String),
}

impl ZaloGuiApp {
    pub(super) fn can_group_person(&self, t: &Thread) -> bool {
        !t.is_group
            && !t.id.is_empty()
            && t.id != "0"
            && t.id != self.user_uin
            && !self.is_thread_hidden(&t.id, t.presentation.hidden)
            && !self.is_thread_archived(&t.id, false)
            && !crate::chat::is_cloud_thread(t, &self.send2me_id)
            && !crate::chat::is_oa_or_system_thread(t)
            && (t.presentation.is_friend == Some(true)
                || !crate::chat::is_in_stranger_box(
                    t,
                    &self.friend_ids,
                    &self.send2me_id,
                    &self.user_uin,
                    false,
                ))
    }

    pub(super) fn active_rail_folder(&self) -> Option<&ChatFolder> {
        let name = &self.settings.active_chat_folder;
        self.settings
            .chat_folders
            .iter()
            .find(|f| f.on_rail && f.name == *name)
    }

    pub(super) fn save_folders(&mut self) {
        if !self
            .settings
            .chat_folders
            .iter()
            .any(|f| f.name == self.settings.active_chat_folder)
        {
            self.settings.active_chat_folder.clear();
        }
        self.thread_list_cache = None;
        self.settings.save();
    }

    pub(super) fn render_rail_header(&mut self, ui: &mut egui::Ui, pal: &ThemePalette) {
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
        let (manage, exit) = rect.split_left_right_at_x(rect.right() - 24.0);
        let edit = ui.interact(manage, ui.id().with("manage_folder"), Sense::click());
        let close = ui.interact(exit, ui.id().with("exit_folder"), Sense::click());
        let name = &self.settings.active_chat_folder;
        draw_lucide_icon(
            ui.painter(),
            rect.left_center() + Vec2::new(13.0, 0.0),
            lucide::FOLDER_OPEN,
            17.0,
            pal.primary_hover,
        );
        let font = FontId::new(14.0, font_family_semibold());
        ui.painter().text(
            rect.left_center() + Vec2::new(30.0, 0.0),
            egui::Align2::LEFT_CENTER,
            fit_text_to_width(ui, name, &font, manage.width() - 62.0),
            font,
            pal.text_primary,
        );
        draw_lucide_icon(
            ui.painter(),
            manage.right_center() - Vec2::new(16.0, 0.0),
            lucide::SETTINGS,
            15.0,
            if edit.hovered() {
                pal.primary_hover
            } else {
                pal.text_secondary
            },
        );
        draw_lucide_icon(
            ui.painter(),
            exit.center(),
            lucide::X,
            15.0,
            if close.hovered() {
                pal.text_primary
            } else {
                pal.text_secondary
            },
        );
        if edit
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(format!("Quản lý “{name}”"))
            .clicked()
        {
            self.close_chat_picker();
            self.folder_modal_open = true;
        }
        if close
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Đóng thư mục (Esc)")
            .clicked()
        {
            self.close_chat_picker();
        }
    }

    pub(super) fn shortcut_drag(
        &self,
        ui: &egui::Ui,
        resp: &egui::Response,
        target: DropTarget<'_>,
        pal: &ThemePalette,
    ) -> Option<RailDrop> {
        if let DropTarget::Person(t) = target {
            if resp.drag_started_by(egui::PointerButton::Primary) {
                resp.dnd_set_drag_payload(DraggedPerson {
                    account: self.user_uin.clone(),
                    id: t.id.clone(),
                    name: t.name.clone(),
                });
            }
        }
        let dragged = resp.dnd_hover_payload::<DraggedPerson>()?;
        if dragged.account != self.user_uin
            || self.account_switch_in_flight
            || ui.input(|i| i.key_pressed(Key::Escape))
        {
            return None;
        }
        let (person, folder) = match target {
            DropTarget::Person(t) if t.id == dragged.id => return None,
            DropTarget::Person(t) => (
                Some(t),
                folders::rail_folder_for(&self.settings.chat_folders, &t.id),
            ),
            DropTarget::Folder(f) => (None, Some(f)),
        };
        let (action, hint) = if let Some(f) = folder {
            if f.contains(&dragged.id) {
                return None;
            }
            (
                RailDrop::Add(dragged.id.clone(), f.name.clone()),
                format!("Thêm vào {}", f.name),
            )
        } else {
            let t = person?;
            (
                RailDrop::Group(dragged.id.clone(), t.id.clone()),
                format!("Gộp với {}", t.name),
            )
        };
        ui.painter().rect_stroke(
            resp.rect.expand(1.0),
            11.0,
            Stroke::new(2.5_f32, pal.accent_online),
        );
        rail_hint(
            ui,
            resp.rect,
            pal,
            &hint,
            &format!("Đang kéo: {}", dragged.name),
        );
        resp.dnd_release_payload::<DraggedPerson>().map(|_| action)
    }

    pub(super) fn handle_rail_drop(&mut self, ctx: &egui::Context, drop: RailDrop) {
        let source = match &drop {
            RailDrop::Group(id, _) | RailDrop::Add(id, _) => id,
        };
        if !self
            .threads
            .iter()
            .any(|t| t.id == *source && self.can_group_person(t))
        {
            return;
        }
        let folders = &mut self.settings.chat_folders;
        let name = match drop {
            RailDrop::Group(from, to) => {
                ctx.data_mut(|d| {
                    d.insert_temp(Id::new(("conversation_rail", &self.user_uin)), true)
                });
                folders::group_people(folders, &from, &to)
            }
            RailDrop::Add(id, name) => {
                folders::set_membership(folders, &name, &id, true).then_some(name)
            }
        };
        if let Some(name) = name {
            self.close_chat_picker();
            self.save_folders();
            self.show_toast(format!("Đã gộp vào “{name}” · Nhấp chuột phải để quản lý"));
        }
    }

    pub(super) fn render_rail_shortcuts(
        &mut self,
        ui: &mut egui::Ui,
        pal: &ThemePalette,
        side: f32,
        gap: f32,
        bottom_h: f32,
    ) -> Option<usize> {
        let items = folders::shortcuts(
            &self.settings.chat_folders,
            self.threads.iter().enumerate().filter(|(_, t)| {
                if t.is_group {
                    !self.is_thread_hidden(&t.id, t.presentation.hidden)
                        && !self.is_thread_archived(&t.id, true)
                } else {
                    self.can_group_person(t)
                }
            }),
        );
        if items.is_empty() {
            return None;
        }
        ui.add_space(gap);
        let (line, _) = ui.allocate_exact_size(Vec2::new(30.0, 2.0), Sense::hover());
        ui.painter().rect_filled(line, 1.0, pal.border);
        ui.add_space(gap);
        let height = (ui.available_height() - bottom_h - 4.0).max(0.0);
        let mut clicked = None;
        let mut open_folder = None;
        let mut pending_drop = None;
        let mut pending_action = None;
        let in_chat = !self.feed_modal_open && !self.contacts_view_open;
        let show_selection = in_chat && self.chat_picker.is_none();
        let show_hints = !ui.input(|i| i.pointer.any_down() || i.pointer.any_released());
        ui.spacing_mut().scroll.floating = true;
        let scroll_id = Id::new(("conversation_rail", &self.user_uin));
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt(scroll_id)
            .drag_to_scroll(false)
            .min_scrolled_height(0.0)
            .max_height(height)
            .auto_shrink([false, false]);
        if ui.data_mut(|d| d.remove_temp::<bool>(scroll_id)).is_some() {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll.show_rows(ui, side + gap, items.len(), |ui, rows| {
            scroll_while_dragging(ui);
            for row in rows {
                let item = &items[row];
                let (id, sense) = match item {
                    Shortcut::Chat(i) => {
                        let t = &self.threads[*i];
                        let sense = if t.is_group {
                            Sense::click()
                        } else {
                            Sense::click_and_drag()
                        };
                        (ui.make_persistent_id(("chat", &t.id)), sense)
                    }
                    Shortcut::Folder { index, .. } => (
                        ui.make_persistent_id(("folder", &self.settings.chat_folders[*index].name)),
                        Sense::click(),
                    ),
                };
                let (_, slot) = ui.allocate_space(Vec2::new(side, side + gap));
                let rect = Rect::from_center_size(slot.center(), Vec2::splat(side));
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                let resp = ui
                    .interact(rect, id, sense)
                    .on_hover_cursor(CursorIcon::PointingHand);
                match item {
                    Shortcut::Chat(i) => {
                        let t = &self.threads[*i];
                        let selected = show_selection && self.selected_thread_index == *i;
                        let unread = self.unread_counts.get(&t.id).copied().unwrap_or(0);
                        rail_indicator(ui, rect, selected, unread > 0 || resp.hovered(), pal);
                        let radius = side * 0.45;
                        paint_user_avatar(
                            ui.painter(),
                            rect.center(),
                            radius,
                            &t.name,
                            t.is_group,
                            t.avatar.as_deref(),
                            &self.sticker_textures,
                            &mut self.loading_stickers,
                        );
                        let custom_color = self.mods.chat_color(&t.id, t.is_group, pal);
                        if selected || resp.hovered() || custom_color.is_some() {
                            ui.painter().circle_stroke(
                                rect.center(),
                                radius + 1.5,
                                Stroke::new(2.0_f32, custom_color.unwrap_or(pal.primary_hover)),
                            );
                        }
                        let dot = rect.center() + Vec2::splat(radius * 0.72);
                        if unread > 0 {
                            paint_badge(ui, pal, rect, unread);
                        } else if t.is_group {
                            ui.painter().circle_filled(dot, 7.5, pal.bg_app);
                            ui.painter().text(
                                dot,
                                egui::Align2::CENTER_CENTER,
                                "#",
                                FontId::new(11.0, font_family_semibold()),
                                pal.text_secondary,
                            );
                        } else if self
                            .user_online_map
                            .get(&t.id)
                            .is_some_and(|(online, _)| *online)
                        {
                            ui.painter().circle_filled(dot, 6.5, pal.bg_app);
                            ui.painter().circle_filled(dot, 4.5, pal.accent_online);
                        }
                        if !t.is_group {
                            if let Some(drop) =
                                self.shortcut_drag(ui, &resp, DropTarget::Person(t), pal)
                            {
                                pending_drop = Some(drop);
                            }
                        }
                        if resp.clicked() {
                            clicked = Some(*i);
                        }
                        if let Some(action) = self.thread_context_menu(&resp, *i, pal) {
                            pending_action = Some(action);
                        }
                        if resp.hovered() && show_hints && !resp.context_menu_opened() {
                            let detail = if t.is_group {
                                "Nhóm Zalo"
                            } else {
                                "Kéo lên một người hoặc thư mục để gộp"
                            };
                            rail_hint(ui, rect, pal, &t.name, detail);
                        }
                    }
                    Shortcut::Folder { index, members } => {
                        let expanded = self.chat_picker.is_some()
                            && self.settings.chat_folders[*index].name
                                == self.settings.active_chat_folder;
                        let active = expanded
                            || (show_selection && members.contains(&self.selected_thread_index));
                        let unread: usize = members
                            .iter()
                            .filter_map(|i| self.unread_counts.get(&self.threads[*i].id))
                            .sum();
                        rail_indicator(ui, rect, active, unread > 0 || resp.hovered(), pal);
                        self.paint_folder_tile(ui, pal, rect, members, active || resp.hovered());
                        paint_badge(ui, pal, rect, unread);
                        let f = &self.settings.chat_folders[*index];
                        if let Some(drop) =
                            self.shortcut_drag(ui, &resp, DropTarget::Folder(f), pal)
                        {
                            pending_drop = Some(drop);
                        }
                        if resp.clicked() || resp.secondary_clicked() {
                            open_folder = Some((
                                f.name.clone(),
                                rect.center().y,
                                expanded,
                                resp.secondary_clicked(),
                            ));
                        }
                        if resp.hovered() && show_hints && !expanded {
                            let title = format!("{} · {} người", f.name, members.len());
                            rail_hint(
                                ui,
                                rect,
                                pal,
                                &title,
                                "Nhấp chuột phải để đổi tên hoặc tách người",
                            );
                        }
                    }
                }
            }
        });
        if let Some(drop) = pending_drop {
            self.handle_rail_drop(ui.ctx(), drop);
        } else if let Some((name, y, expanded, manage)) = open_folder {
            if manage {
                self.close_chat_picker();
                self.contacts_view_open = false;
                self.feed_modal_open = false;
                self.settings.active_chat_folder = name;
                self.folder_modal_open = true;
            } else if expanded {
                self.close_chat_picker();
            } else {
                self.open_chat_picker(ui.ctx(), Some((&name, y)));
            }
        } else if let Some(action) = pending_action {
            self.close_chat_picker();
            self.contacts_view_open = false;
            self.feed_modal_open = false;
            self.apply_thread_action(ui.ctx(), action);
        }
        clicked
    }

    fn paint_folder_tile(
        &mut self,
        ui: &egui::Ui,
        pal: &ThemePalette,
        rect: Rect,
        members: &[usize],
        active: bool,
    ) {
        let side = rect.width();
        let (fill, fg) = if active {
            (pal.primary, pal.primary_fg)
        } else {
            (pal.bg_selected, pal.primary_hover)
        };
        ui.painter().rect_filled(rect, side * 0.30, fill);
        if side < 36.0 {
            draw_lucide_icon(
                ui.painter(),
                rect.center(),
                lucide::FOLDER_OPEN,
                side * 0.56,
                fg,
            );
            return;
        }
        let offset = side * 0.208;
        draw_lucide_icon(
            ui.painter(),
            rect.center() - Vec2::splat(offset),
            lucide::FOLDER_OPEN,
            side * 0.35,
            fg,
        );
        for (n, &i) in members.iter().take(3).enumerate() {
            let t = &self.threads[i];
            let center = rect.center()
                + Vec2::new(
                    if n == 1 { -offset } else { offset },
                    if n == 0 { -offset } else { offset },
                );
            let radius = side * 0.17;
            paint_user_avatar(
                ui.painter(),
                center,
                radius,
                &t.name,
                false,
                t.avatar.as_deref(),
                &self.sticker_textures,
                &mut self.loading_stickers,
            );
            ui.painter().circle_stroke(
                center,
                radius,
                Stroke::new(1.0_f32, fg.gamma_multiply(0.45)),
            );
        }
    }
}

/// Paint beside the shortcut without putting an interactive tooltip layer over a drop target.
pub(super) fn rail_hint(
    ui: &egui::Ui,
    anchor: Rect,
    pal: &ThemePalette,
    title: &str,
    detail: &str,
) {
    let painter = ui.ctx().layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        ui.id().with("rail_hint"),
    ));
    let font = FontId::new(13.5, font_family_semibold());
    let title = painter.layout_no_wrap(
        fit_text_to_width(ui, title, &font, 270.0),
        font,
        pal.text_primary,
    );
    let small = FontId::proportional(11.5);
    let detail = painter.layout_no_wrap(
        fit_text_to_width(ui, detail, &small, 270.0),
        small,
        pal.text_secondary,
    );
    let size = Vec2::new(title.size().x.max(detail.size().x) + 24.0, 50.0);
    let screen = ui.ctx().screen_rect();
    let x = (anchor.right() + 16.0).min(screen.right() - size.x - 6.0);
    let y = (anchor.center().y - 25.0)
        .min(screen.bottom() - size.y - 6.0)
        .max(6.0);
    let rect = Rect::from_min_size(Pos2::new(x, y), size);
    painter.rect_filled(rect, 9.0, pal.bg_elevated);
    painter.rect_stroke(rect, 9.0, Stroke::new(1.0_f32, pal.border));
    painter.galley(rect.min + Vec2::new(12.0, 6.0), title, pal.text_primary);
    painter.galley(rect.min + Vec2::new(12.0, 26.0), detail, pal.text_secondary);
}

fn scroll_while_dragging(ui: &egui::Ui) {
    if !egui::DragAndDrop::has_payload_of_type::<DraggedPerson>(ui.ctx()) {
        return;
    }
    let Some(pos) = ui
        .ctx()
        .pointer_hover_pos()
        .filter(|p| ui.clip_rect().contains(*p))
    else {
        return;
    };
    let edge = (ui.clip_rect().height() * 0.2).min(18.0);
    let top = (edge - (pos.y - ui.clip_rect().top())).max(0.0);
    let bottom = (edge - (ui.clip_rect().bottom() - pos.y)).max(0.0);
    if top != bottom {
        let dy = (top - bottom) * ui.input(|i| i.stable_dt.min(0.05)) * 22.0;
        ui.scroll_with_delta_animation(Vec2::new(0.0, dy), egui::style::ScrollAnimation::none());
        ui.ctx().request_repaint();
    }
}

pub(super) fn paint_badge(ui: &egui::Ui, pal: &ThemePalette, rect: Rect, count: usize) {
    let (text, width) = match count {
        0 => return,
        1..=9 => (count.to_string(), 15.0),
        10..=99 => (count.to_string(), 19.0),
        _ => ("99+".to_owned(), 24.0),
    };
    let badge = Rect::from_center_size(
        rect.right_bottom() - Vec2::splat(5.0),
        Vec2::new(width, 15.0),
    );
    ui.painter().rect_filled(badge, 7.5, pal.danger);
    ui.painter()
        .rect_stroke(badge, 7.5, Stroke::new(2.0_f32, pal.bg_app));
    ui.painter().text(
        badge.center(),
        egui::Align2::CENTER_CENTER,
        text,
        FontId::proportional(9.8),
        Color32::WHITE,
    );
}
