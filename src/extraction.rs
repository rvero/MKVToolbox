use std::{ffi::OsString, path::{Path, PathBuf}, process::Command};
use crate::platform::CommandExt;

fn extension(codec: &str, kind: &str) -> Option<&'static str> {
    let c = codec.to_ascii_lowercase();
    Some(match (kind, c.as_str()) {
        ("video", "avc/h.264/mpeg-4p10") => "h264", ("video", "hevc/h.265/mpeg-h") => "h265",
        ("video", "av1") => "obu", ("video", "mpeg-1/2") => "mpeg", ("video", "mpeg-4p2") => "m4v",
        ("audio", "flac") => "flac", ("audio", "ac-3") => "ac3", ("audio", "e-ac-3") => "eac3",
        ("audio", "aac") | ("audio", "aac/mpeg2") | ("audio", "aac/mpeg4") => "aac",
        ("audio", "dts") => "dts", ("audio", "mpeg-1/2 layer iii") => "mp3",
        ("audio", "mpeg-1/2 layer ii") => "mp2", ("audio", "opus") => "ogg", ("audio", "vorbis") => "ogg",
        ("audio", "pcm") | ("audio", "pcm integer") | ("audio", "pcm float") => "wav",
        ("audio", "truehd") => "thd", ("audio", "wavpack") => "wv",
        ("subtitles", "subrip/srt") => "srt", ("subtitles", "substationalpha") => "ass",
        ("subtitles", "ssa") => "ssa", ("subtitles", "hdmv pgs") => "sup",
        ("subtitles", "vobsub") => "idx", ("subtitles", "webvtt") => "vtt",
        ("subtitles", "usf") => "usf", _ => return None,
    })
}
fn safe_name(name: &str) -> String {
    let name: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    let name = name.trim_matches(|c| c == '.' || c == ' ');
    if name.is_empty() { "anexo".into() } else { name.into() }
}
fn run(args: &[OsString]) -> Result<std::process::Output, String> {
    let output = Command::new(crate::tools::tool("mkvextract.exe")).creation_flags(0x08000000).args(args).output().map_err(|e| e.to_string())?;
    if output.status.code().is_some_and(|c| c <= 1) { Ok(output) } else { Err(format!("{} {}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))) }
}
fn publish(temp: &Path, folder: &Path) -> Result<usize, String> {
    for entry in std::fs::read_dir(temp).map_err(|e| e.to_string())? {
        let dest = folder.join(entry.map_err(|e| e.to_string())?.file_name());
        if dest.exists() { return Err(format!("O arquivo já existe: {}", dest.display())); }
    }
    let mut count = 0;
    for entry in std::fs::read_dir(temp).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let dest = folder.join(entry.file_name());
        std::fs::hard_link(entry.path(), &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        count += 1;
    }
    Ok(count)
}
#[cfg(test)] pub fn extract_all(source: PathBuf, documents: PathBuf) -> Result<String, String> {
    extract(source, documents, None, false, None)
}
#[cfg(test)] pub fn extract_track(source: PathBuf, documents: PathBuf, track_id: u64) -> Result<String, String> {
    extract(source, documents, Some(track_id), false, None)
}
pub fn extract_all_to_folder(source: PathBuf, folder: PathBuf) -> Result<String, String> {
    if folder.exists() { return Err(format!("O destino já existe: {}", folder.display())); }
    extract(source, folder, None, true, None)
}
pub fn extract_track_to_file(source: PathBuf, destination: PathBuf, track_id: u64) -> Result<String, String> {
    let parent = destination.parent().ok_or("Destino inválido.")?.to_path_buf();
    extract(source, parent, Some(track_id), false, Some(destination))
}
pub fn suggested_track_name(kind: &str, codec: &str, codec_id: &str, name: &str, number: u64) -> String {
    let ext = match codec_id { "S_TEXT/SSA" => Some("ssa"), "S_TEXT/ASS" => Some("ass"), _ => extension(codec, kind) }.unwrap_or("bin");
    let label = match kind { "audio" => "Audio", "video" => "Video", _ => "Legenda" };
    let stem = if name.trim().is_empty() { format!("{label}{:02}", number + 1) } else { safe_name(name) };
    format!("{stem}.{ext}")
}
#[cfg(test)] pub fn extract_attachment(source: PathBuf, destination: PathBuf, id: u64, name: &str) -> Result<String, String> {
    let target = destination.join("Fonts");
    std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    let tmp = tempfile::Builder::new().prefix(".extracao-").tempdir_in(&target).map_err(|e| e.to_string())?;
    let mut spec = OsString::from(format!("{id}:")); spec.push(tmp.path().join(safe_name(name)));
    run(&[source.into_os_string(), "attachments".into(), spec])?;
    publish(tmp.path(), &target)?;
    Ok(crate::i18n::format("Fonte extraída em {}.", &[&target.display().to_string()]))
}
pub fn extract_attachment_to_file(source: PathBuf, destination: PathBuf, id: u64) -> Result<String, String> {
    let parent = destination.parent().ok_or("Destino inválido.")?;
    let name = destination.file_name().ok_or("Nome de saída inválido.")?;
    let tmp = tempfile::Builder::new().prefix(".extracao-").tempdir_in(parent).map_err(|e| e.to_string())?;
    let mut spec = OsString::from(format!("{id}:")); spec.push(tmp.path().join(name));
    run(&[source.into_os_string(), "attachments".into(), spec])?;
    publish(tmp.path(), parent)?;
    Ok(crate::i18n::format("Fonte extraída em {}.", &[&destination.display().to_string()]))
}
#[cfg(test)] pub fn extract_chapters(source: PathBuf, destination: PathBuf, xml: Option<String>) -> Result<String, String> {
    use std::io::Write;
    let data = match xml { Some(xml) => xml.into_bytes(), None => run(&[source.into_os_string(), "chapters".into()])?.stdout };
    let target = destination.join("Chapters");
    std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
    let path = target.join("capitulos.xml");
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| e.to_string())?;
    file.write_all(&data).map_err(|e| e.to_string())?;
    Ok(crate::i18n::format("Capítulos extraídos em {}.", &[&path.display().to_string()]))
}
pub fn extract_chapters_to_file(source: PathBuf, destination: PathBuf, xml: Option<String>) -> Result<String, String> {
    use std::io::Write;
    let data = match xml { Some(xml) => xml.into_bytes(), None => run(&[source.into_os_string(), "chapters".into()])?.stdout };
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&destination).map_err(|e| e.to_string())?;
    file.write_all(&data).map_err(|e| e.to_string())?;
    Ok(crate::i18n::format("Capítulos extraídos em {}.", &[&destination.display().to_string()]))
}
fn extract(source: PathBuf, documents: PathBuf, track_id: Option<u64>, named_folder: bool, destination: Option<PathBuf>) -> Result<String, String> {
    if source.as_os_str().is_empty() { return Err("Abra um arquivo MKV para extrair seu conteúdo.".into()); }
    let stem = source.file_stem().ok_or("Nome de arquivo inválido.")?;
    let folder = if track_id.is_some() || named_folder { documents } else { documents.join(stem) };
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let identify = Command::new(crate::tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("-J").arg(&source).output().map_err(|e| e.to_string())?;
    if !identify.status.success() { return Err(format!("Falha ao identificar MKV: {}", String::from_utf8_lossy(&identify.stderr))); }
    let json: serde_json::Value = serde_json::from_slice(&identify.stdout).map_err(|e| e.to_string())?;
    let mut count = 0usize;
    let mut found = false;
    let mut issues = Vec::new();
    if let Some(tracks) = json["tracks"].as_array() {
        let mut counts = std::collections::HashMap::<String, usize>::new();
        for track in tracks {
            let Some(id) = track["id"].as_u64() else { continue };
            let kind = track["type"].as_str().unwrap_or("");
            let number = counts.entry(kind.to_owned()).or_default();
            *number += 1;
            let number = *number;
            if track_id.is_some_and(|selected| selected != id) { continue; }
            found = true;
            let codec = track["codec"].as_str().unwrap_or("");
            let ext_override = match track["properties"]["codec_id"].as_str() { Some("S_TEXT/SSA") => Some("ssa"), Some("S_TEXT/ASS") => Some("ass"), _ => None };
            let Some(ext) = ext_override.or_else(|| extension(codec, kind)) else {
                let issue = crate::i18n::format("faixa {}: formato {} não suportado", &[&id.to_string(), &codec]);
                if destination.is_some() { return Err(issue); }
                issues.push(issue); continue;
            };
            let label = match kind { "audio" => "Audio", "video" => "Video", _ => "Legenda" };
            let category = match kind { "audio" => "Audio", "video" => "Video", _ => "Subtitles" };
            let target = if destination.is_some() { folder.clone() } else { folder.join(category) };
            std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            let raw_name = track["properties"]["track_name"].as_str().filter(|s| !s.trim().is_empty()).map(str::to_owned).unwrap_or_else(|| format!("{label}{number:02}"));
            let name = safe_name(&raw_name);
            let tmp = tempfile::Builder::new().prefix(".extracao-").tempdir_in(&target).map_err(|e| e.to_string())?;
            let file_name = if let Some(destination) = &destination {
                let mut name = destination.file_name().ok_or("Nome de saída inválido.")?.to_os_string();
                if Path::new(&name).extension().is_none() { name.push(format!(".{ext}")); }
                name
            } else { format!("{name}.{ext}").into() };
            let file = tmp.path().join(file_name);
            let mut spec = OsString::from(format!("{id}:")); spec.push(&file);
            let result = run(&[source.as_os_str().into(), "tracks".into(), spec]).and_then(|_| publish(tmp.path(), &target));
            match result { Ok(n) => count += n, Err(e) if destination.is_some() => return Err(format!("faixa {id}: {e}")), Err(e) => issues.push(format!("faixa {id}: {e}")) }
        }
    }
    if track_id.is_some() && !found { return Err("A faixa não foi encontrada no MKV original.".into()); }
    if let Some(attachments) = json["attachments"].as_array().filter(|_| track_id.is_none()) {
        for attachment in attachments {
            let Some(id) = attachment["id"].as_u64() else { continue };
            let name = safe_name(attachment["file_name"].as_str().unwrap_or("anexo"));
            let ext = Path::new(&name).extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
            let category = if matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "woff" | "woff2") { "Fonts" } else { "Attachments" };
            let target = folder.join(category);
            std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            let tmp = tempfile::Builder::new().prefix(".extracao-").tempdir_in(&target).map_err(|e| e.to_string())?;
            let mut spec = OsString::from(format!("{id}:")); spec.push(tmp.path().join(&name));
            let result = run(&[source.as_os_str().into(), "attachments".into(), spec]).and_then(|_| publish(tmp.path(), &target));
            match result { Ok(n) => count += n, Err(e) => issues.push(format!("anexo {id}: {e}")) }
        }
    }
    if track_id.is_none() && json["chapters"].as_array().is_some_and(|c| !c.is_empty()) {
        let result = run(&[source.as_os_str().into(), "chapters".into()]).and_then(|o| {
            let target = folder.join("Chapters");
            std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            let path = target.join("capitulos.xml");
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e| e.to_string())?;
            file.write_all(&o.stdout).map_err(|e| e.to_string())?; Ok(())
        });
        match result { Ok(()) => count += 1, Err(e) => issues.push(format!("capítulos: {e}")) }
    }
    let mut message = crate::i18n::format("Extração concluída: {} arquivo(s) em {}.", &[&count.to_string(), &folder.display().to_string()]);
    if !issues.is_empty() { message.push_str(&crate::i18n::format(" Não extraídos: {}.", &[&issues.join("; ")])); }
    Ok(message)
}
#[cfg(test)]
mod tests {
    #[test]
    fn extracts_to_user_named_folder_and_track_without_overwriting() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let dest = tempfile::tempdir().unwrap();
        let folder = dest.path().join("Minha extração");
        super::extract_all_to_folder(source.clone(), folder.clone()).unwrap();
        assert!(folder.join("Subtitles/Legenda01.srt").is_file());
        assert!(super::extract_all_to_folder(source.clone(), folder).is_err());
        let track = dest.path().join("Minha legenda.srt");
        super::extract_track_to_file(source.clone(), track.clone(), 2).unwrap();
        assert!(track.is_file());
        let original = std::fs::read(&track).unwrap();
        assert!(super::extract_track_to_file(source, track.clone(), 2).is_err());
        assert_eq!(std::fs::read(track).unwrap(), original);
    }
    #[test]
    fn codec_extensions_cover_common_tracks() {
        assert_eq!(super::extension("AVC/H.264/MPEG-4p10", "video"), Some("h264"));
        assert_eq!(super::extension("SubStationAlpha", "subtitles"), Some("ass"));
        assert_eq!(super::extension("FLAC", "audio"), Some("flac"));
        assert_eq!(super::extension("unknown", "video"), None);
        assert_eq!(super::suggested_track_name("audio", "AC-3", "A_AC3", "", 0), "Audio01.ac3");
        assert_eq!(super::suggested_track_name("subtitles", "SubRip/SRT", "S_TEXT/UTF8", "Português", 0), "Português.srt");
        assert_eq!(super::suggested_track_name("subtitles", "SubStationAlpha", "S_TEXT/SSA", "", 0), "Legenda01.ssa");
    }
    #[test]
    fn attachment_names_cannot_escape_destination() {
        assert_eq!(super::safe_name("../../evil.ttf"), "_.._evil.ttf");
    }
    #[test]
    fn extracts_all_tracks_without_overwriting() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let dest = tempfile::tempdir().unwrap();
        let result = super::extract_all(source.clone(), dest.path().to_path_buf()).unwrap();
        let folder = dest.path().join("video-bacana");
        assert!(folder.join("Audio/Audio01.wav").is_file(), "{result}");
        assert!(folder.join("Audio/Audio02.wav").is_file(), "{result}");
        assert!(folder.join("Subtitles/Legenda01.srt").is_file(), "{result}");
        let original = std::fs::read(folder.join("Subtitles/Legenda01.srt")).unwrap();
        let again = super::extract_all(source, dest.path().to_path_buf()).unwrap();
        assert!(again.contains("Não extraídos"));
        assert_eq!(std::fs::read(folder.join("Subtitles/Legenda01.srt")).unwrap(), original);
    }

    #[test]
    #[ignore = "Extração completa do vídeo de exemplo de 1 GB"]
    fn extracts_video_ass_fonts_and_chapters() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/Youjo Senki - 01.mkv");
        let dest = tempfile::tempdir().unwrap();
        let result = super::extract_all(source, dest.path().to_path_buf()).unwrap();
        let folder = dest.path().join("Youjo Senki - 01");
        for name in ["Video/Video01.h264", "Audio/Wan Marc AC3 2.0.ac3", "Audio/Japonês FLAC 2.0.flac", "Subtitles/YS Forced.ass", "Subtitles/YS Full.ass", "Chapters/capitulos.xml"] {
            assert!(folder.join(name).is_file(), "{name}: {result}");
        }
        assert_eq!(std::fs::read_dir(folder.join("Fonts")).unwrap().count(), 3, "{result}");
        assert!(!result.contains("Não extraídos"), "{result}");
    }

    #[test]
    fn extracts_only_requested_track_and_preserves_existing_file() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let dest = tempfile::tempdir().unwrap();
        let folder = dest.path().to_path_buf();
        let result = super::extract_track(source.clone(), dest.path().to_path_buf(), 2).unwrap();
        assert!(folder.join("Subtitles/Legenda01.srt").is_file(), "{result}");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        let original = std::fs::read(folder.join("Subtitles/Legenda01.srt")).unwrap();
        let again = super::extract_track(source.clone(), dest.path().to_path_buf(), 2).unwrap();
        assert!(again.contains("Não extraídos"));
        assert_eq!(std::fs::read(folder.join("Subtitles/Legenda01.srt")).unwrap(), original);
        assert!(super::extract_track(source, dest.path().to_path_buf(), 999).is_err());
    }

    #[test]
    fn extracts_individual_font_and_chapters_into_separate_folders() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/Youjo Senki - 01.mkv");
        let dest = tempfile::tempdir().unwrap();
        super::extract_attachment(source.clone(), dest.path().to_path_buf(), 1, "BASKVILL.TTF").unwrap();
        assert!(dest.path().join("Fonts/BASKVILL.TTF").is_file());
        super::extract_chapters(source, dest.path().to_path_buf(), Some("<Chapters/>".into())).unwrap();
        assert_eq!(std::fs::read_to_string(dest.path().join("Chapters/capitulos.xml")).unwrap(), "<Chapters/>");
    }

    #[test]
    fn individual_font_and_chapters_use_chosen_names_without_overwriting() {
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/Youjo Senki - 01.mkv");
        let dest = tempfile::tempdir().unwrap();
        let font = dest.path().join("Minha fonte.ttf");
        let chapters = dest.path().join("Meus capítulos.xml");
        super::extract_attachment_to_file(source.clone(), font.clone(), 1).unwrap();
        let original = std::fs::read(&font).unwrap();
        assert!(super::extract_attachment_to_file(source.clone(), font.clone(), 1).is_err());
        assert_eq!(std::fs::read(font).unwrap(), original);
        super::extract_chapters_to_file(source.clone(), chapters.clone(), Some("<Chapters/>".into())).unwrap();
        assert!(super::extract_chapters_to_file(source, chapters.clone(), Some("outra".into())).is_err());
        assert_eq!(std::fs::read_to_string(chapters).unwrap(), "<Chapters/>");
    }

}
