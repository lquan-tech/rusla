//! Conversation shortcuts and local drag-and-drop folders.

use super::folders::Shortcut;
use super::thread_menu::ThreadCtxAction;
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

enum RailAction {
    Open(usize),
    Manage(usize),
    Drop(RailDrop),
    Menu(ThreadCtxAction),
}

fn visible_rows(ui: &egui::Ui, top: f32, step: f32, count: usize) -> std::ops::Range<usize> {
    let clip = ui.clip_rect();
    let first = ((clip.top() - top) / step).floor() as usize;
    let end = ((clip.bottom() - top) / step).ceil() as usize;
    first..end.min(count)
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
        let height = (ui.available_height() - bottom_h).max(0.0);
        let step = side + gap;
        let mut action = None;
        ui.spacing_mut().scroll.floating = true;
        let scroll_id = Id::new(("conversation_rail", &self.user_uin));
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt(scroll_id)
            .drag_to_scroll(false)
            .animated(self.settings.animations_enabled)
            .min_scrolled_height(0.0)
            .max_height(height)
            .auto_shrink([false, false]);
        if ui.data_mut(|d| d.remove_temp::<bool>(scroll_id)).is_some() {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll.show_viewport(ui, |ui, viewport| {
            // Align scrolling and painting to the same edges, without egui's extra clip margin.
            ui.shrink_clip_rect(viewport.translate(ui.max_rect().min.to_vec2()));
            scroll_while_dragging(ui);
            let origin = ui.max_rect().center_top();
            let tile = |top| {
                Rect::from_center_size(Pos2::new(origin.x, top + step * 0.5), Vec2::splat(side))
            };
            let mut top = origin.y;
            // Folders precede the fixed-height chat list. Only paint visible avatars,
            // even while the height of several folders is changing.
            let split = items.partition_point(|item| matches!(item, Shortcut::Folder { .. }));
            let (folders, chats) = items.split_at(split);
            for folder in folders {
                let Shortcut::Folder { index, members } = folder else {
                    continue;
                };
                let rect = tile(top);
                let f = &mut self.settings.chat_folders[*index];
                let id = scroll_id.with(("folder", &f.name));
                let full_height = members.len() as f32 * step;
                let header = ui.is_rect_visible(rect).then(|| {
                    ui.interact(rect, id, Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand)
                });
                let toggled = header.as_ref().is_some_and(egui::Response::clicked);
                if toggled {
                    f.expanded = !f.expanded;
                    if f.expanded {
                        let mut target = rect;
                        target.min.y = top;
                        target.max.y = top + (step + full_height).min(viewport.height());
                        ui.scroll_to_rect(target, None);
                    }
                }
                let expanded = f.expanded;
                if toggled && self.chat_picker.is_some() {
                    self.close_chat_picker();
                }
                let t = self.anim_bool(ui.ctx(), id, expanded, 0.20);
                let slide = if self.settings.animations_enabled {
                    t * t * (3.0 - 2.0 * t)
                } else {
                    f32::from(expanded)
                };
                let reveal = full_height * slide;
                let start = top + step;
                top = start + reveal;
                let mut stack = rect;
                stack.max.y += reveal;
                if !ui.is_rect_visible(stack) {
                    continue;
                }
                if reveal > 0.0 {
                    ui.painter().rect_filled(
                        stack.expand(2.0),
                        side * 0.38,
                        pal.primary.gamma_multiply(0.15 * slide),
                    );
                }
                if let Some(resp) = header {
                    let selected = !expanded
                        && self.rail_has_selection()
                        && members.contains(&self.selected_thread_index);
                    let unread = if expanded {
                        0
                    } else {
                        members
                            .iter()
                            .filter_map(|i| self.unread_counts.get(&self.threads[*i].id))
                            .sum()
                    };
                    rail_indicator(ui, rect, selected, unread > 0 || resp.hovered(), pal);
                    self.paint_folder_tile(
                        ui,
                        pal,
                        rect,
                        members,
                        expanded,
                        selected || resp.hovered(),
                    );
                    paint_badge(ui, pal, rect, unread);
                    let f = &self.settings.chat_folders[*index];
                    if let Some(drop) = self.shortcut_drag(ui, &resp, DropTarget::Folder(f), pal) {
                        action = Some(RailAction::Drop(drop));
                    } else if resp.secondary_clicked() {
                        action = Some(RailAction::Manage(*index));
                    } else if !expanded && reveal == 0.0 && show_hint(ui, &resp) {
                        let title = format!("{} · {} người", f.name, members.len());
                        rail_hint(ui, rect, pal, &title, "Bấm để mở · Nhấp phải để quản lý");
                    }
                }
                if reveal <= 0.0 {
                    continue;
                }
                let mut clip = ui.clip_rect();
                clip.min.y = clip.min.y.max(start);
                clip.max.y = clip.max.y.min(top);
                let mut group = ui.new_child(egui::UiBuilder::new().id_salt(id));
                group.set_clip_rect(clip);
                let first = start - step * 0.4 * (1.0 - slide);
                for row in visible_rows(&group, first, step, members.len()) {
                    let rect = tile(first + row as f32 * step);
                    if let Some(event) =
                        self.rail_chat(&group, pal, rect, members[row], Some(*index))
                    {
                        action = Some(event);
                    }
                }
            }
            ui.set_height(top - origin.y + chats.len() as f32 * step);
            for row in visible_rows(ui, top, step, chats.len()) {
                let Shortcut::Chat(i) = chats[row] else {
                    continue;
                };
                let rect = tile(top + row as f32 * step);
                if let Some(event) = self.rail_chat(ui, pal, rect, i, None) {
                    action = Some(event);
                }
            }
        });
        match action? {
            RailAction::Open(i) => return Some(i),
            RailAction::Drop(drop) => self.handle_rail_drop(ui.ctx(), drop),
            RailAction::Manage(index) => {
                self.close_chat_picker();
                self.contacts_view_open = false;
                self.feed_modal_open = false;
                self.settings.active_chat_folder = self.settings.chat_folders[index].name.clone();
                self.folder_modal_open = true;
            }
            RailAction::Menu(action) => {
                self.close_chat_picker();
                self.contacts_view_open = false;
                self.feed_modal_open = false;
                self.apply_thread_action(ui.ctx(), action);
            }
        }
        None
    }

    fn rail_has_selection(&self) -> bool {
        !self.feed_modal_open && !self.contacts_view_open && self.chat_picker.is_none()
    }

    fn rail_chat(
        &mut self,
        ui: &egui::Ui,
        pal: &ThemePalette,
        rect: Rect,
        i: usize,
        folder: Option<usize>,
    ) -> Option<RailAction> {
        if !ui.is_rect_visible(rect) {
            return None;
        }
        let t = &self.threads[i];
        let sense = if t.is_group {
            Sense::click()
        } else {
            Sense::click_and_drag()
        };
        let id = ui.make_persistent_id(("chat", t.is_group, &t.id));
        let resp = ui
            .interact(rect, id, sense)
            .on_hover_cursor(CursorIcon::PointingHand);
        let selected = self.rail_has_selection() && self.selected_thread_index == i;
        let unread = self.unread_counts.get(&t.id).copied().unwrap_or(0);
        rail_indicator(ui, rect, selected, unread > 0 || resp.hovered(), pal);
        let radius = rect.width() * if folder.is_some() { 0.39 } else { 0.45 };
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
        if selected || resp.hovered() {
            ui.painter().circle_stroke(
                rect.center(),
                radius + 1.5,
                Stroke::new(2.0_f32, pal.primary_hover),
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
            if let Some(drop) = self.shortcut_drag(ui, &resp, DropTarget::Person(t), pal) {
                return Some(RailAction::Drop(drop));
            }
        }
        if resp.clicked() {
            return Some(RailAction::Open(i));
        }
        let action = self.thread_context_menu(&resp, i, pal);
        if show_hint(ui, &resp) && !resp.context_menu_opened() {
            let detail = if let Some(index) = folder {
                self.settings.chat_folders[index].name.as_str()
            } else if t.is_group {
                "Nhóm Zalo"
            } else {
                "Kéo lên một người hoặc thư mục để gộp"
            };
            rail_hint(ui, rect, pal, &t.name, detail);
        }
        action.map(RailAction::Menu)
    }

    fn paint_folder_tile(
        &mut self,
        ui: &egui::Ui,
        pal: &ThemePalette,
        rect: Rect,
        members: &[usize],
        expanded: bool,
        active: bool,
    ) {
        let side = rect.width();
        let (fill, fg) = if active || expanded {
            (pal.primary, pal.primary_fg)
        } else {
            (pal.bg_selected, pal.primary_hover)
        };
        ui.painter().rect_filled(rect, side * 0.30, fill);
        if expanded || side < 36.0 {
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

fn show_hint(ui: &egui::Ui, resp: &egui::Response) -> bool {
    resp.hovered() && !ui.input(|i| i.pointer.any_down() || i.pointer.any_released())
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
