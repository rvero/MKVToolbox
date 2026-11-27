use std::{collections::HashSet, path::{Path, PathBuf}};
#[cfg(windows)]
use windows_sys::Win32::{Foundation::{ERROR_MORE_DATA, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS}, System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ, RegCloseKey, RegEnumValueW, RegOpenKeyExW}};

#[derive(Clone, Debug)]
pub struct InstalledFont { pub name: String, pub path: PathBuf, pub index: u32 }

#[cfg(windows)]
fn registry_files(root: HKEY, system_fonts: &Path) -> Vec<PathBuf> {
    let subkey: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts\0".encode_utf16().collect();
    let mut key: HKEY = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(root, subkey.as_ptr(), 0, KEY_READ, &mut key) } != ERROR_SUCCESS { return Vec::new(); }
    let mut result = Vec::new();
    for index in 0..100_000u32 {
        let mut name = vec![0u16; 16_384]; let mut name_len = name.len() as u32;
        let mut data = vec![0u16; 32_768]; let mut data_len = (data.len() * 2) as u32; let mut kind = 0u32;
        let status = unsafe { RegEnumValueW(key, index, name.as_mut_ptr(), &mut name_len, std::ptr::null(), &mut kind, data.as_mut_ptr().cast::<u8>(), &mut data_len) };
        if status == ERROR_NO_MORE_ITEMS { break; }
        if status == ERROR_MORE_DATA { continue; }
        if status != ERROR_SUCCESS { break; }
        if kind != REG_SZ { continue; }
        let length = (data_len as usize / 2).min(data.len());
        let value = String::from_utf16_lossy(&data[..length]).trim_end_matches('\0').to_owned();
        if value.is_empty() { continue; }
        let path = PathBuf::from(value);
        result.push(if path.is_absolute() { path } else { system_fonts.join(path) });
    }
    unsafe { RegCloseKey(key); }
    result
}
fn usable_extension(path: &Path) -> bool {
    path.extension().and_then(|s| s.to_str()).is_some_and(|ext| ["ttf", "otf", "ttc", "otc"].iter().any(|candidate| ext.eq_ignore_ascii_case(candidate)))
}
#[cfg(windows)]
fn collect_directory(directory: &Path, paths: &mut Vec<PathBuf>) {
    if let Ok(entries) = std::fs::read_dir(directory) { paths.extend(entries.filter_map(Result::ok).map(|entry| entry.path()).filter(|path| usable_extension(path))); }
}
pub fn list() -> Vec<InstalledFont> {
    #[cfg(windows)]
    let paths = {
    let system_fonts = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("Fonts");
    let mut paths = registry_files(HKEY_LOCAL_MACHINE, &system_fonts);
    paths.extend(registry_files(HKEY_CURRENT_USER, &system_fonts));
    collect_directory(&system_fonts, &mut paths);
    if let Some(local) = std::env::var_os("LOCALAPPDATA") { collect_directory(&PathBuf::from(local).join("Microsoft/Windows/Fonts"), &mut paths); }
    paths
    };
    #[cfg(not(windows))]
    let paths: Vec<PathBuf> = std::process::Command::new(crate::tools::tool("fc-list")).args(["--format", "%{file}\n"]).output().ok().filter(|output| output.status.success()).map(|output| String::from_utf8_lossy(&output.stdout).lines().map(PathBuf::from).collect()).unwrap_or_default();
    let mut seen = HashSet::new(); let mut fonts = Vec::new();
    for path in paths {
        if !usable_extension(&path) || !seen.insert(path.to_string_lossy().to_lowercase()) { continue; }
        let Ok(meta) = std::fs::metadata(&path) else { continue };
        if !meta.is_file() || meta.len() > 100 * 1024 * 1024 { continue; }
        let Ok(data) = std::fs::read(&path) else { continue };
        let count = ttf_parser::fonts_in_collection(&data).unwrap_or(1).min(256);
        for index in 0..count {
            let Ok(face) = ttf_parser::Face::parse(&data, index) else { continue };
            let name = face.names().into_iter().filter(|name| name.name_id == ttf_parser::name_id::FULL_NAME).find_map(|name| name.to_string())
                .filter(|name| !name.trim().is_empty()).unwrap_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into_owned());
            fonts.push(InstalledFont { name, path: path.clone(), index });
        }
    }
    fonts.sort_by_cached_key(|font| (font.name.to_lowercase(), font.path.to_string_lossy().to_lowercase(), font.index));
    fonts
}
