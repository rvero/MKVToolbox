use eframe::egui;
use xmltree::{Element, XMLNode};

pub fn parse(xml: &str) -> Result<Element, String> {
    if xml.len() > 4 * 1024 * 1024 { return Err("O XML de capítulos excede 4 MB.".into()); }
    let root = Element::parse(xml.as_bytes()).map_err(|e| format!("XML inválido: {e}"))?;
    if root.name != "Chapters" { return Err("O XML não contém o elemento Chapters.".into()); }
    Ok(root)
}

pub(crate) fn valid_timestamp(value: &str) -> Option<u128> {
    let mut parts = value.split(':');
    let hours = parts.next()?.parse::<u128>().ok()?;
    let minutes = parts.next()?.parse::<u128>().ok()?;
    let seconds_part = parts.next()?;
    if parts.next().is_some() || minutes >= 60 { return None; }
    let (seconds_str, fraction) = seconds_part.split_once('.').map_or((seconds_part, ""), |(s, f)| (s, f));
    if seconds_str.is_empty() || fraction.len() > 9 || (!fraction.is_empty() && !fraction.bytes().all(|b| b.is_ascii_digit())) || (seconds_part.contains('.') && fraction.is_empty()) { return None; }
    let seconds = seconds_str.parse::<u128>().ok()?;
    if seconds >= 60 { return None; }
    let fractional = if fraction.is_empty() { 0 } else { fraction.parse::<u128>().ok()?.checked_mul(10_u128.pow((9 - fraction.len()) as u32))? };
    hours.checked_mul(3600)?.checked_add(minutes * 60)?.checked_add(seconds)?.checked_mul(1_000_000_000)?.checked_add(fractional)
}

pub fn validate_times(root: &Element) -> Result<(), String> {
    fn walk(node: &Element, depth: usize) -> Result<(), String> {
        if depth > 128 { return Err("A estrutura de capítulos é profunda demais para validar.".into()); }
        if node.name == "ChapterAtom" {
            let start_text = text(node, "ChapterTimeStart");
            let start = valid_timestamp(&start_text).ok_or_else(|| format!("Tempo inicial inválido: '{start_text}'. Use horas:minutos:segundos.centésimos."))?;
            let end_text = text(node, "ChapterTimeEnd");
            if !end_text.is_empty() {
                let end = valid_timestamp(&end_text).ok_or_else(|| format!("Tempo final inválido: '{end_text}'."))?;
                if end < start { return Err("O tempo final de um capítulo é anterior ao início.".into()); }
            }
        }
        for child in &node.children { if let XMLNode::Element(element) = child { walk(element, depth + 1)?; } }
        Ok(())
    }
    walk(root, 0)?;
    validate_metadata(root)
}

pub fn validate_metadata(root: &Element) -> Result<(), String> {
    fn walk(node: &Element, depth: usize) -> Result<(), String> {
        if depth > 128 { return Err("Estrutura de capítulos profunda demais.".into()); }
        for key in ["EditionUID", "ChapterUID", "ChapterSegmentEditionUID", "ChapterTrackNumber"] {
            let value = text(node, key);
            if !value.is_empty() && value.parse::<u64>().ok().filter(|number| *number > 0).is_none() {
                return Err(format!("{key} deve ser um número inteiro maior que zero."));
            }
        }
        let physical = text(node, "ChapterPhysicalEquiv");
        if !physical.is_empty() && physical.parse::<u64>().is_err() { return Err("O valor físico do capítulo deve ser um número inteiro não negativo.".into()); }
        if node.name == "ChapterAtom" {
            let segment = node.get_child("ChapterSegmentUID");
            if !text(node, "ChapterSegmentEditionUID").is_empty() && segment.is_none() { return Err("O UID da edição vinculada exige o UID do segmento.".into()); }
            if let Some(segment) = segment {
                if segment_uid_bytes(segment).is_none_or(|bytes| bytes.len() != 16) { return Err("O UID do segmento deve conter exatamente 16 bytes válidos.".into()); }
            }
        }
        for child in &node.children { if let XMLNode::Element(element) = child { walk(element, depth + 1)?; } }
        Ok(())
    }
    walk(root, 0)
}
fn segment_uid_bytes(element: &Element) -> Option<Vec<u8>> {
    use base64::Engine;
    let value = element.get_text().unwrap_or_default();
    match element.attributes.get("format").map(String::as_str).unwrap_or("ascii") {
        "hex" => {
            let digits: String = value.chars().filter(|c| !c.is_whitespace()).collect();
            if digits.len() % 2 != 0 || !digits.is_ascii() { return None; }
            (0..digits.len()).step_by(2).map(|i| u8::from_str_radix(&digits[i..i + 2], 16).ok()).collect()
        },
        "base64" => base64::engine::general_purpose::STANDARD.decode(value.trim()).ok(),
        "ascii" => Some(value.as_bytes().to_vec()),
        _ => None,
    }
}
fn segment_uid_field(ui: &mut egui::Ui, chapter: &mut Element) -> bool {
    let mut value = chapter.get_child("ChapterSegmentUID").map(|child| {
        if child.attributes.get("format").is_some_and(|format| format == "hex") { child.get_text().unwrap_or_default().into_owned() }
        else { segment_uid_bytes(child).map(|bytes| bytes.iter().map(|byte| format!("{byte:02X}")).collect::<String>()).unwrap_or_else(|| child.get_text().unwrap_or_default().into_owned()) }
    }).unwrap_or_default();
    let changed = ui.horizontal_wrapped(|ui| {
        ui.label("UID do segmento (hex):");
        ui.add(egui::TextEdit::singleline(&mut value).desired_width(270.0).hint_text("32 dígitos hexadecimais")).changed()
    }).inner;
    if changed {
        if value.is_empty() { remove_child(chapter, "ChapterSegmentUID"); }
        else { set_text(chapter, "ChapterSegmentUID", &value); if let Some(child) = chapter.get_mut_child("ChapterSegmentUID") { child.attributes.insert("format".into(), "hex".into()); } }
    }
    changed
}

/// Avisos não bloqueiam estruturas Matroska que podem ser intencionais.
pub fn structure_warnings(root: &Element) -> Vec<String> {
    fn warn_once(warnings: &mut Vec<String>, message: &str) { if !warnings.iter().any(|item| item == message) { warnings.push(message.to_owned()); } }
    fn walk(node: &Element, ordered: bool, depth: usize, ids: &mut std::collections::HashSet<String>, warnings: &mut Vec<String>) {
        if depth > 128 { warn_once(warnings, "A estrutura de capítulos ultrapassa o limite de profundidade."); return; }
        if node.name == "ChapterAtom" {
            let uid = text(node, "ChapterUID");
            if !uid.is_empty() && !ids.insert(uid) { warn_once(warnings, "Há capítulos com o mesmo identificador (UID)."); }
        }
        let ordered = ordered || (node.name == "EditionEntry" && text(node, "EditionFlagOrdered") == "1");
        let mut previous_start = None; let mut previous_end = None;
        for child in &node.children {
            let XMLNode::Element(child) = child else { continue };
            if child.name == "ChapterAtom" && !ordered {
                let start = valid_timestamp(&text(child, "ChapterTimeStart"));
                if let Some(start) = start {
                    if previous_start.is_some_and(|previous| start < previous) { warn_once(warnings, "Há capítulos fora da ordem dos tempos iniciais."); }
                    if previous_end.is_some_and(|end| start < end) { warn_once(warnings, "Há capítulos do mesmo nível cujos tempos se sobrepõem."); }
                    previous_start = Some(start); previous_end = valid_timestamp(&text(child, "ChapterTimeEnd"));
                }
            }
            walk(child, ordered, depth + 1, ids, warnings);
        }
    }
    let mut warnings = Vec::new();
    let defaults = root.children.iter().filter(|node| matches!(node, XMLNode::Element(e) if e.name == "EditionEntry" && text(e, "EditionFlagDefault") == "1")).count();
    if defaults > 1 { warnings.push("Mais de uma edição está marcada como padrão.".into()); }
    walk(root, false, 0, &mut std::collections::HashSet::new(), &mut warnings); warnings
}

