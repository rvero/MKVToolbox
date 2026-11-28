#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use eframe::egui;
mod chapters;
mod chapter_export;
mod header_editor;
mod multiplex;
mod tools;
mod mpv_render;
#[cfg(windows)] mod window_owner;
mod languages;
mod theme;
mod settings;
mod installed_fonts;
mod platform;
mod update;
use std::{io::{BufRead, BufReader, Write}, path::PathBuf, process::Command, sync::mpsc, time::Duration};
#[cfg(windows)] use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use crate::platform::CommandExt;
#[cfg(windows)] use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;

#[cfg(windows)] type PlayerStream = std::fs::File;
#[cfg(unix)] type PlayerStream = std::os::unix::net::UnixStream;

#[cfg(windows)]
fn open_player_stream(path: &str) -> std::io::Result<PlayerStream> {
    std::fs::OpenOptions::new().read(true).write(true).open(path)
}
#[cfg(unix)]
fn open_player_stream(path: &str) -> std::io::Result<PlayerStream> {
    std::os::unix::net::UnixStream::connect(path)
}

#[derive(Clone, Default)]
struct PlayerStatus { position: f64, duration: f64, paused: bool, current_edition: Option<usize>, chapters: Vec<(f64, String)>, chapter_index: Option<usize>, tracks: Vec<(u64, String, u64, bool)> }

fn edition_is_synchronized(expected: Option<usize>, actual: Option<usize>) -> bool {
    expected.is_some() && expected == actual
}

fn sync_edition_transition(previous: &mut Option<Option<usize>>, desired: Option<usize>, playback: Option<usize>) -> Option<usize> {
    if *previous == Some(desired) { return None; }
    *previous = Some(desired);
    desired.filter(|target| Some(*target) != playback)
}

fn mpv_property(reader: &mut BufReader<PlayerStream>, writer: &mut PlayerStream, property: &str) -> std::io::Result<serde_json::Value> {
    writeln!(writer, "{}", serde_json::json!({"command": ["get_property", property], "request_id": 1}))?;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 { return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof)); }
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) {
            if value["request_id"] == 1 { return Ok(value["data"].clone()); }
        }
    }
}

