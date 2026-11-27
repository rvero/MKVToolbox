use std::{ffi::OsString, path::{Path, PathBuf}, process::Command};
use crate::platform::CommandExt;
use crate::TrackEdit;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SplitMode { Duration, Size, Timestamps, Chapters }
#[derive(Clone)]
pub struct Split { pub mode: SplitMode, pub value: String }
pub fn split_argument(split: &Split) -> Result<String, String> {
    let text = split.value.trim();
    match split.mode {
        SplitMode::Duration => {
            let number = text.replace(',', ".").parse::<f64>().map_err(|_| "Informe a duração em segundos.")?;
            if !number.is_finite() || !(0.001..=86_400_000.0).contains(&number) { return Err("A duração deve ser de 0,001 a 86.400.000 segundos.".into()); }
            Ok(format!("duration:{number:.3}s"))
        },
        SplitMode::Size => {
            let number = text.parse::<u64>().map_err(|_| "Informe o tamanho inteiro em MB.")?;
            if number == 0 || number > 1_000_000 { return Err("O tamanho deve ser entre 1 e 1.000.000 MB.".into()); }
            Ok(format!("size:{number}m"))
        },
        SplitMode::Timestamps => {
            let mut previous = None; let mut items = Vec::new();
            for item in text.split(',').map(str::trim) {
                let value = crate::chapters::valid_timestamp(item).ok_or("Use horários como 00:10:00.000, separados por vírgula.")?;
                if value == 0 || previous.is_some_and(|p| value <= p) { return Err("Os horários devem ser positivos e estar em ordem crescente.".into()); }
                previous = Some(value); items.push(item);
            }
            if items.len() > 999 { return Err("Use no máximo 999 horários.".into()); }
            Ok(format!("timestamps:{}", items.join(",")))
        },
        SplitMode::Chapters => {
            if text.eq_ignore_ascii_case("todos") || text.eq_ignore_ascii_case("all") { return Ok("chapters:all".into()); }
            let mut previous = 0u32; let mut numbers = Vec::new();
            for item in text.split(',').map(str::trim) {
                let number = item.parse::<u32>().map_err(|_| "Informe números de capítulos separados por vírgula, ou 'todos'.")?;
                if number == 0 || number <= previous { return Err("Os capítulos devem estar em ordem crescente e começar em 1.".into()); }
                previous = number; numbers.push(number.to_string());
            }
            if numbers.len() > 999 { return Err("Use no máximo 999 capítulos.".into()); }
            Ok(format!("chapters:{}", numbers.join(",")))
        }
    }
}
pub struct Job { pub source: PathBuf, pub external: Vec<PathBuf>, pub tracks: Vec<TrackEdit>, pub attachments: Vec<u64>, pub removed_attachments: bool, pub chapter_xml: Option<String>, pub chapters_removed: bool, pub destination: PathBuf, pub split: Option<Split> }
fn output(job: Job) -> Result<String, String> {
    if job.destination.exists() { return Err("O arquivo de saída já existe. Escolha outro nome.".into()); }
    if job.source.as_os_str().is_empty() && job.external.is_empty() { return Err("Adicione ao menos uma faixa antes de multiplexar.".into()); }
    let parent = job.destination.parent().ok_or("Destino inválido.")?;
    if job.split.is_some() {
        let stem = job.destination.file_stem().ok_or("Nome de saída inválido")?;
        let mut name = stem.to_os_string(); name.push(" - partes");
        let folder = parent.join(name);
        if folder.exists() { return Err(format!("A pasta de saída já existe: {}. Escolha outro nome.", folder.display())); }
    }
    let temp = tempfile::Builder::new().prefix("mkvtb-mux-").tempdir_in(parent).map_err(|e| e.to_string())?;
    let parts = temp.path().join("partes");
    if job.split.is_some() { std::fs::create_dir(&parts).map_err(|e| e.to_string())?; }
    let output = if job.split.is_some() { parts.join(job.destination.file_name().ok_or("Nome de saída inválido")?) } else { temp.path().join("resultado.mkv") };
    let mut cmd = Command::new(crate::tools::tool("mkvmerge.exe"));
    cmd.creation_flags(0x08000000).arg("-o").arg(&output);
    if let Some(split) = &job.split { cmd.arg("--split").arg(split_argument(split)?); }
    let mut chapter_file = None;
    if let Some(xml) = &job.chapter_xml {
        let root = crate::chapters::parse(xml)?; crate::chapters::validate_times(&root)?;
        let path = temp.path().join("capitulos.xml");
        std::fs::write(&path, crate::chapters::serialize(&root)?).map_err(|e| e.to_string())?;
        chapter_file = Some(path);
    }
    let mut inputs = Vec::new();
    for path in &job.external {
        match path.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
            "ttf" | "otf" | "ttc" => { cmd.arg("--attach-file").arg(path); },
            "xml" | "txt" => {
                if chapter_file.is_some() { return Err("Há mais de uma fonte de capítulos. Mantenha apenas uma.".into()); }
                chapter_file = Some(path.clone());
            },
            _ => inputs.push(path.clone()),
        }
    }
    if let Some(chapters) = chapter_file.as_ref() { cmd.arg("--chapters").arg(chapters); }
    // File IDs in --track-order refer only to input files, not chapters or attachments.
    let mut sources = Vec::new();
    if !job.source.as_os_str().is_empty() { sources.push((job.source.clone(), None)); }
    for input in inputs {
        let has_known = job.tracks.iter().any(|track| track.source.as_ref() == Some(&input));
        let any_included = job.tracks.iter().any(|track| track.source.as_ref() == Some(&input) && track.include);
        if !has_known || any_included { sources.push((input.clone(), Some(input))); }
    }
    let order: Vec<String> = job.tracks.iter().filter(|track| track.include).filter_map(|track| {
        sources.iter().position(|(_, source)| *source == track.source).map(|file_id| format!("{file_id}:{}", track.id))
    }).collect();
    if !order.is_empty() { cmd.arg("--track-order").arg(order.join(",")); }
    for (path, source) in sources {
        let selected: Vec<_> = job.tracks.iter().filter(|track| track.source == source).collect();
        for (kind, allow, deny) in [("video", "--video-tracks", "--no-video"), ("audio", "--audio-tracks", "--no-audio"), ("subtitles", "--subtitle-tracks", "--no-subtitles")] {
            let all: Vec<_> = selected.iter().filter(|track| track.kind == kind).collect();
            if !all.is_empty() {
                let kept: Vec<_> = all.iter().filter(|track| track.include).map(|track| track.id.to_string()).collect();
                if kept.is_empty() { cmd.arg(deny); } else if kept.len() != all.len() { cmd.arg(allow).arg(kept.join(",")); }
            }
        }
        for track in selected.iter().filter(|track| track.include) {
            cmd.arg("--track-name").arg(format!("{}:{}", track.id, track.name));
            if !track.language.trim().is_empty() { cmd.arg("--language").arg(format!("{}:{}", track.id, track.language)); }
            cmd.arg("--default-track-flag").arg(format!("{}:{}", track.id, u8::from(track.default_track)));
            cmd.arg("--forced-display-flag").arg(format!("{}:{}", track.id, u8::from(track.forced_track)));
            let options = &track.options;
            if options.stretch_num == 0 || options.stretch_den == 0 { return Err("A proporção de sincronização deve ser maior que zero.".into()); }
            if options.delay_ms != 0 || options.stretch_num != options.stretch_den {
                cmd.arg("--sync").arg(format!("{}:{},{}/{}", track.id, options.delay_ms, options.stretch_num, options.stretch_den));
            }
            for (option, value) in [("--hearing-impaired-flag", options.hearing_impaired), ("--visual-impaired-flag", options.visual_impaired), ("--text-descriptions-flag", options.text_descriptions), ("--original-flag", options.original), ("--commentary-flag", options.commentary)] {
                if let Some(value) = value { cmd.arg(option).arg(format!("{}:{}", track.id, u8::from(value))); }
            }
        }
        if source.is_none() && job.removed_attachments {
            if job.attachments.is_empty() { cmd.arg("--no-attachments"); }
            else { cmd.arg("--attachments").arg(job.attachments.iter().map(u64::to_string).collect::<Vec<_>>().join(",")); }
        }
        if source.is_none() && (job.chapters_removed || chapter_file.is_some()) { cmd.arg("--no-chapters"); }
        // External files supply tracks only: their additional chapters and attachments are not listed.
        if source.is_some() { cmd.arg("--no-chapters").arg("--no-attachments"); }
        cmd.arg(path);
    }
    let result = cmd.output().map_err(|e| format!("Não foi possível iniciar mkvmerge: {e}"))?;
    if !matches!(result.status.code(), Some(0 | 1)) { return Err(format!("Falha na multiplexação: {}", String::from_utf8_lossy(&result.stdout))); }
    let warning = if result.status.code() == Some(1) { " (o mkvmerge informou avisos)" } else { "" };
    if job.split.is_some() {
        let files: Vec<_> = std::fs::read_dir(&parts).map_err(|e| e.to_string())?.filter_map(Result::ok).filter(|entry| entry.path().is_file()).collect();
        if files.is_empty() { return Err("O mkvmerge não criou os arquivos de saída.".into()); }
        let stem = job.destination.file_stem().ok_or("Nome de saída inválido")?;
        let mut folder_name = stem.to_os_string(); folder_name.push(" - partes");
        let folder = parent.join(folder_name);
        if folder.exists() { return Err(format!("A pasta de saída já existe: {}. Escolha outro nome.", folder.display())); }
        std::fs::rename(&parts, &folder).map_err(|e| format!("Não foi possível criar a pasta de saída: {e}"))?;
        Ok(format!("Multiplexação concluída: {} partes em {}{}", files.len(), folder.display(), warning))
    } else {
        if !output.is_file() { return Err("O mkvmerge não criou o arquivo de saída.".into()); }
        std::fs::hard_link(&output, &job.destination).map_err(|e| format!("Não foi possível publicar o arquivo sem substituir outro: {e}"))?;
        Ok(format!("Multiplexação concluída: {}{}", job.destination.display(), warning))
    }
}
pub fn run(job: Job) -> Result<String, String> { output(job) }
pub fn default_destination(folder: &Path, source: &Path) -> Result<PathBuf, String> {
    let stem: OsString = source.file_stem().unwrap_or(std::ffi::OsStr::new("Novo vídeo")).into();
    for n in 1..=10000 {
        let mut name = stem.clone(); name.push(if n == 1 { " - editado.mkv".to_owned() } else { format!(" - editado ({n}).mkv") });
        let path = folder.join(name); if !path.exists() { return Ok(path); }
    }
    Err("Não foi possível escolher um nome disponível.".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn multiple_chapter_editions_survive_edit_and_remultiplex() {
        let dir = tempfile::tempdir().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let original = std::fs::read(&source).unwrap();
        let first = dir.path().join("primeiro.mkv");
        let edited = dir.path().join("editado.mkv");
        let xml = "<Chapters><EditionEntry><EditionUID>101</EditionUID><EditionFlagDefault>1</EditionFlagDefault><ChapterAtom><ChapterUID>102</ChapterUID><ChapterTimeStart>00:00:00.000</ChapterTimeStart><ChapterDisplay><ChapterString>Primeira edição</ChapterString><ChapterLanguage>por</ChapterLanguage></ChapterDisplay></ChapterAtom></EditionEntry><EditionEntry><EditionUID>201</EditionUID><ChapterAtom><ChapterUID>202</ChapterUID><ChapterTimeStart>00:00:01.000</ChapterTimeStart><ChapterDisplay><ChapterString>Segunda edição</ChapterString><ChapterLanguage>por</ChapterLanguage></ChapterDisplay></ChapterAtom></EditionEntry></Chapters>";
        let job = |source: PathBuf, destination: PathBuf, chapter_xml: String| Job { split: None, source, destination, tracks: vec![], external: vec![], attachments: vec![], removed_attachments: false, chapter_xml: Some(chapter_xml), chapters_removed: false };
        run(job(source.clone(), first.clone(), xml.into())).unwrap();
        let extract = |path: &Path| {
            let result = Command::new(crate::tools::tool("mkvextract.exe")).creation_flags(0x08000000).arg(path).arg("chapters").output().unwrap();
            assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
            String::from_utf8(result.stdout).unwrap()
        };
        let exported = extract(&first);
        let parsed = crate::chapters::parse(&exported).unwrap();
        assert_eq!(parsed.children.iter().filter(|node| matches!(node, xmltree::XMLNode::Element(element) if element.name == "EditionEntry")).count(), 2);
        let modified = exported.replace("Segunda edição", "Segunda edição alterada");
        run(job(first, edited.clone(), modified)).unwrap();
        let final_xml = extract(&edited);
        let parsed = crate::chapters::parse(&final_xml).unwrap();
        assert_eq!(parsed.children.iter().filter(|node| matches!(node, xmltree::XMLNode::Element(element) if element.name == "EditionEntry")).count(), 2);
        assert!(final_xml.contains("Primeira edição"));
        assert!(final_xml.contains("Segunda edição alterada"));
        assert_eq!(std::fs::read(source).unwrap(), original);
    }
    #[test]
    fn split_duration_creates_parts_without_overwriting() {
        let temp = tempfile::tempdir().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/teste-video.mkv");
        let destination = temp.path().join("dividido.mkv");
        let job = || Job { source: source.clone(), external: vec![], tracks: vec![], attachments: vec![], removed_attachments: false, chapter_xml: None, chapters_removed: false, destination: destination.clone(), split: Some(Split { mode: SplitMode::Duration, value: "3".into() }) };
        run(job()).unwrap();
        let parts = temp.path().join("dividido - partes");
        let mut entries = std::fs::read_dir(&parts).unwrap().map(|e| e.unwrap().path()).collect::<Vec<_>>(); entries.sort();
        assert!(entries.len() >= 2, "{entries:?}");
        assert!(entries.iter().all(|p| p.extension().is_some_and(|e| e == "mkv")));
        assert!(run(job()).is_err());
    }
    #[test]
    fn split_modes_generate_expected_mkvmerge_arguments() {
        assert_eq!(split_argument(&Split { mode: SplitMode::Duration, value: "90,5".into() }).unwrap(), "duration:90.500s");
        assert_eq!(split_argument(&Split { mode: SplitMode::Size, value: "700".into() }).unwrap(), "size:700m");
        assert_eq!(split_argument(&Split { mode: SplitMode::Timestamps, value: "00:10:00, 00:20:00".into() }).unwrap(), "timestamps:00:10:00,00:20:00");
        assert_eq!(split_argument(&Split { mode: SplitMode::Chapters, value: "todos".into() }).unwrap(), "chapters:all");
        assert_eq!(split_argument(&Split { mode: SplitMode::Chapters, value: "2, 4".into() }).unwrap(), "chapters:2,4");
    }
    #[test]
    fn split_spec_rejects_invalid_and_unordered_values() {
        assert!(split_argument(&Split { mode: SplitMode::Size, value: "0".into() }).is_err());
        assert!(split_argument(&Split { mode: SplitMode::Duration, value: "NaN".into() }).is_err());
        assert!(split_argument(&Split { mode: SplitMode::Timestamps, value: "00:02:00,00:01:00".into() }).is_err());
        assert!(split_argument(&Split { mode: SplitMode::Chapters, value: "1,1".into() }).is_err());
    }
    #[test]
    fn rejects_invalid_sync_factor_without_creating_output() {
        let temp = tempfile::tempdir().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let dest = temp.path().join("out.mkv");
        let mut options = crate::TrackOptions::default(); options.stretch_den = 0;
        let tracks = vec![TrackEdit { options, source: None, id: 0, kind: "audio".into(), name: String::new(), language: "und".into(), default_track: false, forced_track: false, include: true }];
        assert!(run(Job { split: None, source, destination: dest.clone(), tracks, external: vec![], attachments: vec![], removed_attachments: false, chapter_xml: None, chapters_removed: false }).is_err());
        assert!(!dest.exists());
    }
    #[test]
    fn mux_applies_sync_and_accessibility_flags_without_changing_other_track() {
        let temp = tempfile::tempdir().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let probe = Command::new(crate::tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("-J").arg(&source).output().unwrap();
        let json: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
        let mut tracks: Vec<TrackEdit> = json["tracks"].as_array().unwrap().iter().map(|t| TrackEdit { options: crate::TrackOptions::default(), source: None, id: t["id"].as_u64().unwrap(), kind: t["type"].as_str().unwrap().into(), name: String::new(), language: "und".into(), default_track: false, forced_track: false, include: true }).collect();
        tracks[0].options.delay_ms = 500;
        tracks[0].options.hearing_impaired = Some(true);
        tracks[0].options.commentary = Some(true);
        let dest = temp.path().join("edited.mkv");
        run(Job { split: None, source, destination: dest.clone(), tracks, external: vec![], attachments: vec![], removed_attachments: false, chapter_xml: None, chapters_removed: false }).unwrap();
        let probe = Command::new(crate::tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("-J").arg(dest).output().unwrap();
        let output: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
        let props = &output["tracks"][0]["properties"];
        assert_eq!(props["flag_hearing_impaired"], true, "{props}");
        assert_eq!(props["flag_commentary"], true, "{props}");
        assert!(props["minimum_timestamp"].as_i64().unwrap() >= 490_000_000, "{props}");
        assert_eq!(output["tracks"][1]["properties"]["minimum_timestamp"], 0);
    }
    #[test]
    fn external_subtitle_can_be_named_and_assigned_a_language() {
        let dir = tempfile::tempdir().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let sub = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/legenda.srt");
        let mut external = crate::identify_external_tracks(&sub).unwrap();
        external[0].edit.name = "Legenda externa".into(); external[0].edit.language = "pt-BR".into();
        let destination = dir.path().join("legenda.mkv");
        run(Job { split: None, source, external: vec![sub], tracks: external.into_iter().map(|track| track.edit).collect(), attachments: vec![], removed_attachments: false, chapter_xml: None, chapters_removed: false, destination: destination.clone() }).unwrap();
        let output = Command::new(crate::tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("-J").arg(destination).output().unwrap();
        let json: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let sub = json["tracks"].as_array().unwrap().iter().find(|t| t["properties"]["track_name"] == "Legenda externa").unwrap();
        assert_eq!(sub["properties"]["language_ietf"], "pt-BR");
    }
    #[test]
    fn external_track_edits_and_order_use_file_and_track_ids() {
        let dir = tempfile::tempdir().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let external = dir.path().join("externo.mkv"); std::fs::copy(&source, &external).unwrap();
        let identify = Command::new(crate::tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("-J").arg(&source).output().unwrap();
        let data: serde_json::Value = serde_json::from_slice(&identify.stdout).unwrap();
        let base = data["tracks"].as_array().unwrap().iter().map(|t| TrackEdit { options: crate::TrackOptions::default(), source: None, id: t["id"].as_u64().unwrap(), kind: t["type"].as_str().unwrap().into(), name: "Original".into(), language: "und".into(), default_track: false, forced_track: false, include: true }).collect::<Vec<_>>();
        let mut external_tracks = base.clone();
        for track in &mut external_tracks { track.source = Some(external.clone()); track.name = "Externa".into(); track.language = "pt-BR".into(); }
        let mut tracks = external_tracks.clone(); tracks.extend(base);
        let dest = dir.path().join("saida.mkv");
        run(Job { split: None, source, external: vec![external], tracks, attachments: vec![], removed_attachments: false, chapter_xml: None, chapters_removed: false, destination: dest.clone() }).unwrap();
        let output = Command::new(crate::tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("-J").arg(dest).output().unwrap();
        let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(result["tracks"].as_array().unwrap().len(), external_tracks.len() * 2);
        assert_eq!(result["tracks"][0]["properties"]["track_name"], "Externa");
        assert_eq!(result["tracks"][0]["properties"]["language_ietf"], "pt-BR");
        assert_eq!(result["tracks"][external_tracks.len()]["properties"]["track_name"], "Original");
    }
    #[test]
    fn multiplexes_tracks_chapters_and_prevents_overwrite() {
        let temp = tempfile::tempdir().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let dest = temp.path().join("out.mkv");
        let identify = Command::new(crate::tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("-J").arg(&source).output().unwrap();
        let data: serde_json::Value = serde_json::from_slice(&identify.stdout).unwrap();
        let tracks: Vec<TrackEdit> = data["tracks"].as_array().unwrap().iter().enumerate().map(|(i,t)| TrackEdit { options: crate::TrackOptions::default(), source: None, id: t["id"].as_u64().unwrap(), kind: t["type"].as_str().unwrap().to_owned(), name: if i == 0 { "Faixa editada".into() } else { String::new() }, language: "pt-BR".into(), default_track: false, forced_track: false, include: true }).collect();
        let mut chapters = crate::chapters::from_drafts(&[("Capítulo de teste".into(), 0.0)]);
        crate::chapters::set_all_languages(&mut chapters, "pt-BR").unwrap();
        let xml = crate::chapters::serialize(&chapters).unwrap();
        let mkjob = || Job { split: None, source: source.clone(), destination: dest.clone(), tracks: tracks.clone(), external: vec![], attachments: vec![], removed_attachments: false, chapter_xml: Some(xml.clone()), chapters_removed: false };
        run(mkjob()).unwrap();
        let identify = Command::new(crate::tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("-J").arg(&dest).output().unwrap();
        let result: serde_json::Value = serde_json::from_slice(&identify.stdout).unwrap();
        assert_eq!(result["tracks"][0]["properties"]["track_name"], "Faixa editada");
        assert_eq!(result["tracks"][0]["properties"]["language_ietf"], "pt-BR");
        assert!(result["chapters"].as_array().is_some_and(|chapters| !chapters.is_empty()));
        let extracted = Command::new(crate::tools::tool("mkvextract.exe")).creation_flags(0x08000000).arg(&dest).arg("chapters").output().unwrap();
        assert!(extracted.status.success(), "{}", String::from_utf8_lossy(&extracted.stderr));
        let chapters = String::from_utf8(extracted.stdout).unwrap();
        assert!(chapters.contains("Capítulo de teste"));
        assert!(chapters.contains("<ChapLanguageIETF>pt-BR</ChapLanguageIETF>"), "{chapters}");
        assert!(run(mkjob()).is_err());
    }
}
