use eframe::egui;
use xmltree::{Element, XMLNode};
use crate::chapters::*;

fn segment_uid_field(ui: &mut egui::Ui, chapter: &mut Element) -> bool {
    let mut value = chapter.get_child("ChapterSegmentUID").map(|child| {
        if child.attributes.get("format").is_some_and(|format| format == "hex") { child.get_text().unwrap_or_default().into_owned() }
        else { segment_uid_bytes(child).map(|bytes| bytes.iter().map(|byte| format!("{byte:02X}")).collect::<String>()).unwrap_or_else(|| child.get_text().unwrap_or_default().into_owned()) }
    }).unwrap_or_default();
    let changed = ui.horizontal_wrapped(|ui| {
        ui.label(crate::i18n::tr("UID do segmento (hex):"));
        ui.add(egui::TextEdit::singleline(&mut value).desired_width(270.0).hint_text(crate::i18n::tr("32 dígitos hexadecimais"))).changed()
    }).inner;
    if changed {
        if value.is_empty() { remove_child(chapter, "ChapterSegmentUID"); }
        else { set_text(chapter, "ChapterSegmentUID", &value); if let Some(child) = chapter.get_mut_child("ChapterSegmentUID") { child.attributes.insert("format".into(), "hex".into()); } }
    }
    changed
}

/// Avisos não bloqueiam estruturas Matroska que podem ser intencionais.
fn field(ui: &mut egui::Ui, parent: &mut Element, key: &str, label: &str, optional: bool) -> bool {
    let mut value = text(parent, key);
    let changed = ui.horizontal(|ui| {
        ui.label(label);
        let width = ui.available_width().clamp(20.0, 200.0);
        ui.add(egui::TextEdit::singleline(&mut value).desired_width(width)).changed()
    }).inner;
    if changed {
        if optional && value.is_empty() { remove_child(parent, key); } else { set_text(parent, key, &value); }
    }
    changed
}

fn flag(ui: &mut egui::Ui, parent: &mut Element, key: &str, label: &str, default: bool) -> bool {
    let mut value = match text(parent, key).as_str() { "1" => true, "0" => false, _ => default };
    if ui.checkbox(&mut value, label).changed() { set_text(parent, key, if value { "1" } else { "0" }); true } else { false }
}

fn edit_display(ui: &mut egui::Ui, display: &mut Element) -> bool {
    let mut changed = false;
    changed |= field(ui, display, "ChapterString", crate::i18n::tr("Nome:"), false);
    let id = ui.next_auto_id();
    let open_id = id.with("open");
    let query_id = id.with("query");
    let mut open = ui.ctx().data(|data| data.get_temp::<bool>(open_id).unwrap_or(false));
    let mut query = ui.ctx().data(|data| data.get_temp::<String>(query_id).unwrap_or_default());
    let code = text(display, "ChapLanguageIETF");
    let code = if code.is_empty() { text(display, "ChapterLanguage") } else { code };
    let label = crate::languages::REGIONAL.iter().find(|(_, c, _)| *c == code).map(|(_, code, _)| crate::languages::regional_label(code))
        .or_else(|| crate::languages::all().iter().find(|language| language.iso3 == code || language.ietf() == code || language.legacy_code() == code).map(|language| language.label()))
        .unwrap_or_else(|| if code.is_empty() { "Não definido".to_owned() } else { code.clone() });
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Idioma:"));
        if crate::dropdown_button(ui, &crate::truncate_text(&label, 28), true).on_hover_text(&label).clicked() { open = true; }
    });
    let mut selected = None;
    if open {
        egui::Window::new(crate::i18n::tr("Selecionar idioma")).id(id.with("window")).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).default_size([560.0, 500.0]).min_size([300.0, 220.0]).collapsible(false).open(&mut open).show(ui.ctx(), |ui| {
            ui.add(egui::TextEdit::singleline(&mut query).hint_text(crate::i18n::tr("Pesquisar idioma ou código")).desired_width(f32::INFINITY));
            let mut matches: Vec<(String, String)> = crate::languages::REGIONAL.iter().filter_map(|(label, code, aliases)| {
                let translated = crate::languages::regional_label(code);
                (crate::languages::regional_matches(label, code, aliases, &query) || crate::languages::regional_matches(&translated, code, aliases, &query)).then(|| (translated, (*code).to_owned()))
            }).collect();
            matches.extend(crate::languages::all().iter().filter(|language| language.matches(&query)).map(|language| (language.label(), language.iso3.to_owned())));
            matches.sort_by_cached_key(|(label, _)| label.to_lowercase());
            ui.add_space(6.0);
            let height = ui.available_height().max(80.0);
            egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(height).id_salt(id.with("list")).show_rows(ui, 22.0, matches.len(), |ui, range| {
                for (label, language_code) in &matches[range] {
                    if ui.selectable_label(*language_code == code, crate::truncate_text(label, 65)).on_hover_text(label).clicked() { selected = Some(language_code.clone()); }
                }
            });
        });
    }
    if let Some(language) = selected {
        if set_all_languages(display, &language).is_ok() { changed = true; }
        open = false;
    }
    ui.ctx().data_mut(|data| { data.insert_temp(open_id, open); data.insert_temp(query_id, query); });
    changed |= field(ui, display, "ChapterCountry", crate::i18n::tr("País:"), true);
    changed
}