fn poll_player(pipe: String, tx: mpsc::Sender<PlayerStatus>) {
    std::thread::spawn(move || {
        loop {
            let stream = match open_player_stream(&pipe) {
                Ok(stream) => stream,
                Err(_) => { if tx.send(PlayerStatus { paused: true, ..Default::default() }).is_err() { break; } std::thread::sleep(Duration::from_millis(250)); continue; }
            };
            let Ok(clone) = stream.try_clone() else {
                if tx.send(PlayerStatus { paused: true, ..Default::default() }).is_err() { break; }
                std::thread::sleep(Duration::from_millis(250));
                continue;
            };
            let mut reader = BufReader::new(clone);
            let mut writer = stream;
            loop {
                let result = (|| -> std::io::Result<PlayerStatus> {
                    let position = mpv_property(&mut reader, &mut writer, "time-pos")?.as_f64().unwrap_or(0.0);
                    let duration = mpv_property(&mut reader, &mut writer, "duration")?.as_f64().unwrap_or(0.0);
                    let paused = mpv_property(&mut reader, &mut writer, "pause")?.as_bool().unwrap_or(true);
                    let current_edition = mpv_property(&mut reader, &mut writer, "current-edition")?.as_u64().and_then(|value| usize::try_from(value).ok());
                    let chapters_value = mpv_property(&mut reader, &mut writer, "chapter-list")?;
                    let chapters = chapters_value.as_array().map(|list| list.iter().filter_map(|c| Some((c["time"].as_f64()?, c["title"].as_str().unwrap_or("").to_owned()))).collect()).unwrap_or_default();
                    let chapter_index = mpv_property(&mut reader, &mut writer, "chapter")?.as_u64().and_then(|i| usize::try_from(i).ok());
                    let tracks_value = mpv_property(&mut reader, &mut writer, "track-list")?;
                    let tracks = tracks_value.as_array().map(|list| list.iter().filter_map(|t| Some((t["ff-index"].as_u64()?, t["type"].as_str()?.to_string(), t["id"].as_u64()?, t["selected"].as_bool().unwrap_or(false)))).collect()).unwrap_or_default();
                    Ok(PlayerStatus { position, duration, paused, current_edition, chapters, chapter_index, tracks })
                })();
                match result {
                    Ok(status) => if tx.send(status).is_err() { return; },
                    Err(_) => {
                        if tx.send(PlayerStatus { paused: true, ..Default::default() }).is_err() { return; }
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}

fn reconcile_pause(status: &mut PlayerStatus, pending: &mut Option<(bool, std::time::Instant)>, frozen: Option<f64>) {
    if let Some((requested, since)) = *pending {
        if status.paused == requested || since.elapsed() > Duration::from_secs(2) { *pending = None; }
        else { status.paused = requested; }
    }
    if status.paused { if let Some(position) = frozen { status.position = position; } }
}

fn estimated_position(position: f64, duration: f64, paused: bool, elapsed: Duration) -> f64 {
    let estimate = position.max(0.0) + if paused { 0.0 } else { elapsed.min(Duration::from_millis(250)).as_secs_f64() };
    if duration > 0.0 { estimate.min(duration) } else { estimate }
}

fn time_label(seconds: f64) -> String {
    let centiseconds = (seconds.max(0.0) * 100.0).round() as u64;
    let whole = centiseconds / 100;
    format!("{}:{:02}:{:02}.{:02}", whole / 3600, whole / 60 % 60, whole % 60, centiseconds % 100)
}

fn truncate_text(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit { return text.to_owned(); }
    let mut result: String = text.chars().take(limit.saturating_sub(1)).collect();
    result.push('…'); result
}
fn indeterminate_progress(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().max(1.0), 9.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 4.0, ui.visuals().widgets.inactive.bg_fill);
    let phase = (ui.input(|i| i.time) * 0.7).rem_euclid(1.0) as f32;
    let width = rect.width() * 0.24;
    let x = rect.left() + (rect.width() - width) * phase;
    ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(width, rect.height())), 4.0, ui.visuals().selection.bg_fill);
}
fn visible_tab_range(widths: &[f32], active: usize, available: f32, spacing: f32) -> (std::ops::Range<usize>, bool, f32) {
    let overflow = widths.iter().sum::<f32>() + spacing * widths.len() as f32 > available;
    let room = (available - if overflow { 36.0 } else { 0.0 }).max(1.0);
    let active_end = widths.iter().take(active + 1).sum::<f32>() + spacing * (active + 1) as f32;
    let start = if overflow && active_end > room { active.min(widths.len()) } else { 0 };
    let mut used = 0.0;
    let mut end = start;
    for width in &widths[start..] {
        let width = width.min(room);
        if used + width > room && used > 0.0 { break; }
        used += width + spacing; end += 1;
    }
    (start..end, overflow, (room - used).max(0.0))
}
fn tab_name(tab: &FileTab) -> String {
    let name = if tab.path.as_os_str().is_empty() { tab.project_path.as_ref().and_then(|p| p.file_stem()).unwrap_or(std::ffi::OsStr::new("Sem título")).to_string_lossy() } else { tab.path.file_name().unwrap_or_default().to_string_lossy() };
    let name = truncate_text(&name, 26);
    if tab.is_dirty() { format!("{name} *") } else { name }
}

fn menu_item(ui: &mut egui::Ui, text: &str, active: bool, enabled: bool, width: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 24.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    if enabled && (active || response.hovered()) { ui.painter().rect_filled(rect, 0.0, ui.visuals().selection.bg_fill); }
    let color = if !enabled { egui::Color32::GRAY } else if active || response.hovered() { egui::Color32::WHITE } else { ui.visuals().text_color() };
    ui.painter().text(rect.left_center() + egui::vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, text, egui::TextStyle::Body.resolve(ui.style()), color);
    response
}

fn paint_dropdown_icon(ui: &egui::Ui, rect: egui::Rect, enabled: bool) {
    let color = if enabled { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let icon = egui::Image::from_bytes("bytes://chevron-down.svg", &include_bytes!("../assets/lucide/chevron-down.svg")[..]).tint(color);
    let icon_rect = egui::Rect::from_center_size(egui::pos2(rect.right() - 10.0, rect.center().y), egui::vec2(12.0, 12.0));
    icon.paint_at(ui, icon_rect);
}
fn dropdown_button(ui: &mut egui::Ui, text: &str, enabled: bool) -> egui::Response {
    let text_width = ui.painter().layout_no_wrap(text.to_owned(), egui::TextStyle::Button.resolve(ui.style()), ui.visuals().text_color()).size().x;
    let button = egui::Button::new(text).min_size(egui::vec2(text_width + 32.0, 0.0)).fill(ui.visuals().extreme_bg_color).stroke(ui.visuals().widgets.inactive.bg_stroke);
    let response = ui.add_enabled(enabled, button);
    paint_dropdown_icon(ui, response.rect, enabled);
    response
}
fn menu_action_colors(visuals: &egui::Visuals, enabled: bool, hovered: bool) -> (egui::Color32, egui::Color32) {
    if !enabled { (visuals.weak_text_color(), visuals.weak_text_color()) }
    else if hovered { (egui::Color32::WHITE, egui::Color32::from_gray(220)) }
    else { (visuals.strong_text_color(), visuals.weak_text_color()) }
}

fn menu_action(ui: &mut egui::Ui, text: &str, shortcut: &str, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(245.0, 24.0), if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    if enabled && response.hovered() { ui.painter().rect_filled(rect, 0.0, ui.visuals().selection.bg_fill); }
    let (color, shortcut_color) = menu_action_colors(ui.visuals(), enabled, response.hovered());
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.painter().text(rect.left_center() + egui::vec2(9.0, 0.0), egui::Align2::LEFT_CENTER, text, font.clone(), color);
    ui.painter().text(rect.right_center() - egui::vec2(9.0, 0.0), egui::Align2::RIGHT_CENTER, shortcut, font, shortcut_color);
    response
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct TrackOptions {
    delay_ms: i64, stretch_num: u32, stretch_den: u32,
    hearing_impaired: Option<bool>, visual_impaired: Option<bool>, text_descriptions: Option<bool>,
    original: Option<bool>, commentary: Option<bool>,
}
impl Default for TrackOptions {
    fn default() -> Self { Self { delay_ms: 0, stretch_num: 1, stretch_den: 1, hearing_impaired: None, visual_impaired: None, text_descriptions: None, original: None, commentary: None } }
}
fn track_options_from_properties(properties: &serde_json::Value) -> TrackOptions {
    TrackOptions {
        hearing_impaired: properties["flag_hearing_impaired"].as_bool(),
        visual_impaired: properties["flag_visual_impaired"].as_bool(),
        text_descriptions: properties["flag_text_descriptions"].as_bool(),
        original: properties["flag_original"].as_bool(),
        commentary: properties["flag_commentary"].as_bool(),
        ..TrackOptions::default()
    }
}
fn header_flag_picker(ui: &mut egui::Ui, label: &str, value: &mut Option<bool>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(label).selected_text(match value { None => "Não definido", Some(true) => "Sim", Some(false) => "Não" }).show_ui(ui, |ui| {
            ui.selectable_value(value, None, "Não definido"); ui.selectable_value(value, Some(true), "Sim"); ui.selectable_value(value, Some(false), "Não");
        });
    });
}
fn track_flag_picker(ui: &mut egui::Ui, label: &str, value: &mut Option<bool>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(label).selected_text(match value { None => "Manter original", Some(true) => "Sim", Some(false) => "Não" }).show_ui(ui, |ui| {
            ui.selectable_value(value, None, "Manter original"); ui.selectable_value(value, Some(true), "Sim"); ui.selectable_value(value, Some(false), "Não");
        });
    });
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct TrackEdit { #[serde(default)] options: TrackOptions, #[serde(default)] source: Option<PathBuf>, id: u64, kind: String, name: String, language: String, default_track: bool, forced_track: bool, include: bool }
fn identify_external_tracks(path: &std::path::Path) -> Result<Vec<Track>, String> {
    let result = Command::new(tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("-J").arg(path).output().map_err(|e| format!("Não foi possível identificar {}: {e}", path.display()))?;
    if !result.status.success() { return Err(format!("Não foi possível identificar {}: {}", path.display(), String::from_utf8_lossy(&result.stderr))); }
    let json: serde_json::Value = serde_json::from_slice(&result.stdout).map_err(|e| e.to_string())?;
    let tracks = json["tracks"].as_array().ok_or("Arquivo sem faixas identificáveis.")?.iter().filter_map(|t| {
        let id = t["id"].as_u64()?; let kind = t["type"].as_str()?.to_owned(); let p = &t["properties"];
        let edit = TrackEdit { options: track_options_from_properties(p), source: Some(path.to_owned()), id, kind: kind.clone(), name: p["track_name"].as_str().unwrap_or("").into(), language: p["language_ietf"].as_str().or_else(|| p["language"].as_str()).unwrap_or("und").into(), default_track: p["default_track"].as_bool().unwrap_or(false), forced_track: p["forced_track"].as_bool().unwrap_or(false), include: true };
        Some(Track { id, kind, codec: t["codec"].as_str().unwrap_or("?").to_owned(), codec_id: p["codec_id"].as_str().unwrap_or("").to_owned(), selected: false, edit })
    }).collect::<Vec<_>>();
    if tracks.is_empty() { return Err(format!("Nenhuma faixa encontrada em {}.", path.display())); }
    Ok(tracks)
}
struct Track { id: u64, kind: String, codec: String, codec_id: String, selected: bool, edit: TrackEdit }
#[derive(Clone)]
struct Attachment { id: u64, name: String, is_font: bool }
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct ChapterDraft { title: String, seconds: f64 }
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectFile { #[serde(default)] removed_attachment_ids: Vec<u64>, #[serde(default)] chapters_removed: bool, format: String, version: u32, source: PathBuf, external: Vec<PathBuf>, chapters: Option<Vec<ChapterDraft>>, #[serde(default)] track_edits: Vec<TrackEdit>, #[serde(default)] chapter_xml: Option<String> }
fn encode_project(project: &ProjectFile) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(project).map_err(|e| e.to_string())
}
fn decode_project(data: &[u8]) -> Result<ProjectFile, String> {
    if data.len() > 5 * 1024 * 1024 { return Err("O projeto excede 5 MB.".into()); }
    let project: ProjectFile = serde_json::from_slice(data).map_err(|e| format!("Arquivo de projeto inválido: {e}"))?;
    if let Some(xml) = &project.chapter_xml { chapters::parse(xml)?; }
    if project.format != "MKVToolbox" || project.version != 1 { return Err("Formato ou versão de projeto não suportado.".into()); }
    if project.chapters.as_ref().is_some_and(|c| c.iter().any(|chapter| !chapter.seconds.is_finite() || chapter.seconds < 0.0)) { return Err("O projeto contém dados inválidos.".into()); }
    Ok(project)
}
#[cfg(test)]
fn write_project(path: &std::path::Path, project: &ProjectFile) -> Result<(), String> {
    let bytes = encode_project(project)?;
    let parent = path.parent().ok_or("Destino de projeto inválido")?;
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    temp.write_all(&bytes).map_err(|e| e.to_string())?;
    temp.flush().map_err(|e| e.to_string())?;
    temp.persist(path).map_err(|e| e.error.to_string())?;
    Ok(())
}
#[cfg(test)]
fn write_new_project(dir: &std::path::Path, stem: &str, project: &ProjectFile) -> Result<PathBuf, String> {
    let bytes = encode_project(project)?;
    let mut temp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
    temp.write_all(&bytes).map_err(|e| e.to_string())?;
    temp.flush().map_err(|e| e.to_string())?;
    for n in 1..=10_000 {
        let name = if project.source.as_os_str().is_empty() && stem == "Project" { format!("Project{n:02}.mkvtb") } else if n == 1 { format!("{stem}.mkvtb") } else { format!("{stem} ({n}).mkvtb") };
        let path = dir.join(name);
        match temp.persist_noclobber(&path) {
            Ok(_) => return Ok(path),
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => { temp = e.file; }
            Err(e) => return Err(e.error.to_string()),
        }
    }
    Err("Não foi possível encontrar um nome disponível para o projeto.".into())
}
enum UndoRemoval { Track(usize), External(usize, PathBuf), Attachment(usize, Attachment), Chapters(usize, Option<Vec<ChapterDraft>>, Option<String>), ChapterEdit(String) }
struct FileTab { source_chapter_xml: Option<String>, preview_edition: Option<usize>, preview_edition_count: usize, chapter_redo: Vec<String>, saved_state: Option<Vec<u8>>, removed_attachment_ids: Vec<u64>, chapters_removed: bool, path: PathBuf, tracks: Vec<Track>, attachments: Vec<Attachment>, has_ass: bool, chapters: usize, chapters_selected: bool, draft_chapters: Option<Vec<ChapterDraft>>, external: Vec<PathBuf>, project_path: Option<PathBuf>, chapter_xml: Option<String>, selected_external: Option<usize>, undo: Vec<UndoRemoval> }
impl FileTab {
    fn source_preview_edition(&self) -> Option<usize> {
        if self.chapters_removed { return None; }
        let original = chapters::parse(self.source_chapter_xml.as_ref()?).ok()?;
        let edited = chapters::parse(self.chapter_xml.as_ref()?).ok()?;
        chapters::playback_edition_index(&original, &edited, self.preview_edition)
    }
    fn project_state(&self) -> ProjectFile {
        ProjectFile { removed_attachment_ids: self.removed_attachment_ids.clone(), chapters_removed: self.chapters_removed, format: "MKVToolbox".into(), version: 1, source: self.path.clone(), external: self.external.clone(), chapters: self.draft_chapters.clone(), track_edits: self.tracks.iter().map(|track| track.edit.clone()).collect(), chapter_xml: self.chapter_xml.clone() }
    }
    fn mark_saved(&mut self) { self.saved_state = encode_project(&self.project_state()).ok(); }
    fn is_dirty(&self) -> bool { self.saved_state.as_ref().is_none_or(|saved| encode_project(&self.project_state()).map_or(true, |current| &current != saved)) }
    fn move_track(&mut self, index: usize, direction: i32) -> bool {
        let other = if direction < 0 { (0..index).rev().find(|i| self.tracks[*i].edit.include) } else { (index + 1..self.tracks.len()).find(|i| self.tracks[*i].edit.include) };
        let Some(other) = other else { return false; };
        self.tracks.swap(index, other);
        for entry in &mut self.undo { if let UndoRemoval::Track(i) = entry { if *i == index { *i = other; } else if *i == other { *i = index; } } }
        true
    }
    fn remove_track(&mut self, index: usize) -> bool {
        let Some(track) = self.tracks.get_mut(index) else { return false; };
        if !track.edit.include { return false; }
        track.edit.include = false; track.selected = false;
        self.undo.push(UndoRemoval::Track(index)); true
    }
    fn remove_external(&mut self, index: usize) -> bool {
        if index >= self.external.len() { return false; }
        let path = self.external.remove(index);
        self.selected_external = None;
        self.undo.push(UndoRemoval::External(index, path)); true
    }
    fn record_chapter_edit(&mut self, previous: String, coalesce: bool) {
        self.chapter_redo.clear();
        if !coalesce || !matches!(self.undo.last(), Some(UndoRemoval::ChapterEdit(_))) {
            while self.undo.len() >= 100 || self.undo.iter().map(|entry| match entry { UndoRemoval::ChapterEdit(xml) => xml.len(), _ => 0 }).sum::<usize>() + previous.len() > 16 * 1024 * 1024 {
                if self.undo.is_empty() { break; }
                self.undo.remove(0);
            }
            self.undo.push(UndoRemoval::ChapterEdit(previous));
        }
    }
    fn redo_chapter(&mut self) -> bool {
        if self.chapter_xml.is_none() { return false; }
        let Some(next) = self.chapter_redo.pop() else { return false; };
        let Some(previous) = self.chapter_xml.replace(next) else { return false; };
        self.undo.push(UndoRemoval::ChapterEdit(previous)); self.chapters_selected = true; true
    }
    fn undo_removal(&mut self) -> bool {
        match self.undo.pop() {
            Some(UndoRemoval::Track(index)) => {
                for track in &mut self.tracks { track.selected = false; }
                if let Some(track) = self.tracks.get_mut(index) { track.edit.include = true; track.selected = true; self.selected_external = None; self.chapters_selected = false; true } else { false }
            }
            Some(UndoRemoval::External(index, path)) => {
                let index = index.min(self.external.len()); self.external.insert(index, path);
                for track in &mut self.tracks { track.selected = false; }
                self.selected_external = Some(index); self.chapters_selected = false; true
            }
            Some(UndoRemoval::Attachment(index, attachment)) => {
                self.removed_attachment_ids.retain(|id| *id != attachment.id);
                self.attachments.insert(index.min(self.attachments.len()), attachment); true
            }
            Some(UndoRemoval::Chapters(count, drafts, xml)) => {
                self.chapters = count; self.draft_chapters = drafts; self.chapter_xml = xml;
                self.chapters_removed = false; true
            }
            Some(UndoRemoval::ChapterEdit(xml)) => {
                if let Some(current) = self.chapter_xml.replace(xml) {
                    while self.chapter_redo.len() >= 100 || self.chapter_redo.iter().map(String::len).sum::<usize>() + current.len() > 16 * 1024 * 1024 {
                        if self.chapter_redo.is_empty() { break; } self.chapter_redo.remove(0);
                    }
                    self.chapter_redo.push(current);
                }
                self.chapters_selected = true; true
            }
            None => false,
        }
    }
}
#[derive(Clone, Copy)]
enum CloseIntent { Tab(usize), Quit }
struct SaveOutcome { index: usize, snapshot: Vec<u8>, result: Result<PathBuf, String> }
enum UpdateEvent { Checked(Result<Option<update::Release>, String>), Downloaded(Result<update::Downloaded, String>) }
#[derive(Default)]
struct App { update_rx: Option<mpsc::Receiver<UpdateEvent>>, update_offer: Option<update::Release>, update_manual: bool, update_downloading: bool, update_notice: Option<String>, #[cfg(windows)] update_installer: Option<PathBuf>, #[cfg(unix)] ipc_directory: Option<tempfile::TempDir>, previous_sync_target: Option<Option<usize>>, edition_mapping_cache: Option<(String, String, Option<usize>, Option<usize>)>, playback_edition: Option<usize>, edition_list_cache: Option<(String, Vec<(usize, String)>)>, defer_close_prompt: bool, last_chapter_edit: Option<(usize, egui::Id, std::time::Instant)>, chapter_preview_cache: Option<(String, Option<usize>, Result<std::sync::Arc<[chapters::PreviewChapter]>, String>)>, header_confirm_exit: bool, header_pending_destination: Option<PathBuf>, header_editor: Option<header_editor::Editor>, show_header_editor: bool, header_language_target: Option<(PathBuf, usize)>, installed_fonts: Vec<installed_fonts::InstalledFont>, interface_font_data: Option<Vec<u8>>, preview_font_data: Option<Vec<u8>>, preferences: settings::Preferences, preferences_draft: settings::Preferences, preferences_theme_draft: usize, preferences_error: String, show_mux_options: bool, mux_split_mode: usize, mux_split_value: String, track_language_target: Option<(usize, Option<PathBuf>, u64)>, mux_pending: Option<(usize, Vec<u8>)>, language_matches: Vec<(String, String)>, language_query_cache: Option<String>, save_rx: Option<mpsc::Receiver<SaveOutcome>>, close_after_save: Option<(CloseIntent, usize)>, quit_after_operation: bool, themes: Vec<theme::Theme>, selected_theme: usize, applied_theme: Option<usize>, pause_pending: Option<(bool, std::time::Instant)>, paused_freeze: Option<f64>, pending_close: Option<CloseIntent>, allow_quit: bool, show_language_picker: bool, chapter_language_search: String, chapter_language: String, chapter_shift_seconds: String, preferences_page: usize, context_menu_open: bool, right_selected_chapter: Option<PathBuf>, right_selected_font: Option<(PathBuf, u64)>, right_selected_track: Option<(PathBuf, u64)>, extraction_rx: Option<mpsc::Receiver<Result<String, String>>>, tabs: Vec<FileTab>, active: usize, message: String, player: Option<mpv_render::Player>, playing_file: Option<PathBuf>, player_pipe: Option<String>, load_preview: bool, status: PlayerStatus, status_rx: Option<mpsc::Receiver<PlayerStatus>>, status_stamp: Option<std::time::Instant>, dragging: bool, seek_position: f64, pending_seek: Option<(f64, std::time::Instant)>, show_help: bool, show_preferences: bool, show_information: bool, show_file_menu: bool, disabled_parent: usize, preview_font: Option<(PathBuf, String)>, pending_font: Option<(PathBuf, String)>, selected_font: Option<(PathBuf, String)>, last_hover_font: Option<(PathBuf, u64)> }
impl App {
    fn check_updates(&mut self, ctx: &egui::Context, manual: bool) {
        if !update::supported() {
            if manual { self.update_notice = Some("A atualização automática está disponível no AppImage e na versão instalada do Windows.".into()); }
            return;
        }
        if self.update_rx.is_some() { return; }
        self.update_manual = manual;
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || { let _ = tx.send(UpdateEvent::Checked(update::check())); ctx.request_repaint(); });
    }
    fn download_update(&mut self, ctx: &egui::Context, release: update::Release) {
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        self.update_downloading = true;
        let ctx = ctx.clone();
        std::thread::spawn(move || { let _ = tx.send(UpdateEvent::Downloaded(update::download(release))); ctx.request_repaint(); });
    }
    fn poll_updates(&mut self) {
        let event = self.update_rx.as_ref().and_then(|rx| match rx.try_recv() {
            Ok(event) => Some(event),
            Err(mpsc::TryRecvError::Disconnected) => Some(UpdateEvent::Checked(Err("A verificação de atualização foi interrompida.".into()))),
            Err(mpsc::TryRecvError::Empty) => None,
        });
        if let Some(event) = event {
            self.update_rx = None;
            self.update_downloading = false;
            match event {
                UpdateEvent::Checked(Ok(Some(release))) => self.update_offer = Some(release),
                UpdateEvent::Checked(Ok(None)) if self.update_manual => self.update_notice = Some("O MKVToolbox já está atualizado.".into()),
                UpdateEvent::Checked(Err(error)) if self.update_manual => self.update_notice = Some(error),
                UpdateEvent::Checked(_) => (),
                #[cfg(target_os = "linux")]
                UpdateEvent::Downloaded(Ok(update::Downloaded::AppImage)) => self.update_notice = Some("Atualização instalada. Feche e abra o MKVToolbox para usar a nova versão.".into()),
                #[cfg(windows)]
                UpdateEvent::Downloaded(Ok(update::Downloaded::Installer(path))) => self.update_installer = Some(path),
                UpdateEvent::Downloaded(Err(error)) => self.update_notice = Some(format!("Não foi possível atualizar: {error}")),
            }
        }
    }
    fn open_header_editor(&mut self) {
        if self.header_editor.as_ref().is_some_and(header_editor::Editor::changed) { self.show_header_editor = true; return; }
        let active = self.tabs.get(self.active).map(|tab| tab.path.clone()).filter(|path| !path.as_os_str().is_empty());
        let selected = active.or_else(|| rfd::FileDialog::new().set_title("Abrir MKV para editar cabeçalho").add_filter("Matroska", &["mkv", "mka", "mks"]).pick_file());
        if let Some(source) = selected {
            match header_editor::Editor::load(source) {
                Ok(editor) => { self.header_editor = Some(editor); self.show_header_editor = true; },
                Err(error) => self.message = format!("Falha ao abrir o cabeçalho: {error}"),
            }
        }
    }
    fn open_preferences(&mut self) {
        self.preferences_draft = self.preferences.clone();
        self.installed_fonts = installed_fonts::list();
        self.preferences_theme_draft = self.selected_theme;
        self.preferences_error.clear();
        self.show_preferences = true;
    }
    fn apply_preferences(&mut self, ctx: &egui::Context) -> Result<(), String> {
        let mut draft = self.preferences_draft.clone();
        let font_data = load_interface_font(draft.interface_font.as_deref(), draft.interface_font_index)?;
        draft.theme = self.themes.get(self.preferences_theme_draft).map(|theme| theme.name.clone());
        let path = settings::config_path().ok_or("Pasta de configurações não encontrada.")?;
        settings::write_to(&path, &draft)?;
        self.preferences = draft.clone(); self.preferences_draft = draft;
        self.selected_theme = self.preferences_theme_draft;
        self.interface_font_data = font_data;
        ctx.set_fonts(interface_fonts(self.interface_font_data.as_deref(), self.preferences.interface_font_index, self.preview_font_data.as_deref()));
        Ok(())
    }
    fn close_tab(&mut self, index: usize) {
        if index >= self.tabs.len() { return; }
        self.tabs.remove(index);
        if index < self.active { self.active -= 1; }
        else if self.active >= self.tabs.len() { self.active = self.tabs.len().saturating_sub(1); }
    }
    fn edited_chapter_preview(&mut self) -> Option<Result<std::sync::Arc<[chapters::PreviewChapter]>, String>> {
        let tab = self.tabs.get(self.active)?;
        if tab.chapters_removed { return Some(Ok(std::sync::Arc::from([]))); }
        let xml = tab.chapter_xml.as_ref()?;
        if !self.chapter_preview_cache.as_ref().is_some_and(|(cached, edition, _)| cached == xml && *edition == tab.preview_edition) {
            let result = chapters::parse(xml).and_then(|root| chapters::preview_chapters_for_edition(&root, tab.preview_edition)).map(std::sync::Arc::from);
            self.chapter_preview_cache = Some((xml.clone(), tab.preview_edition, result));
        }
        self.chapter_preview_cache.as_ref().map(|(_, _, preview)| preview.clone())
    }
    fn request_close_tab(&mut self, index: usize) {
        let Some(tab) = self.tabs.get(index) else { return; };
        if tab.is_dirty() {
            if self.active != index { self.active = index; self.load_preview = true; self.defer_close_prompt = true; }
            self.pending_close = Some(CloseIntent::Tab(index));
        } else { self.close_tab(index); }
    }
    fn prepare_quit(&mut self) {
        // Close clean tabs first, keeping the selected dirty tab selected.
        for index in (0..self.tabs.len()).rev() {
            if !self.tabs[index].is_dirty() { self.close_tab(index); }
        }
        self.load_preview = !self.tabs.is_empty();
        self.pending_close = Some(CloseIntent::Quit);
    }
    fn new_project(&mut self) {
        self.stop_player();
        self.tabs.push(FileTab { source_chapter_xml: None, preview_edition: None, preview_edition_count: 0, chapter_redo: vec![], saved_state: None, removed_attachment_ids: vec![], chapters_removed: false, path: PathBuf::new(), tracks: Vec::new(), attachments: Vec::new(), has_ass: false, chapters: 0, chapters_selected: false, draft_chapters: None, external: Vec::new(), project_path: None, chapter_xml: None, selected_external: None, undo: vec![] });
        self.active = self.tabs.len() - 1;
        self.load_preview = false;
        self.message = "Projeto vazio criado. Use + para adicionar arquivos.".into();
    }
    fn stop_player(&mut self) {
        if self.playing_file.is_some() { if let Some(player) = &self.player { let _ = player.command(&["stop"]); } }
        self.playing_file = None;
        self.playback_edition = None;
        self.previous_sync_target = None;
        self.status_rx = None;
        self.status_stamp = None;
        self.status = PlayerStatus { paused: true, ..Default::default() };
        self.dragging = false;
        self.pending_seek = None;
        self.pause_pending = None;
        self.paused_freeze = None;
    }
    fn player_command(&mut self, command: serde_json::Value) {
        let Some(pipe) = self.player_pipe.as_ref() else { self.message = "Player indisponível.".into(); return; };
        let result = open_player_stream(pipe).and_then(|mut stream| {
            let mut data = serde_json::to_vec(&serde_json::json!({"command": command}))?;
            data.push(b'\n'); stream.write_all(&data)
        });
        if let Err(e) = result { self.message = format!("Não foi possível controlar o mpv: {e}"); }
    }
    fn start_player(&mut self, _frame: &mut eframe::Frame, paused: bool) {
        self.stop_player();
        let Some(tab) = self.tabs.get(self.active) else { return; };
        if tab.path.as_os_str().is_empty() { return; }
        let Some(player) = &self.player else { self.message = "O player libmpv não está disponível.".into(); return; };
        let path = tab.path.to_string_lossy();
        let source_edition = tab.source_preview_edition();
        let edition = source_edition.map(|value| value.to_string()).unwrap_or_else(|| "auto".into());
        let result = player.command(&["set", "edition", &edition]).and_then(|_| player.command(&["set", "pause", if paused { "yes" } else { "no" }])).and_then(|_| player.command(&["loadfile", &path, "replace"]));
        match result {
            Ok(()) => {
                self.playing_file = Some(tab.path.clone());
                self.playback_edition = source_edition;
                self.previous_sync_target = Some(source_edition);
                if let Some(pipe) = &self.player_pipe { let (tx, rx) = mpsc::channel(); poll_player(pipe.clone(), tx); self.status_rx = Some(rx); }
                self.status.paused = paused; self.message.clear();
            },
            Err(e) => self.message = format!("Falha ao abrir vídeo: {e}"),
        }
    }
    #[cfg(test)]
    fn open_project(&mut self, path: PathBuf) {
        let result = (|| -> Result<ProjectFile, String> {
            let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
            if meta.len() > 5 * 1024 * 1024 { return Err("O projeto excede 5 MB.".into()); }
            let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
            let project = decode_project(&bytes)?;
            for file in std::iter::once(&project.source).filter(|p| !p.as_os_str().is_empty()).chain(project.external.iter()) {
                if !file.is_file() { return Err(format!("Arquivo necessário não encontrado: {}", file.display())); }
            }
            Ok(project)
        })();
        match result {
            Ok(project) => {
                if self.tabs.iter().any(|t| t.project_path.as_ref() == Some(&path) || (!project.source.as_os_str().is_empty() && t.path == project.source)) { self.message = "Feche a aba do projeto ou do arquivo de origem antes de abri-lo novamente.".into(); return; }
                let previous_count = self.tabs.len();
                if project.source.as_os_str().is_empty() { self.new_project(); } else { self.open(project.source); }
                if self.tabs.len() == previous_count { return; }
                let tab = &mut self.tabs[self.active];
                tab.external = project.external;
                tab.draft_chapters = project.chapters;
                tab.chapter_xml = project.chapter_xml;
                tab.chapters_removed = project.chapters_removed;
                if tab.chapters_removed { tab.chapters = 0; tab.draft_chapters = None; tab.chapter_xml = None; }
                tab.removed_attachment_ids = project.removed_attachment_ids;
                tab.attachments.retain(|a| !tab.removed_attachment_ids.contains(&a.id));
                for saved in project.track_edits {
                    if let Some(track) = tab.tracks.iter_mut().find(|track| track.id == saved.id && track.kind == saved.kind) { track.edit = saved; }
                }
                tab.project_path = Some(path);
                tab.mark_saved();
                self.message = "Projeto aberto.".into();
            }
            Err(e) => self.message = format!("Não foi possível abrir o projeto: {e}"),
        }
    }
    #[cfg(test)]
    fn save_project(&mut self, save_as: bool) {
        if self.save_rx.is_some() { return; }
        let Some(tab) = self.tabs.get(self.active) else { self.message = "Abra ou crie um projeto antes de salvar.".into(); return; };
        let existing = tab.project_path.clone();
        let stem = tab.path.file_stem().filter(|s| !s.is_empty()).unwrap_or(std::ffi::OsStr::new("Project")).to_string_lossy().into_owned();
        let project = tab.project_state();
        let snapshot = match encode_project(&project) { Ok(bytes) => bytes, Err(e) => { self.message = format!("Não foi possível salvar o projeto: {e}"); return; } };
        let new_project = !save_as && existing.is_none();
        let destination = if new_project {
            match dirs::document_dir() { Some(documents) => documents.join("MKVToolbox"), None => { self.message = "Não foi possível salvar o projeto: pasta Documentos não encontrada.".into(); return; } }
        } else {
            let chosen = if save_as {
                let suggested = existing.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| if tab.path.as_os_str().is_empty() { "Project01.mkvtb".into() } else { format!("{stem}.mkvtb") });
                let Some(path) = rfd::FileDialog::new().set_title("Salvar projeto como").add_filter("Projeto MKVToolbox", &["mkvtb"]).set_file_name(suggested).save_file() else { return };
                let mut actual = path.clone();
                if !actual.extension().is_some_and(|e| e.eq_ignore_ascii_case("mkvtb")) { actual.set_extension("mkvtb"); }
                if actual != path && actual.exists() { self.message = format!("Não foi possível salvar o projeto: o arquivo já existe: {}.", actual.display()); return; }
                actual
            } else { existing.expect("existing project") };
            let same_file = |a: &std::path::Path, b: &std::path::Path| a == b || (a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(x,y)| x == y));
            if (!tab.path.as_os_str().is_empty() && same_file(&chosen, &tab.path)) || tab.external.iter().any(|file| same_file(&chosen, file)) { self.message = "Não foi possível salvar o projeto sobre um arquivo de origem.".into(); return; }
            chosen
        };
        let index = self.active;
        let (tx, rx) = mpsc::channel(); self.save_rx = Some(rx);
        self.message = "Salvando projeto...".into();
        std::thread::spawn(move || {
            let result = if new_project {
                std::fs::create_dir_all(&destination).map_err(|e| e.to_string()).and_then(|_| write_new_project(&destination, &stem, &project))
            } else { write_project(&destination, &project).map(|()| destination) };
            let _ = tx.send(SaveOutcome { index, snapshot, result });
        });
    }
    fn open(&mut self, path: PathBuf) {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("mkvtb")) { self.message = "Projetos .mkvtb não são mais utilizados.".into(); return; }
        if self.tabs.iter().any(|t| t.path == path) { self.active = self.tabs.iter().position(|t| t.path == path).unwrap(); return; }
        let result = Command::new(tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("-J").arg(&path).output();
        match result {
            Ok(out) if out.status.success() => match serde_json::from_slice::<serde_json::Value>(&out.stdout) {
                Ok(json) => {
                    let tracks = json["tracks"].as_array().map(|a| a.iter().filter_map(|t| {
                        let id = t["id"].as_u64()?;
                        let kind = t["type"].as_str()?.to_string();
                        let properties = &t["properties"];
                        let edit = TrackEdit { options: track_options_from_properties(properties), source: None, id, kind: kind.clone(), name: properties["track_name"].as_str().unwrap_or("").into(), language: properties["language_ietf"].as_str().or_else(|| properties["language"].as_str()).unwrap_or("und").into(), default_track: properties["default_track"].as_bool().unwrap_or(false), forced_track: properties["forced_track"].as_bool().unwrap_or(false), include: true };
                        Some(Track { id, kind, codec: t["codec"].as_str().unwrap_or("?").into(), codec_id: properties["codec_id"].as_str().unwrap_or("").into(), selected: false, edit })
                    }).collect()).unwrap_or_default();
                    let has_ass = json["tracks"].as_array().is_some_and(|a| a.iter().any(|t| matches!(t["properties"]["codec_id"].as_str(), Some("S_TEXT/ASS" | "S_TEXT/SSA"))));
                    let attachments = json["attachments"].as_array().map(|a| a.iter().filter_map(|item| {
                        let name = item["file_name"].as_str()?.to_string();
                        let mime = item["content_type"].as_str().unwrap_or("").to_ascii_lowercase();
                        let ext = std::path::Path::new(&name).extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
                        let is_font = mime.starts_with("font/") || mime.contains("font") || matches!(ext.as_str(), "ttf" | "otf" | "ttc");
                        Some(Attachment { id: item["id"].as_u64()?, name, is_font })
                    }).collect()).unwrap_or_default();
                    let chapters = json["chapters"].as_array().map_or(0, |a| a.iter().map(|c| c["num_entries"].as_u64().unwrap_or(0) as usize).sum());
                    self.tabs.push(FileTab { source_chapter_xml: None, preview_edition: None, preview_edition_count: 0, chapter_redo: vec![], saved_state: None, removed_attachment_ids: vec![], chapters_removed: false, path, tracks, attachments, has_ass, chapters, chapters_selected: false, draft_chapters: None, external: Vec::new(), project_path: None, chapter_xml: None, selected_external: None, undo: vec![] }); self.active = self.tabs.len()-1; self.tabs[self.active].mark_saved(); self.load_preview = true; self.message.clear(); self.prepare_chapter_editor();
                },
                Err(e) => self.message = format!("Falha ao ler identificação: {e}"),
            },
            Ok(out) => self.message = format!("Falha ao identificar arquivo: {}", String::from_utf8_lossy(&out.stderr)),
            Err(e) => self.message = format!("Não foi possível executar mkvmerge: {e}"),
        }
    }
    fn prepare_chapter_editor(&mut self) {
        let Some(tab) = self.tabs.get_mut(self.active) else { return };
        if tab.chapter_xml.is_some() { return; }
        let result = if let Some(drafts) = &tab.draft_chapters {
            let items: Vec<_> = drafts.iter().map(|c| (c.title.clone(), c.seconds)).collect();
            chapters::serialize(&chapters::from_drafts(&items))
        } else if tab.chapters > 0 && !tab.path.as_os_str().is_empty() {
            Command::new(tools::tool("mkvextract.exe")).creation_flags(0x08000000)
                .arg(&tab.path).arg("chapters").output().map_err(|e| e.to_string())
                .and_then(|out| if out.status.success() { String::from_utf8(out.stdout).map_err(|e| e.to_string()) } else { Err(String::from_utf8_lossy(&out.stderr).into_owned()) })
                .and_then(|xml| { chapters::parse(&xml)?; Ok(xml) })
        } else { return };
        match result { Ok(xml) => {
            // Loading original chapters for the first time is not an edit.
            if tab.draft_chapters.is_none() {
                if let Some(saved) = tab.saved_state.as_ref().and_then(|bytes| decode_project(bytes).ok()) {
                    if saved.chapter_xml.is_none() && saved.chapters.is_none() && !saved.chapters_removed {
                        let mut baseline = saved; baseline.chapter_xml = Some(xml.clone());
                        tab.saved_state = encode_project(&baseline).ok();
                    }
                }
            }
            if tab.draft_chapters.is_none() && !tab.path.as_os_str().is_empty() { tab.source_chapter_xml = Some(xml.clone()); }
            tab.chapter_xml = Some(xml); self.message.clear();
        }, Err(e) => self.message = format!("Não foi possível carregar os capítulos: {e}") }
    }
    fn preview_attachment_font(&mut self, ctx: &egui::Context, attachment: Attachment) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let source = tab.path.clone();
        let result = (|| -> Result<Vec<u8>, String> {
            let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
            let output = temp.path().join("font-data");
            let mut spec = std::ffi::OsString::from(format!("{}:", attachment.id)); spec.push(&output);
            let result = Command::new(tools::tool("mkvextract.exe")).creation_flags(0x08000000).arg(&source).arg("attachments").arg(spec).output().map_err(|e| e.to_string())?;
            if !result.status.success() { return Err(String::from_utf8_lossy(&result.stderr).into_owned()); }
            let meta = std::fs::metadata(&output).map_err(|e| e.to_string())?;
            if meta.len() > 20 * 1024 * 1024 { return Err("A fonte excede o limite de 20 MB para prévia.".into()); }
            let data = std::fs::read(output).map_err(|e| e.to_string())?;
            ab_glyph::FontArc::try_from_vec(data.clone()).map_err(|_| "Formato de fonte não suportado na prévia.".to_string())?;
            Ok(data)
        })();
        match result {
            Ok(data) => {
                self.preview_font_data = Some(data);
                ctx.set_fonts(interface_fonts(self.interface_font_data.as_deref(), self.preferences.interface_font_index, self.preview_font_data.as_deref()));
                self.pending_font = Some((source, attachment.name)); ctx.request_repaint(); self.message.clear();
            }
            Err(e) => self.message = format!("Não foi possível pré-visualizar a fonte: {e}"),
        }
    }
    fn multiplex(&mut self) {
        if self.extraction_rx.is_some() { self.message = "Aguarde a operação em andamento.".into(); return; }
        let Some(tab) = self.tabs.get(self.active) else { self.message = "Abra um MKV ou adicione faixas.".into(); return; };
        let source = tab.path.clone();
        let split = match self.mux_split_mode {
            0 => None,
            mode @ 1..=4 => {
                let mode = match mode { 1 => multiplex::SplitMode::Duration, 2 => multiplex::SplitMode::Size, 3 => multiplex::SplitMode::Timestamps, _ => multiplex::SplitMode::Chapters };
                let split = multiplex::Split { mode, value: self.mux_split_value.clone() };
                if let Err(error) = multiplex::split_argument(&split) { self.message = format!("Opções de saída: {error}"); self.show_mux_options = true; return; }
                Some(split)
            }
            _ => { self.message = "Opção de divisão inválida.".into(); return; }
        };
        let destination = {
            let suggestion = source.file_name().and_then(|s| s.to_str()).map(str::to_owned).unwrap_or_else(|| "Novo vídeo.mkv".into());
            let mut dialog = rfd::FileDialog::new().set_title("Multiplexar").add_filter("Matroska", &["mkv"]).set_file_name(suggestion);
            if let Some(folder) = source.parent().filter(|p| p.is_dir()) { dialog = dialog.set_directory(folder); }
            let Some(path) = dialog.save_file() else { return; };
            let mut path = path; if path.extension().is_none() { path.set_extension("mkv"); } path
        };
        let chapter_xml = match (&tab.chapter_xml, &tab.draft_chapters) {
            (Some(xml), _) => Some(xml.clone()),
            (None, Some(drafts)) => {
                let items: Vec<_> = drafts.iter().map(|d| (d.title.clone(), d.seconds)).collect();
                match chapters::serialize(&chapters::from_drafts(&items)) { Ok(xml) => Some(xml), Err(error) => { self.message = error; return; } }
            },
            _ => None,
        };
        let snapshot = encode_project(&tab.project_state()).unwrap_or_default();
        let job = multiplex::Job { split, source, external: tab.external.clone(), tracks: tab.tracks.iter().map(|track| track.edit.clone()).collect(), attachments: tab.attachments.iter().map(|attachment| attachment.id).collect(), removed_attachments: !tab.removed_attachment_ids.is_empty(), chapter_xml, chapters_removed: tab.chapters_removed, destination };
        let (tx, rx) = mpsc::channel(); self.extraction_rx = Some(rx); self.mux_pending = Some((self.active, snapshot));
        std::thread::spawn(move || { let _ = tx.send(multiplex::run(job)); });
    }
    fn extract_track(&mut self, track_id: u64) {
        if self.extraction_rx.is_some() { self.message = "Já existe uma extração em andamento.".into(); return; }
        let Some(tab) = self.tabs.get(self.active) else { return };
        let source = tab.path.clone();
        let Some(track) = tab.tracks.iter().find(|track| track.id == track_id && track.edit.source.is_none()) else { return; };
        let number = tab.tracks.iter().filter(|item| item.kind == track.kind && item.edit.source.is_none()).position(|item| item.id == track_id).unwrap_or(0) as u64;
        let suggestion = extraction::suggested_track_name(&track.kind, &track.codec, &track.codec_id, &track.edit.name, number);
        let mut dialog = rfd::FileDialog::new().set_title("Extrair faixa").set_file_name(suggestion);
        if let Some(folder) = source.parent().filter(|p| p.is_dir()) { dialog = dialog.set_directory(folder); }
        let Some(destination) = dialog.save_file() else { return; };
        let (tx, rx) = mpsc::channel();
        self.extraction_rx = Some(rx);
        self.message = format!("Extraindo faixa {track_id}. Aguarde...");
        std::thread::spawn(move || { let _ = tx.send(extraction::extract_track_to_file(source, destination, track_id)); });
    }
    fn extract_all(&mut self) {
        if self.extraction_rx.is_some() { self.message = "Já existe uma extração em andamento.".into(); return; }
        let Some(tab) = self.tabs.get(self.active) else { return };
        if tab.path.as_os_str().is_empty() { self.message = "Abra um arquivo MKV para extrair seu conteúdo.".into(); return; }
        let source = tab.path.clone();
        let suggestion = source.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let mut dialog = rfd::FileDialog::new().set_title("Nome e local da pasta de extração").set_file_name(suggestion);
        if let Some(folder) = source.parent().filter(|p| p.is_dir()) { dialog = dialog.set_directory(folder); }
        let Some(destination) = dialog.save_file() else { return; };
        let (tx, rx) = mpsc::channel();
        self.extraction_rx = Some(rx);
        self.message = "Extraindo o conteúdo do MKV. Aguarde...".into();
        std::thread::spawn(move || { let _ = tx.send(extraction::extract_all_to_folder(source, destination)); });
    }

}
impl Drop for App { fn drop(&mut self) { #[cfg(windows)] if self.disabled_parent != 0 { unsafe { EnableWindow(self.disabled_parent as _, 1); } } self.stop_player(); } }
impl eframe::App for App {
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.stop_player();
        if let (Some(player), Some(gl)) = (self.player.take(), gl) { player.close(gl); }
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.poll_updates();
        if ctx.input(|input| input.viewport().close_requested()) && !self.allow_quit {
            if self.save_rx.is_some() || self.extraction_rx.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.quit_after_operation = true;
            } else if self.header_editor.as_ref().is_some_and(header_editor::Editor::changed) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.header_confirm_exit = true;
            } else if self.pending_close.is_some() || self.tabs.iter().any(FileTab::is_dirty) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if self.pending_close.is_none() { self.prepare_quit(); }
            }
        }
        if let Some(rx) = &self.save_rx {
            match rx.try_recv() {
                Ok(outcome) => {
                    self.save_rx = None;
                    match outcome.result {
                        Ok(path) => {
                            if let Some(tab) = self.tabs.get_mut(outcome.index) { tab.project_path = Some(path.clone()); tab.saved_state = Some(outcome.snapshot); }
                            self.message = format!("Projeto salvo: {}", path.display());
                            if let Some((intent, index)) = self.close_after_save.take() {
                                if index < self.tabs.len() && !self.tabs[index].is_dirty() {
                                    self.close_tab(index);
                                    if matches!(intent, CloseIntent::Tab(_)) { self.pending_close = None; }
                                    else if !self.tabs.is_empty() { self.load_preview = true; }
                                }
                            }
                        },
                        Err(error) => { self.close_after_save = None; self.message = format!("Não foi possível salvar o projeto: {error}"); },
                    }
                },
                Err(mpsc::TryRecvError::Disconnected) => { self.save_rx = None; self.close_after_save = None; self.message = "Não foi possível salvar o projeto: operação interrompida.".into(); },
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(50)),
            }
        }
        if let Some(font) = self.pending_font.take() { self.preview_font = Some(font); }
        if let Some(rx) = &self.extraction_rx {
            match rx.try_recv() {
                Ok(result) => {
                    if let Some(destination) = self.header_pending_destination.take() {
                        if result.is_ok() { if let Ok(editor) = header_editor::Editor::load(destination) { self.header_editor = Some(editor); } }
                    }
                    if result.is_ok() { if let Some((index, snapshot)) = self.mux_pending.take() { if let Some(tab) = self.tabs.get_mut(index) { if encode_project(&tab.project_state()).ok().as_ref() == Some(&snapshot) { tab.saved_state = Some(snapshot); } } } }
                    else { self.mux_pending = None; }
                    self.message = result.unwrap_or_else(|e| format!("Falha na operação: {e}")); self.extraction_rx = None;
                },
                Err(mpsc::TryRecvError::Disconnected) => { self.message = "A operação foi interrompida.".into(); self.mux_pending = None; self.header_pending_destination = None; self.extraction_rx = None; },
                Err(mpsc::TryRecvError::Empty) => ctx.request_repaint_after(Duration::from_millis(200)),
            }
        }
        if self.quit_after_operation && self.save_rx.is_none() && self.extraction_rx.is_none() {
            self.quit_after_operation = false;
            if self.header_editor.as_ref().is_some_and(header_editor::Editor::changed) { self.header_confirm_exit = true; }
            else if self.tabs.iter().any(FileTab::is_dirty) { self.prepare_quit(); }
            else { self.allow_quit = true; ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
        }
        if let Some(rx) = &self.status_rx {
            while let Ok(mut status) = rx.try_recv() {
                if let Some((target, since)) = self.pending_seek {
                    if (status.position - target).abs() > 1.0 && since.elapsed() < Duration::from_secs(4) { status.position = target; } else { self.pending_seek = None; }
                }
                reconcile_pause(&mut status, &mut self.pause_pending, self.paused_freeze);
                self.status = status;
                self.status_stamp = Some(std::time::Instant::now());
            }
        }
        if !self.show_preferences && !self.show_information && self.save_rx.is_none() && self.extraction_rx.is_none() {
            let action = ctx.input(|i| {
                if i.key_pressed(egui::Key::Delete) && !i.modifiers.ctrl && !i.modifiers.alt { return Some("delete"); }
                if !i.modifiers.ctrl || i.modifiers.alt { return None; }
                let shift = i.modifiers.shift;
                if i.key_pressed(egui::Key::Z) { return Some(if shift { "redo_chapters" } else { "undo" }); }
                if !shift && i.key_pressed(egui::Key::M) { Some("multiplex") }
                else if !shift && i.key_pressed(egui::Key::O) { Some("open") }
                else if !shift && i.key_pressed(egui::Key::N) { Some("new") }
                else if !shift && i.key_pressed(egui::Key::Q) { Some("quit") }
                else if !shift && i.key_pressed(egui::Key::E) { Some("extract") }
                else { None }
            });
            match action {
                Some("delete") if !ctx.wants_keyboard_input() => {
                    if let Some(tab) = self.tabs.get_mut(self.active) {
                        let selected_font_id = self.selected_font.as_ref().filter(|(source, _)| *source == tab.path).and_then(|(_, name)| tab.attachments.iter().position(|a| &a.name == name));
                        let removed = if tab.chapters_selected {
                            tab.undo.push(UndoRemoval::Chapters(tab.chapters, tab.draft_chapters.take(), tab.chapter_xml.take()));
                            tab.chapters = 0; tab.chapters_removed = true; tab.chapters_selected = false; true
                        } else if let Some(index) = selected_font_id {
                            let attachment = tab.attachments.remove(index); tab.removed_attachment_ids.push(attachment.id);
                            tab.undo.push(UndoRemoval::Attachment(index, attachment)); self.selected_font = None; true
                        } else if let Some(index) = tab.selected_external { tab.remove_external(index) } else if let Some(index) = tab.tracks.iter().position(|track| track.selected && track.edit.include) { tab.remove_track(index) } else { false };
                        if removed { self.message = "Faixa removida do projeto. Use Ctrl+Z para desfazer.".into(); }
                    }
                }
                Some("undo") if !ctx.wants_keyboard_input() => {
                    self.last_chapter_edit = None;
                    if let Some(tab) = self.tabs.get_mut(self.active) { if tab.undo_removal() { self.message = "Alteração desfeita.".into(); } }
                }
                Some("redo_chapters") if !ctx.wants_keyboard_input() => {
                    self.last_chapter_edit = None;
                    if let Some(tab) = self.tabs.get_mut(self.active) { if tab.redo_chapter() { self.message = "Alteração de capítulos refeita.".into(); } }
                }
                Some("new") => self.new_project(),
                Some("quit") => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                Some("extract") => self.extract_all(),
                Some("multiplex") => self.multiplex(),
                Some("open") => if let Some(path) = rfd::FileDialog::new().add_filter("Matroska", &["mkv"]).pick_file() { self.open(path); },
                _ => {}
            }
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect::<Vec<_>>());
        for path in dropped { self.open(path); }
        let mut file_rect = egui::Rect::NOTHING;
        let mut help_rect = egui::Rect::NOTHING;
        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                let file = menu_item(ui, "Arquivo", self.show_file_menu, true, 64.0); file_rect = file.rect;
                if file.hovered() || file.clicked() { self.show_file_menu = true; self.show_help = false; }
                if menu_item(ui, "Informações", false, true, 95.0).clicked() { self.show_file_menu = false; self.show_help = false; self.show_information = true; }
                if menu_item(ui, "Preferências", false, true, 95.0).clicked() { self.show_file_menu = false; self.show_help = false; self.open_preferences(); }
                let help = menu_item(ui, "Ajuda", self.show_help, true, 58.0); help_rect = help.rect;
                if help.hovered() || help.clicked() { self.show_help = true; self.show_file_menu = false; }
            });
            ui.separator();
            ui.horizontal(|ui| {
                let font = egui::TextStyle::Body.resolve(ui.style());
                let labels: Vec<_> = self.tabs.iter().map(tab_name).collect();
                let widths: Vec<_> = labels.iter().map(|name| ui.painter().layout_no_wrap(name.clone(), font.clone(), ui.visuals().text_color()).size().x + 38.0).collect();
                let (visible, overflow, remaining) = visible_tab_range(&widths, self.active, ui.available_width(), ui.spacing().item_spacing.x);
                let room = (ui.available_width() - if overflow { 36.0 } else { 0.0 }).max(1.0);
                let mut close = None;
                for i in visible {
                    let width = widths[i].min(room);
                    let galley = ui.painter().layout_no_wrap(labels[i].clone(), font.clone(), ui.visuals().text_color());
                    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 26.0), egui::Sense::click());
                    if i == self.active || response.hovered() { ui.painter().rect_filled(rect, 0.0, if i == self.active { ui.visuals().widgets.active.weak_bg_fill } else { ui.visuals().widgets.hovered.weak_bg_fill }); }
                    ui.painter().with_clip_rect(rect.shrink2(egui::vec2(5.0, 0.0))).galley(rect.left_center() + egui::vec2(8.0, -galley.size().y / 2.0), galley, ui.visuals().text_color());
                    let close_rect = egui::Rect::from_center_size(egui::pos2(rect.right() - 13.0, rect.center().y), egui::vec2(20.0, 20.0));
                    let close_response = ui.interact(close_rect, response.id.with("close"), egui::Sense::click());
                    if close_response.hovered() { ui.painter().rect_filled(close_rect, 0.0, ui.visuals().error_fg_color); }
                    ui.painter().text(close_rect.center(), egui::Align2::CENTER_CENTER, "×", font.clone(), if close_response.hovered() { egui::Color32::WHITE } else { ui.visuals().text_color() });
                    if close_response.clicked() { close = Some(i); }
                    else if response.clicked() && !close_response.hovered() && self.active != i { self.active = i; self.load_preview = true; }
                    let full_name = self.tabs[i].path.file_name().or_else(|| self.tabs[i].project_path.as_ref().and_then(|p| p.file_name())).unwrap_or(std::ffi::OsStr::new("Sem título")).to_string_lossy();
                    response.on_hover_text(full_name);
                }
                if overflow {
                    ui.add_space(remaining);
                    let tabs_menu = ui.menu_button("   ", |ui| {
                        ui.set_min_width(240.0);
                        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                            for (i, label) in labels.iter().enumerate() {
                                if ui.selectable_label(i == self.active, label).clicked() { self.active = i; self.load_preview = true; ui.close_menu(); }
                            }
                        });
                    }).response;
                    paint_dropdown_icon(ui, tabs_menu.rect, true);
                    tabs_menu.on_hover_text("Projetos abertos");
                }
                if let Some(i) = close { self.request_close_tab(i); }
            });
        });
        if self.show_file_menu || self.show_help {
            let anchor = if self.show_file_menu { file_rect } else { help_rect };
            let pos = egui::pos2(anchor.left(), anchor.bottom());
            let response = egui::Area::new(egui::Id::new("main-dropdown"))
                .order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.set_min_width(if self.show_file_menu { 245.0 } else { 160.0 });
                        if self.show_file_menu {
                            if menu_action(ui, "Abrir", "Ctrl+O", true).clicked() { self.show_file_menu = false; if let Some(path) = rfd::FileDialog::new().add_filter("Matroska", &["mkv"]).pick_file() { self.open(path); } }
                            if menu_action(ui, "Editar cabeçalho", "", true).clicked() { self.show_file_menu = false; self.open_header_editor(); }
                            if menu_action(ui, "Novo", "Ctrl+N", true).clicked() { self.show_file_menu = false; self.new_project(); }
                            if menu_action(ui, "Extrair", "Ctrl+E", !self.tabs.is_empty()).clicked() { self.show_file_menu = false; self.extract_all(); }
                            if menu_action(ui, "Opções de saída", "", !self.tabs.is_empty()).clicked() { self.show_file_menu = false; self.show_mux_options = true; }
                            if menu_action(ui, "Multiplexar", "Ctrl+M", !self.tabs.is_empty()).clicked() { self.show_file_menu = false; self.multiplex(); }
                            ui.separator();
                            if menu_action(ui, "Sair", "Ctrl+Q", true).clicked() { self.show_file_menu = false; ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                        } else {
                            if menu_action(ui, "Verificar atualizações", "", true).clicked() { self.show_help = false; self.check_updates(ctx, true); }
                        }
                    });
                });
            if let Some(pointer) = ctx.pointer_hover_pos() {
                if !anchor.expand(4.0).contains(pointer) && !response.response.rect.expand(4.0).contains(pointer) { self.show_file_menu = false; self.show_help = false; }
            }
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { self.show_file_menu = false; self.show_help = false; }
        }
        if self.show_preferences || self.show_information {
            let mut close = false;
            let mut apply = false;
            let mut close_after_apply = false;
            let information = self.show_information;
            let title = if information { "Informações" } else { "Preferências" };
            let details = self.tabs.get(self.active).map(|tab| (tab.path.clone(), tab.tracks.iter().filter(|track| track.edit.include).count(), tab.chapters, tab.attachments.len()));
            let id = egui::ViewportId::from_hash_of(if information { "information-window" } else { "preferences-window" });
            let position = ctx.input(|i| i.viewport().outer_rect.map(|rect| rect.center() - egui::vec2(300.0, 210.0)));
            let mut builder = egui::ViewportBuilder::default().with_title(title).with_inner_size([600.0, 420.0]).with_min_inner_size([400.0, 300.0]).with_taskbar(false);
            if let Some(position) = position { builder = builder.with_position(position); }
            ctx.show_viewport_immediate(id, builder, |ctx, _| {
                if ctx.input(|i| i.viewport().close_requested()) { close = true; }
                egui::TopBottomPanel::bottom("dialog-footer").show(ctx, |ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if information {
                            if ui.button("Fechar").clicked() { close = true; }
                        } else {
                            if ui.button("Aplicar").clicked() { apply = true; }
                            if ui.button("Cancelar").clicked() { close = true; }
                            if ui.button("OK").clicked() { apply = true; close_after_apply = true; }
                        }
                    });
                });
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.heading(title);
                    if information {
                        if let Some((path, tracks, chapters, attachments)) = &details {
                            if path.as_os_str().is_empty() { ui.label("Projeto sem arquivo de origem."); } else { let label = format!("Arquivo: {}", path.display()); ui.label(truncate_text(&label, 80)).on_hover_text(label); }
                            ui.label(format!("Faixas: {tracks} · Capítulos originais: {chapters} · Anexos: {attachments}"));
                        } else { ui.label("Nenhum arquivo aberto."); }
                    } else {
                        ui.separator();
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(125.0);
                                if ui.selectable_label(self.preferences_page == 0, "Geral").clicked() { self.preferences_page = 0; }
                                if ui.selectable_label(self.preferences_page == 1, "Aparência").clicked() { self.preferences_page = 1; }
                            });
                            ui.separator();
                            egui::ScrollArea::vertical().id_salt("preferences-content").show(ui, |ui| {
                              ui.vertical(|ui| {
                                ui.set_min_width(ui.available_width());
                                if self.preferences_page == 0 {
                                    ui.heading("Geral"); ui.add_space(8.0);
                                    egui::Frame::group(ui.style()).show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.label(egui::RichText::new("Idioma").strong());
                                        dropdown_button(ui, "Português (Brasil)", false);
                                    });
                                } else {
                                    ui.heading("Aparência"); ui.add_space(8.0);
                                    egui::Frame::group(ui.style()).show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.label(egui::RichText::new("Tema").strong());
                                        ui.horizontal_wrapped(|ui| {
                                            for (index, theme) in self.themes.iter().enumerate() {
                                                ui.vertical(|ui| {
                                                    let (rect, response) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), egui::Sense::click());
                                                    ui.painter().rect_filled(rect.shrink(3.0), 4.0, theme.color);
                                                    let stroke = if index == self.preferences_theme_draft { ui.visuals().selection.bg_fill } else { ui.visuals().widgets.inactive.bg_stroke.color };
                                                    ui.painter().rect_stroke(rect, 4.0, egui::Stroke::new(if index == self.preferences_theme_draft { 2.0_f32 } else { 1.0_f32 }, stroke), egui::StrokeKind::Inside);
                                                    if response.on_hover_text(&theme.name).clicked() { self.preferences_theme_draft = index; }
                                                    if ui.selectable_label(index == self.preferences_theme_draft, truncate_text(&theme.name, 20)).clicked() { self.preferences_theme_draft = index; }
                                                });
                                            }
                                        });
                                        if ui.button("Recarregar temas").on_hover_text("Ler novamente os arquivos da pasta themes").clicked() {
                                            let active = self.themes.get(self.selected_theme).map(|t| t.name.clone());
                                            let draft = self.themes.get(self.preferences_theme_draft).map(|t| t.name.clone());
                                            self.themes = theme::load();
                                            self.selected_theme = active.and_then(|name| self.themes.iter().position(|t| t.name == name)).unwrap_or(0);
                                            self.preferences_theme_draft = draft.and_then(|name| self.themes.iter().position(|t| t.name == name)).unwrap_or(self.selected_theme);
                                            self.applied_theme = None;
                                        }
                                        let directory = format!("Pasta dos temas: {}", theme::directory().display());
                                        ui.label(truncate_text(&directory, 55)).on_hover_text(directory);
                                    });
                                    ui.add_space(8.0);
                                    egui::Frame::group(ui.style()).show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.label(egui::RichText::new("Fonte da interface").strong());
                                        let current = self.preferences_draft.interface_font.as_ref().map(|path| {
                                            self.installed_fonts.iter().find(|font| &font.path == path && font.index == self.preferences_draft.interface_font_index).map(|font| font.name.clone())
                                                .unwrap_or_else(|| path.file_name().unwrap_or_default().to_string_lossy().into_owned())
                                        }).unwrap_or_else(|| "Padrão".into());
                                        egui::ComboBox::from_id_salt("interface-font-picker").width(240.0).truncate().selected_text(truncate_text(&current, 32)).show_ui(ui, |ui| {
                                            ui.set_width(240.0);
                                            if ui.selectable_label(self.preferences_draft.interface_font.is_none(), "Padrão").clicked() {
                                                self.preferences_draft.interface_font = None; self.preferences_draft.interface_font_index = 0; ui.close_menu();
                                            }
                                            egui::ScrollArea::vertical().id_salt("installed-font-list").max_height(300.0)
                                                .show_rows(ui, 22.0, self.installed_fonts.len(), |ui, range| {
                                                    for font in &self.installed_fonts[range] {
                                                        let selected = self.preferences_draft.interface_font.as_ref() == Some(&font.path) && self.preferences_draft.interface_font_index == font.index;
                                                        let label = truncate_text(&font.name.replace(['\n', '\r'], " "), 36);
                                                        let tooltip = format!("{}\n{}", font.name, font.path.display());
                                                        if ui.add_sized([220.0, 22.0], egui::Button::new(label).selected(selected).frame(false).truncate()).on_hover_text(tooltip).clicked() {
                                                            self.preferences_draft.interface_font = Some(font.path.clone()); self.preferences_draft.interface_font_index = font.index; ui.close_menu();
                                                        }
                                                    }
                                                });
                                        });
                                        if ui.button("Escolher arquivo de fonte…").on_hover_text("Selecione um arquivo TTF ou OTF.").clicked() {
                                            let mut dialog = rfd::FileDialog::new().set_title("Escolha a fonte da interface").add_filter("Fontes", &["ttf", "otf"]);
                                            if let Some(path) = &self.preferences_draft.interface_font { if let Some(parent) = path.parent() { dialog = dialog.set_directory(parent); } }
                                            if let Some(path) = dialog.pick_file() { self.preferences_draft.interface_font = Some(path); self.preferences_draft.interface_font_index = 0; }
                                        }
                                    });
                                }
                                if !self.preferences_error.is_empty() { ui.colored_label(ui.visuals().error_fg_color, &self.preferences_error); }
                              });
                            });
                        });
                    }
                });
            });
            if apply && !information {
                match self.apply_preferences(ctx) {
                    Ok(()) => { self.preferences_error.clear(); if close_after_apply { close = true; } },
                    Err(error) => self.preferences_error = format!("Não foi possível aplicar: {error}"),
                }
            }
            if close {
                self.show_preferences = false;
                self.show_information = false;
                #[cfg(windows)] if self.disabled_parent != 0 { unsafe { EnableWindow(self.disabled_parent as _, 1); } self.disabled_parent = 0; }
            } else if self.disabled_parent == 0 {
                #[cfg(windows)]
                if let Ok(handle) = frame.window_handle() {
                    if let RawWindowHandle::Win32(handle) = handle.as_raw() {
                        let owner = handle.hwnd.get() as _;
                        if window_owner::attach_dialog(title, owner) {
                            self.disabled_parent = handle.hwnd.get() as usize;
                            unsafe { EnableWindow(owner, 0); }
                            ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus);
                        } else {
                            // Do not block the main window until the dialog exists and is owned.
                            ctx.request_repaint_after(Duration::from_millis(50));
                        }
                    }
                }
            }
        }
        if self.applied_theme != Some(self.selected_theme) {
            if let Some(theme) = self.themes.get(self.selected_theme) {
                ctx.set_visuals(theme.visuals.clone());
                self.applied_theme = Some(self.selected_theme);
            }
        }
        let screen = ctx.screen_rect();
        let tracks_max = (screen.width() - 340.0).max(160.0);
        let edit_max = (screen.height() - 230.0).max(100.0);
        let mut context_menu_open = false;
        egui::SidePanel::left("tracks").resizable(true).default_width(300.0).min_width(160.0).max_width(tracks_max).show(ctx, |ui| {
            ui.heading("Faixas");
            if self.tabs.is_empty() {
                let (rect, response) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click());
                let color = ui.visuals().weak_text_color();
                let font = egui::TextStyle::Body.resolve(ui.style());
                let center = rect.center();
                ui.painter().text(center + egui::vec2(0.0, -12.0), egui::Align2::CENTER_CENTER, "Clique duas vezes ou arraste arquivos", font.clone(), color);
                let left = ui.painter().layout_no_wrap("ou vá em Arquivo".into(), font.clone(), color);
                let right = ui.painter().layout_no_wrap("Abrir".into(), font.clone(), color);
                let icon_size = 15.0;
                let total = left.size().x + right.size().x + icon_size + 12.0;
                let x = center.x - total / 2.0;
                ui.painter().galley(egui::pos2(x, center.y + 9.0 - left.size().y / 2.0), left.clone(), color);
                let icon_x = x + left.size().x + 5.0;
                ui.put(egui::Rect::from_center_size(egui::pos2(icon_x + icon_size / 2.0, center.y + 9.0), egui::vec2(icon_size, icon_size)), egui::Image::from_bytes("bytes://arrow-right.svg", &include_bytes!("../assets/lucide/arrow-right.svg")[..]).sense(egui::Sense::hover()));
                ui.painter().galley(egui::pos2(icon_x + icon_size + 5.0, center.y + 9.0 - right.size().y / 2.0), right, color);
                if response.double_clicked() { if let Some(path) = rfd::FileDialog::new().add_filter("Matroska", &["mkv"]).pick_file() { self.open(path); } }
                return;
            }
            let mut request_create_chapters = false;
            let mut request_add_files = false;
            let mut activate = None;
            let mut font_to_preview = None;
            let mut hovered_font = None;
            let mut font_action: Option<(u64, String, bool)> = None;
            let mut chapter_action: Option<bool> = None;
            if let Some(tab) = self.tabs.get(self.active) {
                if tab.has_ass {
                    ui.push_id(&tab.path, |ui| {
                        let id = ui.make_persistent_id("fonts");
                        let mut state = egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
                        let header = ui.horizontal(|ui| {
                            let folder = ui.add(egui::Image::from_bytes("bytes://folder.svg", &include_bytes!("../assets/lucide/folder.svg")[..]).fit_to_exact_size(egui::vec2(16.0, 16.0)).sense(egui::Sense::click()));
                            let (uri, bytes): (&str, &[u8]) = if state.is_open() { ("bytes://chevron-down.svg", include_bytes!("../assets/lucide/chevron-down.svg")) } else { ("bytes://chevron-right.svg", include_bytes!("../assets/lucide/chevron-right.svg")) };
                            let arrow = ui.add(egui::Button::image(egui::Image::from_bytes(uri.to_owned(), bytes.to_vec()).fit_to_exact_size(egui::vec2(14.0, 14.0))).frame(false));
                            let label = ui.add(egui::Label::new("Fonts").sense(egui::Sense::click()));
                            if folder.clicked() || arrow.clicked() || label.clicked() { state.toggle(ui); }
                        });
                        state.show_body_indented(&header.response, ui, |ui| {
                            let fonts: Vec<_> = tab.attachments.iter().filter(|a| a.is_font).collect();
                            if fonts.is_empty() { ui.label("Nenhuma fonte anexada ao MKV."); }
                            for font in fonts {
                                ui.horizontal(|ui| {
                                    ui.add(egui::Image::from_bytes("bytes://file-type.svg", &include_bytes!("../assets/lucide/file-type.svg")[..]).fit_to_exact_size(egui::vec2(15.0, 15.0)));
                                    let selected = self.selected_font.as_ref().is_some_and(|(source, name)| source == &tab.path && name == &font.name);
                                    let font_label = truncate_text(&font.name, 30);
                                    let response = ui.add(egui::Label::new(&font_label).sense(egui::Sense::click()));
                                    if response.hovered() && !selected { ui.painter().rect_filled(response.rect.expand(2.0), 1.0, ui.visuals().widgets.hovered.weak_bg_fill); ui.painter().text(response.rect.left_center(), egui::Align2::LEFT_CENTER, &font_label, egui::TextStyle::Body.resolve(ui.style()), ui.visuals().text_color()); }
                                    if selected && self.right_selected_font.as_ref().is_some_and(|(path, id)| *path == tab.path && *id == font.id) {
                                        ui.painter().rect_filled(response.rect.expand(2.0), 1.0, ui.visuals().widgets.hovered.weak_bg_fill);
                                        ui.painter().text(response.rect.left_center(), egui::Align2::LEFT_CENTER, &font_label, egui::TextStyle::Body.resolve(ui.style()), ui.visuals().text_color());
                                    }
                                    response.context_menu(|ui| {
                                        if ui.button("Extrair fonte").clicked() { font_action = Some((font.id, font.name.clone(), true)); ui.close_menu(); }
                                        if ui.button("Excluir fonte").clicked() { font_action = Some((font.id, font.name.clone(), false)); ui.close_menu(); }
                                    });
                                    context_menu_open |= response.context_menu_opened();
                                    if response.secondary_clicked() { self.right_selected_font = Some((tab.path.clone(), font.id)); self.selected_font = Some((tab.path.clone(), font.name.clone())); }
                                    if response.clicked() {
                                        self.right_selected_font = None;
                                        if !tab.chapters_selected && tab.selected_external.is_none() && !tab.tracks.iter().any(|track| track.selected) {
                                            self.selected_font = Some((tab.path.clone(), font.name.clone()));
                                        }
                                        if !self.preview_font.as_ref().is_some_and(|(source, name)| source == &tab.path && name == &font.name) { font_to_preview = Some(font.clone()); }
                                    }
                                    if response.hovered() && !context_menu_open && !self.context_menu_open && !response.secondary_clicked() {
                                        hovered_font = Some((tab.path.clone(), font.id));
                                        let loaded = self.preview_font.as_ref().is_some_and(|(source, name)| source == &tab.path && name == &font.name);
                                        if !loaded && self.last_hover_font.as_ref() != hovered_font.as_ref() { font_to_preview = Some(font.clone()); }
                                        let pos = egui::pos2(ui.clip_rect().left() + 4.0, response.rect.bottom() + 4.0);
                                        let max_width = (ui.clip_rect().width() - 22.0).max(70.0);
                                        egui::show_tooltip_at(ctx, ui.layer_id(), response.id.with("preview"), pos, |ui| {
                                            ui.set_max_width(max_width);
                                            ui.label(egui::RichText::new(truncate_text(&font.name, 70)).strong());
                                            if loaded {
                                                ui.label(egui::RichText::new("Lorem ipsum dolor sit amet, consectetur adipiscing elit.").font(egui::FontId::new(20.0, egui::FontFamily::Name("fonte-anexada".into()))));
                                            } else { ui.label("Carregando prévia..."); }
                                        });
                                    }
                                });
                            }
                        });
                    });
                }
            }
            let mut open_chapter_editor = false;
            if let Some(tab) = self.tabs.get_mut(self.active) {
                if tab.chapters > 0 || tab.draft_chapters.is_some() || tab.chapter_xml.is_some() {
                    let count = tab.chapter_xml.as_ref().and_then(|xml| chapters::parse(xml).ok()).map_or_else(|| tab.draft_chapters.as_ref().map_or(tab.chapters, Vec::len), |root| chapters::count(&root));
                    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), egui::Sense::click());
                    if response.hovered() && !tab.chapters_selected { ui.painter().rect_filled(rect.shrink(0.5), 2.0, ui.visuals().widgets.hovered.weak_bg_fill); }
                    if tab.chapters_selected && self.right_selected_chapter.as_ref() == Some(&tab.path) { ui.painter().rect_filled(rect.shrink(0.5), 2.0, ui.visuals().widgets.hovered.weak_bg_fill); }
                    if tab.chapters_selected { ui.painter().rect_stroke(rect.shrink(0.5), 2.0, egui::Stroke::new(1.0_f32, ui.visuals().selection.bg_fill), egui::StrokeKind::Inside); }
                    ui.put(egui::Rect::from_min_size(rect.left_top() + egui::vec2(5.0, 5.0), egui::vec2(16.0, 16.0)), egui::Image::from_bytes("bytes://book-open.svg", &include_bytes!("../assets/lucide/book-open.svg")[..]).sense(egui::Sense::hover()));
                    ui.painter().text(rect.left_center() + egui::vec2(26.0, 0.0), egui::Align2::LEFT_CENTER, format!("Capítulos ({})", count), egui::TextStyle::Body.resolve(ui.style()), ui.visuals().text_color());
                    response.context_menu(|ui| {
                        if ui.button("Extrair capítulos").clicked() { chapter_action = Some(true); ui.close_menu(); }
                        if ui.button("Excluir capítulos").clicked() { chapter_action = Some(false); ui.close_menu(); }
                    });
                    context_menu_open |= response.context_menu_opened();
                    if response.secondary_clicked() { self.right_selected_chapter = Some(tab.path.clone()); }
                    else if response.clicked() { self.right_selected_chapter = None; }
                    if response.clicked() || response.secondary_clicked() { tab.chapters_selected = true; tab.selected_external = None; for track in &mut tab.tracks { track.selected = false; } self.selected_font = None; open_chapter_editor = true; }
                }
            }
            if open_chapter_editor { self.prepare_chapter_editor(); }
            if let Some((id, name, extracting)) = font_action {
                if extracting {
                    if self.extraction_rx.is_some() { self.message = "Já existe uma extração em andamento.".into(); }
                    else if let Some(destination) = rfd::FileDialog::new().set_title("Extrair fonte").set_file_name(&name).save_file() {
                        let source = self.tabs[self.active].path.clone();
                        let mut destination = destination;
                        if destination.extension().is_none() { if let Some(ext) = std::path::Path::new(&name).extension() { destination.set_extension(ext); } }
                        let (tx, rx) = mpsc::channel(); self.extraction_rx = Some(rx);
                        self.message = "Extraindo fonte. Aguarde...".into();
                        std::thread::spawn(move || { let _ = tx.send(extraction::extract_attachment_to_file(source, destination, id)); });
                    }
                } else if let Some(tab) = self.tabs.get_mut(self.active) {
                    if let Some(index) = tab.attachments.iter().position(|a| a.id == id) {
                        let attachment = tab.attachments.remove(index); tab.removed_attachment_ids.push(id);
                        tab.undo.push(UndoRemoval::Attachment(index, attachment)); self.selected_font = None;
                        self.message = "Fonte removida do projeto. Use Ctrl+Z para desfazer.".into();
                    }
                }
            }
            if let Some(extracting) = chapter_action {
                if extracting {
                    self.prepare_chapter_editor();
                    if self.extraction_rx.is_some() { self.message = "Já existe uma extração em andamento.".into(); }
                    else if let Some(mut destination) = rfd::FileDialog::new().set_title("Extrair capítulos").add_filter("Capítulos XML", &["xml"]).set_file_name("capitulos.xml").save_file() {
                        if destination.extension().is_none() { destination.set_extension("xml"); }
                        let tab = &self.tabs[self.active]; let source = tab.path.clone(); let xml = tab.chapter_xml.clone();
                        let (tx, rx) = mpsc::channel(); self.extraction_rx = Some(rx);
                        self.message = "Extraindo capítulos. Aguarde...".into();
                        std::thread::spawn(move || { let _ = tx.send(extraction::extract_chapters_to_file(source, destination, xml)); });
                    }
                } else if let Some(tab) = self.tabs.get_mut(self.active) {
                    tab.undo.push(UndoRemoval::Chapters(tab.chapters, tab.draft_chapters.take(), tab.chapter_xml.take()));
                    tab.chapters = 0; tab.chapters_removed = true; tab.chapters_selected = false;
                    self.message = "Capítulos removidos do projeto. Use Ctrl+Z para desfazer.".into();
                }
            }
            let mut extract_track_id = None;
            if let Some(tab) = self.tabs.get_mut(self.active) {
                let mut clicked = None;
                let mut remove = None;
                for (i, track) in tab.tracks.iter().enumerate() {
                    if !track.edit.include { continue; }
                    let kind = match track.kind.as_str() { "subtitles" => "sub", "audio" => "audio", "video" => "video", _ => "" };
                    let active = track.edit.source.is_none() && self.status.tracks.iter().any(|(index, mpv_kind, _, selected)| *index == track.id && mpv_kind == kind && *selected);
                    let label = match track.kind.as_str() { "video" => "Vídeo", "audio" => "Áudio", "subtitles" => "Legenda", _ => "Faixa" };
                    let text = if let Some(path) = &track.edit.source { format!("{} | {} | {} — {}", track.id, label, track.codec, path.file_name().unwrap_or_default().to_string_lossy()) } else { format!("{} | {} | {}", track.id, label, track.codec) };
                    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), egui::Sense::click());
                    if response.hovered() && !track.selected { ui.painter().rect_filled(rect.shrink(0.5), 2.0, ui.visuals().widgets.hovered.weak_bg_fill); }
                    if track.selected && self.right_selected_track.as_ref().is_some_and(|(path, id)| *path == track.edit.source.clone().unwrap_or_else(|| tab.path.clone()) && *id == track.id) {
                        ui.painter().rect_filled(rect.shrink(0.5), 2.0, ui.visuals().widgets.hovered.weak_bg_fill);
                    }
                    if track.selected {
                        ui.painter().rect_stroke(rect.shrink(0.5), 2.0, egui::Stroke::new(1.0_f32, ui.visuals().selection.bg_fill), egui::StrokeKind::Inside);
                    }
                    let (uri, bytes): (&str, &[u8]) = match track.kind.as_str() {
                        "video" => ("bytes://video.svg", include_bytes!("../assets/lucide/video.svg")),
                        "audio" => ("bytes://audio-lines.svg", include_bytes!("../assets/lucide/audio-lines.svg")),
                        "subtitles" => ("bytes://captions.svg", include_bytes!("../assets/lucide/captions.svg")),
                        _ => ("bytes://file.svg", include_bytes!("../assets/lucide/file.svg")),
                    };
                    ui.put(egui::Rect::from_min_size(rect.left_top() + egui::vec2(5.0, 5.0), egui::vec2(16.0, 16.0)), egui::Image::from_bytes(uri.to_owned(), bytes.to_vec()).sense(egui::Sense::hover()));
                    if active { ui.painter().circle_filled(rect.left_center() + egui::vec2(26.0, 0.0), 3.0, ui.visuals().selection.bg_fill); }
                    ui.painter().with_clip_rect(rect).text(rect.left_center() + egui::vec2(34.0, 0.0), egui::Align2::LEFT_CENTER, truncate_text(&text, 50), egui::TextStyle::Body.resolve(ui.style()), ui.visuals().text_color());
                    if text.chars().count() > 50 { response.clone().on_hover_text(&text); }
                    response.context_menu(|ui| {
                        if track.edit.source.is_none() && ui.button("Extrair faixa").clicked() { extract_track_id = Some(track.id); ui.close_menu(); }
                        if ui.button("Excluir faixa").clicked() { remove = Some(i); ui.close_menu(); }
                    });
                    context_menu_open |= response.context_menu_opened();
                    if response.secondary_clicked() {
                        self.right_selected_track = Some((track.edit.source.clone().unwrap_or_else(|| tab.path.clone()), track.id));
                        clicked = Some(i);
                    } else if response.clicked() || response.double_clicked() {
                        self.right_selected_track = None;
                        clicked = Some(i);
                    }
                    if response.double_clicked() {
                        if track.edit.source.is_none() { activate = Some((track.id, track.kind.clone())); }
                        else { self.message = "A prévia de faixas externas ainda não está disponível.".into(); }
                    }
                }
                if let Some(i) = clicked {
                    tab.chapters_selected = false;
                    tab.selected_external = None;
                    for (index, track) in tab.tracks.iter_mut().enumerate() { track.selected = index == i; }
                }
                if let Some(index) = remove { if tab.remove_track(index) { self.message = "Faixa removida do projeto. Use Ctrl+Z para desfazer.".into(); } }
            }
            if let Some(track_id) = extract_track_id { self.extract_track(track_id); }
            if let Some(tab) = self.tabs.get(self.active) {
                let other = tab.attachments.iter().filter(|a| !a.is_font || !tab.has_ass).count();
                if other > 0 { ui.collapsing(format!("Anexos ({})", other), |ui| {
                    for attachment in tab.attachments.iter().filter(|a| !a.is_font || !tab.has_ass) {
                        ui.horizontal(|ui| { ui.add(egui::Image::from_bytes("bytes://paperclip.svg", &include_bytes!("../assets/lucide/paperclip.svg")[..]).fit_to_exact_size(egui::vec2(15.0, 15.0))); ui.label(truncate_text(&attachment.name, 40)).on_hover_text(&attachment.name); });
                    }
                }); }
            }
            if hovered_font.is_none() && self.last_hover_font.is_some() {
                if let Some((source, name)) = &self.selected_font {
                    if self.preview_font.as_ref() != Some(&(source.clone(), name.clone())) {
                        if let Some(tab) = self.tabs.get(self.active).filter(|tab| &tab.path == source) {
                            font_to_preview = tab.attachments.iter().find(|font| &font.name == name).cloned();
                        }
                    }
                }
            }
            let mut select_external = None;
            let mut remove_external = None;
            if let Some(tab) = self.tabs.get(self.active) {
                for (index, path) in tab.external.iter().enumerate() {
                    if tab.tracks.iter().any(|track| track.edit.source.as_ref() == Some(path)) { continue; }
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                    let (uri, bytes): (&str, &[u8]) = match ext.as_str() {
                        "srt" | "ass" | "ssa" | "vtt" | "sup" => ("bytes://captions.svg", include_bytes!("../assets/lucide/captions.svg")),
                        "aac" | "ac3" | "eac3" | "dts" | "flac" | "mp3" | "wav" | "mka" => ("bytes://audio-lines.svg", include_bytes!("../assets/lucide/audio-lines.svg")),
                        "ttf" | "otf" | "ttc" => ("bytes://file-type.svg", include_bytes!("../assets/lucide/file-type.svg")),
                        "xml" | "txt" => ("bytes://book-open.svg", include_bytes!("../assets/lucide/book-open.svg")),
                        _ => ("bytes://video.svg", include_bytes!("../assets/lucide/video.svg")),
                    };
                    ui.horizontal(|ui| {
                        ui.add(egui::Image::from_bytes(uri.to_owned(), bytes.to_vec()).fit_to_exact_size(egui::vec2(16.0, 16.0)));
                        let row = ui.selectable_label(tab.selected_external == Some(index), format!("{} (externo)", truncate_text(&name, 42))).on_hover_text(path.display().to_string());
                        if row.clicked() { select_external = Some(index); }
                        row.context_menu(|ui| { if ui.button("Excluir faixa").clicked() { remove_external = Some(index); ui.close_menu(); } });
                        context_menu_open |= row.context_menu_opened();
                    });
                }
            }
            if let Some(tab) = self.tabs.get_mut(self.active) {
                if let Some(index) = select_external { tab.selected_external = Some(index); tab.chapters_selected = false; for track in &mut tab.tracks { track.selected = false; } self.selected_font = None; }
                if let Some(index) = remove_external { if tab.remove_external(index) { self.message = "Arquivo removido do projeto. Use Ctrl+Z para desfazer.".into(); } }
            }
            let can_create = self.tabs.get(self.active).is_some_and(|tab| tab.chapters == 0 && tab.draft_chapters.is_none());
            let remaining = ui.available_size();
            let (_, blank) = ui.allocate_exact_size(egui::vec2(remaining.x, (remaining.y - 48.0).max(0.0)), egui::Sense::click());
            blank.context_menu(|ui| {
                if can_create && ui.button("Criar capítulos").clicked() { request_create_chapters = true; ui.close_menu(); }
                if ui.button("Adicionar faixas").clicked() { request_add_files = true; ui.close_menu(); }
            });
            context_menu_open |= blank.context_menu_opened();
            let add_button = ui.add(egui::Button::image(egui::Image::from_bytes("bytes://add-button.svg", &include_bytes!("../assets/lucide/add-button.svg")[..]).fit_to_exact_size(egui::vec2(32.0, 32.0))).frame(false).min_size(egui::vec2(32.0, 32.0)));
            if add_button.hovered() { ui.painter().rect_filled(add_button.rect, 2.0, egui::Color32::from_white_alpha(40)); }
            if add_button.on_hover_text("Adicionar arquivos").clicked() { request_add_files = true; }
            if request_create_chapters {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    tab.chapters_removed = false;
                    tab.draft_chapters = Some(vec![ChapterDraft { title: "Capítulo 1".into(), seconds: 0.0 }]);
                    tab.chapters_selected = true;
                    for track in &mut tab.tracks { track.selected = false; }
                    self.selected_font = None;
                }
                self.prepare_chapter_editor();
            }
            if request_add_files {
                if let Some(paths) = rfd::FileDialog::new().set_title("Adicionar arquivos ao projeto").pick_files() {
                    if let Some(tab) = self.tabs.get_mut(self.active) {
                        let mut errors = Vec::new();
                        for path in paths {
                            if tab.external.contains(&path) || path == tab.path { continue; }
                            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
                            if matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "xml" | "txt") { tab.external.push(path); }
                            else { match identify_external_tracks(&path) { Ok(tracks) => { tab.tracks.extend(tracks); tab.external.push(path); }, Err(error) => errors.push(error) } }
                        }
                        self.message = if errors.is_empty() { "Arquivos adicionados à sessão.".into() } else { errors.join("; ") };
                    }
                }
            }
            self.last_hover_font = hovered_font;
            if let Some(font) = font_to_preview { self.preview_attachment_font(ctx, font); }
            if let Some((track_id, kind)) = activate {
                let player_kind = match kind.as_str() { "video" => "video", "audio" => "audio", "subtitles" => "sub", _ => "" };
                let property = match player_kind { "video" => "vid", "audio" => "aid", "sub" => "sid", _ => "" };
                if let Some((_, _, mpv_id, _)) = self.status.tracks.iter().find(|(index, t, _, _)| *index == track_id && t == player_kind).cloned() {
                    self.player_command(serde_json::json!(["set_property", property, mpv_id]));
                    if player_kind == "sub" { self.player_command(serde_json::json!(["set_property", "sub-visibility", true])); }
                } else { self.message = "Não foi possível identificar esta faixa na prévia.".into(); }
            }
        });
        if !context_menu_open {
            let track_closed = self.right_selected_track.take().is_some();
            let font_closed = self.right_selected_font.take().is_some();
            let chapter_closed = self.right_selected_chapter.take().is_some();
            if font_closed && self.tabs.get(self.active).is_some_and(|tab| tab.chapters_selected || tab.selected_external.is_some() || tab.tracks.iter().any(|track| track.selected)) { self.selected_font = None; }
            if track_closed || font_closed || chapter_closed { ctx.request_repaint(); }
        }
        self.context_menu_open = context_menu_open;
        if self.playing_file.as_ref().is_some_and(|p| self.tabs.get(self.active).map(|t| &t.path) != Some(p)) { self.stop_player(); }
        if self.load_preview { self.load_preview = false; self.start_player(frame, true); }
        egui::TopBottomPanel::bottom("edit_panel_v2").resizable(true).default_height((screen.height() * 0.48).min(edit_max)).min_height(100.0).max_height(edit_max).show(ctx, |ui| {
            egui::ScrollArea::vertical().id_salt("editing-panel-scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.heading("Edição");
            if self.tabs.get(self.active).is_some_and(|tab| tab.chapters_selected) {
                let chapter_before = self.tabs.get(self.active).and_then(|tab| tab.chapter_xml.clone());
                let mut undo_chapters = false; let mut redo_chapters = false;
                ui.horizontal_wrapped(|ui| {
                    let can_undo = self.tabs.get(self.active).is_some_and(|tab| matches!(tab.undo.last(), Some(UndoRemoval::ChapterEdit(_))));
                    let can_redo = self.tabs.get(self.active).is_some_and(|tab| !tab.chapter_redo.is_empty());
                    if ui.add_enabled(can_undo, egui::Button::new("Desfazer")).on_hover_text("Ctrl+Z").clicked() { undo_chapters = true; }
                    if ui.add_enabled(can_redo, egui::Button::new("Refazer")).on_hover_text("Ctrl+Shift+Z").clicked() { redo_chapters = true; }
                });
                ui.label("Edite os capítulos; use Multiplexar ou exporte XML para guardar as alterações.");
                let mut import = false;
                let mut export = false;
                let mut export_mkv = false;
                let mut export_simple = false;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Importar capítulos").clicked() { import = true; }
                    if ui.button("Exportar XML").clicked() { export = true; }
                    if ui.button("Exportar TXT").on_hover_text("O formato simples guarda apenas os tempos iniciais e nomes; idiomas e outras propriedades não são incluídos.").clicked() { export_simple = true; }
                    if ui.add_enabled(self.extraction_rx.is_none(), egui::Button::new("Criar MKV com capítulos")).on_hover_text("Cria uma cópia do MKV original aplicando apenas os capítulos; outras edições do projeto não são aplicadas.").clicked() { export_mkv = true; }
                });
                if import {
                    if let Some(path) = rfd::FileDialog::new().add_filter("Capítulos", &["xml", "txt", "cue"]).pick_file() {
                        let result = (|| -> Result<String, String> {
                            if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 4 * 1024 * 1024 { return Err("O XML de capítulos excede 4 MB.".into()); }
                            let xml = String::from_utf8(std::fs::read(&path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
                            if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("txt")) { chapters::serialize(&chapters::parse_simple(&xml)?) } else if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("cue")) { chapters::serialize(&chapters::parse_cue(&xml)?) } else { chapters::parse(&xml)?; Ok(xml) }
                        })();
                        match result { Ok(xml) => { if let Some(tab) = self.tabs.get_mut(self.active) { tab.chapter_xml = Some(xml); tab.preview_edition = None; } self.message = "Capítulos importados para o projeto.".into(); }, Err(e) => self.message = format!("Falha ao importar capítulos: {e}") }
                    }
                }
                if export {
                    if let Some(xml) = self.tabs.get(self.active).and_then(|tab| tab.chapter_xml.as_ref()) {
                        if let Err(e) = chapters::parse(xml).and_then(|root| chapters::validate_times(&root)) {
                            self.message = format!("Corrija os tempos antes de exportar: {e}");
                        } else if let Some(chosen) = rfd::FileDialog::new().add_filter("Capítulos XML", &["xml"]).set_file_name("capitulos.xml").save_file() {
                            let mut path = chosen.clone();
                            if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("xml")) { path.set_extension("xml"); }
                            let result = (|| -> Result<(), String> {
                                if path != chosen && path.exists() { return Err("O arquivo XML já existe; escolha-o para confirmar a substituição.".into()); }
                                let tab = &self.tabs[self.active];
                                let same = |a: &std::path::Path, b: &std::path::Path| a == b || a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(x, y)| x == y);
                                if (!tab.path.as_os_str().is_empty() && same(&path, &tab.path)) || tab.external.iter().any(|source| same(&path, source)) || tab.project_path.as_ref().is_some_and(|source| same(&path, source)) { return Err("O destino pertence a um arquivo de origem ou projeto.".into()); }
                                let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Destino inválido")?).map_err(|e| e.to_string())?;
                                temp.write_all(xml.as_bytes()).map_err(|e| e.to_string())?;
                                temp.persist(&path).map_err(|e| e.error.to_string())?;
                                Ok(())
                            })();
                            match result { Ok(()) => self.message = format!("Capítulos exportados: {}", path.display()), Err(e) => self.message = format!("Falha ao exportar capítulos: {e}") }
                        }
                    }
                }
                if export_simple {
                    if let Some(xml) = self.tabs.get(self.active).and_then(|tab| tab.chapter_xml.as_ref()) {
                        match chapters::parse(xml).and_then(|root| chapters::export_simple(&root)) {
                            Ok(contents) => if let Some(path) = rfd::FileDialog::new().set_title("Exportar capítulos simples (TXT)").add_filter("Capítulos simples", &["txt"]).set_file_name("capitulos.txt").save_file() {
                                let mut path = path; if path.extension().is_none() { path.set_extension("txt"); }
                                let result = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).and_then(|mut f| f.write_all(contents.as_bytes()));
                                self.message = match result { Ok(()) => format!("Capítulos exportados: {}", path.display()), Err(e) => format!("Não foi possível exportar (use um nome novo): {e}") };
                            },
                            Err(error) => self.message = format!("Não foi possível exportar TXT: {error}"),
                        }
                    }
                }
                if export_mkv {
                    if let Some(tab) = self.tabs.get(self.active) {
                        if tab.path.as_os_str().is_empty() { self.message = "Abra um MKV de origem antes de criar a cópia.".into(); }
                        else if let Some(xml) = tab.chapter_xml.clone() {
                            if let Err(error) = chapters::parse(&xml).and_then(|root| chapters::validate_times(&root)) { self.message = format!("Corrija os capítulos: {error}"); }
                            else if let Some(destination) = rfd::FileDialog::new().add_filter("Matroska", &["mkv"]).set_file_name("capitulos-editados.mkv").save_file() {
                                let mut destination = destination;
                                if destination.extension().is_none() { destination.set_extension("mkv"); }
                                let source = tab.path.clone();
                                let (tx, rx) = mpsc::channel(); self.extraction_rx = Some(rx);
                                std::thread::spawn(move || { let _ = tx.send(chapter_export::export(&source, &destination, &xml)); });
                            }
                        }
                    }
                }
                let mut shift_direction = 0i128;
                ui.horizontal_wrapped(|ui| {
                    ui.label("Deslocar todos os capítulos:");
                    ui.add(egui::TextEdit::singleline(&mut self.chapter_shift_seconds).hint_text("segundos").desired_width(80.0));
                    if ui.button("Antecipar").on_hover_text("Subtrair o tempo informado").clicked() { shift_direction = -1; }
                    if ui.button("Atrasar").on_hover_text("Somar o tempo informado").clicked() { shift_direction = 1; }
                });
                let mut remove_ends = false;
                let mut sort_chapters = false;
                let mut apply_language = false;
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Remover todos os tempos finais").clicked() { remove_ends = true; }
                    if ui.button("Ordenar por início").on_hover_text("Ordena capítulos e subcapítulos pelo tempo inicial, dentro de cada nível.").clicked() { sort_chapters = true; }
                    ui.label("Idioma de todos:");
                    let selected_code = if self.chapter_language.is_empty() { "und".to_owned() } else { self.chapter_language.clone() };
                    let selected_label = languages::REGIONAL.iter().find(|(_, code, _)| *code == selected_code).map(|(label, _, _)| (*label).to_owned())
                        .or_else(|| languages::all().iter().find(|l| l.iso3 == selected_code).map(|l| l.label())).unwrap_or_else(|| "Selecione um idioma".into());
                    if dropdown_button(ui, &truncate_text(&selected_label, 34), true).on_hover_text("Escolher idioma").clicked() { self.track_language_target = None; self.header_language_target = None; self.show_language_picker = true; }
                    if ui.button("Aplicar idioma").clicked() { apply_language = true; }
                });
                let preview_seconds = self.playing_file.as_ref().map(|_| self.seek_position);
                let chapter_tab_path = self.tabs.get(self.active).map(|tab| tab.path.clone());
                if let Some(xml) = self.tabs.get_mut(self.active).and_then(|tab| tab.chapter_xml.as_mut()) {
                    match chapters::parse(xml) {
                        Ok(mut root) => {
                            if remove_ends || apply_language || sort_chapters {
                                let result = if remove_ends { chapters::remove_end_times(&mut root) } else if sort_chapters { chapters::sort_by_start(&mut root) } else { chapters::set_all_languages(&mut root, if self.chapter_language.is_empty() { "und" } else { &self.chapter_language }) };
                                match result.and_then(|_| chapters::serialize(&root)) {
                                    Ok(updated) => { *xml = updated; self.message = "Capítulos atualizados. Multiplexe para guardar as alterações.".into(); },
                                    Err(error) => self.message = format!("Não foi possível atualizar os capítulos: {error}"),
                                }
                            }
                            if shift_direction != 0 {
                                let seconds = self.chapter_shift_seconds.trim().replace(',', ".").parse::<f64>();
                                match seconds {
                                    Ok(value) if value.is_finite() && value >= 0.0 && value <= 1_000_000_000.0 => {
                                        let offset = (value * 1_000_000_000.0).round() as i128 * shift_direction;
                                        match chapters::shift_times(&mut root, offset).and_then(|_| chapters::serialize(&root)) {
                                            Ok(updated) => { *xml = updated; self.message = "Tempos ajustados. Multiplexe para guardar as alterações.".into(); },
                                            Err(error) => self.message = format!("Não foi possível ajustar os capítulos: {error}"),
                                        }
                                    },
                                    _ => self.message = "Informe uma quantidade válida de segundos, igual ou maior que zero.".into(),
                                }
                            }
                            if let Err(error) = chapters::validate_times(&root) { ui.colored_label(ui.visuals().error_fg_color, error); }
                            for warning in chapters::structure_warnings(&root) { ui.colored_label(egui::Color32::from_rgb(220, 169, 72), format!("Aviso: {warning}")); }
                            if ui.push_id((self.active, &chapter_tab_path), |ui| chapters::edit(ui, &mut root, preview_seconds, (self.status.duration > 0.0).then_some(self.status.duration), if self.chapter_language.is_empty() { "und" } else { &self.chapter_language })).inner {
                                match chapters::serialize(&root) { Ok(updated) => *xml = updated, Err(e) => self.message = format!("Falha ao atualizar capítulos: {e}") }
                            }
                        },
                        Err(e) => { ui.colored_label(ui.visuals().error_fg_color, e); }
                    }
                } else { ui.label("Selecione os capítulos novamente para tentar carregá-los."); }
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    if let Some(before) = chapter_before {
                        if tab.chapter_xml.as_ref().is_some_and(|after| after != &before) {
                            let focus = if ctx.wants_keyboard_input() { ctx.memory(|memory| memory.focused()) } else { None };
                            let now = std::time::Instant::now();
                            let coalesce = focus.is_some_and(|id| self.last_chapter_edit.is_some_and(|(index, last, time)| index == self.active && last == id && now.duration_since(time) < Duration::from_secs(2)));
                            tab.record_chapter_edit(before, coalesce);
                            self.last_chapter_edit = focus.map(|id| (self.active, id, now));
                        }
                    }
                    if undo_chapters || redo_chapters {
                        self.last_chapter_edit = None;
                        if undo_chapters { tab.undo_removal(); } else { tab.redo_chapter(); }
                    }
                }
            } else if let Some(tab) = self.tabs.get_mut(self.active) {
                if let Some(index) = tab.tracks.iter().position(|track| track.selected && track.edit.include) {
                    let track = &mut tab.tracks[index];
                    ui.label(format!("Propriedades: {} · {}", track.kind, track.codec));
                    ui.horizontal(|ui| { ui.label("Nome:"); ui.add(egui::TextEdit::singleline(&mut track.edit.name).desired_width(220.0)); });
                    let language = &track.edit.language;
                    let label = languages::REGIONAL.iter().find(|(_, code, _)| *code == language).map(|(label, _, _)| (*label).to_owned())
                        .or_else(|| languages::all().iter().find(|item| item.iso3 == language || item.ietf() == language).map(|item| item.label())).unwrap_or_else(|| language.clone());
                    ui.horizontal(|ui| {
                        ui.label("Idioma:");
                        if dropdown_button(ui, &truncate_text(&label, 32), true).on_hover_text(&label).clicked() {
                            self.track_language_target = Some((self.active, track.edit.source.clone(), track.id));
                            self.header_language_target = None; self.chapter_language_search.clear(); self.show_language_picker = true;
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut track.edit.default_track, "Faixa padrão");
                        ui.checkbox(&mut track.edit.forced_track, "Forçada").on_hover_text("Sinaliza que a faixa contém conteúdo que deve ser exibido conforme as preferências do player.");
                    });
                    ui.separator();
                    ui.label("Sincronização");
                    ui.small("Os ajustes são aplicados ao multiplexar; a prévia não muda.");
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Atraso:");
                        ui.add(egui::DragValue::new(&mut track.edit.options.delay_ms).range(-86_400_000..=86_400_000).speed(10).suffix(" ms"))
                            .on_hover_text("Valores positivos atrasam; negativos antecipam. A prévia não aplica esse ajuste.");
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Ajuste de duração:");
                        ui.add(egui::DragValue::new(&mut track.edit.options.stretch_num).range(1..=1_000_000)); ui.label("/");
                        ui.add(egui::DragValue::new(&mut track.edit.options.stretch_den).range(1..=1_000_000));
                    });
                    ui.label("Sinalizadores adicionais");
                    ui.push_id((track.edit.source.clone(), track.id), |ui| {
                        track_flag_picker(ui, "Acessibilidade auditiva:", &mut track.edit.options.hearing_impaired);
                        track_flag_picker(ui, "Acessibilidade visual:", &mut track.edit.options.visual_impaired);
                        track_flag_picker(ui, "Descrição textual:", &mut track.edit.options.text_descriptions);
                        track_flag_picker(ui, "Idioma original:", &mut track.edit.options.original);
                        track_flag_picker(ui, "Comentários:", &mut track.edit.options.commentary);
                    });
                    let mut direction = 0;
                    ui.horizontal(|ui| {
                        if ui.button("Subir faixa").clicked() { direction = -1; }
                        if ui.button("Descer faixa").clicked() { direction = 1; }
                    });
                    if direction != 0 { tab.move_track(index, direction); }
                }
            }
            if !self.message.is_empty() { ui.label(truncate_text(&self.message, 160)).on_hover_text(&self.message); }
            });
        });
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
                ui.heading("Prévia");
                if preview_editions.len() > 1 {
                    if let Some(tab) = self.tabs.get_mut(self.active) {
                        let label = tab.preview_edition.and_then(|selected| preview_editions.iter().find(|(index, _)| *index == selected).map(|(_, label)| label.as_str())).unwrap_or("Padrão");
                        ui.label("Edição:");
                        egui::ComboBox::from_id_salt(("preview-edition", self.active)).width(130.0).selected_text(truncate_text(label, 25)).show_ui(ui, |ui| {
                            ui.selectable_value(&mut tab.preview_edition, None, "Padrão");
                            for (index, name) in &preview_editions { ui.selectable_value(&mut tab.preview_edition, Some(*index), truncate_text(name, 35)); }
                        }).response.on_hover_text("Quando a edição existe sem alterações no arquivo, o player também troca de edição e reinicia a reprodução.");
                        let synchronized = self.playing_file.as_ref() == Some(&tab.path) && edition_is_synchronized(source_edition_match, self.status.current_edition);
                        if !synchronized { ui.weak("Só marcadores").on_hover_text("O player ainda não confirmou esta edição; edições alteradas são mostradas apenas nos marcadores."); }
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
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://chevrons-left.svg", include_bytes!("../assets/lucide/chevrons-left.svg")))).on_hover_text("Voltar 1 minuto e 30 segundos").clicked() { self.paused_freeze = None; self.player_command(serde_json::json!(["seek", -90, "relative+exact"])); }
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://rewind.svg", include_bytes!("../assets/lucide/rewind.svg")))).on_hover_text("Voltar 5 segundos").clicked() { self.paused_freeze = None; self.player_command(serde_json::json!(["seek", -5, "relative+exact"])); }
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://skip-back.svg", include_bytes!("../assets/lucide/skip-back.svg")))).on_hover_text("Voltar um quadro").clicked() { self.paused_freeze = None; self.player_command(serde_json::json!(["frame-back-step"])); }
                let paused = !enabled || self.status.paused;
                let icon = if paused { image("bytes://play.svg", include_bytes!("../assets/lucide/play.svg")) } else { image("bytes://pause.svg", include_bytes!("../assets/lucide/pause.svg")) };
                if ui.add_enabled(self.tabs.get(self.active).is_some_and(|tab| !tab.path.as_os_str().is_empty()), egui::Button::image(icon)).on_hover_text(if paused { "Reproduzir" } else { "Pausar" }).clicked() {
                    if enabled { let target = !paused; self.pause_pending = Some((target, std::time::Instant::now())); self.paused_freeze = if target { Some(self.seek_position) } else { None }; self.player_command(serde_json::json!(["set_property", "pause", target])); self.status.position = self.seek_position; self.status_stamp = Some(std::time::Instant::now()); self.status.paused = target; } else { self.start_player(frame, false); }
                }
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://square.svg", include_bytes!("../assets/lucide/square.svg")))).on_hover_text("Parar").clicked() { self.stop_player(); }
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://skip-forward.svg", include_bytes!("../assets/lucide/skip-forward.svg")))).on_hover_text("Avançar um quadro").clicked() { self.paused_freeze = None; self.player_command(serde_json::json!(["frame-step"])); }
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://fast-forward.svg", include_bytes!("../assets/lucide/fast-forward.svg")))).on_hover_text("Avançar 5 segundos").clicked() { self.paused_freeze = None; self.player_command(serde_json::json!(["seek", 5, "relative+exact"])); }
                if ui.add_enabled(enabled, egui::Button::image(image("bytes://chevrons-right.svg", include_bytes!("../assets/lucide/chevrons-right.svg")))).on_hover_text("Avançar 1 minuto e 30 segundos").clicked() { self.paused_freeze = None; self.player_command(serde_json::json!(["seek", 90, "relative+exact"])); }
                let chapter = match &edited_chapters {
                    Some(Ok(chapters)) => chapters::preview_name(chapters, self.seek_position),
                    Some(Err(_)) => None,
                    None => self.status.chapter_index.and_then(|i| self.status.chapters.get(i)).map(|(_, title)| title.as_str()).filter(|s| !s.is_empty()),
                }.unwrap_or("—");
                let response = ui.label(format!("Capítulo: {}", chapter));
                if let Some(Err(error)) = &edited_chapters { response.on_hover_text(error); ui.weak("Capítulos indisponíveis").on_hover_text(error); }
            });
        });
        if self.show_header_editor && self.pending_close.is_none() {
            let mut open = true; let mut export_header = false; let mut discard_header = false;
            if let Some(editor) = &mut self.header_editor {
                egui::Window::new("Editar cabeçalho").id(egui::Id::new("header-editor-window"))
                    .default_size([720.0, 520.0]).min_size([420.0, 300.0]).collapsible(false).open(&mut open).show(ctx, |ui| {
                        let source = editor.source.display().to_string();
                        ui.label(truncate_text(&source, 80)).on_hover_text(source);
                        ui.small("As alterações afetam somente o cabeçalho da cópia criada; as outras edições da aba não são incluídas.");
                        ui.separator();
                        ui.horizontal_wrapped(|ui| { ui.label("Título do arquivo:"); ui.add(egui::TextEdit::singleline(&mut editor.title).desired_width(340.0)); });
                        ui.add_space(5.0);
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width((ui.available_width() * 0.29).clamp(115.0, 220.0));
                                ui.strong("Faixas");
                                egui::ScrollArea::vertical().id_salt("header-tracks").max_height(300.0).show(ui, |ui| {
                                    for (index, track) in editor.tracks.iter().enumerate() {
                                        let kind = match track.kind.as_str() { "video" => "Vídeo", "audio" => "Áudio", "subtitles" => "Legenda", _ => "Faixa" };
                                        let name = if track.name.is_empty() { track.codec.as_str() } else { &track.name };
                                        if ui.selectable_label(editor.selected == index, truncate_text(&format!("{} · {}", kind, name), 25)).on_hover_text(format!("{} · {}", kind, name)).clicked() { editor.selected = index; }
                                    }
                                });
                            });
                            ui.separator();
                            egui::ScrollArea::vertical().id_salt("header-fields").max_height(300.0).show(ui, |ui| {
                                ui.vertical(|ui| {
                                    if let Some(track) = editor.tracks.get_mut(editor.selected) {
                                        ui.strong(format!("{} · {}", track.kind, track.codec));
                                        ui.horizontal_wrapped(|ui| { ui.label("Nome:"); ui.add(egui::TextEdit::singleline(&mut track.name).desired_width(220.0)); });
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label("Idioma:");
                                            ui.add(egui::TextEdit::singleline(&mut track.language).desired_width(90.0));
                                            if ui.button("Escolher…").clicked() {
                                                self.header_language_target = Some((editor.source.clone(), editor.selected));
                                                self.track_language_target = None; self.chapter_language_search.clear(); self.show_language_picker = true;
                                            }
                                        });
                                        ui.horizontal_wrapped(|ui| { ui.checkbox(&mut track.enabled, "Ativada"); ui.checkbox(&mut track.default_track, "Padrão"); ui.checkbox(&mut track.forced, "Forçada"); });
                                        ui.separator(); ui.label("Sinalizadores adicionais:");
                                        ui.push_id(("header-flags", editor.selected), |ui| {
                                            header_flag_picker(ui, "Acessibilidade auditiva:", &mut track.hearing);
                                            header_flag_picker(ui, "Acessibilidade visual:", &mut track.visual);
                                            header_flag_picker(ui, "Descrição textual:", &mut track.description);
                                            header_flag_picker(ui, "Idioma original:", &mut track.original);
                                            header_flag_picker(ui, "Comentários:", &mut track.commentary);
                                        });
                                    } else { ui.label("Este arquivo não contém faixas editáveis."); }
                                });
                            });
                        });
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            if ui.add_enabled(editor.changed() && self.extraction_rx.is_none(), egui::Button::new("Criar cópia com cabeçalho editado…")).clicked() { export_header = true; }
                            if ui.add_enabled(editor.changed(), egui::Button::new("Descartar alterações")).clicked() { discard_header = true; }
                        });
                    });
            }
            if discard_header {
                if let Some(editor) = self.header_editor.as_mut() { editor.revert(); }
            }
            if export_header {
                if let Some(editor) = &self.header_editor {
                    let suggested = editor.source.file_stem().and_then(|name| name.to_str()).map(|name| format!("{name} - cabeçalho.mkv")).unwrap_or_else(|| "cabeçalho-editado.mkv".into());
                    let mut dialog = rfd::FileDialog::new().set_title("Criar cópia com cabeçalho editado").add_filter("Matroska", &["mkv"]).set_file_name(suggested);
                    if let Some(folder) = editor.source.parent().filter(|p| p.is_dir()) { dialog = dialog.set_directory(folder); }
                    if let Some(mut destination) = dialog.save_file() {
                        if destination.extension().is_none() { destination.set_extension("mkv"); }
                        let editor = editor.clone(); let (tx, rx) = mpsc::channel(); self.extraction_rx = Some(rx); self.header_pending_destination = Some(destination.clone());
                        std::thread::spawn(move || { let _ = tx.send(header_editor::export(&editor, &destination)); });
                    }
                }
            }
            self.show_header_editor = open;
        }
        if self.show_mux_options && self.pending_close.is_none() {
            let mut open = true;
            egui::Window::new("Opções de saída").id(egui::Id::new("mux-output-options"))
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).default_width(410.0)
                .collapsible(false).open(&mut open).show(ctx, |ui| {
                    ui.label("Dividir o arquivo:");
                    let labels = ["Não dividir", "Por duração", "Por tamanho", "Por horários", "Por capítulos"];
                    egui::ComboBox::from_id_salt("mux-split-mode").selected_text(labels[self.mux_split_mode.min(4)]).show_ui(ui, |ui| {
                        for (index, label) in labels.iter().enumerate() { if ui.selectable_value(&mut self.mux_split_mode, index, *label).changed() { self.mux_split_value.clear(); } }
                    });
                    if self.mux_split_mode != 0 {
                        let (label, hint) = match self.mux_split_mode {
                            1 => ("Duração por parte (segundos):", "ex.: 300 ou 90.5"),
                            2 => ("Tamanho por parte (MB):", "ex.: 700"),
                            3 => ("Horários de corte:", "ex.: 00:10:00, 00:20:00"),
                            _ => ("Capítulos:", "todos ou 2, 4, 6"),
                        };
                        ui.add_space(8.0); ui.label(label);
                        ui.add(egui::TextEdit::singleline(&mut self.mux_split_value).hint_text(hint).desired_width(f32::INFINITY));
                        let mode = match self.mux_split_mode { 1 => multiplex::SplitMode::Duration, 2 => multiplex::SplitMode::Size, 3 => multiplex::SplitMode::Timestamps, _ => multiplex::SplitMode::Chapters };
                        if !self.mux_split_value.trim().is_empty() {
                            if let Err(error) = multiplex::split_argument(&multiplex::Split { mode, value: self.mux_split_value.clone() }) { ui.colored_label(ui.visuals().error_fg_color, error); }
                        }
                        ui.small("As partes serão criadas em uma nova pasta ao lado do destino escolhido.");
                        ui.small("Os cortes podem ocorrer no quadro-chave mais próximo.");
                    }
                });
            self.show_mux_options = open;
        }
        if self.show_language_picker && self.pending_close.is_none() {
            let mut open = true;
            let mut chosen = None;
            egui::Window::new("Selecionar idioma")
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .default_size([560.0, 500.0]).min_size([300.0, 220.0])
                .collapsible(false).open(&mut open).show(ctx, |ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.chapter_language_search)
                        .hint_text("Pesquisar idioma ou código").desired_width(f32::INFINITY));
                    if self.language_query_cache.as_deref() != Some(self.chapter_language_search.as_str()) {
                        let query = &self.chapter_language_search;
                        let mut matches: Vec<(String, String)> = languages::all().iter().filter(|l| l.matches(query)).map(|l| (l.label(), l.iso3.to_owned())).collect();
                        matches.extend(languages::REGIONAL.iter().filter(|(label, code, aliases)| languages::regional_matches(label, code, aliases, query)).map(|(label, code, _)| ((*label).to_owned(), (*code).to_owned())));
                        matches.sort_by_cached_key(|(label, _)| label.to_lowercase());
                        self.language_matches = matches;
                        self.language_query_cache = Some(query.clone());
                    }
                    if self.language_matches.is_empty() { ui.label("Nenhum idioma encontrado."); }
                    ui.add_space(6.0);
                    let height = ui.available_height().max(80.0);
                    egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(height).id_salt("chapter-language-list")
                        .show_rows(ui, 22.0, self.language_matches.len(), |ui, range| {
                            for index in range {
                                let (label, code) = &self.language_matches[index];
                                if ui.selectable_label(*code == self.chapter_language, truncate_text(label, 65)).on_hover_text(label).clicked() {
                                    chosen = Some(code.clone());
                                }
                            }
                        });
                });
            if let Some(language) = chosen {
                if let Some((source, index)) = self.header_language_target.take() {
                    if let Some(editor) = self.header_editor.as_mut().filter(|editor| editor.source == source) {
                        if let Some(track) = editor.tracks.get_mut(index) { track.language = language; }
                    }
                } else if let Some((index, source, id)) = self.track_language_target.take() {
                    if let Some(track) = self.tabs.get_mut(index).and_then(|tab| tab.tracks.iter_mut().find(|track| track.id == id && track.edit.source == source)) { track.edit.language = language; }
                } else { self.chapter_language = language; }
                open = false;
            }
            if !open { self.track_language_target = None; self.header_language_target = None; }
            self.show_language_picker = open;
        }
        if self.header_confirm_exit {
            let mut discard = false; let mut cancel = false;
            egui::Modal::new(egui::Id::new("header-unsaved-confirmation")).show(ctx, |ui| {
                ui.heading("Alterações no cabeçalho");
                ui.label("Há alterações no editor de cabeçalho que ainda não foram aplicadas a uma cópia.");
                ui.horizontal(|ui| {
                    if ui.button("Descartar e sair").clicked() { discard = true; }
                    if ui.button("Cancelar").clicked() { cancel = true; }
                });
            });
            if ctx.input(|input| input.key_pressed(egui::Key::Escape)) { cancel = true; }
            if discard { self.header_editor = None; self.header_confirm_exit = false; ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
            if cancel { self.header_confirm_exit = false; self.show_header_editor = true; }
        }
        if self.save_rx.is_none() && !self.defer_close_prompt { if let Some(intent) = self.pending_close {
            let target = match intent {
                CloseIntent::Tab(index) => (index < self.tabs.len()).then_some(index),
                CloseIntent::Quit => self.tabs.len().checked_sub(1).map(|last| self.active.min(last)),
            };
            if let Some(index) = target {
                let tab = &self.tabs[index];
                let name = tab.project_path.as_ref().and_then(|p| p.file_name()).or_else(|| tab.path.file_name()).unwrap_or(std::ffi::OsStr::new("Sem título")).to_string_lossy().into_owned();
                let mut decision = 0;
                egui::Modal::new(egui::Id::new("unsaved-changes-dialog")).show(ctx, |ui| {
                    ui.set_min_width(480.0);
                    ui.heading("Alterações não salvas");
                    ui.add_space(8.0);
                    ui.label(format!("Descartar as alterações de “{}”?", truncate_text(&name, 60))).on_hover_text(&name);
                    ui.label("Multiplexe ou exporte os capítulos antes de fechar para manter as alterações.");
                    if self.message.starts_with("Não foi possível salvar") { ui.colored_label(ui.visuals().error_fg_color, &self.message); }
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if ui.button("Descartar alterações").clicked() { decision = 2; }
                        if ui.button("Cancelar").clicked() { decision = 3; }
                    });
                });
                if ctx.input(|input| input.key_pressed(egui::Key::Escape)) { decision = 3; }
                if decision == 3 { self.pending_close = None; }
                else if decision == 2 {
                    match intent {
                        CloseIntent::Tab(_) => { self.close_tab(index); self.pending_close = None; },
                        CloseIntent::Quit => { self.close_tab(index); if !self.tabs.is_empty() { self.load_preview = true; } },
                    }
                }
            } else {
                self.pending_close = None;
                if matches!(intent, CloseIntent::Quit) { self.allow_quit = true; ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
            }
        } }
        if self.pending_close.is_none() && !self.header_confirm_exit && self.save_rx.is_none() && self.extraction_rx.is_none() {
            if let Some(release) = self.update_offer.clone() {
                let mut choice = 0;
                egui::Modal::new(egui::Id::new("update-offer")).show(ctx, |ui| {
                    ui.set_min_width(400.0);
                    ui.heading("Atualização disponível");
                    ui.label(format!("A versão {} está disponível. Baixar e instalar agora?", release.version));
                    ui.horizontal(|ui| { if ui.button("Atualizar").clicked() { choice = 1; } if ui.button("Depois").clicked() { choice = 2; } });
                });
                if choice != 0 { self.update_offer = None; }
                if choice == 1 { self.download_update(ctx, release); }
            }
            if let Some(notice) = self.update_notice.clone() {
                egui::Modal::new(egui::Id::new("update-notice")).show(ctx, |ui| {
                    ui.set_min_width(400.0); ui.heading("Atualizações"); ui.label(notice);
                    if ui.button("OK").clicked() { self.update_notice = None; }
                });
            }
            #[cfg(windows)]
            if let Some(path) = self.update_installer.clone() {
                let dirty = self.tabs.iter().any(FileTab::is_dirty) || self.header_editor.as_ref().is_some_and(header_editor::Editor::changed);
                egui::Modal::new(egui::Id::new("update-installer")).show(ctx, |ui| {
                    ui.set_min_width(400.0); ui.heading("Atualização baixada");
                    if dirty { ui.label("Há alterações abertas. Multiplexe ou exporte antes de instalar a atualização."); }
                    else { ui.label("O MKVToolbox será fechado para abrir o instalador."); }
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!dirty, egui::Button::new("Abrir instalador")).clicked() {
                            match update::run_installer(&path) {
                                Ok(()) => { self.update_installer = None; ctx.send_viewport_cmd(egui::ViewportCommand::Close); },
                                Err(error) => { self.update_installer = None; self.update_notice = Some(error); }
                            }
                        }
                        if ui.button("Depois").clicked() { self.update_installer = None; }
                    });
                });
            }
            if self.update_downloading {
                egui::Modal::new(egui::Id::new("update-progress")).show(ctx, |ui| {
                    ui.set_min_width(400.0); ui.heading("Baixando atualização");
                    ui.label("Aguarde o download e a verificação do arquivo."); indeterminate_progress(ui);
                });
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        if self.defer_close_prompt { self.defer_close_prompt = false; ctx.request_repaint(); }
        if self.save_rx.is_some() || self.extraction_rx.is_some() {
            let title = if self.header_pending_destination.is_some() { "Criando cópia do MKV" } else if self.mux_pending.is_some() { "Multiplexando" } else if self.save_rx.is_some() { "Salvando projeto" } else { "Processando arquivos" };
            egui::Modal::new(egui::Id::new("operation-progress")).show(ctx, |ui| {
                ui.set_min_width(400.0);
                ui.heading(title);
                ui.label("Aguarde a conclusão. O tempo restante não está disponível.");
                indeterminate_progress(ui);
            });
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }
}
fn load_interface_font(path: Option<&std::path::Path>, index: u32) -> Result<Option<Vec<u8>>, String> {
    let Some(path) = path else { return Ok(None); };
    let meta = std::fs::metadata(path).map_err(|e| format!("Não foi possível abrir a fonte: {e}"))?;
    if meta.len() > 100 * 1024 * 1024 { return Err("A fonte excede 100 MB.".into()); }
    let data = std::fs::read(path).map_err(|e| format!("Não foi possível ler a fonte: {e}"))?;
    ab_glyph::FontVec::try_from_vec_and_index(data.clone(), index).map_err(|_| "A fonte selecionada não é suportada.".to_owned())?;
    Ok(Some(data))
}
fn interface_fonts(interface: Option<&[u8]>, index: u32, preview: Option<&[u8]>) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    if let Some(data) = interface {
        let mut font = egui::FontData::from_owned(data.to_vec()); font.index = index;
        fonts.font_data.insert("fonte-interface".into(), font.into());
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.entry(family).or_default().insert(0, "fonte-interface".into());
        }
    }
    if let Some(data) = preview {
        fonts.font_data.insert("fonte-anexada".into(), egui::FontData::from_owned(data.to_vec()).into());
        fonts.families.insert(egui::FontFamily::Name("fonte-anexada".into()), vec!["fonte-anexada".into()]);
    }
    fonts
}
fn app_icon() -> egui::IconData {
    let image = image::load_from_memory(include_bytes!("../assets/app-icon.png"))
        .expect("ícone do aplicativo inválido").into_rgba8();
    egui::IconData { width: image.width(), height: image.height(), rgba: image.into_raw() }
}
fn main() -> eframe::Result { eframe::run_native("MKVToolbox", eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_icon(app_icon()).with_min_inner_size([720.0, 500.0]), ..Default::default() }, Box::new(|cc| {
    egui_extras::install_image_loaders(&cc.egui_ctx);
    let mut app = App::default();
    app.check_updates(&cc.egui_ctx, false);
    app.themes = theme::load();
    app.preferences = settings::config_path().and_then(|path| settings::read_from(&path).ok()).unwrap_or_default();
    match load_interface_font(app.preferences.interface_font.as_deref(), app.preferences.interface_font_index) {
        Ok(data) => { app.interface_font_data = data; cc.egui_ctx.set_fonts(interface_fonts(app.interface_font_data.as_deref(), app.preferences.interface_font_index, None)); },
        Err(error) => app.message = format!("Não foi possível carregar a fonte da interface: {error}"),
    }
    let selected_theme = app.preferences.theme.as_deref().map(theme::canonical_name).map(str::to_owned).or_else(theme::selected_name).unwrap_or_else(|| "Dark".into());
    app.selected_theme = app.themes.iter().position(|t| t.name == selected_theme).unwrap_or(0);
    #[cfg(windows)]
    let pipe = format!(r"\\.\pipe\mkvtoolbox-libmpv-{}", std::process::id());
    #[cfg(unix)]
    let pipe = match tempfile::Builder::new().prefix("mkvtb-").tempdir() {
        Ok(dir) => { let path = dir.path().join("mpv.sock").to_string_lossy().into_owned(); app.ipc_directory = Some(dir); path },
        Err(error) => { app.message = format!("Falha ao criar diretório do player: {error}"); return Ok(Box::new(app)); }
    };
    match mpv_render::Player::new(cc, &tools::tool("libmpv-2.dll"), &pipe) {
        Ok(player) => { app.player = Some(player); app.player_pipe = Some(pipe); },
        Err(e) => app.message = format!("Falha ao iniciar player: {e}"),
    }
    Ok(Box::new(app))
})) }