#[derive(Clone, Debug)]
pub struct PreviewChapter { pub start: f64, pub end: Option<f64>, pub name: String, depth: usize }
#[cfg(test)]
pub fn preview_chapters(root: &Element) -> Result<Vec<PreviewChapter>, String> {
    preview_chapters_for_edition(root, None)
}
pub fn preview_editions(root: &Element) -> Vec<(usize, String)> {
    root.children.iter().filter_map(|node| match node { XMLNode::Element(e) if e.name == "EditionEntry" => Some(e), _ => None })
        .enumerate().filter(|(_, edition)| text(edition, "EditionFlagHidden") != "1")
        .map(|(index, edition)| {
            let name = edition.get_child("EditionDisplay").map(|display| text(display, "EditionString")).filter(|name| !name.is_empty()).unwrap_or_else(|| format!("Edição {}", index + 1));
            (index, name)
        }).collect()
}
/// Só associa a edição editada ao arquivo original quando a equivalência é inequívoca.
pub fn source_edition_index(original: &Element, edited: &Element, selected: usize) -> Option<usize> {
    fn editions(root: &Element) -> Vec<&Element> {
        root.children.iter().filter_map(|node| match node { XMLNode::Element(e) if e.name == "EditionEntry" => Some(e), _ => None }).collect()
    }
    let source = editions(original);
    let current = editions(edited);
    let chosen = *current.get(selected)?;
    let uid = text(chosen, "EditionUID");
    if !uid.is_empty() && (current.iter().filter(|edition| text(edition, "EditionUID") == uid).count() != 1 || source.iter().filter(|edition| text(edition, "EditionUID") == uid).count() != 1) { return None; }
    let chosen_xml = serialize(chosen).ok()?;
    let matches: Vec<usize> = source.iter().enumerate().filter_map(|(index, edition)| {
        ((uid.is_empty() || text(edition, "EditionUID") == uid) && serialize(edition).ok().as_deref() == Some(chosen_xml.as_str())).then_some(index)
    }).collect();
    if matches.len() != 1 { return None; }
    if uid.is_empty() && current.iter().filter(|edition| serialize(edition).ok().as_deref() == Some(chosen_xml.as_str())).count() != 1 { return None; }
    Some(matches[0])
}
pub fn playback_edition_index(original: &Element, edited: &Element, selected: Option<usize>) -> Option<usize> {
    let editions: Vec<_> = edited.children.iter().filter_map(|node| match node { XMLNode::Element(e) if e.name == "EditionEntry" => Some(e), _ => None }).collect();
    let selected = match selected {
        Some(index) if editions.get(index).is_some_and(|edition| text(edition, "EditionFlagHidden") != "1") => index,
        Some(_) => return None,
        None => editions.iter().enumerate().find(|(_, edition)| text(edition, "EditionFlagHidden") != "1" && text(edition, "EditionFlagDefault") == "1").or_else(|| editions.iter().enumerate().find(|(_, edition)| text(edition, "EditionFlagHidden") != "1"))?.0,
    };
    source_edition_index(original, edited, selected)
}
pub fn preview_chapters_for_edition(root: &Element, selected: Option<usize>) -> Result<Vec<PreviewChapter>, String> {
    validate_times(root)?;
    let editions: Vec<_> = root.children.iter().filter_map(|node| match node { XMLNode::Element(e) if e.name == "EditionEntry" => Some(e), _ => None }).collect();
    let edition = if let Some(index) = selected { Some(*editions.get(index).filter(|edition| text(edition, "EditionFlagHidden") != "1").ok_or("A edição selecionada não está disponível.")?) } else { editions.iter().copied().filter(|edition| text(edition, "EditionFlagHidden") != "1").find(|edition| text(edition, "EditionFlagDefault") == "1").or_else(|| editions.iter().copied().find(|edition| text(edition, "EditionFlagHidden") != "1")) };
    let Some(edition) = edition else { return Ok(Vec::new()); };
    if text(edition, "EditionFlagOrdered") == "1" { return Err("A prévia não representa edições ordenadas.".into()); }
    fn walk(parent: &Element, depth: usize, parent_end: Option<f64>, output: &mut Vec<PreviewChapter>) -> Result<(), String> {
        if depth > 128 { return Err("Estrutura de capítulos profunda demais.".into()); }
        let children: Vec<_> = parent.children.iter().filter_map(|node| match node { XMLNode::Element(e) if e.name == "ChapterAtom" => Some(e), _ => None }).collect();
        let mut starts: Vec<f64> = children.iter().filter_map(|chapter| valid_timestamp(&text(chapter, "ChapterTimeStart")).map(|n| n as f64 / 1e9)).collect();
        starts.sort_by(|a, b| a.total_cmp(b));
        for chapter in &children {
            if chapter.get_child("ChapterSegmentUID").is_some() { return Err("A prévia não representa capítulos de outros segmentos.".into()); }
            let start = valid_timestamp(&text(chapter, "ChapterTimeStart")).ok_or("Tempo inválido na prévia.")? as f64 / 1e9;
            let explicit = valid_timestamp(&text(chapter, "ChapterTimeEnd")).map(|n| n as f64 / 1e9);
            let next = starts.get(starts.partition_point(|value| *value <= start)).copied();
            let end = [explicit, next, parent_end].into_iter().flatten().min_by(|a,b| a.total_cmp(b));
            if text(chapter, "ChapterFlagEnabled") != "0" {
                if text(chapter, "ChapterFlagHidden") != "1" {
                    let name = chapter.get_child("ChapterDisplay").map(|display| text(display, "ChapterString")).unwrap_or_default();
                    output.push(PreviewChapter { start, end, name, depth });
                }
                walk(chapter, depth + 1, end, output)?;
            }
        }
        Ok(())
    }
    let mut output = Vec::new(); walk(edition, 0, None, &mut output)?;
    output.sort_by(|a,b| a.start.total_cmp(&b.start).then(a.depth.cmp(&b.depth)));
    Ok(output)
}
pub fn preview_name(chapters: &[PreviewChapter], position: f64) -> Option<&str> {
    chapters.iter().filter(|chapter| chapter.start <= position && chapter.end.is_none_or(|end| position < end))
        .max_by(|a,b| a.start.total_cmp(&b.start).then(a.depth.cmp(&b.depth)))
        .map(|chapter| chapter.name.as_str()).filter(|name| !name.is_empty())
}

pub fn shift_times(root: &mut Element, offset: i128) -> Result<(), String> {
    fn shift(node: &mut Element, offset: i128, depth: usize) -> Result<(), String> {
        if depth > 128 { return Err("A estrutura de capítulos é profunda demais.".into()); }
        if node.name == "ChapterAtom" {
            for key in ["ChapterTimeStart", "ChapterTimeEnd"] {
                let value = text(node, key);
                if value.is_empty() && key == "ChapterTimeEnd" { continue; }
                let nanos = valid_timestamp(&value).and_then(|v| i128::try_from(v).ok()).ok_or_else(|| format!("Tempo inválido: {value}"))?;
                let shifted = nanos.checked_add(offset).filter(|v| *v >= 0).ok_or("O ajuste deixaria um capítulo com tempo negativo ou fora do limite.")? as u128;
                let seconds = shifted / 1_000_000_000;
                set_text(node, key, &format!("{:02}:{:02}:{:02}.{:09}", seconds / 3600, seconds / 60 % 60, seconds % 60, shifted % 1_000_000_000));
            }
        }
        for child in &mut node.children { if let XMLNode::Element(element) = child { shift(element, offset, depth + 1)?; } }
        Ok(())
    }
    let mut updated = root.clone();
    shift(&mut updated, offset, 0)?;
    *root = updated;
    Ok(())
}

/// Reordena capítulos dentro da mesma edição ou capítulo pai, sem mover outros metadados.
pub fn sort_by_start(root: &mut Element) -> Result<(), String> {
    fn walk(node: &mut Element, depth: usize) -> Result<(), String> {
        if depth > 128 { return Err("A estrutura de capítulos é profunda demais.".into()); }
        for child in &mut node.children {
            if let XMLNode::Element(element) = child { walk(element, depth + 1)?; }
        }
        let positions: Vec<usize> = node.children.iter().enumerate().filter_map(|(i, child)|
            matches!(child, XMLNode::Element(element) if element.name == "ChapterAtom").then_some(i)).collect();
        let mut chapters = Vec::with_capacity(positions.len());
        for &i in &positions {
            let XMLNode::Element(element) = &node.children[i] else { unreachable!() };
            let value = text(element, "ChapterTimeStart");
            let time = valid_timestamp(&value).ok_or_else(|| format!("Tempo inicial inválido: '{value}'."))?;
            chapters.push((time, node.children[i].clone()));
        }
        chapters.sort_by_key(|(time, _)| *time);
        for (i, (_, chapter)) in positions.into_iter().zip(chapters) { node.children[i] = chapter; }
        Ok(())
    }
    let mut updated = root.clone();
    walk(&mut updated, 0)?;
    *root = updated;
    Ok(())
}

pub fn remove_end_times(root: &mut Element) -> Result<(), String> {
    fn walk(node: &mut Element, depth: usize) -> Result<(), String> {
        if depth > 128 { return Err("A estrutura de capítulos é profunda demais.".into()); }
        if node.name == "ChapterAtom" { remove_child(node, "ChapterTimeEnd"); }
        for child in &mut node.children { if let XMLNode::Element(element) = child { walk(element, depth + 1)?; } }
        Ok(())
    }
    let mut updated = root.clone(); walk(&mut updated, 0)?; *root = updated; Ok(())
}