fn scoped_actions(ui: &mut egui::Ui, node: &mut Element, language: &str) -> bool {
    let mut changed = false;
    let time_id = ui.make_persistent_id("scoped-shift-seconds");
    let error_id = ui.make_persistent_id("scoped-error");
    let mut seconds = ui.ctx().data(|data| data.get_temp::<String>(time_id).unwrap_or_default());
    let mut error = ui.ctx().data(|data| data.get_temp::<String>(error_id).unwrap_or_default());
    ui.collapsing(crate::i18n::tr("Alterações neste item e seus subcapítulos"), |ui| {
        let mut direction = 0i128;
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut seconds).hint_text(crate::i18n::tr("segundos")).desired_width(85.0));
            if ui.small_button(crate::i18n::tr("Antecipar")).clicked() { direction = -1; }
            if ui.small_button(crate::i18n::tr("Atrasar")).clicked() { direction = 1; }
        });
        if direction != 0 {
            let parsed = seconds.trim().replace(',', ".").parse::<f64>();
            let result = match parsed {
                Ok(value) if value.is_finite() && (0.0..=1_000_000_000.0).contains(&value) => shift_times(node, (value * 1e9).round() as i128 * direction),
                _ => Err("Informe uma quantidade válida de segundos.".into()),
            };
            match result { Ok(()) => { changed = true; error.clear(); }, Err(message) => error = message }
        }
        ui.horizontal_wrapped(|ui| {
            if ui.small_button(crate::i18n::tr("Aplicar idioma escolhido")).on_hover_text(crate::i18n::tr("Usa o idioma de 'Idioma de todos' acima.")).clicked() {
                match set_all_languages(node, language) { Ok(()) => { changed = true; error.clear(); }, Err(message) => error = message }
            }
            if ui.small_button(crate::i18n::tr("Remover tempos finais")).clicked() {
                match remove_end_times(node) { Ok(()) => { changed = true; error.clear(); }, Err(message) => error = message }
            }
            if ui.small_button(crate::i18n::tr("Ordenar por início")).clicked() {
                match sort_by_start(node) { Ok(()) => { changed = true; error.clear(); }, Err(message) => error = message }
            }
        });
        if !error.is_empty() { ui.colored_label(ui.visuals().error_fg_color, crate::i18n::message(&error)); }
    });
    ui.ctx().data_mut(|data| { data.insert_temp(time_id, seconds); data.insert_temp(error_id, error); });
    changed
}
#[derive(Clone, Copy)]
pub(crate) enum SelectedAction<'a> { Shift(i128), Language(&'a str), RemoveEnds }