#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonte_anexada_fica_disponivel_no_proximo_quadro() {
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/Youjo Senki - 01.mkv");
        assert!(source.exists(), "Vídeo de teste ausente");
        let mut app = App::default();
        app.tabs.push(FileTab { source_chapter_xml: None, preview_edition: None, preview_edition_count: 0, chapter_redo: vec![], saved_state: None, removed_attachment_ids: vec![], chapters_removed: false, path: source, tracks: vec![], attachments: vec![], has_ass: true, chapters: 0, chapters_selected: false, draft_chapters: None, external: Vec::new(), project_path: None, chapter_xml: None, selected_external: None, undo: vec![] });
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            app.preview_attachment_font(ctx, Attachment { id: 1, name: "BASKVILL.TTF".into(), is_font: true });
            assert!(app.preview_font.is_none());
            assert!(app.pending_font.is_some(), "{}", app.message);
        });
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            app.preview_font = app.pending_font.take();
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.label(egui::RichText::new("Prévia da fonte").font(egui::FontId::new(24.0, egui::FontFamily::Name("fonte-anexada".into()))));
            });
        });
        assert!(app.preview_font.is_some());
    }
}

#[cfg(test)]
mod project_tests {
    use super::*;
    #[test]
    fn projeto_preserva_referencias_e_capitulos() {
        let project = ProjectFile { removed_attachment_ids: vec![], chapters_removed: false, format: "MKVToolbox".into(), version: 1, source: PathBuf::from("C:/videos/original.mkv"), external: vec![PathBuf::from("C:/videos/legenda.ass")], chapters: Some(vec![ChapterDraft { title: "Abertura".into(), seconds: 12.5 }]), track_edits: vec![], chapter_xml: None };
        let data = encode_project(&project).unwrap();
        let loaded = decode_project(&data).unwrap();
        assert_eq!(loaded.source, project.source);
        assert_eq!(loaded.external, project.external);
        assert_eq!(loaded.chapters.unwrap()[0].title, "Abertura");
    }
    #[test]
    fn salva_e_reabre_com_capitulos_e_arquivos_externos() {
        let dir = tempfile::tempdir().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let external = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/legenda.srt");
        let project = ProjectFile { removed_attachment_ids: vec![], chapters_removed: false, format: "MKVToolbox".into(), version: 1, source: source.clone(), external: vec![external.clone()], chapters: Some(vec![ChapterDraft { title: "Introdução".into(), seconds: 4.2 }]), track_edits: vec![], chapter_xml: None };
        let path = dir.path().join("teste.mkvtb");
        write_project(&path, &project).unwrap();
        let mut app = App::default();
        app.open_project(path.clone());
        assert_eq!(app.tabs.len(), 1, "{}", app.message);
        let tab = &app.tabs[0];
        assert_eq!(tab.path, source);
        assert_eq!(tab.external, vec![external]);
        assert_eq!(tab.draft_chapters.as_ref().unwrap()[0].title, "Introdução");
        assert_eq!(tab.project_path.as_ref(), Some(&path));
        let missing = ProjectFile { removed_attachment_ids: vec![], chapters_removed: false, format: "MKVToolbox".into(), version: 1, source: dir.path().join("ausente.mkv"), external: vec![], chapters: None, track_edits: vec![], chapter_xml: None };
        write_project(&path, &missing).unwrap();
        let mut fresh = App::default();
        fresh.open_project(path);
        assert!(fresh.tabs.is_empty());
        assert!(fresh.message.contains("não encontrado"));
    }
    #[test]
    fn recusa_versao_desconhecida() {
        let data = br#"{"format":"MKVToolbox","version":42,"source":"a.mkv","external":[],"chapters":null}"#;
        assert!(decode_project(data).is_err());
    }
}