pub fn set_all_languages(root: &mut Element, language: &str) -> Result<(), String> {
    let (legacy, ietf) = match language {
        _ if crate::languages::REGIONAL.iter().any(|(_, code, _)| *code == language) => {
            let legacy = if language.starts_with("pt-") { "por" } else { "spa" };
            (legacy, language)
        },
        _ => {
            let selected = crate::languages::all().iter().find(|item| item.iso3 == language)
                .ok_or("Selecione um idioma da lista.")?;
            (selected.legacy_code(), selected.ietf())
        }
    };
    fn walk(node: &mut Element, legacy: &str, ietf: &str, depth: usize) -> Result<(), String> {
        if depth > 128 { return Err("A estrutura de capítulos é profunda demais.".into()); }
        if node.name == "ChapterDisplay" {
            remove_child(node, "ChapterLanguage");
            remove_child(node, "ChapLanguageIETF");
            set_text(node, "ChapterLanguage", legacy);
            set_text(node, "ChapLanguageIETF", ietf);
        }
        for child in &mut node.children { if let XMLNode::Element(element) = child { walk(element, legacy, ietf, depth + 1)?; } }
        Ok(())
    }
    let mut updated = root.clone(); walk(&mut updated, legacy, ietf, 0)?; *root = updated; Ok(())
}

pub fn count(root: &Element) -> usize {
    root.children.iter().map(|node| match node {
        XMLNode::Element(child) => usize::from(child.name == "ChapterAtom") + count(child),
        _ => 0,
    }).sum()
}

pub fn serialize(root: &Element) -> Result<String, String> {
    let mut bytes = Vec::new();
    root.write(&mut bytes).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

pub fn text(parent: &Element, name: &str) -> String {
    parent.get_child(name).and_then(|child| child.get_text()).map(|v| v.into_owned()).unwrap_or_default()
}

pub fn set_text(parent: &mut Element, name: &str, value: &str) {
    if let Some(child) = parent.get_mut_child(name) {
        child.children.retain(|node| !matches!(node, XMLNode::Text(_) | XMLNode::CData(_)));
        child.children.insert(0, XMLNode::Text(value.to_owned()));
    } else {
        let mut child = Element::new(name);
        child.children.push(XMLNode::Text(value.to_owned()));
        parent.children.push(XMLNode::Element(child));
    }
}

fn remove_child(parent: &mut Element, name: &str) {
    parent.children.retain(|node| !matches!(node, XMLNode::Element(child) if child.name == name));
}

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

pub fn new_chapter() -> Element {
    let mut chapter = Element::new("ChapterAtom");
    set_text(&mut chapter, "ChapterTimeStart", "00:00:00.000000000");
    let mut display = Element::new("ChapterDisplay");
    set_text(&mut display, "ChapterString", "Novo capítulo");
    set_text(&mut display, "ChapterLanguage", "und");
    chapter.children.push(XMLNode::Element(display));
    chapter
}

pub fn from_drafts(chapters: &[(String, f64)]) -> Element {
    let mut root = Element::new("Chapters");
    let mut edition = Element::new("EditionEntry");
    for (title, seconds) in chapters {
        let mut chapter = new_chapter();
        let nanos = (seconds.max(0.0) * 1_000_000_000.0).round() as u64;
        let whole = nanos / 1_000_000_000;
        set_text(&mut chapter, "ChapterTimeStart", &format!("{:02}:{:02}:{:02}.{:09}", whole / 3600, whole / 60 % 60, whole % 60, nanos % 1_000_000_000));
        if let Some(display) = chapter.get_mut_child("ChapterDisplay") { set_text(display, "ChapterString", title); }
        edition.children.push(XMLNode::Element(chapter));
    }
    root.children.push(XMLNode::Element(edition));
    root
}

/// Importa o formato simples OGM; entradas incompletas são recusadas.
pub fn parse_simple(input: &str) -> Result<Element, String> {
    let mut chapters: std::collections::BTreeMap<u32, (Option<String>, Option<String>)> = std::collections::BTreeMap::new();
    for raw in input.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') { continue; }
        let (key, value) = line.split_once('=').ok_or("Linha de capítulo inválida.")?;
        let key = key.trim().to_ascii_uppercase();
        let rest = key.strip_prefix("CHAPTER").ok_or("Esperado CHAPTER seguido de número.")?;
        let digits = rest.bytes().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 { return Err("Número de capítulo ausente.".into()); }
        let index: u32 = rest[..digits].parse().map_err(|_| "Número de capítulo inválido.")?;
        if index == 0 || index > 10000 { return Err("Número de capítulo fora do limite.".into()); }
        let entry = chapters.entry(index).or_default();
        match &rest[digits..] {
            "" if entry.0.is_none() => entry.0 = Some(value.trim().to_owned()),
            "NAME" if entry.1.is_none() => entry.1 = Some(value.trim().to_owned()),
            _ => return Err("Campo de capítulo duplicado ou desconhecido.".into()),
        }
    }
    if chapters.is_empty() { return Err("Nenhum capítulo encontrado.".into()); }
    let mut root = Element::new("Chapters"); let mut edition = Element::new("EditionEntry");
    for (index, (start, name)) in chapters {
        let start = start.ok_or_else(|| format!("Falta o tempo do capítulo {index}."))?;
        if valid_timestamp(&start).is_none() { return Err(format!("Tempo inválido no capítulo {index}.")); }
        let mut chapter = new_chapter(); set_text(&mut chapter, "ChapterTimeStart", &start);
        if let Some(display) = chapter.get_mut_child("ChapterDisplay") { set_text(display, "ChapterString", &name.unwrap_or_default()); }
        edition.children.push(XMLNode::Element(chapter));
    }
    root.children.push(XMLNode::Element(edition)); Ok(root)
}

/// CUE de um único arquivo: os índices são tempos relativos a esse arquivo.
pub fn parse_cue(input: &str) -> Result<Element, String> {
    struct CueTrack { number: u32, title: Option<String>, nanos: Option<u128> }
    let mut file_count = 0usize; let mut tracks: Vec<CueTrack> = Vec::new();
    for raw in input.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() { continue; }
        let command = line.split_whitespace().next().unwrap_or("").to_ascii_uppercase();
        let rest = line[command.len()..].trim();
        match command.as_str() {
            "FILE" => { file_count += 1; if file_count > 1 || !tracks.is_empty() { return Err("CUE com vários arquivos não é suportado; os tempos poderiam ficar incorretos.".into()); } },
            "TRACK" => {
                if file_count != 1 { return Err("O CUE precisa declarar um arquivo antes das faixas.".into()); }
                if tracks.len() >= 10_000 { return Err("O CUE contém faixas demais.".into()); }
                let mut parts = rest.split_whitespace();
                let number = parts.next().and_then(|n| n.parse::<u32>().ok()).filter(|n| *n > 0).ok_or("Número de faixa CUE inválido.")?;
                if !parts.next().is_some_and(|kind| kind.eq_ignore_ascii_case("AUDIO")) || parts.next().is_some() { return Err("Somente faixas de áudio são suportadas no CUE.".into()); }
                if tracks.last().is_some_and(|track| track.number >= number || track.nanos.is_none()) { return Err("Ordem de faixas inválida ou índice 01 ausente no CUE.".into()); }
                tracks.push(CueTrack { number, title: None, nanos: None });
            },
            "TITLE" if !tracks.is_empty() => {
                let title = if let Some(quoted) = rest.strip_prefix('"') { quoted.strip_suffix('"').ok_or("Título CUE sem aspas de fechamento.")? } else { rest };
                tracks.last_mut().unwrap().title = Some(title.to_owned());
            },
            "INDEX" => {
                let mut parts = rest.split_whitespace(); let index = parts.next().ok_or("Índice CUE inválido.")?;
                let timestamp = parts.next().ok_or("Tempo CUE ausente.")?;
                if parts.next().is_some() { return Err("Índice CUE inválido.".into()); }
                if index == "01" {
                    let mut values = timestamp.split(':');
                    let minutes = values.next().and_then(|v| v.parse::<u128>().ok()).ok_or("Minutos CUE inválidos.")?;
                    let seconds = values.next().and_then(|v| v.parse::<u128>().ok()).filter(|v| *v < 60).ok_or("Segundos CUE inválidos.")?;
                    let frames = values.next().and_then(|v| v.parse::<u128>().ok()).filter(|v| *v < 75).ok_or("Quadros CUE inválidos.")?;
                    if values.next().is_some() { return Err("Tempo CUE inválido.".into()); }
                    let nanos = minutes.checked_mul(60).and_then(|v| v.checked_add(seconds)).and_then(|v| v.checked_mul(1_000_000_000)).and_then(|v| v.checked_add((frames * 1_000_000_000 + 37) / 75)).ok_or("Tempo CUE fora do limite.")?;
                    let track = tracks.last_mut().ok_or("Índice CUE sem faixa.")?;
                    if track.nanos.replace(nanos).is_some() { return Err("Índice 01 duplicado no CUE.".into()); }
                }
            },
            _ => {},
        }
    }
    if file_count != 1 || tracks.is_empty() || tracks.last().is_some_and(|track| track.nanos.is_none()) { return Err("O CUE não contém faixas com índice 01 válido.".into()); }
    let mut root = Element::new("Chapters"); let mut edition = Element::new("EditionEntry"); let mut previous = None;
    for track in tracks {
        let nanos = track.nanos.ok_or("Índice 01 ausente no CUE.")?;
        if previous.is_some_and(|value| nanos <= value) { return Err("Os índices CUE devem estar em ordem crescente.".into()); } previous = Some(nanos);
        let whole = nanos / 1_000_000_000;
        let mut chapter = new_chapter();
        set_text(&mut chapter, "ChapterTimeStart", &format!("{:02}:{:02}:{:02}.{:09}", whole / 3600, whole / 60 % 60, whole % 60, nanos % 1_000_000_000));
        if let Some(display) = chapter.get_mut_child("ChapterDisplay") { set_text(display, "ChapterString", &track.title.unwrap_or_else(|| format!("Capítulo {:02}", track.number))); }
        edition.children.push(XMLNode::Element(chapter));
    }
    root.children.push(XMLNode::Element(edition)); Ok(root)
}