pub(crate) fn apply_selected(root: &mut Element, selected: &[String], action: SelectedAction<'_>) -> Result<(), String> {
    fn walk(node: &mut Element, path: &str, selected: &[String], action: SelectedAction<'_>, depth: usize, found: &mut usize) -> Result<(), String> {
        if depth > 128 { return Err("Estrutura de capítulos profunda demais.".into()); }
        for (index, child) in node.children.iter_mut().enumerate() {
            let XMLNode::Element(element) = child else { continue };
            let next = if element.name == "EditionEntry" && depth == 0 { format!("edition-{index}") } else if element.name == "ChapterAtom" { format!("{path}-{index}") } else { continue };
            // Process descendants before removing any parent fields, so their paths stay valid.
            walk(element, &next, selected, action, depth + 1, found)?;
            if element.name == "ChapterAtom" && selected.contains(&next) {
                *found += 1;
                match action {
                    SelectedAction::Shift(offset) => for key in ["ChapterTimeStart", "ChapterTimeEnd"] {
                        let value = text(element, key);
                        if value.is_empty() && key == "ChapterTimeEnd" { continue; }
                        let nanos = valid_timestamp(&value).and_then(|v| i128::try_from(v).ok()).and_then(|v| v.checked_add(offset)).filter(|v| *v >= 0).ok_or("O ajuste resultaria em um tempo inválido ou negativo.")? as u128;
                        let seconds = nanos / 1_000_000_000;
                        set_text(element, key, &format!("{:02}:{:02}:{:02}.{:09}", seconds / 3600, seconds / 60 % 60, seconds % 60, nanos % 1_000_000_000));
                    },
                    SelectedAction::Language(language) => for child in &mut element.children {
                        if let XMLNode::Element(display) = child { if display.name == "ChapterDisplay" { set_all_languages(display, language)?; } }
                    },
                    SelectedAction::RemoveEnds => remove_child(element, "ChapterTimeEnd"),
                }
            }
        }
        Ok(())
    }
    let mut updated = root.clone();
    let mut found = 0;
    walk(&mut updated, "", selected, action, 0, &mut found)?;
    if found != selected.len() || found == 0 { return Err("Selecione capítulos válidos antes de aplicar a alteração.".into()); }
    *root = updated;
    Ok(())
}

fn edit_children(ui: &mut egui::Ui, parent: &mut Element, parent_path: &str, depth: usize, preview_seconds: Option<f64>, language: &str, selected: &mut Vec<String>) -> bool {
    if depth > 32 { ui.label(crate::i18n::tr("Nível de capítulos excede o limite de edição.")); return false; }
    let mut changed = false;
    let mut remove = None;
    let mut swap = None;
    let indices: Vec<usize> = parent.children.iter().enumerate().filter_map(|(i, node)| match node { XMLNode::Element(e) if e.name == "ChapterAtom" => Some(i), _ => None }).collect();
    for (order, &idx) in indices.iter().enumerate() {
        let XMLNode::Element(chapter) = &mut parent.children[idx] else { continue };
        let title = chapter.get_child("ChapterDisplay").map(|d| text(d, "ChapterString")).filter(|t| !t.is_empty()).unwrap_or_else(|| crate::i18n::format("Capítulo {}", &[&(order + 1).to_string()]));
        let mut remove_this = false;
        let mut direction: i8 = 0;
        ui.push_id(format!("{parent_path}-{idx}"), |ui| {
            let path = format!("{parent_path}-{idx}");
            let marked = selected.contains(&path);
            if ui.selectable_label(marked, if marked { crate::i18n::tr("Selecionado para alteração em grupo") } else { crate::i18n::tr("Selecionar para alteração em grupo") }).clicked() {
                if marked { selected.retain(|item| item != &path); } else { selected.push(path); }
            }
            egui::CollapsingHeader::new(format!("{}  {}", text(chapter, "ChapterTimeStart"), crate::truncate_text(&title, 42))).default_open(false).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.small_button(crate::i18n::tr("Subir")).on_hover_text(crate::i18n::tr("Mover para cima")).clicked() { direction = -1; }
                    if ui.small_button(crate::i18n::tr("Descer")).on_hover_text(crate::i18n::tr("Mover para baixo")).clicked() { direction = 1; }
                    if ui.small_button(crate::i18n::tr("Remover")).clicked() { remove_this = true; }
                });
                changed |= field(ui, chapter, "ChapterTimeStart", crate::i18n::tr("Início:"), false);
                if let Some(seconds) = preview_seconds {
                    if ui.small_button(crate::i18n::tr("Usar posição da prévia como início")).clicked() {
                        set_text(chapter, "ChapterTimeStart", &format_timestamp(seconds)); changed = true;
                    }
                }
                changed |= field(ui, chapter, "ChapterTimeEnd", crate::i18n::tr("Fim (opcional):"), true);
                if let Some(seconds) = preview_seconds {
                    if ui.small_button(crate::i18n::tr("Usar posição da prévia como fim")).clicked() {
                        set_text(chapter, "ChapterTimeEnd", &format_timestamp(seconds)); changed = true;
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    changed |= flag(ui, chapter, "ChapterFlagHidden", crate::i18n::tr("Oculto"), false);
                    changed |= flag(ui, chapter, "ChapterFlagEnabled", crate::i18n::tr("Ativado"), true);
                });
                let mut display_found = false;
                let mut remove_display = None;
                for (j, child) in chapter.children.iter_mut().enumerate() {
                    if let XMLNode::Element(display) = child {
                        if display.name == "ChapterDisplay" {
                            display_found = true;
                            ui.separator();
                            ui.label(crate::i18n::tr("Nome e idioma"));
                            changed |= edit_display(ui, display);
                            if ui.small_button(crate::i18n::tr("Remover este nome")).clicked() { remove_display = Some(j); }
                        }
                    }
                }
                if let Some(j) = remove_display { chapter.children.remove(j); changed = true; }
                if !display_found { ui.label(crate::i18n::tr("Este capítulo não tem nome.")); }
                if ui.button(crate::i18n::tr("Adicionar nome e idioma")).clicked() {
                    let mut display = Element::new("ChapterDisplay");
                    set_text(&mut display, "ChapterString", crate::i18n::tr("Novo nome")); set_text(&mut display, "ChapterLanguage", "und");
                    chapter.children.push(XMLNode::Element(display)); changed = true;
                }
                ui.collapsing(crate::i18n::tr("Propriedades avançadas"), |ui| {
                    changed |= field(ui, chapter, "ChapterUID", crate::i18n::tr("UID do capítulo:"), true);
                    changed |= segment_uid_field(ui, chapter);
                    changed |= field(ui, chapter, "ChapterSegmentEditionUID", crate::i18n::tr("UID da edição vinculada:"), true);
                    changed |= field(ui, chapter, "ChapterPhysicalEquiv", crate::i18n::tr("Equivalente físico:"), true);
                });
                changed |= scoped_actions(ui, chapter, language);
                ui.separator(); ui.label(crate::i18n::tr("Subcapítulos"));
                changed |= edit_children(ui, chapter, &format!("{parent_path}-{idx}"), depth + 1, preview_seconds, language, selected);
                if ui.button(crate::i18n::tr("Adicionar subcapítulo")).clicked() { chapter.children.push(XMLNode::Element(new_chapter())); changed = true; }
            });
        });
        if remove_this { remove = Some(idx); }
        if direction == -1 && order > 0 { swap = Some((idx, indices[order - 1])); }
        if direction == 1 && order + 1 < indices.len() { swap = Some((idx, indices[order + 1])); }
    }
    if let Some(index) = remove { parent.children.remove(index); changed = true; }
    else if let Some((a, b)) = swap { parent.children.swap(a, b); changed = true; }
    changed
}

