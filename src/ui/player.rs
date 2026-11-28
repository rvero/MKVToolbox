use std::time::Duration;
use crate::{App, PlayerStatus, chapters, edition_is_synchronized, i18n, sync_edition_transition, truncate_text};
use eframe::egui;

pub(crate) fn reconcile_pause(status: &mut PlayerStatus, pending: &mut Option<(bool, std::time::Instant)>, frozen: Option<f64>) {
    if let Some((requested, since)) = *pending {
        if status.paused == requested || since.elapsed() > Duration::from_secs(2) { *pending = None; }
        else { status.paused = requested; }
    }
    if status.paused { if let Some(position) = frozen { status.position = position; } }
}

pub(crate) fn estimated_position(position: f64, duration: f64, paused: bool, elapsed: Duration) -> f64 {
    let estimate = position.max(0.0) + if paused { 0.0 } else { elapsed.min(Duration::from_millis(250)).as_secs_f64() };
    if duration > 0.0 { estimate.min(duration) } else { estimate }
}

pub(crate) fn time_label(seconds: f64) -> String {
    let centiseconds = (seconds.max(0.0) * 100.0).round() as u64;
    let whole = centiseconds / 100;
    format!("{}:{:02}:{:02}.{:02}", whole / 3600, whole / 60 % 60, whole % 60, centiseconds % 100)
}


