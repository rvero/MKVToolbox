use std::{io::Write, path::{Path, PathBuf}};

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Preferences { pub output_directory: Option<PathBuf>, pub theme: Option<String>, pub interface_font: Option<PathBuf>, pub interface_font_index: u32 }

pub fn default_output() -> Option<PathBuf> { dirs::document_dir().map(|dir| dir.join("MKVToolbox")) }
pub fn config_path() -> Option<PathBuf> { dirs::config_dir().map(|dir| dir.join("MKVToolbox").join("preferencias.json")) }
pub fn read_from(path: &Path) -> Result<Preferences, String> {
    let data = std::fs::read(path).map_err(|e| e.to_string())?;
    if data.len() > 1024 * 1024 { return Err("Arquivo de preferências muito grande.".into()); }
    serde_json::from_slice(&data).map_err(|e| e.to_string())
}
pub fn write_to(path: &Path, preferences: &Preferences) -> Result<(), String> {
    let directory = path.parent().ok_or("Caminho de preferências inválido.")?;
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let mut file = tempfile::NamedTempFile::new_in(directory).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(preferences).map_err(|e| e.to_string())?;
    file.write_all(&bytes).map_err(|e| e.to_string())?;
    file.flush().map_err(|e| e.to_string())?;
    file.persist(path).map_err(|e| e.error.to_string())?;
    Ok(())
}