fn edit_names(ui: &mut egui::Ui, parent: &mut Element, depth: usize) -> bool {
    if depth > 32 { return false; }
    let mut changed = false;
    for node in &mut parent.children {
        let XMLNode::Element(element) = node else { continue };
        if element.name == "ChapterAtom" {
            ui.separator();
            ui.label(crate::i18n::format("Capítulo em {}", &[&text(element, "ChapterTimeStart")]));
            let mut found = false;
            for child in &mut element.children {
                if let XMLNode::Element(display) = child {
                    if display.name == "ChapterDisplay" { found = true; changed |= edit_display(ui, display); }
                }
            }
            if !found { ui.label(crate::i18n::tr("Sem nome; adicione um nome na estrutura à esquerda.")); }
        }
        if element.name == "ChapterAtom" || element.name == "EditionEntry" || element.name == "Chapters" {
            changed |= edit_names(ui, element, depth + 1);
        }
    }
    changed
}

pub fn edit(ui: &mut egui::Ui, root: &mut Element, preview_seconds: Option<f64>, duration: Option<f64>, language: &str) -> bool {
    let mut changed = false;
    let selection_id = ui.make_persistent_id("chapter-multi-selection");
    let mut selected = ui.ctx().data(|data| data.get_temp::<Vec<String>>(selection_id).unwrap_or_default());
    let current_xml = serialize(root).unwrap_or_default();
    if ui.ctx().data(|data| data.get_temp::<String>(selection_id.with("snapshot"))).is_some_and(|previous| previous != current_xml) { selected.clear(); }
    let mut seconds = ui.ctx().data(|data| data.get_temp::<String>(selection_id.with("seconds")).unwrap_or_default());
    let mut selection_error = ui.ctx().data(|data| data.get_temp::<String>(selection_id.with("error")).unwrap_or_default());
    ui.collapsing(crate::i18n::format("Alterar capítulos selecionados ({})", &[&selected.len().to_string()]), |ui| {
        ui.small(crate::i18n::tr("Selecione os capítulos na estrutura abaixo. Subcapítulos só mudam se também forem selecionados."));
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut seconds).hint_text(crate::i18n::tr("segundos")).desired_width(80.0));
            if ui.add_enabled(!selected.is_empty(), egui::Button::new(crate::i18n::tr("Antecipar"))).clicked() { action = Some(-1i128); }
            if ui.add_enabled(!selected.is_empty(), egui::Button::new(crate::i18n::tr("Atrasar"))).clicked() { action = Some(1i128); }
        });
        let mut result = None;
        if let Some(direction) = action {
            result = Some(match seconds.trim().replace(',', ".").parse::<f64>() {
                Ok(value) if value.is_finite() && (0.0..=1_000_000_000.0).contains(&value) => apply_selected(root, &selected, SelectedAction::Shift((value * 1e9).round() as i128 * direction)),
                _ => Err("Informe uma quantidade válida de segundos.".into()),
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!selected.is_empty(), egui::Button::new(crate::i18n::tr("Aplicar idioma escolhido"))).clicked() { result = Some(apply_selected(root, &selected, SelectedAction::Language(language))); }
            if ui.add_enabled(!selected.is_empty(), egui::Button::new(crate::i18n::tr("Remover tempos finais"))).clicked() { result = Some(apply_selected(root, &selected, SelectedAction::RemoveEnds)); }
            if ui.add_enabled(!selected.is_empty(), egui::Button::new(crate::i18n::tr("Limpar seleção"))).clicked() { selected.clear(); }
        });
        if let Some(result) = result { match result { Ok(()) => { changed = true; selection_error.clear(); }, Err(error) => selection_error = error } }
        if !selection_error.is_empty() { ui.colored_label(ui.visuals().error_fg_color, crate::i18n::message(&selection_error)); }
    });
    let id = ui.make_persistent_id("chapter-generation-interval");
    let mut interval = ui.ctx().data(|data| data.get_temp::<f64>(id).unwrap_or(300.0));
    let mut start = ui.ctx().data(|data| data.get_temp::<f64>(id.with("start")).unwrap_or(0.0));
    let mut template = ui.ctx().data(|data| data.get_temp::<String>(id.with("template")).unwrap_or_else(|| crate::i18n::tr("Capítulo {n}").into()));
    let mut generation_error = ui.ctx().data(|data| data.get_temp::<String>(id.with("error")).unwrap_or_default());
    ui.collapsing(crate::i18n::tr("Gerar capítulos por intervalo"), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::tr("Início:")); ui.add(egui::DragValue::new(&mut start).range(0.0..=1_000_000_000.0).speed(1.0).suffix(" s"));
            ui.label(crate::i18n::tr("Intervalo:")); ui.add(egui::DragValue::new(&mut interval).range(0.01..=86400.0).speed(1.0).suffix(" s"));
        });
        ui.horizontal_wrapped(|ui| { ui.label(crate::i18n::tr("Nome:")); ui.add(egui::TextEdit::singleline(&mut template).desired_width(200.0).char_limit(200)); });
        ui.small(crate::i18n::tr("Use {n} para o número e {tempo} para o início. O idioma escolhido acima será usado."));
        if ui.add_enabled(duration.is_some_and(|d| d > 0.0), egui::Button::new(crate::i18n::tr("Gerar nova edição"))).on_hover_text(crate::i18n::tr("Cria uma nova edição e mantém os capítulos existentes.")).clicked() {
            match generate_interval_config(root, duration.unwrap_or(0.0), interval, start, &template, language) {
                Ok(_) => { changed = true; generation_error.clear(); }, Err(error) => generation_error = error,
            }
        }
        if duration.is_none_or(|d| d <= 0.0) { ui.weak(crate::i18n::tr("Abra um vídeo com duração conhecida para gerar capítulos.")); }
        if !generation_error.is_empty() { ui.colored_label(ui.visuals().error_fg_color, crate::i18n::message(&generation_error)); }
    });
    ui.ctx().data_mut(|data| { data.insert_temp(id, interval); data.insert_temp(id.with("start"), start); data.insert_temp(id.with("template"), template); data.insert_temp(id.with("error"), generation_error); });
    let mut remove_edition = None;
    ui.columns(2, |columns| {
        for column in columns.iter_mut() {
            column.set_clip_rect(column.clip_rect().intersect(column.max_rect()));
        }
        columns[0].heading(crate::i18n::tr("Estrutura e tempos"));
        egui::ScrollArea::vertical().id_salt("chapter-editor-scroll").show(&mut columns[0], |ui| {
            let mut edition_number = 0;
            for (index, node) in root.children.iter_mut().enumerate() {
                let XMLNode::Element(edition) = node else { continue };
                if edition.name != "EditionEntry" { continue; }
                edition_number += 1;
                ui.push_id(index, |ui| {
                    egui::CollapsingHeader::new(crate::i18n::format("Edição {}", &[&edition_number.to_string()])).default_open(true).show(ui, |ui| {
                        if ui.button(crate::i18n::tr("Remover edição")).clicked() { remove_edition = Some(index); }
                        ui.horizontal_wrapped(|ui| {
                            changed |= flag(ui, edition, "EditionFlagDefault", crate::i18n::tr("Edição padrão"), false);
                            changed |= flag(ui, edition, "EditionFlagHidden", crate::i18n::tr("Edição oculta"), false);
                            changed |= flag(ui, edition, "EditionFlagOrdered", crate::i18n::tr("Edição ordenada"), false);
                        });
                        ui.collapsing(crate::i18n::tr("Nomes da edição"), |ui| {
                            let mut remove_name = None;
                            for (i, node) in edition.children.iter_mut().enumerate() {
                                if let XMLNode::Element(display) = node {
                                    if display.name == "EditionDisplay" {
                                        ui.push_id(i, |ui| {
                                            changed |= field(ui, display, "EditionString", crate::i18n::tr("Nome:"), false);
                                            changed |= field(ui, display, "EditionLanguageIETF", crate::i18n::tr("Idioma:"), true);
                                            if ui.small_button(crate::i18n::tr("Remover nome")).clicked() { remove_name = Some(i); }
                                            ui.separator();
                                        });
                                    }
                                }
                            }
                            if let Some(i) = remove_name { edition.children.remove(i); changed = true; }
                            if ui.button(crate::i18n::tr("Adicionar nome à edição")).clicked() {
                                let mut display = Element::new("EditionDisplay");
                                set_text(&mut display, "EditionString", crate::i18n::tr("Nova edição"));
                                set_text(&mut display, "EditionLanguageIETF", "und");
                                edition.children.push(XMLNode::Element(display)); changed = true;
                            }
                        });
                        ui.collapsing(crate::i18n::tr("Propriedades avançadas"), |ui| { changed |= field(ui, edition, "EditionUID", crate::i18n::tr("UID da edição:"), true); });
                        changed |= scoped_actions(ui, edition, language);
                        changed |= edit_children(ui, edition, &format!("edition-{index}"), 0, preview_seconds, language, &mut selected);
                        if ui.button(crate::i18n::tr("Adicionar capítulo")).clicked() { edition.children.push(XMLNode::Element(new_chapter())); changed = true; }
                    });
                });
            }
            if let Some(index) = remove_edition { root.children.remove(index); changed = true; }
            if ui.button(crate::i18n::tr("Adicionar edição")).clicked() { root.children.push(XMLNode::Element(Element::new("EditionEntry"))); changed = true; }
        });
        columns[1].heading(crate::i18n::tr("Nomes e idiomas"));
        egui::ScrollArea::vertical().id_salt("chapter-names-scroll").show(&mut columns[1], |ui| {
            if count(root) == 0 { ui.label(crate::i18n::tr("Nenhum capítulo para editar.")); }
            changed |= edit_names(ui, root, 0);
        });
    });
    if changed { selected.clear(); }
    let snapshot = serialize(root).unwrap_or_default();
    ui.ctx().data_mut(|data| { data.insert_temp(selection_id, selected); data.insert_temp(selection_id.with("snapshot"), snapshot); data.insert_temp(selection_id.with("seconds"), seconds); data.insert_temp(selection_id.with("error"), selection_error); });
    changed
}