#[cfg(test)]
mod new_project_tests {
    use super::*;
    #[test]
    fn projeto_vazio_pode_ser_salvo_e_reaberto() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::default();
        app.new_project();
        assert!(app.tabs[0].path.as_os_str().is_empty());
        let project = ProjectFile { removed_attachment_ids: vec![], chapters_removed: false, format: "MKVToolbox".into(), version: 1, source: app.tabs[0].path.clone(), external: vec![], chapters: None, track_edits: vec![], chapter_xml: None };
        let path = write_new_project(dir.path(), "Sem título", &project).unwrap();
        let mut loaded = App::default();
        loaded.open_project(path);
        assert_eq!(loaded.tabs.len(), 1, "{}", loaded.message);
        assert!(loaded.tabs[0].path.as_os_str().is_empty());
    }
    #[test]
    fn primeiro_salvamento_nao_substitui_projeto_existente() {
        let dir = tempfile::tempdir().unwrap();
        let project = ProjectFile { removed_attachment_ids: vec![], chapters_removed: false, format: "MKVToolbox".into(), version: 1, source: PathBuf::new(), external: vec![], chapters: None, track_edits: vec![], chapter_xml: None };
        let first = write_new_project(dir.path(), "Filme", &project).unwrap();
        let second = write_new_project(dir.path(), "Filme", &project).unwrap();
        assert_ne!(first, second);
        assert_eq!(first.file_name().unwrap(), "Filme.mkvtb");
        assert_eq!(second.file_name().unwrap(), "Filme (2).mkvtb");
    }
}