pub fn export_simple(root: &Element) -> Result<String, String> {
    validate_times(root)?;
    let editions: Vec<_> = root.children.iter().filter_map(|node| match node { XMLNode::Element(element) if element.name == "EditionEntry" => Some(element), _ => None }).collect();
    if editions.len() != 1 { return Err("O formato simples exige exatamente uma edição.".into()); }
    let chapters: Vec<_> = editions[0].children.iter().filter_map(|node| match node { XMLNode::Element(element) if element.name == "ChapterAtom" => Some(element), _ => None }).collect();
    if chapters.is_empty() { return Err("Não há capítulos para exportar.".into()); }
    let mut result = String::new();
    for (i, chapter) in chapters.iter().enumerate() {
        if chapter.get_child("ChapterAtom").is_some() { return Err("O formato simples não suporta subcapítulos; exporte XML.".into()); }
        let displays: Vec<_> = chapter.children.iter().filter_map(|node| match node { XMLNode::Element(element) if element.name == "ChapterDisplay" => Some(element), _ => None }).collect();
        if displays.len() > 1 { return Err("O formato simples não suporta mais de um nome por capítulo; exporte XML.".into()); }
        let name = displays.first().map(|display| text(display, "ChapterString")).unwrap_or_default();
        if name.contains(['\n', '\r']) { return Err("O nome contém uma quebra de linha; exporte XML.".into()); }
        result.push_str(&format!("CHAPTER{:02}={}\nCHAPTER{:02}NAME={}\n", i+1, text(chapter, "ChapterTimeStart"), i+1, name));
    }
    Ok(result)
}

#[cfg(test)]
pub fn generate_interval(root: &mut Element, duration: f64, interval: f64) -> Result<usize, String> {
    generate_interval_config(root, duration, interval, 0.0, "Capítulo {n}", "und")
}
pub fn generate_interval_config(root: &mut Element, duration: f64, interval: f64, start: f64, template: &str, language: &str) -> Result<usize, String> {
    if !duration.is_finite() || !interval.is_finite() || !start.is_finite() || duration <= 0.0 || interval <= 0.0 || start < 0.0 || start >= duration { return Err("Confira a duração, o intervalo e o início dos capítulos.".into()); }
    if template.trim().is_empty() || template.chars().count() > 200 { return Err("Informe um modelo de nome com até 200 caracteres.".into()); }
    let total = ((duration - start) / interval).ceil();
    if total > 10_000.0 { return Err("O intervalo geraria mais de 10.000 capítulos.".into()); }
    let count = total as usize;
    let mut edition = Element::new("EditionEntry");
    for i in 0..count {
        let mut chapter = new_chapter();
        let timestamp = format_timestamp(start + i as f64 * interval);
        set_text(&mut chapter, "ChapterTimeStart", &timestamp);
        if let Some(display) = chapter.get_mut_child("ChapterDisplay") {
            let title = template.replace("{n}", &format!("{:02}", i + 1)).replace("{tempo}", &timestamp);
            set_text(display, "ChapterString", &title);
        }
        edition.children.push(XMLNode::Element(chapter));
    }
    set_all_languages(&mut edition, language)?;
    let mut updated = root.clone(); updated.children.push(XMLNode::Element(edition));
    if serialize(&updated)?.len() > 4 * 1024 * 1024 { return Err("Os capítulos gerados excedem o limite de 4 MB.".into()); }
    *root = updated;
    Ok(count)
}

fn edit_display(ui: &mut egui::Ui, display: &mut Element) -> bool {
    let mut changed = false;
    changed |= field(ui, display, "ChapterString", "Nome:", false);
    let id = ui.next_auto_id();
    let open_id = id.with("open");
    let query_id = id.with("query");
    let mut open = ui.ctx().data(|data| data.get_temp::<bool>(open_id).unwrap_or(false));
    let mut query = ui.ctx().data(|data| data.get_temp::<String>(query_id).unwrap_or_default());
    let code = text(display, "ChapLanguageIETF");
    let code = if code.is_empty() { text(display, "ChapterLanguage") } else { code };
    let label = crate::languages::REGIONAL.iter().find(|(_, c, _)| *c == code).map(|(label, _, _)| (*label).to_owned())
        .or_else(|| crate::languages::all().iter().find(|language| language.iso3 == code || language.ietf() == code || language.legacy_code() == code).map(|language| language.label()))
        .unwrap_or_else(|| if code.is_empty() { "Não definido".to_owned() } else { code.clone() });
    ui.horizontal(|ui| {
        ui.label("Idioma:");
        if crate::dropdown_button(ui, &crate::truncate_text(&label, 28), true).on_hover_text(&label).clicked() { open = true; }
    });
    let mut selected = None;
    if open {
        egui::Window::new("Selecionar idioma").id(id.with("window")).anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO).default_size([560.0, 500.0]).min_size([300.0, 220.0]).collapsible(false).open(&mut open).show(ui.ctx(), |ui| {
            ui.add(egui::TextEdit::singleline(&mut query).hint_text("Pesquisar idioma ou código").desired_width(f32::INFINITY));
            let mut matches: Vec<(String, String)> = crate::languages::REGIONAL.iter().filter(|(label, code, aliases)| crate::languages::regional_matches(label, code, aliases, &query)).map(|(label, code, _)| ((*label).to_owned(), (*code).to_owned())).collect();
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
    changed |= field(ui, display, "ChapterCountry", "País:", true);
    changed
}

fn scoped_actions(ui: &mut egui::Ui, node: &mut Element, language: &str) -> bool {
    let mut changed = false;
    let time_id = ui.make_persistent_id("scoped-shift-seconds");
    let error_id = ui.make_persistent_id("scoped-error");
    let mut seconds = ui.ctx().data(|data| data.get_temp::<String>(time_id).unwrap_or_default());
    let mut error = ui.ctx().data(|data| data.get_temp::<String>(error_id).unwrap_or_default());
    ui.collapsing("Alterações neste item e seus subcapítulos", |ui| {
        let mut direction = 0i128;
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut seconds).hint_text("segundos").desired_width(85.0));
            if ui.small_button("Antecipar").clicked() { direction = -1; }
            if ui.small_button("Atrasar").clicked() { direction = 1; }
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
            if ui.small_button("Aplicar idioma escolhido").on_hover_text("Usa o idioma de 'Idioma de todos' acima.").clicked() {
                match set_all_languages(node, language) { Ok(()) => { changed = true; error.clear(); }, Err(message) => error = message }
            }
            if ui.small_button("Remover tempos finais").clicked() {
                match remove_end_times(node) { Ok(()) => { changed = true; error.clear(); }, Err(message) => error = message }
            }
            if ui.small_button("Ordenar por início").clicked() {
                match sort_by_start(node) { Ok(()) => { changed = true; error.clear(); }, Err(message) => error = message }
            }
        });
        if !error.is_empty() { ui.colored_label(ui.visuals().error_fg_color, &error); }
    });
    ui.ctx().data_mut(|data| { data.insert_temp(time_id, seconds); data.insert_temp(error_id, error); });
    changed
}
#[derive(Clone, Copy)]
enum SelectedAction<'a> { Shift(i128), Language(&'a str), RemoveEnds }