impl App {
    pub(crate) fn show_player(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let preview_editions = if let Some(xml) = self.tabs.get(self.active).and_then(|tab| tab.chapter_xml.as_ref()) {
            if !self.edition_list_cache.as_ref().is_some_and(|(cached, _)| cached == xml) {
                let editions = chapters::parse(xml).ok().map(|root| chapters::preview_editions(&root)).unwrap_or_default();
                self.edition_list_cache = Some((xml.clone(), editions));
            }
            self.edition_list_cache.as_ref().map(|(_, editions)| editions.clone()).unwrap_or_default()
        } else { Vec::new() };
        if let Some(tab) = self.tabs.get_mut(self.active) {
            if tab.preview_edition_count != preview_editions.len() || tab.preview_edition.is_some_and(|index| !preview_editions.iter().any(|(i, _)| *i == index)) { tab.preview_edition = None; }
            tab.preview_edition_count = preview_editions.len();
        }
        let edited_chapters = self.edited_chapter_preview();
        let source_edition_match = if let Some(tab) = self.tabs.get(self.active).filter(|tab| !tab.chapters_removed) {
            match (&tab.source_chapter_xml, &tab.chapter_xml) {
                (Some(source), Some(edited)) => {
                    if !self.edition_mapping_cache.as_ref().is_some_and(|(a, b, selected, _)| a == source && b == edited && *selected == tab.preview_edition) {
                        self.edition_mapping_cache = Some((source.clone(), edited.clone(), tab.preview_edition, tab.source_preview_edition()));
                    }
                    self.edition_mapping_cache.as_ref().and_then(|(_, _, _, result)| *result)
                },
                _ => None,
            }
        } else { None };
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading(crate::i18n::tr("Prévia"));
                if preview_editions.len() > 1 {
                    if let Some(tab) = self.tabs.get_mut(self.active) {
                        let label = tab.preview_edition.and_then(|selected| preview_editions.iter().find(|(index, _)| *index == selected).map(|(_, label)| label.as_str())).unwrap_or(i18n::tr("Padrão"));
                        ui.label(crate::i18n::tr("Edição:"));
                        egui::ComboBox::from_id_salt(("preview-edition", self.active)).width(130.0).selected_text(truncate_text(label, 25)).show_ui(ui, |ui| {
                            ui.selectable_value(&mut tab.preview_edition, None, crate::i18n::tr("Padrão"));
                            for (index, name) in &preview_editions { ui.selectable_value(&mut tab.preview_edition, Some(*index), truncate_text(name, 35)); }
                        }).response.on_hover_text(crate::i18n::tr("Quando a edição existe sem alterações no arquivo, o player também troca de edição e reinicia a reprodução."));
                        let synchronized = self.playing_file.as_ref() == Some(&tab.path) && edition_is_synchronized(source_edition_match, self.status.current_edition);
                        if !synchronized { ui.weak(crate::i18n::tr("Só marcadores")).on_hover_text(crate::i18n::tr("O player ainda não confirmou esta edição; edições alteradas são mostradas apenas nos marcadores.")); }
                    }
                }
            });
            if self.tabs.get(self.active).is_some_and(|tab| self.playing_file.as_ref() == Some(&tab.path)) {
                if let Some(target) = sync_edition_transition(&mut self.previous_sync_target, source_edition_match, self.playback_edition) {
                    let result = self.player.as_ref().ok_or_else(|| "Player indisponível.".to_owned()).and_then(|player| player.command(&["set", "edition", &target.to_string()]));
                    match result {
                        Ok(()) => { self.playback_edition = Some(target); self.status.position = 0.0; self.seek_position = 0.0; self.status_stamp = Some(std::time::Instant::now()); self.pending_seek = None; self.paused_freeze = None; },
                        Err(error) => { self.playback_edition = None; self.message = format!("Não foi possível trocar a edição no player: {error}"); }
                    }
                }
            }
            let available = ui.available_size();
            let height = (available.y - 58.0).max(60.0);
            let (rect, _) = ui.allocate_exact_size(egui::vec2(available.x.max(1.0), height), egui::Sense::hover());
            ui.painter().rect_filled(rect, 0.0, egui::Color32::BLACK);
            if self.playing_file.is_some() {
                if let Some(player) = self.player.as_mut() { player.paint(frame, ui, rect); }
                ctx.request_repaint_after(Duration::from_millis(if self.status.paused { 100 } else { 16 }));
            }
            let duration = self.status.duration;
            if !self.dragging { self.seek_position = estimated_position(self.status.position, duration, self.status.paused, self.status_stamp.map_or(Duration::ZERO, |stamp| stamp.elapsed())); }
            ui.horizontal(|ui| {
                ui.add_sized([82.0, 18.0], egui::Label::new(time_label(self.seek_position)));
                let width = (ui.available_width() - 88.0).max(20.0);
                let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 20.0), if duration > 0.0 { egui::Sense::click_and_drag() } else { egui::Sense::hover() });
                let radius = 8.0;
                let left = rect.left() + radius;
                let right = rect.right() - radius;
                if duration > 0.0 && (response.dragged() || response.drag_started() || response.clicked()) {
                    if let Some(pointer) = response.interact_pointer_pos() {
                        self.seek_position = (((pointer.x - left) / (right - left)).clamp(0.0, 1.0) as f64) * duration;
                    }
                }
                let progress = if duration > 0.0 { (self.seek_position / duration).clamp(0.0, 1.0) as f32 } else { 0.0 };
                let current_x = egui::lerp(left..=right, progress);
                ui.painter().line_segment([egui::pos2(left, rect.center().y), egui::pos2(right, rect.center().y)], egui::Stroke::new(6.0_f32, ui.visuals().widgets.inactive.bg_fill));
                if progress > 0.0 { ui.painter().line_segment([egui::pos2(left, rect.center().y), egui::pos2(current_x, rect.center().y)], egui::Stroke::new(6.0_f32, ui.visuals().selection.bg_fill)); }
                if duration > 0.0 {
                    let timestamps: Vec<f64> = match &edited_chapters {
                        Some(Ok(chapters)) => chapters.iter().map(|chapter| chapter.start).collect(),
                        Some(Err(_)) => Vec::new(),
                        None => self.status.chapters.iter().map(|(time, _)| *time).collect(),
                    };
                    for time in timestamps {
                        if time >= 0.0 && time <= duration {
                            let x = egui::lerp(left..=right, (time / duration) as f32);
                            ui.painter().line_segment([egui::pos2(x, rect.center().y - 5.0), egui::pos2(x, rect.center().y + 5.0)], egui::Stroke::new(1.0_f32, egui::Color32::WHITE));
                        }
                    }
                }
                ui.painter().circle_filled(egui::pos2(current_x, rect.center().y), radius, egui::Color32::WHITE);
                self.dragging = response.dragged();
                if response.drag_stopped() || response.clicked() {
                    self.paused_freeze = if self.status.paused { Some(self.seek_position) } else { None };
                    self.pending_seek = Some((self.seek_position, std::time::Instant::now()));
                    self.status.position = self.seek_position;
                    self.status_stamp = Some(std::time::Instant::now());
                    self.player_command(serde_json::json!(["seek", self.seek_position, "absolute+exact"]));
                }
                ui.add_sized([82.0, 18.0], egui::Label::new(time_label(duration)));
            });
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                let enabled = self.playing_file.is_some();
                let image = |name: &'static str, bytes: &'static [u8]| egui::Image::from_bytes(name, bytes).fit_to_exact_size(egui::vec2(17.0, 17.0));
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://chevrons-left.svg", include_bytes!("../../assets/icons/lucide/chevrons-left.svg")))).on_hover_text(crate::i18n::tr("Voltar 1 minuto e 30 segundos")).clicked() { self.paused_freeze = None; self.player_command(serde_json::json!(["seek", -90, "relative+exact"])); }
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://rewind.svg", include_bytes!("../../assets/icons/lucide/rewind.svg")))).on_hover_text(crate::i18n::tr("Voltar 5 segundos")).clicked() { self.paused_freeze = None; self.player_command(serde_json::json!(["seek", -5, "relative+exact"])); }
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://skip-back.svg", include_bytes!("../../assets/icons/lucide/skip-back.svg")))).on_hover_text(crate::i18n::tr("Voltar um quadro")).clicked() { self.paused_freeze = None; self.player_command(serde_json::json!(["frame-back-step"])); }
                let paused = !enabled || self.status.paused;
                let icon = if paused { image("bytes://play.svg", include_bytes!("../../assets/icons/lucide/play.svg")) } else { image("bytes://pause.svg", include_bytes!("../../assets/icons/lucide/pause.svg")) };
                if ui.add_enabled(self.tabs.get(self.active).is_some_and(|tab| !tab.path.as_os_str().is_empty()), egui::Button::image(icon)).on_hover_text(if paused { "Reproduzir" } else { "Pausar" }).clicked() {
                    if enabled { let target = !paused; self.pause_pending = Some((target, std::time::Instant::now())); self.paused_freeze = if target { Some(self.seek_position) } else { None }; self.player_command(serde_json::json!(["set_property", "pause", target])); self.status.position = self.seek_position; self.status_stamp = Some(std::time::Instant::now()); self.status.paused = target; } else { self.start_player(frame, false); }
                }
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://square.svg", include_bytes!("../../assets/icons/lucide/square.svg")))).on_hover_text(crate::i18n::tr("Parar")).clicked() { self.stop_player(); }
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://skip-forward.svg", include_bytes!("../../assets/icons/lucide/skip-forward.svg")))).on_hover_text(crate::i18n::tr("Avançar um quadro")).clicked() { self.paused_freeze = None; self.player_command(serde_json::json!(["frame-step"])); }
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://fast-forward.svg", include_bytes!("../../assets/icons/lucide/fast-forward.svg")))).on_hover_text(crate::i18n::tr("Avançar 5 segundos")).clicked() { self.paused_freeze = None; self.player_command(serde_json::json!(["seek", 5, "relative+exact"])); }
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://chevrons-right.svg", include_bytes!("../../assets/icons/lucide/chevrons-right.svg")))).on_hover_text(crate::i18n::tr("Avançar 1 minuto e 30 segundos")).clicked() { self.paused_freeze = None; self.player_command(serde_json::json!(["seek", 90, "relative+exact"])); }
                let chapter = match &edited_chapters {
                    Some(Ok(chapters)) => chapters::preview_name(chapters, self.seek_position),
                    Some(Err(_)) => None,
                    None => self.status.chapter_index.and_then(|i| self.status.chapters.get(i)).map(|(_, title)| title.as_str()).filter(|s| !s.is_empty()),
                }.unwrap_or("—");
                let response = ui.label(i18n::format("Capítulo: {}", &[&chapter]));
                if let Some(Err(error)) = &edited_chapters { response.on_hover_text(i18n::message(error)); ui.weak(crate::i18n::tr("Capítulos indisponíveis")).on_hover_text(i18n::message(error)); }
            });
        });
    }
}