#[cfg(test)]
mod track_edit_tests {
    use super::*;
    #[test]
    fn projeto_preserva_edicoes_de_faixa() {
        let project = ProjectFile { removed_attachment_ids: vec![], chapters_removed: false, format: "MKVToolbox".into(), version: 1, source: PathBuf::from("C:/filme.mkv"), external: vec![], chapters: None, track_edits: vec![TrackEdit { options: TrackOptions::default(), source: None, id: 2, kind: "audio".into(), name: "Dublagem".into(), language: "por".into(), default_track: true, forced_track: false, include: true }], chapter_xml: None };
        let loaded = decode_project(&encode_project(&project).unwrap()).unwrap();
        assert_eq!(loaded.track_edits[0].name, "Dublagem");
        assert_eq!(loaded.track_edits[0].language, "por");
        assert!(loaded.track_edits[0].default_track);
    }
    #[test]
    fn reabre_projeto_com_edicao_da_faixa() {
        let dir = tempfile::tempdir().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let project = ProjectFile { removed_attachment_ids: vec![], chapters_removed: false, format: "MKVToolbox".into(), version: 1, source, external: vec![], chapters: None, track_edits: vec![TrackEdit { options: TrackOptions::default(), source: None, id: 0, kind: "audio".into(), name: "Dublagem".into(), language: "pt-BR".into(), default_track: false, forced_track: true, include: false }], chapter_xml: None };
        let file = dir.path().join("teste.mkvtb");
        write_project(&file, &project).unwrap();
        let mut app = App::default();
        app.open_project(file);
        let edit = &app.tabs[0].tracks[0].edit;
        assert_eq!(edit.name, "Dublagem");
        assert_eq!(edit.language, "pt-BR");
        assert!(edit.forced_track);
        assert!(!edit.include);
    }
    #[test]
    fn nomeia_projetos_vazios_com_numeros_de_dois_digitos() {
        let dir = tempfile::tempdir().unwrap();
        let project = ProjectFile { removed_attachment_ids: vec![], chapters_removed: false, format: "MKVToolbox".into(), version: 1, source: PathBuf::new(), external: vec![], chapters: None, track_edits: vec![], chapter_xml: None };
        assert_eq!(write_new_project(dir.path(), "Project", &project).unwrap().file_name().unwrap(), "Project01.mkvtb");
        assert_eq!(write_new_project(dir.path(), "Project", &project).unwrap().file_name().unwrap(), "Project02.mkvtb");
    }
    #[test]
    fn projetos_antigos_sem_edicoes_continuam_abrindo() {
        let data = br#"{"format":"MKVToolbox","version":1,"source":"C:/filme.mkv","external":[],"chapters":null}"#;
        assert!(decode_project(data).unwrap().track_edits.is_empty());
    }
}

