use std::{path::{Path, PathBuf}, process::Command, time::SystemTime};
use crate::platform::CommandExt;

#[derive(Clone, PartialEq)]
pub struct Track {
    pub uid: Option<u64>, pub position: usize, pub kind: String, pub codec: String,
    pub name: String, pub language: String, pub default_track: bool, pub forced: bool, pub enabled: bool,
    pub hearing: Option<bool>, pub visual: Option<bool>, pub description: Option<bool>, pub original: Option<bool>, pub commentary: Option<bool>,
}
#[derive(Clone)]
pub struct Editor {
    pub source: PathBuf, pub title: String, pub tracks: Vec<Track>, pub selected: usize,
    original_title: String, original_tracks: Vec<Track>, source_len: u64, source_modified: Option<SystemTime>,
}
impl Editor {
    pub fn load(source: PathBuf) -> Result<Self, String> {
        let metadata = std::fs::metadata(&source).map_err(|e| format!("Não foi possível abrir o MKV: {e}"))?;
        let output = Command::new(crate::tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("-J").arg(&source).output().map_err(|e| e.to_string())?;
        if !output.status.success() { return Err(format!("Não foi possível ler o cabeçalho: {}", String::from_utf8_lossy(&output.stdout))); }
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
        if !json["container"]["type"].as_str().is_some_and(|kind| kind.contains("Matroska")) { return Err("Selecione um arquivo Matroska válido.".into()); }
        let title = json["container"]["properties"]["title"].as_str().unwrap_or("").to_owned();
        let tracks: Vec<Track> = json["tracks"].as_array().into_iter().flatten().enumerate().map(|(position, t)| {
            let p = &t["properties"];
            Track { uid: p["uid"].as_u64(), position, kind: t["type"].as_str().unwrap_or("faixa").to_owned(), codec: t["codec"].as_str().unwrap_or("?").to_owned(),
                name: p["track_name"].as_str().unwrap_or("").to_owned(), language: p["language_ietf"].as_str().or_else(|| p["language"].as_str()).unwrap_or("und").to_owned(),
                default_track: p["default_track"].as_bool().unwrap_or(false), forced: p["forced_track"].as_bool().unwrap_or(false), enabled: p["enabled_track"].as_bool().unwrap_or(true),
                hearing: p["flag_hearing_impaired"].as_bool(), visual: p["flag_visual_impaired"].as_bool(), description: p["flag_text_descriptions"].as_bool(), original: p["flag_original"].as_bool(), commentary: p["flag_commentary"].as_bool() }
        }).collect();
        Ok(Self { source, original_title: title.clone(), title, original_tracks: tracks.clone(), tracks, selected: 0, source_len: metadata.len(), source_modified: metadata.modified().ok() })
    }
    pub fn changed(&self) -> bool { self.title != self.original_title || self.tracks != self.original_tracks }
    pub fn revert(&mut self) { self.title = self.original_title.clone(); self.tracks = self.original_tracks.clone(); }
}
fn set_text(cmd: &mut Command, key: &str, value: &str) {
    if value.is_empty() { cmd.arg("--delete").arg(key); } else { cmd.arg("--set").arg(format!("{key}={value}")); }
}
fn set_optional_flag(cmd: &mut Command, key: &str, before: Option<bool>, after: Option<bool>) {
    if before != after { if let Some(value) = after { cmd.arg("--set").arg(format!("{key}={}", u8::from(value))); } else { cmd.arg("--delete").arg(key); } }
}
pub fn export(editor: &Editor, destination: &Path) -> Result<String, String> {
    if !editor.changed() { return Err("Não há alterações no cabeçalho.".into()); }
    if destination.exists() { return Err("O arquivo de destino já existe; escolha outro nome.".into()); }
    let meta = std::fs::metadata(&editor.source).map_err(|e| e.to_string())?;
    if meta.len() != editor.source_len || meta.modified().ok() != editor.source_modified { return Err("O arquivo de origem foi alterado. Reabra o editor de cabeçalho.".into()); }
    let parent = destination.parent().ok_or("Destino inválido.")?;
    let temp = tempfile::Builder::new().prefix("mkvtb-cabecalho-").tempdir_in(parent).map_err(|e| e.to_string())?;
    let copy = temp.path().join("video.mkv");
    std::fs::copy(&editor.source, &copy).map_err(|e| format!("Não foi possível copiar o MKV: {e}"))?;
    let meta_after = std::fs::metadata(&editor.source).map_err(|e| e.to_string())?;
    if meta_after.len() != editor.source_len || meta_after.modified().ok() != editor.source_modified { return Err("O arquivo de origem mudou durante a cópia.".into()); }
    let mut cmd = Command::new(crate::tools::tool("mkvpropedit.exe"));
    cmd.creation_flags(0x08000000).arg(&copy);
    if editor.title != editor.original_title { cmd.arg("--edit").arg("info"); set_text(&mut cmd, "title", &editor.title); }
    for (track, original) in editor.tracks.iter().zip(&editor.original_tracks) {
        if track == original { continue; }
        let selector = track.uid.map(|uid| format!("track:={uid}")).unwrap_or_else(|| format!("track:{}", track.position + 1));
        cmd.arg("--edit").arg(selector);
        if track.name != original.name { set_text(&mut cmd, "name", &track.name); }
        if track.language != original.language {
            if track.language.trim().is_empty() { return Err("Informe um idioma válido, como und ou pt-BR.".into()); }
            cmd.arg("--set").arg(format!("language={}", track.language.trim()));
        }
        for (key, before, after) in [("flag-default", original.default_track, track.default_track), ("flag-forced", original.forced, track.forced), ("flag-enabled", original.enabled, track.enabled)] {
            if before != after { cmd.arg("--set").arg(format!("{key}={}", u8::from(after))); }
        }
        for (key, before, after) in [("flag-hearing-impaired", original.hearing, track.hearing), ("flag-visual-impaired", original.visual, track.visual), ("flag-text-descriptions", original.description, track.description), ("flag-original", original.original, track.original), ("flag-commentary", original.commentary, track.commentary)] { set_optional_flag(&mut cmd, key, before, after); }
    }
    let result = cmd.output().map_err(|e| format!("Não foi possível iniciar mkvpropedit: {e}"))?;
    if !matches!(result.status.code(), Some(0 | 1)) { return Err(crate::i18n::format("Não foi possível editar o cabeçalho: {} {}", &[&String::from_utf8_lossy(&result.stdout), &String::from_utf8_lossy(&result.stderr)])); }
    std::fs::hard_link(&copy, destination).map_err(|e| format!("Não foi possível publicar a cópia sem substituir outro arquivo: {e}"))?;
    let warning = if result.status.code() == Some(1) { crate::i18n::tr(" (com avisos do MKVToolNix)") } else { "" };
    Ok(crate::i18n::format("Cópia com cabeçalho editado: {}{}", &[&destination.display().to_string(), &warning]))
}
