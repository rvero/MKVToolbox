use eframe::egui::{self, Color32, Stroke};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Theme { pub name: String, pub color: Color32, pub visuals: egui::Visuals }
fn parse_color(value: &str) -> Option<Color32> {
    let value = value.trim().strip_prefix('#')?;
    if value.len() != 6 || !value.is_ascii() { return None; }
    let rgb = u32::from_str_radix(value, 16).ok()?;
    Some(Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8))
}
pub fn parse(contents: &str) -> Result<Theme, String> {
    let mut values = std::collections::HashMap::new();
    for line in contents.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')) {
        let (key, value) = line.split_once('=').ok_or("Linha inválida")?;
        values.insert(key.trim(), value.trim());
    }
    let name = values.get("nome").filter(|s| !s.is_empty()).ok_or("Informe nome")?.to_string();
    let get = |key: &str| values.get(key).and_then(|s| parse_color(s)).ok_or_else(|| format!("Cor inválida: {key}"));
    let dark = match values.get("modo").copied() { Some("escuro") => true, Some("claro") => false, _ => return Err("Modo deve ser escuro ou claro".into()) };
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    let text = get("texto")?; let border = get("borda")?;
    let background = get("fundo")?; let panel = get("painel")?; let button = get("botao")?; let hover = get("hover")?; let accent = get("selecao")?;
    v.panel_fill = panel; v.window_fill = panel; v.faint_bg_color = background; v.extreme_bg_color = get("campo")?;
    v.override_text_color = None; v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, text);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text); v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, text); v.widgets.active.fg_stroke = Stroke::new(1.0_f32, text);
    v.widgets.inactive.bg_fill = button; v.widgets.inactive.weak_bg_fill = button;
    v.widgets.hovered.bg_fill = hover; v.widgets.hovered.weak_bg_fill = hover;
    v.widgets.active.bg_fill = hover; v.widgets.active.weak_bg_fill = hover;
    v.widgets.open.bg_fill = hover; v.widgets.open.weak_bg_fill = hover; v.widgets.open.fg_stroke = Stroke::new(1.0_f32, text);
    v.widgets.noninteractive.bg_fill = background; v.widgets.noninteractive.weak_bg_fill = background;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, border); v.window_stroke = Stroke::new(1.0_f32, border);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, border); v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, accent);
    v.selection.bg_fill = accent; v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.hyperlink_color = accent; v.error_fg_color = get("erro")?;
    v.widgets.noninteractive.fg_stroke.color = text; v.widgets.inactive.bg_stroke.color = border;
    Ok(Theme { name, color: get("color")?, visuals: v })
}
pub fn directory() -> PathBuf {
    #[cfg(unix)]
    if let Some(config) = dirs::config_dir() {
        let directory = config.join("MKVToolbox").join("themes");
        if std::fs::create_dir_all(&directory).is_ok() {
            for (name, content) in [("Grafite.txt", include_str!("../themes/Grafite.txt")), ("Claro.txt", include_str!("../themes/Claro.txt"))] {
                let path = directory.join(name);
                if !path.exists() { let _ = std::fs::write(path, content); }
            }
            return directory;
        }
    }
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
    // Na estrutura do projeto: Test/aplicativo ou Test/compilacao/release -> Code/themes.
    if let Some(root) = exe_dir.parent().and_then(Path::parent) {
        let project_themes = root.join("Code").join("themes");
        if project_themes.is_dir() { return project_themes; }
    }
    #[cfg(windows)]
    if let Some(config) = dirs::config_dir() {
        let directory = config.join("MKVToolbox").join("themes");
        if std::fs::create_dir_all(&directory).is_ok() {
            for (name, content) in [("Grafite.txt", include_str!("../themes/Grafite.txt")), ("Claro.txt", include_str!("../themes/Claro.txt"))] {
                let path = directory.join(name);
                if !path.exists() { let _ = std::fs::write(path, content); }
            }
            return directory;
        }
    }
    let beside_exe = exe_dir.join("themes");
    if beside_exe.is_dir() { return beside_exe; }
    let source_themes = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("themes");
    if source_themes.is_dir() { source_themes } else { beside_exe }
}

pub fn canonical_name(name: &str) -> &str { match name { "Grafite" => "Dark", "Claro" => "White", _ => name } }
pub fn selected_name() -> Option<String> {
    let value = std::fs::read_to_string(directory().join("selecionado.cfg")).ok()?;
    let value = value.trim();
    if value.is_empty() { None } else { Some(canonical_name(value).to_owned()) }
}
pub fn load() -> Vec<Theme> {
    let mut themes = Vec::new();
    if let Ok(entries) = std::fs::read_dir(directory()) {
        let mut files: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt"))).collect();
        files.sort();
        for path in files { if let Ok(content) = std::fs::read_to_string(path) { if let Ok(theme) = parse(&content) { themes.push(theme); } } }
    }
    if themes.is_empty() { if let Ok(theme) = parse(include_str!("../themes/Grafite.txt")) { themes.push(theme); } }
    themes
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn parse_palette_and_reject_invalid_colors() {
        let theme = parse(include_str!("../themes/Grafite.txt")).unwrap();
        assert_eq!(theme.name, "Dark"); assert_eq!(theme.color, Color32::from_rgb(48,48,48));
        assert!(parse("nome=Teste\ncolor=red\nmodo=escuro").is_err());
    }
}