#[cfg(test)]
mod player_time_tests {
    use super::*;
    #[test]
    fn formatacao_exibe_horas_e_centesimos() {
        assert_eq!(time_label(0.0), "0:00:00.00");
        assert_eq!(time_label(61.23), "0:01:01.23");
        assert_eq!(time_label(3600.0), "1:00:00.00");
        assert_eq!(time_label(59.999), "0:01:00.00");
    }
}

#[cfg(test)]
mod chapter_editor_tests {
    use super::*;
    #[test]
    fn capitulos_reais_sao_guardados_e_reabertos_no_projeto() {
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/Youjo Senki - 01.mkv");
        let mut app = App::default();
        app.open(source.clone());
        assert_eq!(app.tabs.len(), 1, "{}", app.message);
        app.prepare_chapter_editor();
        let xml = app.tabs[0].chapter_xml.clone().expect("capítulos extraídos");
        let mut root = chapters::parse(&xml).unwrap();
        assert_eq!(chapters::count(&root), 3);
        let ctx = egui::Context::default();
        let mut changed = false;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| { changed = chapters::edit(ui, &mut root, None, None, "und"); });
        });
        assert!(!changed);
        assert!(xml.contains("<ChapterUID>356</ChapterUID>"));
        let project = ProjectFile { removed_attachment_ids: vec![], chapters_removed: false, format: "MKVToolbox".into(), version: 1, source, external: vec![], chapters: None, track_edits: vec![], chapter_xml: Some(xml.clone()) };
        let decoded = decode_project(&encode_project(&project).unwrap()).unwrap();
        assert_eq!(decoded.chapter_xml.as_deref(), Some(xml.as_str()));
    }
    #[test]
    fn xml_gerado_e_aceito_pelo_mkvmerge() {
        let dir = tempfile::tempdir().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let mut root = chapters::from_drafts(&[("Introdução".into(), 0.0)]);
        let edition = root.get_mut_child("EditionEntry").unwrap();
        chapters::set_text(edition, "EditionFlagDefault", "1");
        let atom = edition.get_mut_child("ChapterAtom").unwrap();
        chapters::set_text(atom, "ChapterTimeEnd", "00:00:00.900000000");
        chapters::set_text(atom, "ChapterFlagHidden", "1");
        atom.children.push(xmltree::XMLNode::Element(chapters::new_chapter()));
        let xml = chapters::serialize(&root).unwrap();
        let chapter_file = dir.path().join("capitulos.xml");
        std::fs::write(&chapter_file, xml).unwrap();
        let output = Command::new(tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("--chapters").arg(chapter_file).arg("-o").arg(dir.path().join("teste.mkv")).arg(source).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    }
    #[test]
    fn preserva_campos_e_capitulos_aninhados_ao_editar_nome() {
        let xml = r#"<Chapters><EditionEntry><EditionUID>9</EditionUID><ChapterAtom><ChapterUID>7</ChapterUID><ChapterTimeStart>00:00:01.123456789</ChapterTimeStart><ChapterDisplay><ChapterString>Antigo</ChapterString><ChapterLanguage>por</ChapterLanguage></ChapterDisplay><ChapterAtom><ChapterTimeStart>00:00:02.000</ChapterTimeStart></ChapterAtom></ChapterAtom></EditionEntry></Chapters>"#;
        let mut root = chapters::parse(xml).unwrap();
        let edition = root.get_mut_child("EditionEntry").unwrap();
        let atom = edition.get_mut_child("ChapterAtom").unwrap();
        let display = atom.get_mut_child("ChapterDisplay").unwrap();
        chapters::set_text(display, "ChapterString", "Novo");
        let encoded = chapters::serialize(&root).unwrap();
        assert!(encoded.contains("<ChapterUID>7</ChapterUID>"));
        assert!(encoded.contains("<ChapterString>Novo</ChapterString>"));
        assert!(encoded.contains("<ChapterLanguage>por</ChapterLanguage>"));
        assert_eq!(encoded.matches("<ChapterAtom>").count(), 2);
    }
}

