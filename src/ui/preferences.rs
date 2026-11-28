use eframe::egui;
use crate::{App, i18n, theme, truncate_text};
#[cfg(windows)] use crate::{window_owner, EnableWindow};
#[cfg(windows)] use raw_window_handle::{HasWindowHandle, RawWindowHandle};
#[cfg(windows)] use std::time::Duration;

pub(crate) fn load_interface_font(path: Option<&std::path::Path>, index: u32) -> Result<Option<Vec<u8>>, String> {
    let Some(path) = path else { return Ok(None); };
    let meta = std::fs::metadata(path).map_err(|e| format!("Não foi possível abrir a fonte: {e}"))?;
    if meta.len() > 100 * 1024 * 1024 { return Err("A fonte excede 100 MB.".into()); }
    let data = std::fs::read(path).map_err(|e| format!("Não foi possível ler a fonte: {e}"))?;
    ab_glyph::FontVec::try_from_vec_and_index(data.clone(), index).map_err(|_| "A fonte selecionada não é suportada.".to_owned())?;
    Ok(Some(data))
}
pub(crate) fn interface_fonts(interface: Option<&[u8]>, index: u32, preview: Option<&[u8]>) -> egui::FontDefinitions {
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

impl App {
    pub(crate) fn show_preferences_and_information(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        #[cfg(not(windows))] let _ = frame;
        if self.show_preferences || self.show_information {
            let mut close = false;
            let mut apply = false;
            let mut close_after_apply = false;
            let information = self.show_information;
            let title = if information { crate::i18n::tr("Informações") } else { crate::i18n::tr("Preferências") };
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
                            if ui.button(crate::i18n::tr("Fechar")).clicked() { close = true; }
                        } else {
                            if ui.button(crate::i18n::tr("Aplicar")).clicked() { apply = true; }
                            if ui.button(crate::i18n::tr("Cancelar")).clicked() { close = true; }
                            if ui.button(crate::i18n::tr("OK")).clicked() { apply = true; close_after_apply = true; }
                        }
                    });
                });
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.heading(title);
                    if information {
                        if let Some((path, tracks, chapters, attachments)) = &details {
                            if path.as_os_str().is_empty() { ui.label(crate::i18n::tr("Projeto sem arquivo de origem.")); } else { let label = i18n::format("Arquivo: {}", &[&path.display().to_string()]); ui.label(truncate_text(&label, 80)).on_hover_text(label); }
                            ui.label(i18n::format("Faixas: {} · Capítulos originais: {} · Anexos: {}", &[&tracks.to_string(), &chapters.to_string(), &attachments.to_string()]));
                        } else { ui.label(crate::i18n::tr("Nenhum arquivo aberto.")); }
                    } else {
                        ui.separator();
                        ui.horizontal_top(|ui| {
                            ui.vertical(|ui| {
                                ui.set_width(125.0);
                                if ui.selectable_label(self.preferences_page == 0, crate::i18n::tr("Geral")).clicked() { self.preferences_page = 0; }
                                if ui.selectable_label(self.preferences_page == 1, crate::i18n::tr("Aparência")).clicked() { self.preferences_page = 1; }
                            });
                            ui.separator();
                            egui::ScrollArea::vertical().id_salt("preferences-content").show(ui, |ui| {
                              ui.vertical(|ui| {
                                ui.set_min_width(ui.available_width());
                                if self.preferences_page == 0 {
                                    ui.heading(crate::i18n::tr("Geral")); ui.add_space(8.0);
                                    egui::Frame::group(ui.style()).show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.label(egui::RichText::new(crate::i18n::tr("Idioma")).strong());
                                        use i18n::LanguagePreference;
                                        let selected = match self.preferences_draft.language {
                                            LanguagePreference::System => crate::i18n::tr("Sistema"),
                                            LanguagePreference::Portuguese => "Português (Brasil)",
                                            LanguagePreference::English => "English",
                                            LanguagePreference::Spanish => "Español",
                                        };
                                        egui::ComboBox::from_id_salt("interface-language").selected_text(selected).show_ui(ui, |ui| {
                                            ui.selectable_value(&mut self.preferences_draft.language, LanguagePreference::System, crate::i18n::tr("Sistema"));
                                            ui.selectable_value(&mut self.preferences_draft.language, LanguagePreference::Portuguese, "Português (Brasil)");
                                            ui.selectable_value(&mut self.preferences_draft.language, LanguagePreference::English, "English");
                                            ui.selectable_value(&mut self.preferences_draft.language, LanguagePreference::Spanish, "Español");
                                        });
                                    });
                                } else {
                                    ui.heading(crate::i18n::tr("Aparência")); ui.add_space(8.0);
                                    egui::Frame::group(ui.style()).show(ui, |ui| {
                                        ui.set_min_width(ui.available_width());
                                        ui.label(egui::RichText::new(crate::i18n::tr("Tema")).strong());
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
                                        if ui.button(crate::i18n::tr("Recarregar temas")).on_hover_text(crate::i18n::tr("Ler novamente os arquivos da pasta themes")).clicked() {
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
                                        ui.label(egui::RichText::new(crate::i18n::tr("Fonte da interface")).strong());
                                        let current = self.preferences_draft.interface_font.as_ref().map(|path| {
                                            self.installed_fonts.iter().find(|font| &font.path == path && font.index == self.preferences_draft.interface_font_index).map(|font| font.name.clone())
                                                .unwrap_or_else(|| path.file_name().unwrap_or_default().to_string_lossy().into_owned())
                                        }).unwrap_or_else(|| "Padrão".into());
                                        egui::ComboBox::from_id_salt("interface-font-picker").width(240.0).truncate().selected_text(truncate_text(&current, 32)).show_ui(ui, |ui| {
                                            ui.set_width(240.0);
                                            if ui.selectable_label(self.preferences_draft.interface_font.is_none(), crate::i18n::tr("Padrão")).clicked() {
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
                                        if ui.button(crate::i18n::tr("Escolher arquivo de fonte…")).on_hover_text(crate::i18n::tr("Selecione um arquivo TTF ou OTF.")).clicked() {
                                            let mut dialog = rfd::FileDialog::new().set_title(crate::i18n::tr("Escolha a fonte da interface")).add_filter(crate::i18n::tr("Fontes"), &["ttf", "otf"]);
                                            if let Some(path) = &self.preferences_draft.interface_font { if let Some(parent) = path.parent() { dialog = dialog.set_directory(parent); } }
                                            if let Some(path) = dialog.pick_file() { self.preferences_draft.interface_font = Some(path); self.preferences_draft.interface_font_index = 0; }
                                        }
                                    });
                                }
                                if !self.preferences_error.is_empty() { ui.colored_label(ui.visuals().error_fg_color, i18n::message(&self.preferences_error)); }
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
    }
}
