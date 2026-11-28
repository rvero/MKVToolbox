#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, asset: &str, digest: &str) -> String {
        serde_json::json!({"tag_name": tag, "draft": false, "prerelease": false,
            "assets": [{"name": asset, "state": "uploaded", "size": 42,
                "digest": digest,
                "browser_download_url": format!("https://github.com/rvero/MKVToolbox/releases/download/{tag}/{asset}")}]}).to_string()
    }

    #[test]
    fn selects_only_newer_stable_version_with_matching_asset() {
        let hash = format!("sha256:{}", "a".repeat(64));
        let json = release("v1.2.3", "MKVToolbox-x86_64.AppImage", &hash);
        let update = parse_release(&json, "1.2.2", "MKVToolbox-x86_64.AppImage").unwrap().unwrap();
        assert_eq!(update.version, "1.2.3");
        assert!(parse_release(&json, "1.2.3", "MKVToolbox-x86_64.AppImage").unwrap().is_none());
        assert!(parse_release(&json, "1.2.4", "MKVToolbox-x86_64.AppImage").unwrap().is_none());
        assert!(parse_release(&json, "1.2.2", "wrong.exe").is_err());
    }

    #[test]
    fn rejects_untrusted_or_unverifiable_downloads() {
        let hash = format!("sha256:{}", "a".repeat(64));
        let valid = release("v1.2.3", "MKVToolbox-x86_64.AppImage", &hash);
        assert!(parse_release(&valid.replace("https://github.com/", "https://evil.example/"), "1.0.0", "MKVToolbox-x86_64.AppImage").is_err());
        assert!(parse_release(&release("v1.2.3", "MKVToolbox-x86_64.AppImage", "sha256:bad"), "1.0.0", "MKVToolbox-x86_64.AppImage").is_err());
        assert!(parse_release(&valid.replace("\"prerelease\":false", "\"prerelease\":true"), "1.0.0", "MKVToolbox-x86_64.AppImage").is_err());
        assert!(parse_release(&release("v1.2.3-rc.1", "MKVToolbox-x86_64.AppImage", &hash), "1.0.0", "MKVToolbox-x86_64.AppImage").is_err());
    }

    #[test]
    fn verifies_content_and_exact_size_before_installation() {
        let bytes = b"arquivo de teste";
        let digest = format!("{:x}", Sha256::digest(bytes));
        let mut output = Vec::new();
        assert!(copy_verified(&bytes[..], &mut output, bytes.len() as u64, &digest).is_ok());
        assert_eq!(output, bytes);
        assert!(copy_verified(&bytes[..], Vec::new(), bytes.len() as u64, &"0".repeat(64)).is_err());
        assert!(copy_verified(&bytes[..], Vec::new(), bytes.len() as u64 - 1, &digest).is_err());
        assert!(copy_verified(&bytes[..], Vec::new(), bytes.len() as u64 + 1, &digest).is_err());
    }
}
use std::{io::{Read, Write}, path::{Path, PathBuf}, time::Duration};
use sha2::{Digest, Sha256};

const API: &str = "https://api.github.com/repos/rvero/MKVToolbox/releases/latest";
const MAX_DOWNLOAD: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct Release { pub version: String, url: String, digest: String, size: u64 }

fn parse_release(json: &str, current: &str, asset_name: &str) -> Result<Option<Release>, String> {
    let data: serde_json::Value = serde_json::from_str(json).map_err(|_| "Resposta inválida do GitHub.")?;
    if data["draft"].as_bool() != Some(false) || data["prerelease"].as_bool() != Some(false) { return Err("A versão não é estável.".into()); }
    let tag = data["tag_name"].as_str().ok_or("Versão ausente.")?;
    let version = semver::Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_| "Versão inválida.")?;
    if !version.pre.is_empty() || !version.build.is_empty() { return Err("A versão não é estável.".into()); }
    let current = semver::Version::parse(current).map_err(|_| "Versão local inválida.")?;
    if version <= current { return Ok(None); }
    let asset = data["assets"].as_array().and_then(|assets| assets.iter().find(|a| a["name"].as_str() == Some(asset_name) && a["state"].as_str() == Some("uploaded"))).ok_or("O download para esta plataforma ainda não foi publicado.")?;
    let url = asset["browser_download_url"].as_str().ok_or("Endereço de download ausente.")?;
    if url != format!("https://github.com/rvero/MKVToolbox/releases/download/{tag}/{asset_name}") { return Err("Endereço de download não reconhecido.".into()); }
    let digest = asset["digest"].as_str().and_then(|s| s.strip_prefix("sha256:")).filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())).ok_or("A versão não informa um SHA-256 válido.")?;
    let size = asset["size"].as_u64().filter(|size| *size > 0 && *size <= MAX_DOWNLOAD).ok_or("Tamanho de download inválido.")?;
    Ok(Some(Release { version: version.to_string(), url: url.into(), digest: digest.to_ascii_lowercase(), size }))
}