#[cfg(test)]
mod track_removal_tests {
    use super::*;
    fn project_with_track() -> FileTab {
        let edit = TrackEdit { options: TrackOptions::default(), source: None, id: 3, kind: "audio".into(), name: "Som".into(), language: "por".into(), default_track: true, forced_track: false, include: true };
        FileTab { source_chapter_xml: None, preview_edition: None, preview_edition_count: 0, chapter_redo: vec![], saved_state: None, removed_attachment_ids: vec![], chapters_removed: false, path: PathBuf::new(), tracks: vec![Track { id: 3, kind: "audio".into(), codec: "FLAC".into(), codec_id: "A_FLAC".into(), selected: true, edit }], attachments: vec![], has_ass: false, chapters: 0, chapters_selected: false, draft_chapters: None, external: vec![PathBuf::from("legenda.ass")], project_path: None, chapter_xml: None, selected_external: None, undo: vec![] }
    }
    #[test]
    fn excluir_e_desfazer_faixa_interna() {
        let mut tab = project_with_track();
        assert!(tab.remove_track(0));
        assert!(!tab.tracks[0].edit.include);
        assert!(tab.undo_removal());
        assert!(tab.tracks[0].edit.include);
        assert!(tab.tracks[0].selected);
    }
    #[test]
    fn excluir_e_desfazer_arquivo_externo() {
        let mut tab = project_with_track();
        assert!(tab.remove_external(0));
        assert!(tab.external.is_empty());
        assert!(tab.undo_removal());
        assert_eq!(tab.external, vec![PathBuf::from("legenda.ass")]);
    }
}

#[cfg(test)]
mod smooth_timer_tests {
    use super::*;
    #[test]
    fn interpola_quando_reproduz_e_para_quando_pausado() {
        assert!((estimated_position(1.25, 10.0, false, Duration::from_millis(10)) - 1.26).abs() < 0.000001);
        assert_eq!(estimated_position(1.25, 10.0, true, Duration::from_millis(100)), 1.25);
        assert_eq!(estimated_position(9.99, 10.0, false, Duration::from_millis(100)), 10.0);
    }
}

mod extraction;

#[cfg(test)]
mod removal_extra_tests {
    use super::*;
    #[test]
    fn undo_restores_chapters_and_attachment() {
        let mut tab = FileTab { source_chapter_xml: None, preview_edition: None, preview_edition_count: 0, chapter_redo: vec![], saved_state: None, removed_attachment_ids: vec![7], chapters_removed: true, path: PathBuf::new(), tracks: vec![], attachments: vec![], has_ass: true, chapters: 0, chapters_selected: false, draft_chapters: None, external: vec![], project_path: None, chapter_xml: None, selected_external: None, undo: vec![UndoRemoval::Chapters(2, None, None), UndoRemoval::Attachment(0, Attachment { id: 7, name: "fonte.ttf".into(), is_font: true })] };
        assert!(tab.undo_removal()); assert_eq!(tab.attachments[0].id, 7); assert!(tab.removed_attachment_ids.is_empty());
        assert!(tab.undo_removal()); assert_eq!(tab.chapters, 2); assert!(!tab.chapters_removed);
    }
}

#[cfg(test)]
mod menu_color_tests {
    use super::*;
    #[test]
    fn active_labels_have_more_contrast_than_shortcuts_in_both_themes() {
        for visuals in [egui::Visuals::dark(), egui::Visuals::light()] {
            let (label, shortcut) = menu_action_colors(&visuals, true, false);
            if visuals.dark_mode { assert!(label.r() > shortcut.r()); } else { assert!(label.r() < shortcut.r()); }
            let (hover_label, hover_shortcut) = menu_action_colors(&visuals, true, true);
            assert!(hover_label.r() > hover_shortcut.r());
        }
    }
}

#[cfg(test)]
mod unsaved_tests {
    use super::*;
    #[test]
    fn lazy_chapter_loading_is_clean_but_editing_marks_tab_dirty() {
        let mut app = App::default();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/Youjo Senki - 01.mkv");
        app.open(source);
        assert!(!app.tabs[0].is_dirty());
        app.prepare_chapter_editor();
        assert!(!app.tabs[0].is_dirty());
        app.tabs[0].tracks[0].edit.name = "Novo".into();
        assert!(app.tabs[0].is_dirty());
        app.tabs[0].mark_saved();
        assert!(!app.tabs[0].is_dirty());
    }
    #[test]
    fn new_project_is_unsaved_and_undo_can_restore_clean_state() {
        let mut app = App::default(); app.new_project();
        assert!(app.tabs[0].is_dirty());
        app.tabs[0].mark_saved();
        app.tabs[0].external.push(PathBuf::from("legenda.ass"));
        assert!(app.tabs[0].is_dirty());
        app.tabs[0].external.clear();
        assert!(!app.tabs[0].is_dirty());
    }
}

#[cfg(test)]
mod ui_workflow_tests {
    use super::*;
    #[test]
    fn edition_is_synchronized_only_after_player_confirms_it() {
        assert!(!edition_is_synchronized(Some(1), None));
        assert!(!edition_is_synchronized(Some(1), Some(0)));
        assert!(edition_is_synchronized(Some(1), Some(1)));
        assert!(!edition_is_synchronized(None, Some(1)));
    }

    #[test]
    fn restoring_original_edition_requests_sync_once() {
        let mut previous = Some(Some(0));
        assert_eq!(sync_edition_transition(&mut previous, None, Some(0)), None);
        assert_eq!(sync_edition_transition(&mut previous, Some(1), Some(0)), Some(1));
        assert_eq!(sync_edition_transition(&mut previous, Some(1), Some(0)), None);
        assert_eq!(sync_edition_transition(&mut previous, Some(0), Some(0)), None);
    }