fn apply_selected(root: &mut Element, selected: &[String], action: SelectedAction<'_>) -> Result<(), String> {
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
    if depth > 32 { ui.label("Nível de capítulos excede o limite de edição."); return false; }
    let mut changed = false;
    let mut remove = None;
    let mut swap = None;
    let indices: Vec<usize> = parent.children.iter().enumerate().filter_map(|(i, node)| match node { XMLNode::Element(e) if e.name == "ChapterAtom" => Some(i), _ => None }).collect();
    for (order, &idx) in indices.iter().enumerate() {
        let XMLNode::Element(chapter) = &mut parent.children[idx] else { continue };
        let title = chapter.get_child("ChapterDisplay").map(|d| text(d, "ChapterString")).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("Capítulo {}", order + 1));
        let mut remove_this = false;
        let mut direction: i8 = 0;
        ui.push_id(format!("{parent_path}-{idx}"), |ui| {
            let path = format!("{parent_path}-{idx}");
            let marked = selected.contains(&path);
            if ui.selectable_label(marked, if marked { "Selecionado para alteração em grupo" } else { "Selecionar para alteração em grupo" }).clicked() {
                if marked { selected.retain(|item| item != &path); } else { selected.push(path); }
            }
            egui::CollapsingHeader::new(format!("{}  {}", text(chapter, "ChapterTimeStart"), crate::truncate_text(&title, 42))).default_open(false).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui.small_button("Subir").on_hover_text("Mover para cima").clicked() { direction = -1; }
                    if ui.small_button("Descer").on_hover_text("Mover para baixo").clicked() { direction = 1; }
                    if ui.small_button("Remover").clicked() { remove_this = true; }
                });
                changed |= field(ui, chapter, "ChapterTimeStart", "Início:", false);
                if let Some(seconds) = preview_seconds {
                    if ui.small_button("Usar posição da prévia como início").clicked() {
                        set_text(chapter, "ChapterTimeStart", &format_timestamp(seconds)); changed = true;
                    }
                }
                changed |= field(ui, chapter, "ChapterTimeEnd", "Fim (opcional):", true);
                if let Some(seconds) = preview_seconds {
                    if ui.small_button("Usar posição da prévia como fim").clicked() {
                        set_text(chapter, "ChapterTimeEnd", &format_timestamp(seconds)); changed = true;
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    changed |= flag(ui, chapter, "ChapterFlagHidden", "Oculto", false);
                    changed |= flag(ui, chapter, "ChapterFlagEnabled", "Ativado", true);
                });
                let mut display_found = false;
                let mut remove_display = None;
                for (j, child) in chapter.children.iter_mut().enumerate() {
                    if let XMLNode::Element(display) = child {
                        if display.name == "ChapterDisplay" {
                            display_found = true;
                            ui.separator();
                            ui.label("Nome e idioma");
                            changed |= edit_display(ui, display);
                            if ui.small_button("Remover este nome").clicked() { remove_display = Some(j); }
                        }
                    }
                }
                if let Some(j) = remove_display { chapter.children.remove(j); changed = true; }
                if !display_found { ui.label("Este capítulo não tem nome."); }
                if ui.button("Adicionar nome e idioma").clicked() {
                    let mut display = Element::new("ChapterDisplay");
                    set_text(&mut display, "ChapterString", "Novo nome"); set_text(&mut display, "ChapterLanguage", "und");
                    chapter.children.push(XMLNode::Element(display)); changed = true;
                }
                ui.collapsing("Propriedades avançadas", |ui| {
                    changed |= field(ui, chapter, "ChapterUID", "UID do capítulo:", true);
                    changed |= segment_uid_field(ui, chapter);
                    changed |= field(ui, chapter, "ChapterSegmentEditionUID", "UID da edição vinculada:", true);
                    changed |= field(ui, chapter, "ChapterPhysicalEquiv", "Equivalente físico:", true);
                });
                changed |= scoped_actions(ui, chapter, language);
                ui.separator(); ui.label("Subcapítulos");
                changed |= edit_children(ui, chapter, &format!("{parent_path}-{idx}"), depth + 1, preview_seconds, language, selected);
                if ui.button("Adicionar subcapítulo").clicked() { chapter.children.push(XMLNode::Element(new_chapter())); changed = true; }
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
            ui.label(format!("Capítulo em {}", text(element, "ChapterTimeStart")));
            let mut found = false;
            for child in &mut element.children {
                if let XMLNode::Element(display) = child {
                    if display.name == "ChapterDisplay" { found = true; changed |= edit_display(ui, display); }
                }
            }
            if !found { ui.label("Sem nome; adicione um nome na estrutura à esquerda."); }
        }
        if element.name == "ChapterAtom" || element.name == "EditionEntry" || element.name == "Chapters" {
            changed |= edit_names(ui, element, depth + 1);
        }
    }
    changed
}

fn format_timestamp(seconds: f64) -> String {
    let nanos = (seconds.max(0.0) * 1_000_000_000.0).round() as u64;
    let whole = nanos / 1_000_000_000;
    format!("{:02}:{:02}:{:02}.{:09}", whole / 3600, whole / 60 % 60, whole % 60, nanos % 1_000_000_000)
}