pub fn supported() -> bool {
    #[cfg(target_os = "linux")]
    { std::env::var_os("APPIMAGE").is_some() && cfg!(target_arch = "x86_64") }
    #[cfg(windows)]
    { std::env::current_exe().ok().and_then(|p| p.file_name().map(|s| s.to_string_lossy().eq_ignore_ascii_case("MKVToolbox.exe"))).unwrap_or(false) && cfg!(target_arch = "x86_64") }
    #[cfg(not(any(windows, target_os = "linux")))]
    { false }
}

pub fn check() -> Result<Option<Release>, String> {
    let asset = if cfg!(windows) { "MKVToolbox-Windows-x86_64-Setup.exe" } else { "MKVToolbox-x86_64.AppImage" };
    let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(30)).build();
    let response = agent.get(API).set("User-Agent", "MKVToolbox-updater").set("Accept", "application/vnd.github+json").call().map_err(|e| format!("Não foi possível consultar atualizações: {e}"))?;
    let mut body = String::new();
    response.into_reader().take(2 * 1024 * 1024).read_to_string(&mut body).map_err(|e| e.to_string())?;
    parse_release(&body, env!("CARGO_PKG_VERSION"), asset)
}

fn download_to(release: &Release, parent: &Path) -> Result<tempfile::NamedTempFile, String> {
    let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(15)).timeout_read(Duration::from_secs(120)).build();
    let response = agent.get(&release.url).set("User-Agent", "MKVToolbox-updater").call().map_err(|e| format!("Falha no download: {e}"))?;
    let mut file = tempfile::Builder::new().prefix("mkvtoolbox-update-").suffix(if cfg!(windows) { ".exe" } else { ".AppImage" }).tempfile_in(parent).map_err(|e| e.to_string())?;
    copy_verified(response.into_reader(), &mut file, release.size, &release.digest)?;
    file.as_file().sync_all().map_err(|e| e.to_string())?;
    Ok(file)
}

fn copy_verified(mut input: impl Read, mut output: impl Write, expected_size: u64, expected_digest: &str) -> Result<(), String> {
    let mut hash = Sha256::new();
    let mut total = 0u64;
    let mut buffer = [0u8; 65536];
    loop {
        let count = input.read(&mut buffer).map_err(|e| format!("Falha no download: {e}"))?;
        if count == 0 { break; }
        total += count as u64;
        if total > expected_size { return Err("O arquivo recebido excede o tamanho informado.".into()); }
        hash.update(&buffer[..count]);
        output.write_all(&buffer[..count]).map_err(|e| e.to_string())?;
    }
    if total != expected_size || format!("{:x}", hash.finalize()) != expected_digest { return Err("A verificação do arquivo baixado falhou.".into()); }
    Ok(())
}

pub enum Downloaded { #[cfg(target_os = "linux")] AppImage, #[cfg(windows)] Installer(PathBuf) }

pub fn download(release: Release) -> Result<Downloaded, String> {
    #[cfg(target_os = "linux")]
    {
        let image = PathBuf::from(std::env::var_os("APPIMAGE").ok_or("O aplicativo não está executando como AppImage.")?).canonicalize().map_err(|e| e.to_string())?;
        let parent = image.parent().ok_or("Pasta do AppImage inválida.")?;
        let file = download_to(&release, parent)?;
        let permissions = std::fs::metadata(&image).map_err(|e| e.to_string())?.permissions();
        file.as_file().set_permissions(permissions).map_err(|e| e.to_string())?;
        file.persist(&image).map_err(|e| format!("Não foi possível substituir o AppImage: {}", e.error))?;
        Ok(Downloaded::AppImage)
    }
    #[cfg(windows)]
    {
        let dir = dirs::cache_dir().ok_or("Pasta de cache não encontrada.")?.join("MKVToolbox").join("updates");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = download_to(&release, &dir)?;
        let (_, path) = file.keep().map_err(|e| e.error.to_string())?;
        Ok(Downloaded::Installer(path))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    { let _ = release; Err("Plataforma não suportada.".into()) }
}

#[cfg(windows)]
pub fn run_installer(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let path: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let result = unsafe { ShellExecuteW(std::ptr::null_mut(), std::ptr::null(), path.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) } as isize;
    if result <= 32 { Err(format!("Não foi possível abrir o instalador (código {result}).")) } else { Ok(()) }
}