    #[test]
    #[cfg(windows)]
    fn player_poll_reports_unknown_edition_when_connection_closes() {
        let path = std::env::temp_dir().join(format!("mkvtb-poll-eof-{}", std::process::id()));
        std::fs::write(&path, b"").unwrap();
        let (tx, rx) = mpsc::channel();
        poll_player(path.to_string_lossy().into_owned(), tx);
        let status = rx.recv_timeout(Duration::from_secs(2)).expect("a closed connection must invalidate the player status");
        assert_eq!(status.current_edition, None);
        assert!(status.paused);
        let retry = rx.recv_timeout(Duration::from_secs(2)).expect("the monitor must retry after the connection closes");
        assert_eq!(retry.current_edition, None);
        drop(rx);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    #[cfg(windows)]
    #[ignore = "requer libmpv e a amostra local de duas edições"]
    fn player_poll_recovers_after_real_mpv_restart() {
        use std::{ffi::{c_char, c_int, c_void, CString}, ptr, time::Instant};
        unsafe {
            let lib = libloading::Library::new(tools::tool("libmpv-2.dll")).unwrap();
            let create: unsafe extern "C" fn() -> *mut c_void = *lib.get(b"mpv_create\0").unwrap();
            let set: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int = *lib.get(b"mpv_set_option_string\0").unwrap();
            let init: unsafe extern "C" fn(*mut c_void) -> c_int = *lib.get(b"mpv_initialize\0").unwrap();
            let command: unsafe extern "C" fn(*mut c_void, *const *const c_char) -> c_int = *lib.get(b"mpv_command\0").unwrap();
            let destroy: unsafe extern "C" fn(*mut c_void) = *lib.get(b"mpv_terminate_destroy\0").unwrap();
            let pipe = format!(r"\\.\pipe\mkvtoolbox-reconnect-test-{}", std::process::id());
            let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/edicoes-ui-curto.mkv");
            assert!(file.is_file(), "amostra de teste ausente");
            let start = || {
                let handle = create(); assert!(!handle.is_null());
                for (key, value) in [("config", "no"), ("vo", "null"), ("ao", "null"), ("idle", "yes"), ("pause", "yes"), ("keep-open", "yes"), ("input-ipc-server", pipe.as_str())] {
                    assert!(set(handle, CString::new(key).unwrap().as_ptr(), CString::new(value).unwrap().as_ptr()) >= 0);
                }
                assert!(init(handle) >= 0);
                let args = [CString::new("loadfile").unwrap(), CString::new(file.to_string_lossy().as_bytes()).unwrap()];
                let raw = [args[0].as_ptr(), args[1].as_ptr(), ptr::null()];
                assert!(command(handle, raw.as_ptr()) >= 0);
                handle
            };
            let wait_for = |rx: &mpsc::Receiver<PlayerStatus>, predicate: &dyn Fn(&PlayerStatus) -> bool| {
                let deadline = Instant::now() + Duration::from_secs(10);
                loop {
                    let status = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())).expect("estado do mpv não chegou a tempo");
                    if predicate(&status) { break; }
                }
            };
            let first = start();
            let (tx, rx) = mpsc::channel();
            poll_player(pipe.clone(), tx);
            wait_for(&rx, &|s| s.current_edition == Some(0) && s.duration > 0.0);
            let seek = [CString::new("seek").unwrap(), CString::new("0.89").unwrap(), CString::new("absolute+exact").unwrap()];
            assert!(command(first, [seek[0].as_ptr(), seek[1].as_ptr(), seek[2].as_ptr(), ptr::null()].as_ptr()) >= 0);
            wait_for(&rx, &|s| s.position > 0.8 && s.duration > 0.0);
            let edition = [CString::new("set").unwrap(), CString::new("edition").unwrap(), CString::new("1").unwrap()];
            assert!(command(first, [edition[0].as_ptr(), edition[1].as_ptr(), edition[2].as_ptr(), ptr::null()].as_ptr()) >= 0);
            wait_for(&rx, &|s| s.current_edition == Some(1) && s.duration > 0.0 && s.paused);
            destroy(first);
            wait_for(&rx, &|s| s.current_edition.is_none());
            let second = start();
            wait_for(&rx, &|s| s.current_edition == Some(0) && s.duration > 0.0 && s.paused);
            drop(rx);
            destroy(second);
        }
    }
    fn ui_frame(ctx: &egui::Context, app: &mut App, frame: &mut eframe::Frame, size: [f32; 2]) -> egui::FullOutput {
        let mut input = egui::RawInput::default();
        input.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0], size[1])));
        ctx.run(input, |ctx| eframe::App::update(app, ctx, frame))
    }
    #[test]
    fn chapter_undo_redo_restores_versions_and_new_edits_clear_redo() {
        let mut app = App::default(); app.new_project(); let tab = &mut app.tabs[0];
        tab.chapter_xml = Some("nova".into()); tab.record_chapter_edit("original".into(), false);
        assert!(tab.undo_removal()); assert_eq!(tab.chapter_xml.as_deref(), Some("original"));
        assert!(tab.redo_chapter()); assert_eq!(tab.chapter_xml.as_deref(), Some("nova"));
        assert!(tab.undo_removal()); tab.chapter_xml = Some("outra".into()); tab.record_chapter_edit("original".into(), false);
        assert!(!tab.redo_chapter());
    }
    #[test]
    fn chapter_preview_selection_is_per_tab_and_invalidates_cache() {
        let xml = "<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart><ChapterDisplay><ChapterString>Primeira</ChapterString></ChapterDisplay></ChapterAtom></EditionEntry><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart><ChapterDisplay><ChapterString>Segunda</ChapterString></ChapterDisplay></ChapterAtom></EditionEntry></Chapters>";
        let mut app = App::default(); app.new_project(); app.new_project(); app.active = 0;
        app.tabs[0].chapter_xml = Some(xml.into()); app.tabs[0].preview_edition = Some(1);
        app.tabs[1].chapter_xml = Some(xml.into());
        let preview = app.edited_chapter_preview().unwrap().unwrap();
        assert_eq!(chapters::preview_name(&preview, 1.0), Some("Segunda"));
        app.active = 1;
        let preview = app.edited_chapter_preview().unwrap().unwrap();
        assert_eq!(chapters::preview_name(&preview, 1.0), Some("Primeira"));
        app.active = 0;
        let preview = app.edited_chapter_preview().unwrap().unwrap();
        assert_eq!(chapters::preview_name(&preview, 1.0), Some("Segunda"));
    }
    #[test]
    fn loaded_mkv_editions_map_to_the_original_player_editions() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/edicoes-ui-curto.mkv");
        let mut app = App::default(); app.open(path);
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(app.tabs[0].source_preview_edition(), Some(0));
        app.tabs[0].preview_edition = Some(1);
        assert_eq!(app.tabs[0].source_preview_edition(), Some(1));
        let xml = app.tabs[0].chapter_xml.as_ref().unwrap().replace("Versao alternativa", "Nome modificado");
        app.tabs[0].chapter_xml = Some(xml);
        assert_eq!(app.tabs[0].source_preview_edition(), None);
    }
    #[test]
    fn chapter_preview_updates_selected_edition_after_pending_time_edit() {
        let xml = "<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart><ChapterDisplay><ChapterString>Primeira</ChapterString></ChapterDisplay></ChapterAtom></EditionEntry><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:02</ChapterTimeStart><ChapterDisplay><ChapterString>Segunda</ChapterString></ChapterDisplay></ChapterAtom></EditionEntry></Chapters>";
        let mut app = App::default(); app.new_project();
        app.tabs[0].chapter_xml = Some(xml.into()); app.tabs[0].preview_edition = Some(1);
        let before = app.edited_chapter_preview().unwrap().unwrap();
        assert_eq!(before[0].start, 2.0);
        assert_eq!(chapters::preview_name(&before, 1.5), None);
        app.tabs[0].chapter_xml = Some(xml.replace("00:00:02", "00:00:01"));
        let after = app.edited_chapter_preview().unwrap().unwrap();
        assert_eq!(after[0].start, 1.0);
        assert_eq!(chapters::preview_name(&after, 1.5), Some("Segunda"));
        assert_eq!(before[0].start, 2.0);
    }
    #[test]
    fn app_layout_renders_many_tabs_at_small_and_large_sizes() {
        for size in [[720.0, 500.0], [1920.0, 1080.0]] {
            let ctx = egui::Context::default(); let mut frame = eframe::Frame::_new_kittest();
            let mut app = App::default();
            for i in 0..12 { app.new_project(); app.tabs[i].project_path = Some(PathBuf::from(format!("projeto-muito-longo-numero-{i:02}.mkvtb"))); }
            let out = ui_frame(&ctx, &mut app, &mut frame, size);
            assert!(!out.shapes.is_empty()); assert_eq!(app.active, 11);
            app.prepare_quit();
            let out = ui_frame(&ctx, &mut app, &mut frame, size);
            assert!(!out.shapes.is_empty()); assert_eq!(app.tabs.len(), 12);
        }
    }
    #[test]
    fn closing_inactive_dirty_tab_selects_it_before_confirmation() {
        let mut app = App::default(); app.new_project(); app.new_project();
        app.active = 0; app.load_preview = false;
        app.request_close_tab(1);
        assert_eq!(app.active, 1);
        assert!(app.load_preview);
        assert!(app.defer_close_prompt);
        assert!(matches!(app.pending_close, Some(CloseIntent::Tab(1))));
    }
    #[test]
    fn header_editor_renders_at_small_and_large_sizes() {
        let ctx = egui::Context::default(); let mut frame = eframe::Frame::_new_kittest(); let mut app = App::default();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        app.header_editor = Some(header_editor::Editor::load(source).unwrap()); app.show_header_editor = true;
        for size in [[720.0, 500.0], [1920.0, 1080.0]] { assert!(!ui_frame(&ctx, &mut app, &mut frame, size).shapes.is_empty()); }
    }
    #[test]
    fn output_options_render_in_small_and_large_windows() {
        for mode in 0..=4 {
            let ctx = egui::Context::default(); let mut frame = eframe::Frame::_new_kittest();
            let mut app = App::default(); app.new_project(); app.show_mux_options = true;
            app.mux_split_mode = mode;
            app.mux_split_value = match mode { 1 => "300", 2 => "700", 3 => "00:10:00", 4 => "todos", _ => "" }.into();
            for size in [[720.0, 500.0], [1920.0, 1080.0]] { assert!(!ui_frame(&ctx, &mut app, &mut frame, size).shapes.is_empty()); }
        }
    }
    #[test]
    fn external_track_editor_renders_at_multiple_window_sizes() {
        let ctx = egui::Context::default(); let mut frame = eframe::Frame::_new_kittest();
        let mut app = App::default(); app.new_project();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/legenda.srt");
        let mut tracks = identify_external_tracks(&source).unwrap(); tracks[0].selected = true;
        app.tabs[0].external.push(source); app.tabs[0].tracks = tracks;
        for size in [[720.0, 500.0], [1920.0, 1080.0]] {
            assert!(!ui_frame(&ctx, &mut app, &mut frame, size).shapes.is_empty());
        }
    }
    #[test]
    fn chapter_editor_renders_at_small_and_large_window_sizes() {
        let ctx = egui::Context::default(); let mut frame = eframe::Frame::_new_kittest();
        let mut app = App::default(); app.new_project();
        app.tabs[0].chapters_selected = true;
        app.tabs[0].chapter_xml = Some(chapters::serialize(&chapters::from_drafts(&[("Capítulo".into(), 0.0)])).unwrap());
        for size in [[720.0, 500.0], [1024.0, 768.0], [1920.0, 1080.0]] {
            let result = ui_frame(&ctx, &mut app, &mut frame, size);
            assert!(!result.shapes.is_empty());
        }
    }
    #[test]
    fn pending_tab_closes_only_after_successful_save() {
        let dir = tempfile::tempdir().unwrap();
        let destination = dir.path().join("projeto.mkvtb");
        let mut app = App::default(); app.new_project(); app.tabs[0].project_path = Some(destination.clone());
        app.pending_close = Some(CloseIntent::Tab(0)); app.save_project(false);
        assert!(app.save_rx.is_some()); assert_eq!(app.tabs.len(), 1);
        app.close_after_save = Some((CloseIntent::Tab(0), 0));
        let ctx = egui::Context::default(); let mut frame = eframe::Frame::_new_kittest();
        for _ in 0..200 {
            let _ = ui_frame(&ctx, &mut app, &mut frame, [720.0, 500.0]);
            if app.save_rx.is_none() { break; }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(destination.is_file()); assert!(app.tabs.is_empty()); assert!(app.pending_close.is_none());
    }
    #[test]
    fn failed_save_keeps_the_pending_tab_open() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::default(); app.new_project(); app.tabs[0].project_path = Some(dir.path().join("missing").join("projeto.mkvtb"));
        app.pending_close = Some(CloseIntent::Tab(0)); app.save_project(false); app.close_after_save = Some((CloseIntent::Tab(0), 0));
        let ctx = egui::Context::default(); let mut frame = eframe::Frame::_new_kittest();
        for _ in 0..200 {
            let _ = ui_frame(&ctx, &mut app, &mut frame, [720.0, 500.0]);
            if app.save_rx.is_none() { break; }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(app.tabs.len(), 1); assert!(app.tabs[0].is_dirty()); assert!(app.pending_close.is_some());
        assert!(app.message.starts_with("Não foi possível salvar"));
    }
    #[test]
    fn pause_ignores_late_playing_samples_and_stays_frozen() {
        let mut pending = Some((true, std::time::Instant::now()));
        let mut stale = PlayerStatus { position: 12.4, paused: false, ..Default::default() };
        reconcile_pause(&mut stale, &mut pending, Some(12.0));
        assert!(stale.paused); assert_eq!(stale.position, 12.0); assert!(pending.is_some());
        let mut ack = PlayerStatus { position: 12.5, paused: true, ..Default::default() };
        reconcile_pause(&mut ack, &mut pending, Some(12.0));
        assert_eq!(ack.position, 12.0); assert!(pending.is_none());
    }
    #[test]
    fn quit_queue_discards_clean_tabs_and_keeps_selected_project() {
        let mut app = App::default();
        app.new_project(); app.tabs[0].mark_saved();
        app.new_project(); app.new_project();
        app.active = 2; app.prepare_quit();
        assert_eq!(app.tabs.len(), 2); assert_eq!(app.active, 1);
        assert!(app.tabs.iter().all(FileTab::is_dirty));
        app.close_tab(app.active);
        assert_eq!(app.tabs.len(), 1); assert_eq!(app.active, 0);
    }
    #[test]
    fn tab_layout_keeps_active_tab_visible_at_small_and_large_widths() {
        let widths = vec![180.0; 12];
        let (small, small_overflow, _) = visible_tab_range(&widths, 8, 720.0, 8.0);
        assert!(small_overflow && small.contains(&8));
        let (large, large_overflow, _) = visible_tab_range(&widths, 8, 2560.0, 8.0);
        assert!(!large_overflow && large.contains(&8));
        assert_eq!(large, 0..12);
        assert_eq!(visible_tab_range(&[], 0, 720.0, 8.0).0, 0..0);
    }
    #[test]
    fn truncation_respects_unicode_and_preserves_short_titles() {
        assert_eq!(truncate_text("áudio e vídeo longo", 8), "áudio e…");
        assert_eq!(truncate_text("curto", 8), "curto");
    }
}
#[cfg(test)]
mod added_file_tests {
    use super::*;
    #[test]
    fn moving_track_keeps_removal_undo_pointing_to_the_same_track() {
        let mut app = App::default(); app.new_project();
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let identified = identify_external_tracks(&path).unwrap();
        let mut tracks = Vec::new();
        for i in 0..3 { let mut track = identify_external_tracks(&path).unwrap().remove(0); track.id = i; track.edit.id = i; tracks.push(track); }
        assert!(!identified.is_empty()); app.tabs[0].tracks = tracks;
        assert!(app.tabs[0].remove_track(1));
        assert!(app.tabs[0].move_track(0, 1));
        assert!(app.tabs[0].undo_removal());
        assert!(app.tabs[0].tracks.iter().find(|track| track.id == 1).unwrap().edit.include);
        assert_eq!(app.tabs[0].tracks[0].id, 2);
    }
    #[test]
    fn added_file_identifies_each_track_with_its_source() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let tracks = identify_external_tracks(&path).unwrap();
        assert!(!tracks.is_empty());
        assert!(tracks.iter().all(|t| t.edit.source.as_ref() == Some(&path)));
    }
}
#[cfg(test)]
mod additional_track_option_tests {
    use super::*;
    #[test]
    fn defaults_preserve_original_flags_and_timing() {
        let options = TrackOptions::default();
        assert_eq!(options.delay_ms, 0);
        assert_eq!((options.stretch_num, options.stretch_den), (1, 1));
        assert_eq!(options.hearing_impaired, None);
        assert_eq!(options.commentary, None);
    }
}
#[cfg(test)]
mod preferences_tests {
    use super::*;
    #[test]
    fn old_theme_names_are_migrated_without_losing_the_selection() {
        assert_eq!(theme::canonical_name("Grafite"), "Dark");
        assert_eq!(theme::canonical_name("Claro"), "White");
        assert_eq!(theme::canonical_name("Meu tema"), "Meu tema");
    }
    #[test]
    fn settings_roundtrip_theme_and_font() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("prefs.json");
        let prefs = settings::Preferences { theme: Some("White".into()), interface_font: Some(temp.path().join("fonte.otf")), interface_font_index: 2 };
        settings::write_to(&path, &prefs).unwrap();
        let loaded = settings::read_from(&path).unwrap();
        assert_eq!(loaded.theme.as_deref(), Some("White"));
        assert_eq!(loaded.interface_font, prefs.interface_font);
        assert_eq!(loaded.interface_font_index, 2);
        let changed = settings::Preferences { theme: Some("Dark".into()), interface_font: None, interface_font_index: 0 };
        settings::write_to(&path, &changed).unwrap();
        assert_eq!(settings::read_from(&path).unwrap().theme.as_deref(), Some("Dark"));
    }
}
#[cfg(test)]
mod interface_font_tests {
    use super::*;
    #[test]
    fn interface_and_preview_fonts_remain_in_same_definitions() {
        let font = installed_fonts::list().into_iter().next().expect("uma fonte do Windows deve estar disponível");
        let data = load_interface_font(Some(&font.path), font.index).unwrap().unwrap();
        let definitions = interface_fonts(Some(&data), font.index, Some(&data));
        assert!(definitions.font_data.contains_key("fonte-interface"));
        assert!(definitions.font_data.contains_key("fonte-anexada"));
        assert_eq!(definitions.families[&egui::FontFamily::Proportional][0], "fonte-interface");
        assert_eq!(definitions.families[&egui::FontFamily::Name("fonte-anexada".into())][0], "fonte-anexada");
    }
    #[test]
    fn old_preferences_without_font_load_with_default_font() {
        let settings: settings::Preferences = serde_json::from_str(r#"{"theme":"Dark"}"#).unwrap();
        assert!(settings.interface_font.is_none());
    }
    #[test]
    fn invalid_font_is_rejected_before_preferences_are_saved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("invalid.ttf");
        std::fs::write(&path, b"not a font").unwrap();
        assert!(load_interface_font(Some(&path), 0).is_err());
        assert!(load_interface_font(None, 0).unwrap().is_none());
    }
}
#[cfg(test)]
mod installed_font_tests {
    use super::*;
    #[test]
    fn system_list_includes_more_than_the_previous_hard_coded_choices() {
        let fonts = installed_fonts::list();
        assert!(fonts.len() > 7, "O Windows deve ter mais de sete fontes instaladas");
        assert!(fonts.iter().any(|font| font.name.to_lowercase().contains("arial")));
        assert!(fonts.windows(2).all(|pair| pair[0].name.to_lowercase() <= pair[1].name.to_lowercase()));
    }
}
#[cfg(test)]
mod header_editor_tests {
    use super::*;
    #[test]
    fn detects_when_source_changes_after_editor_opened() {
        let dir = tempfile::tempdir().unwrap();
        let sample = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let source = dir.path().join("source.mkv"); std::fs::copy(sample, &source).unwrap();
        let mut editor = header_editor::Editor::load(source.clone()).unwrap(); editor.title = "Novo título".into();
        let mut file = std::fs::OpenOptions::new().append(true).open(&source).unwrap(); file.write_all(b"change").unwrap(); drop(file);
        let dest = dir.path().join("out.mkv");
        assert!(header_editor::export(&editor, &dest).is_err()); assert!(!dest.exists());
    }
    #[test]
    fn edits_a_copy_without_modifying_source_or_existing_files() {
        let dir = tempfile::tempdir().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let dest = dir.path().join("cabecalho.mkv");
        let mut editor = header_editor::Editor::load(source.clone()).unwrap();
        let original_name = editor.tracks[0].name.clone();
        editor.title = "Título de teste".into();
        editor.tracks[0].name = "Nome de teste".into();
        editor.tracks[0].language = "pt-BR".into();
        editor.tracks[0].hearing = Some(true);
        let other_track = editor.tracks.get(1).map(|track| (track.name.clone(), track.language.clone()));
        header_editor::export(&editor, &dest).unwrap();
        let result = header_editor::Editor::load(dest.clone()).unwrap();
        let untouched = header_editor::Editor::load(source).unwrap();
        assert_eq!(result.title, "Título de teste");
        assert_eq!(result.tracks[0].name, "Nome de teste");
        assert_eq!(result.tracks[0].language, "pt-BR");
        assert_eq!(result.tracks[0].hearing, Some(true));
        assert_eq!(result.tracks.get(1).map(|track| (track.name.clone(), track.language.clone())), other_track);
        assert_eq!(untouched.tracks[0].name, original_name);
        assert!(header_editor::export(&editor, &dest).is_err());
    }
}