pub fn edit(ui: &mut egui::Ui, root: &mut Element, preview_seconds: Option<f64>, duration: Option<f64>, language: &str) -> bool {
    let mut changed = false;
    let selection_id = ui.make_persistent_id("chapter-multi-selection");
    let mut selected = ui.ctx().data(|data| data.get_temp::<Vec<String>>(selection_id).unwrap_or_default());
    let current_xml = serialize(root).unwrap_or_default();
    if ui.ctx().data(|data| data.get_temp::<String>(selection_id.with("snapshot"))).is_some_and(|previous| previous != current_xml) { selected.clear(); }
    let mut seconds = ui.ctx().data(|data| data.get_temp::<String>(selection_id.with("seconds")).unwrap_or_default());
    let mut selection_error = ui.ctx().data(|data| data.get_temp::<String>(selection_id.with("error")).unwrap_or_default());
    ui.collapsing(format!("Alterar capítulos selecionados ({})", selected.len()), |ui| {
        ui.small("Selecione os capítulos na estrutura abaixo. Subcapítulos só mudam se também forem selecionados.");
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut seconds).hint_text("segundos").desired_width(80.0));
            if ui.add_enabled(!selected.is_empty(), egui::Button::new("Antecipar")).clicked() { action = Some(-1i128); }
            if ui.add_enabled(!selected.is_empty(), egui::Button::new("Atrasar")).clicked() { action = Some(1i128); }
        });
        let mut result = None;
        if let Some(direction) = action {
            result = Some(match seconds.trim().replace(',', ".").parse::<f64>() {
                Ok(value) if value.is_finite() && (0.0..=1_000_000_000.0).contains(&value) => apply_selected(root, &selected, SelectedAction::Shift((value * 1e9).round() as i128 * direction)),
                _ => Err("Informe uma quantidade válida de segundos.".into()),
            });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!selected.is_empty(), egui::Button::new("Aplicar idioma escolhido")).clicked() { result = Some(apply_selected(root, &selected, SelectedAction::Language(language))); }
            if ui.add_enabled(!selected.is_empty(), egui::Button::new("Remover tempos finais")).clicked() { result = Some(apply_selected(root, &selected, SelectedAction::RemoveEnds)); }
            if ui.add_enabled(!selected.is_empty(), egui::Button::new("Limpar seleção")).clicked() { selected.clear(); }
        });
        if let Some(result) = result { match result { Ok(()) => { changed = true; selection_error.clear(); }, Err(error) => selection_error = error } }
        if !selection_error.is_empty() { ui.colored_label(ui.visuals().error_fg_color, &selection_error); }
    });
    let id = ui.make_persistent_id("chapter-generation-interval");
    let mut interval = ui.ctx().data(|data| data.get_temp::<f64>(id).unwrap_or(300.0));
    let mut start = ui.ctx().data(|data| data.get_temp::<f64>(id.with("start")).unwrap_or(0.0));
    let mut template = ui.ctx().data(|data| data.get_temp::<String>(id.with("template")).unwrap_or_else(|| "Capítulo {n}".into()));
    let mut generation_error = ui.ctx().data(|data| data.get_temp::<String>(id.with("error")).unwrap_or_default());
    ui.collapsing("Gerar capítulos por intervalo", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Início:"); ui.add(egui::DragValue::new(&mut start).range(0.0..=1_000_000_000.0).speed(1.0).suffix(" s"));
            ui.label("Intervalo:"); ui.add(egui::DragValue::new(&mut interval).range(0.01..=86400.0).speed(1.0).suffix(" s"));
        });
        ui.horizontal_wrapped(|ui| { ui.label("Nome:"); ui.add(egui::TextEdit::singleline(&mut template).desired_width(200.0).char_limit(200)); });
        ui.small("Use {n} para o número e {tempo} para o início. O idioma escolhido acima será usado.");
        if ui.add_enabled(duration.is_some_and(|d| d > 0.0), egui::Button::new("Gerar nova edição")).on_hover_text("Cria uma nova edição e mantém os capítulos existentes.").clicked() {
            match generate_interval_config(root, duration.unwrap_or(0.0), interval, start, &template, language) {
                Ok(_) => { changed = true; generation_error.clear(); }, Err(error) => generation_error = error,
            }
        }
        if duration.is_none_or(|d| d <= 0.0) { ui.weak("Abra um vídeo com duração conhecida para gerar capítulos."); }
        if !generation_error.is_empty() { ui.colored_label(ui.visuals().error_fg_color, &generation_error); }
    });
    ui.ctx().data_mut(|data| { data.insert_temp(id, interval); data.insert_temp(id.with("start"), start); data.insert_temp(id.with("template"), template); data.insert_temp(id.with("error"), generation_error); });
    let mut remove_edition = None;
    ui.columns(2, |columns| {
        for column in columns.iter_mut() {
            column.set_clip_rect(column.clip_rect().intersect(column.max_rect()));
        }
        columns[0].heading("Estrutura e tempos");
        egui::ScrollArea::vertical().id_salt("chapter-editor-scroll").show(&mut columns[0], |ui| {
            let mut edition_number = 0;
            for (index, node) in root.children.iter_mut().enumerate() {
                let XMLNode::Element(edition) = node else { continue };
                if edition.name != "EditionEntry" { continue; }
                edition_number += 1;
                ui.push_id(index, |ui| {
                    egui::CollapsingHeader::new(format!("Edição {}", edition_number)).default_open(true).show(ui, |ui| {
                        if ui.button("Remover edição").clicked() { remove_edition = Some(index); }
                        ui.horizontal_wrapped(|ui| {
                            changed |= flag(ui, edition, "EditionFlagDefault", "Edição padrão", false);
                            changed |= flag(ui, edition, "EditionFlagHidden", "Edição oculta", false);
                            changed |= flag(ui, edition, "EditionFlagOrdered", "Edição ordenada", false);
                        });
                        ui.collapsing("Nomes da edição", |ui| {
                            let mut remove_name = None;
                            for (i, node) in edition.children.iter_mut().enumerate() {
                                if let XMLNode::Element(display) = node {
                                    if display.name == "EditionDisplay" {
                                        ui.push_id(i, |ui| {
                                            changed |= field(ui, display, "EditionString", "Nome:", false);
                                            changed |= field(ui, display, "EditionLanguageIETF", "Idioma:", true);
                                            if ui.small_button("Remover nome").clicked() { remove_name = Some(i); }
                                            ui.separator();
                                        });
                                    }
                                }
                            }
                            if let Some(i) = remove_name { edition.children.remove(i); changed = true; }
                            if ui.button("Adicionar nome à edição").clicked() {
                                let mut display = Element::new("EditionDisplay");
                                set_text(&mut display, "EditionString", "Nova edição");
                                set_text(&mut display, "EditionLanguageIETF", "und");
                                edition.children.push(XMLNode::Element(display)); changed = true;
                            }
                        });
                        ui.collapsing("Propriedades avançadas", |ui| { changed |= field(ui, edition, "EditionUID", "UID da edição:", true); });
                        changed |= scoped_actions(ui, edition, language);
                        changed |= edit_children(ui, edition, &format!("edition-{index}"), 0, preview_seconds, language, &mut selected);
                        if ui.button("Adicionar capítulo").clicked() { edition.children.push(XMLNode::Element(new_chapter())); changed = true; }
                    });
                });
            }
            if let Some(index) = remove_edition { root.children.remove(index); changed = true; }
            if ui.button("Adicionar edição").clicked() { root.children.push(XMLNode::Element(Element::new("EditionEntry"))); changed = true; }
        });
        columns[1].heading("Nomes e idiomas");
        egui::ScrollArea::vertical().id_salt("chapter-names-scroll").show(&mut columns[1], |ui| {
            if count(root) == 0 { ui.label("Nenhum capítulo para editar."); }
            changed |= edit_names(ui, root, 0);
        });
    });
    if changed { selected.clear(); }
    let snapshot = serialize(root).unwrap_or_default();
    ui.ctx().data_mut(|data| { data.insert_temp(selection_id, selected); data.insert_temp(selection_id.with("snapshot"), snapshot); data.insert_temp(selection_id.with("seconds"), seconds); data.insert_temp(selection_id.with("error"), selection_error); });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn playback_edition_mapping_uses_current_default_and_rejects_modified_content() {
        let original = parse("<Chapters><EditionEntry><EditionUID>10</EditionUID><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart></ChapterAtom></EditionEntry><EditionEntry><EditionUID>20</EditionUID><EditionFlagDefault>1</EditionFlagDefault><ChapterAtom><ChapterTimeStart>00:00:01</ChapterTimeStart></ChapterAtom></EditionEntry></Chapters>").unwrap();
        assert_eq!(playback_edition_index(&original, &original, None), Some(1));
        assert_eq!(playback_edition_index(&original, &original, Some(0)), Some(0));
        let changed = parse("<Chapters><EditionEntry><EditionUID>10</EditionUID><ChapterAtom><ChapterTimeStart>00:00:02</ChapterTimeStart></ChapterAtom></EditionEntry></Chapters>").unwrap();
        assert_eq!(playback_edition_index(&original, &changed, Some(0)), None);
    }
    #[test]
    fn source_edition_mapping_rejects_changes_and_ambiguous_identifiers() {
        let original = parse("<Chapters><EditionEntry><EditionUID>10</EditionUID><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart></ChapterAtom></EditionEntry><EditionEntry><EditionUID>20</EditionUID><ChapterAtom><ChapterTimeStart>00:00:01</ChapterTimeStart></ChapterAtom></EditionEntry></Chapters>").unwrap();
        let reordered = parse("<Chapters><EditionEntry><EditionUID>20</EditionUID><ChapterAtom><ChapterTimeStart>00:00:01</ChapterTimeStart></ChapterAtom></EditionEntry><EditionEntry><EditionUID>10</EditionUID><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart></ChapterAtom></EditionEntry></Chapters>").unwrap();
        assert_eq!(source_edition_index(&original, &reordered, 0), Some(1));
        let modified = parse("<Chapters><EditionEntry><EditionUID>20</EditionUID><ChapterAtom><ChapterTimeStart>00:00:02</ChapterTimeStart></ChapterAtom></EditionEntry></Chapters>").unwrap();
        assert_eq!(source_edition_index(&original, &modified, 0), None);
        let duplicate = parse("<Chapters><EditionEntry><EditionUID>20</EditionUID></EditionEntry><EditionEntry><EditionUID>20</EditionUID></EditionEntry></Chapters>").unwrap();
        assert_eq!(source_edition_index(&duplicate, &duplicate, 0), None);
        let anonymous = parse("<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart></ChapterAtom></EditionEntry></Chapters>").unwrap();
        assert_eq!(source_edition_index(&anonymous, &anonymous, 0), Some(0));
    }
    #[test]
    fn preview_can_select_an_edition_without_changing_default() {
        let root = parse("<Chapters><EditionEntry><EditionFlagDefault>1</EditionFlagDefault><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart><ChapterDisplay><ChapterString>Primeira</ChapterString></ChapterDisplay></ChapterAtom></EditionEntry><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:02</ChapterTimeStart><ChapterDisplay><ChapterString>Segunda</ChapterString></ChapterDisplay></ChapterAtom></EditionEntry></Chapters>").unwrap();
        assert_eq!(preview_name(&preview_chapters(&root).unwrap(), 3.0), Some("Primeira"));
        assert_eq!(preview_name(&preview_chapters_for_edition(&root, Some(1)).unwrap(), 3.0), Some("Segunda"));
        assert!(preview_chapters_for_edition(&root, Some(2)).is_err());
    }
    #[test]
    fn selected_batch_changes_only_requested_chapters_and_is_atomic() {
        let mut root = parse("<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:02</ChapterTimeStart><ChapterTimeEnd>00:00:04</ChapterTimeEnd><ChapterDisplay><ChapterString>A</ChapterString><ChapterLanguage>eng</ChapterLanguage></ChapterDisplay><ChapterAtom><ChapterTimeStart>00:00:03</ChapterTimeStart><ChapterDisplay><ChapterString>Filho</ChapterString><ChapterLanguage>eng</ChapterLanguage></ChapterDisplay></ChapterAtom></ChapterAtom><ChapterAtom><ChapterTimeStart>00:00:05</ChapterTimeStart><ChapterDisplay><ChapterString>B</ChapterString><ChapterLanguage>eng</ChapterLanguage></ChapterDisplay></ChapterAtom></EditionEntry></Chapters>").unwrap();
        let selected = vec!["edition-0-0".to_owned(), "edition-0-1".to_owned()];
        apply_selected(&mut root, &selected, SelectedAction::Shift(1_000_000_000)).unwrap();
        let xml = serialize(&root).unwrap();
        assert!(xml.contains("00:00:03.000000000"));
        assert!(xml.contains("00:00:06.000000000"));
        assert!(xml.contains("<ChapterTimeStart>00:00:03</ChapterTimeStart>"));
        let before = xml;
        assert!(apply_selected(&mut root, &selected, SelectedAction::Shift(-20_000_000_000)).is_err());
        assert_eq!(serialize(&root).unwrap(), before);
        apply_selected(&mut root, &selected, SelectedAction::Language("pt-BR")).unwrap();
        let xml = serialize(&root).unwrap();
        assert_eq!(xml.matches("<ChapterLanguage>por</ChapterLanguage>").count(), 2);
        assert_eq!(xml.matches("<ChapterLanguage>eng</ChapterLanguage>").count(), 1);
    }
    #[test]
    fn selected_parent_and_child_can_remove_end_times_together() {
        let mut root = parse("<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart><ChapterTimeEnd>00:00:10</ChapterTimeEnd><ChapterAtom><ChapterTimeStart>00:00:01</ChapterTimeStart><ChapterTimeEnd>00:00:05</ChapterTimeEnd></ChapterAtom></ChapterAtom></EditionEntry></Chapters>").unwrap();
        let selected = vec!["edition-0-0".to_owned(), "edition-0-0-2".to_owned()];
        apply_selected(&mut root, &selected, SelectedAction::RemoveEnds).unwrap();
        assert!(!serialize(&root).unwrap().contains("ChapterTimeEnd"));
    }
    #[test]
    fn imports_single_file_cue_with_frame_accurate_times() {
        let cue = "FILE \"video.wav\" WAVE\n  TRACK 01 AUDIO\n    TITLE \"Abertura\"\n    INDEX 01 00:00:00\n  TRACK 02 AUDIO\n    TITLE \"Parte A\"\n    INDEX 01 01:02:37\n";
        let root = parse_cue(cue).unwrap(); let xml = serialize(&root).unwrap();
        assert_eq!(count(&root), 2); assert!(xml.contains("Abertura")); assert!(xml.contains("00:01:02.493333333"));
        assert!(parse_cue("FILE \"a.wav\" WAVE\nFILE \"b.wav\" WAVE\n").is_err());
        assert!(parse_cue("FILE \"a.wav\" WAVE\nTRACK 01 AUDIO\nINDEX 01 00:00:75\n").is_err());
    }
    #[test]
    fn visible_subchapter_of_hidden_parent_appears_in_preview() {
        let root = parse("<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart><ChapterFlagHidden>1</ChapterFlagHidden><ChapterAtom><ChapterTimeStart>00:00:01</ChapterTimeStart><ChapterDisplay><ChapterString>Visível</ChapterString></ChapterDisplay></ChapterAtom></ChapterAtom></EditionEntry></Chapters>").unwrap();
        assert_eq!(preview_name(&preview_chapters(&root).unwrap(), 2.0), Some("Visível"));
    }
    #[test]
    fn advanced_linked_chapters_are_accepted_by_mkvmerge() {
        use crate::platform::CommandExt;
        let xml = r#"<?xml version="1.0"?><Chapters><EditionEntry><EditionUID>10</EditionUID><EditionFlagOrdered>1</EditionFlagOrdered><EditionDisplay><EditionString>Teste</EditionString><EditionLanguageIETF>pt-BR</EditionLanguageIETF></EditionDisplay><ChapterAtom><ChapterTimeStart>00:00:00.000</ChapterTimeStart><ChapterTimeEnd>00:00:00.500</ChapterTimeEnd><ChapterUID>11</ChapterUID><ChapterSegmentUID format="hex">00112233445566778899AABBCCDDEEFF</ChapterSegmentUID><ChapterSegmentEditionUID>12</ChapterSegmentEditionUID><ChapterDisplay><ChapterString>Introdução</ChapterString><ChapterLanguage>por</ChapterLanguage></ChapterDisplay></ChapterAtom></EditionEntry></Chapters>"#;
        let mut root = parse(xml).unwrap(); validate_times(&root).unwrap();
        // Match the editor: advanced fields may be added after existing chapter displays.
        let edition = root.get_mut_child("EditionEntry").unwrap();
        let atom = edition.get_mut_child("ChapterAtom").unwrap();
        set_text(atom, "ChapterPhysicalEquiv", "10");
        let dir = tempfile::tempdir().unwrap(); let chapters = dir.path().join("capitulos.xml"); std::fs::write(&chapters, serialize(&root).unwrap()).unwrap();
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let output = std::process::Command::new(crate::tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("--chapters").arg(chapters).arg("-o").arg(dir.path().join("output.mkv")).arg(source).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stdout));
    }
    #[test]
    fn validates_advanced_chapter_identifiers_and_segment_links() {
        let invalid_uid = parse("<Chapters><EditionEntry><EditionUID>0</EditionUID></EditionEntry></Chapters>").unwrap();
        assert!(validate_metadata(&invalid_uid).is_err());
        let unlinked = parse("<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart><ChapterSegmentEditionUID>4</ChapterSegmentEditionUID></ChapterAtom></EditionEntry></Chapters>").unwrap();
        assert!(validate_metadata(&unlinked).is_err());
        let valid = parse("<Chapters><EditionEntry><EditionUID>7</EditionUID><ChapterAtom><ChapterUID>8</ChapterUID><ChapterTimeStart>00:00:00</ChapterTimeStart><ChapterSegmentUID format=\"base64\">AAECAwQFBgcICQoLDA0ODw==</ChapterSegmentUID><ChapterSegmentEditionUID>4</ChapterSegmentEditionUID></ChapterAtom></EditionEntry></Chapters>").unwrap();
        assert!(validate_metadata(&valid).is_ok());
    }
    #[test]
    fn validation_warns_about_unsorted_overlapping_siblings_and_duplicate_ids() {
        let xml = "<Chapters><EditionEntry><ChapterAtom><ChapterUID>7</ChapterUID><ChapterTimeStart>00:00:05</ChapterTimeStart><ChapterTimeEnd>00:00:12</ChapterTimeEnd></ChapterAtom><ChapterAtom><ChapterUID>7</ChapterUID><ChapterTimeStart>00:00:03</ChapterTimeStart></ChapterAtom></EditionEntry></Chapters>";
        let warnings = structure_warnings(&parse(xml).unwrap());
        assert!(warnings.iter().any(|warning| warning.contains("ordem")));
        assert!(warnings.iter().any(|warning| warning.contains("identificador")));
        let overlap = "<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:01</ChapterTimeStart><ChapterTimeEnd>00:00:10</ChapterTimeEnd></ChapterAtom><ChapterAtom><ChapterTimeStart>00:00:05</ChapterTimeStart></ChapterAtom></EditionEntry></Chapters>";
        assert!(structure_warnings(&parse(overlap).unwrap()).iter().any(|warning| warning.contains("sobrepõem")));
    }
    #[test]
    fn generation_supports_start_template_and_language_atomically() {
        let mut root = parse("<Chapters/>").unwrap();
        assert_eq!(generate_interval_config(&mut root, 30.0, 10.0, 5.0, "Parte {n}: {tempo}", "pt-BR").unwrap(), 3);
        let xml = serialize(&root).unwrap();
        assert!(xml.contains("Parte 01: 00:00:05.000000000"));
        assert!(xml.contains("<ChapLanguageIETF>pt-BR</ChapLanguageIETF>"));
        let before = xml;
        assert!(generate_interval_config(&mut root, 30.0, 10.0, 30.0, "Parte {n}", "pt-BR").is_err());
        assert_eq!(serialize(&root).unwrap(), before);
    }
    #[test]
    fn scoped_shift_and_language_do_not_touch_other_editions() {
        let mut root = parse("<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:02</ChapterTimeStart><ChapterDisplay><ChapterString>A</ChapterString><ChapterLanguage>eng</ChapterLanguage></ChapterDisplay></ChapterAtom></EditionEntry><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:05</ChapterTimeStart><ChapterDisplay><ChapterString>B</ChapterString><ChapterLanguage>eng</ChapterLanguage></ChapterDisplay></ChapterAtom></EditionEntry></Chapters>").unwrap();
        let first = root.get_mut_child("EditionEntry").unwrap();
        shift_times(first, 1_000_000_000).unwrap(); set_all_languages(first, "pt-BR").unwrap();
        let xml = serialize(&root).unwrap();
        assert!(xml.contains("00:00:03.000000000")); assert!(xml.contains("00:00:05"));
        assert_eq!(xml.matches("<ChapterLanguage>por</ChapterLanguage>").count(), 1);
        assert_eq!(xml.matches("<ChapterLanguage>eng</ChapterLanguage>").count(), 1);
    }
    #[test]
    fn preview_uses_default_edition_and_respects_hidden_and_end() {
        let xml = "<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart><ChapterDisplay><ChapterString>Outra edição</ChapterString></ChapterDisplay></ChapterAtom></EditionEntry><EditionEntry><EditionFlagDefault>1</EditionFlagDefault><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart><ChapterTimeEnd>00:00:10</ChapterTimeEnd><ChapterDisplay><ChapterString>Abertura</ChapterString></ChapterDisplay><ChapterAtom><ChapterTimeStart>00:00:05</ChapterTimeStart><ChapterTimeEnd>00:00:07</ChapterTimeEnd><ChapterDisplay><ChapterString>Subcapítulo</ChapterString></ChapterDisplay></ChapterAtom></ChapterAtom><ChapterAtom><ChapterTimeStart>00:00:11</ChapterTimeStart><ChapterFlagHidden>1</ChapterFlagHidden></ChapterAtom><ChapterAtom><ChapterTimeStart>00:00:12</ChapterTimeStart><ChapterFlagEnabled>0</ChapterFlagEnabled></ChapterAtom></EditionEntry></Chapters>";
        let preview = preview_chapters(&parse(xml).unwrap()).unwrap();
        assert_eq!(preview.len(), 2);
        assert_eq!(preview_name(&preview, 1.0), Some("Abertura"));
        assert_eq!(preview_name(&preview, 6.0), Some("Subcapítulo"));
        assert_eq!(preview_name(&preview, 8.0), Some("Abertura"));
        assert_eq!(preview_name(&preview, 11.0), None);
    }
    #[test]
    fn preview_does_not_guess_ordered_or_linked_chapter_timing() {
        let xml = "<Chapters><EditionEntry><EditionFlagOrdered>1</EditionFlagOrdered></EditionEntry></Chapters>";
        assert!(preview_chapters(&parse(xml).unwrap()).unwrap_err().contains("ordenadas"));
        let linked = "<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart><ChapterAtom><ChapterTimeStart>00:00:01</ChapterTimeStart><ChapterSegmentUID format=\"hex\">00112233445566778899AABBCCDDEEFF</ChapterSegmentUID></ChapterAtom></ChapterAtom></EditionEntry></Chapters>";
        assert!(preview_chapters(&parse(linked).unwrap()).unwrap_err().contains("outros segmentos"));
        let mixed = "<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:00</ChapterTimeStart><ChapterDisplay><ChapterString>Normal</ChapterString></ChapterDisplay></ChapterAtom></EditionEntry><EditionEntry><EditionFlagOrdered>1</EditionFlagOrdered></EditionEntry></Chapters>";
        let root = parse(mixed).unwrap();
        assert_eq!(preview_name(&preview_chapters_for_edition(&root, Some(0)).unwrap(), 0.0), Some("Normal"));
        assert!(preview_chapters_for_edition(&root, Some(1)).unwrap_err().contains("ordenadas"));
    }
    #[test]
    fn imports_simple_chapters_and_rejects_incomplete_entries() {
        let root = parse_simple("CHAPTER01=00:00:01.000\nCHAPTER01NAME=Abertura\nCHAPTER02=00:01:00.000\nCHAPTER02NAME=Parte A\n").unwrap();
        assert_eq!(count(&root), 2); assert!(serialize(&root).unwrap().contains("Abertura"));
        assert!(parse_simple("CHAPTER01NAME=Falta tempo").is_err());
        assert!(parse_simple("CHAPTER01=invalid").is_err());
    }
    #[test]
    fn simple_export_roundtrips_names_and_times_and_rejects_multiple_editions() {
        let mut root = from_drafts(&[("Introdução & créditos".into(), 1.25), ("Cena 日本語".into(), 65.5)]);
        let txt = export_simple(&root).unwrap();
        let imported = parse_simple(&txt).unwrap();
        let edition = imported.get_child("EditionEntry").unwrap();
        let chapters: Vec<_> = edition.children.iter().filter_map(|node| match node { XMLNode::Element(e) if e.name == "ChapterAtom" => Some(e), _ => None }).collect();
        assert_eq!(chapters.len(), 2);
        assert_eq!(text(chapters[0].get_child("ChapterDisplay").unwrap(), "ChapterString"), "Introdução & créditos");
        assert_eq!(text(chapters[1].get_child("ChapterDisplay").unwrap(), "ChapterString"), "Cena 日本語");
        assert_eq!(valid_timestamp(&text(chapters[0], "ChapterTimeStart")), Some(1_250_000_000));
        assert_eq!(valid_timestamp(&text(chapters[1], "ChapterTimeStart")), Some(65_500_000_000));
        root.children.push(XMLNode::Element(Element::new("EditionEntry")));
        assert!(export_simple(&root).is_err());
    }
    #[test]
    fn generates_interval_in_new_edition_without_destroying_existing() {
        let mut root = parse("<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:42.000</ChapterTimeStart></ChapterAtom></EditionEntry></Chapters>").unwrap();
        assert_eq!(generate_interval(&mut root, 61.0, 30.0).unwrap(), 3);
        let xml = serialize(&root).unwrap();
        assert_eq!(xml.matches("<EditionEntry>").count(), 2);
        assert!(xml.contains("00:01:00.000000000"));
        let old = xml;
        assert!(generate_interval(&mut root, 61.0, 0.0).is_err());
        assert_eq!(serialize(&root).unwrap(), old);
    }
    #[test]
    fn sorts_nested_chapters_stably_and_rejects_invalid_times_atomically() {
        let mut root = parse("<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:05.000</ChapterTimeStart><ChapterDisplay><ChapterString>Segundo</ChapterString></ChapterDisplay><ChapterAtom><ChapterTimeStart>00:00:07.000</ChapterTimeStart></ChapterAtom><ChapterAtom><ChapterTimeStart>00:00:06.000</ChapterTimeStart></ChapterAtom></ChapterAtom><ChapterAtom><ChapterTimeStart>00:00:01.000</ChapterTimeStart><ChapterDisplay><ChapterString>Primeiro</ChapterString></ChapterDisplay></ChapterAtom></EditionEntry></Chapters>").unwrap();
        sort_by_start(&mut root).unwrap();
        let xml = serialize(&root).unwrap();
        assert!(xml.find("Primeiro").unwrap() < xml.find("Segundo").unwrap());
        assert!(xml.find("00:00:06.000").unwrap() < xml.find("00:00:07.000").unwrap());
        let mut invalid = parse("<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>inválido</ChapterTimeStart></ChapterAtom></EditionEntry></Chapters>").unwrap();
        let before = serialize(&invalid).unwrap();
        assert!(sort_by_start(&mut invalid).is_err());
        assert_eq!(serialize(&invalid).unwrap(), before);
    }
    #[test]
    fn valida_tempos_e_ordem() {
        assert!(valid_timestamp("0:00:00.00").is_some());
        assert!(valid_timestamp("01:12:59.123456789").is_some());
        assert!(valid_timestamp("00:60:00.000").is_none());
        assert!(valid_timestamp("00:00:00.1234567890").is_none());
        let root = parse("<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:02.000</ChapterTimeStart><ChapterTimeEnd>00:00:01.000</ChapterTimeEnd></ChapterAtom></EditionEntry></Chapters>").unwrap();
        assert!(validate_times(&root).is_err());
    }
    #[test]
    fn shifts_all_start_and_end_times_atomically() {
        let xml = "<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:05.000</ChapterTimeStart><ChapterTimeEnd>00:00:09.500</ChapterTimeEnd><ChapterAtom><ChapterTimeStart>00:00:06.000</ChapterTimeStart></ChapterAtom></ChapterAtom></EditionEntry></Chapters>";
        let mut root = parse(xml).unwrap();
        shift_times(&mut root, 1_500_000_000).unwrap();
        let result = serialize(&root).unwrap();
        assert!(result.contains("00:00:06.500000000"));
        assert!(result.contains("00:00:11.000000000"));
        assert!(result.contains("00:00:07.500000000"));
        let before = serialize(&root).unwrap();
        assert!(shift_times(&mut root, -8_000_000_000).is_err());
        assert_eq!(serialize(&root).unwrap(), before);
    }

    #[test]
    fn batch_actions_preserve_names_and_starts_in_nested_chapters() {
        let xml = "<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:01.000</ChapterTimeStart><ChapterTimeEnd>00:00:02.000</ChapterTimeEnd><ChapterDisplay><ChapterString>Primeiro</ChapterString><ChapterLanguage>eng</ChapterLanguage><ChapLanguageIETF>en-US</ChapLanguageIETF></ChapterDisplay><ChapterAtom><ChapterTimeStart>00:00:01.500</ChapterTimeStart><ChapterTimeEnd>00:00:01.900</ChapterTimeEnd><ChapterDisplay><ChapterString>Filho</ChapterString><ChapterLanguage>jpn</ChapterLanguage></ChapterDisplay></ChapterAtom></ChapterAtom></EditionEntry></Chapters>";
        let mut root = parse(xml).unwrap();
        remove_end_times(&mut root).unwrap();
        set_all_languages(&mut root, "por").unwrap();
        let output = serialize(&root).unwrap();
        assert!(!output.contains("ChapterTimeEnd"));
        assert!(output.contains("00:00:01.000") && output.contains("00:00:01.500"));
        assert!(output.contains("Primeiro") && output.contains("Filho"));
        assert_eq!(output.matches("<ChapterLanguage>por</ChapterLanguage>").count(), 2);
        assert_eq!(output.matches("<ChapLanguageIETF>pt</ChapLanguageIETF>").count(), 2);
        let before = serialize(&root).unwrap();
        assert!(set_all_languages(&mut root, "xx-YY").is_err());
        assert_eq!(serialize(&root).unwrap(), before);
    }

    #[test]
    fn languages_without_legacy_code_are_written_with_ietf_and_und_fallback() {
        let mut root = from_drafts(&[("Teste".into(), 0.0)]);
        set_all_languages(&mut root, "alu").unwrap();
        let xml = serialize(&root).unwrap();
        assert!(xml.contains("<ChapterLanguage>und</ChapterLanguage>"));
        assert!(xml.contains("<ChapLanguageIETF>alu</ChapLanguageIETF>"));
        let out = tempfile::tempdir().unwrap();
        let chapter_file = out.path().join("chapters.xml");
        std::fs::write(&chapter_file, xml).unwrap();
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        use crate::platform::CommandExt;
        let result = std::process::Command::new(crate::tools::tool("mkvmerge.exe")).creation_flags(0x08000000)
            .arg("--chapters").arg(chapter_file).arg("-o").arg(out.path().join("out.mkv")).arg(source).output().unwrap();
        assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stdout));
    }

    #[test]
    fn brazilian_portuguese_preserves_legacy_and_region_codes() {
        let mut root = from_drafts(&[("Teste".into(), 0.0)]);
        set_all_languages(&mut root, "pt-BR").unwrap();
        let xml = serialize(&root).unwrap();
        assert!(xml.contains("<ChapterLanguage>por</ChapterLanguage>"));
        assert!(xml.contains("<ChapLanguageIETF>pt-BR</ChapLanguageIETF>"));
    }

    #[test]
    fn latin_american_spanish_saves_both_codes() {
        let mut root = from_drafts(&[("Teste".into(), 0.0)]);
        set_all_languages(&mut root, "es-419").unwrap();
        let xml = serialize(&root).unwrap();
        assert!(xml.contains("<ChapterLanguage>spa</ChapterLanguage>"));
        assert!(xml.contains("<ChapLanguageIETF>es-419</ChapLanguageIETF>"));
    }

}
