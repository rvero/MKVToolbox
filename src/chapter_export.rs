use std::{io::Write, path::Path, process::Command};
use crate::platform::CommandExt;

/// Cria uma cópia, aplica somente os capítulos e publica o resultado sem substituir arquivos.
pub fn export(source: &Path, destination: &Path, xml: &str) -> Result<String, String> {
    let root = crate::chapters::parse(xml)?;
    crate::chapters::validate_times(&root)?;
    let xml = crate::chapters::serialize(&root)?;
    if !source.is_file() { return Err("Arquivo MKV de origem não encontrado.".into()); }
    let parent = destination.parent().ok_or("Destino inválido.")?;
    if destination.exists() { return Err("O destino já existe. Escolha outro nome para não substituí-lo.".into()); }
    let temporary = tempfile::Builder::new().prefix("mkvtb-capitulos-").tempdir_in(parent).map_err(|e| e.to_string())?;
    let copy = temporary.path().join("video.mkv");
    let chapters = temporary.path().join("chapters.xml");
    std::fs::copy(source, &copy).map_err(|e| format!("Não foi possível copiar o MKV: {e}"))?;
    std::fs::File::create(&chapters).and_then(|mut f| f.write_all(xml.as_bytes())).map_err(|e| e.to_string())?;
    let result = Command::new(crate::tools::tool("mkvpropedit.exe")).creation_flags(0x08000000)
        .arg(&copy).arg("--chapters").arg(&chapters).output().map_err(|e| format!("Não foi possível iniciar mkvpropedit: {e}"))?;
    if !matches!(result.status.code(), Some(0 | 1)) { return Err(format!("Falha ao aplicar capítulos: {}", String::from_utf8_lossy(&result.stdout))); }
    std::fs::hard_link(&copy, destination).map_err(|e| format!("Não foi possível salvar o resultado sem substituir outro arquivo: {e}"))?;
    Ok(crate::i18n::format("MKV com capítulos criado: {}", &[&destination.display().to_string()]))
}

#[cfg(test)]
mod tests {
    #[test]
    fn exports_multiple_editions_without_modifying_source_or_tracks() {
        use crate::platform::CommandExt;
        let dir = tempfile::tempdir().unwrap();
        let original = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let source = dir.path().join("origem.mkv");
        std::fs::copy(original, &source).unwrap();
        let source_before = std::fs::read(&source).unwrap();
        let output = dir.path().join("resultado.mkv");
        let xml = "<Chapters><EditionEntry><EditionUID>101</EditionUID><EditionFlagDefault>1</EditionFlagDefault><ChapterAtom><ChapterUID>102</ChapterUID><ChapterTimeStart>00:00:00.000</ChapterTimeStart><ChapterDisplay><ChapterString>Primeira edição</ChapterString><ChapterLanguage>por</ChapterLanguage></ChapterDisplay></ChapterAtom></EditionEntry><EditionEntry><EditionUID>201</EditionUID><ChapterAtom><ChapterUID>202</ChapterUID><ChapterTimeStart>00:00:01.000</ChapterTimeStart><ChapterDisplay><ChapterString>Segunda edição</ChapterString><ChapterLanguage>por</ChapterLanguage></ChapterDisplay></ChapterAtom></EditionEntry></Chapters>";
        super::export(&source, &output, xml).unwrap();
        let extracted = std::process::Command::new(crate::tools::tool("mkvextract.exe")).creation_flags(0x08000000).arg(&output).arg("chapters").output().unwrap();
        assert!(extracted.status.success(), "{}", String::from_utf8_lossy(&extracted.stderr));
        let root = crate::chapters::parse(std::str::from_utf8(&extracted.stdout).unwrap()).unwrap();
        assert_eq!(root.children.iter().filter(|n| matches!(n, xmltree::XMLNode::Element(e) if e.name == "EditionEntry")).count(), 2);
        let chapters = crate::chapters::serialize(&root).unwrap();
        assert!(chapters.contains("Primeira edição") && chapters.contains("Segunda edição"));
        let identify = |path: &std::path::Path| {
            let result = std::process::Command::new(crate::tools::tool("mkvmerge.exe")).creation_flags(0x08000000).arg("-J").arg(path).output().unwrap();
            assert!(result.status.success());
            serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap()
        };
        let source_tracks = identify(&source);
        let output_tracks = identify(&output);
        assert_eq!(source_tracks["tracks"], output_tracks["tracks"]);
        assert_eq!(std::fs::read(&source).unwrap(), source_before);
    }
    #[test]
    fn exports_to_new_file_and_refuses_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Test/amostras/video-bacana.mkv");
        let output = dir.path().join("resultado.mkv");
        let xml = "<Chapters><EditionEntry><ChapterAtom><ChapterTimeStart>00:00:00.000</ChapterTimeStart><ChapterDisplay><ChapterString>Teste</ChapterString><ChapterLanguage>por</ChapterLanguage></ChapterDisplay></ChapterAtom></EditionEntry></Chapters>";
        super::export(&source, &output, xml).unwrap();
        let before = std::fs::metadata(&output).unwrap().len();
        assert!(super::export(&source, &output, xml).is_err());
        assert_eq!(std::fs::metadata(&output).unwrap().len(), before);
    }
}
