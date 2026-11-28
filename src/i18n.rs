#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LanguagePreference { #[default] System, Portuguese, English, Spanish }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language { Portuguese, English, Spanish }

static CURRENT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn current() -> Language {
    match CURRENT.load(std::sync::atomic::Ordering::Relaxed) { 1 => Language::English, 2 => Language::Spanish, _ => Language::Portuguese }
}

pub fn set(language: Language) {
    CURRENT.store(match language { Language::Portuguese => 0, Language::English => 1, Language::Spanish => 2 }, std::sync::atomic::Ordering::Relaxed);
}

pub fn tr(text: &'static str) -> &'static str {
    static TEXTS: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    let locale = match current() { Language::Portuguese => return text, Language::English => "en", Language::Spanish => "es" };
    TEXTS.get_or_init(|| serde_json::from_str(include_str!("../assets/locales/traducoes-ui.json")).expect("traduções válidas"))[locale][text].as_str().unwrap_or(text)
}

pub fn format(text: &'static str, args: &[&str]) -> String {
    let mut parts = tr(text).split("{}");
    let mut result = parts.next().unwrap_or_default().to_owned();
    for (index, part) in parts.enumerate() { if let Some(arg) = args.get(index) { result.push_str(arg); } else { result.push_str("{}"); } result.push_str(part); }
    result
}

pub fn message(text: &str) -> String { message_for(text, current()) }
fn message_for(text: &str, language: Language) -> String {
    static TEXTS: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    let locale = match language { Language::Portuguese => return text.to_owned(), Language::English => "en", Language::Spanish => "es" };
    let data = TEXTS.get_or_init(|| serde_json::from_str(include_str!("../assets/locales/traducoes-mensagens.json")).expect("traduções válidas"));
    let Some(messages) = data[locale].as_object() else { return text.to_owned(); };
    if let Some(value) = messages.get(text).and_then(serde_json::Value::as_str) { return value.to_owned(); }
    if let Some((prefix, translation)) = messages.iter().filter(|(key, _)| key.ends_with(' ') && text.starts_with(key.as_str())).max_by_key(|(key, _)| key.len()) {
        if let Some(value) = translation.as_str() { return format!("{}{}", value, &text[prefix.len()..]); }
    }
    text.to_owned()
}

pub fn from_system_locale(locale: Option<&str>) -> Language {
    let primary = locale.unwrap_or("").split(['-', '_', '.']).next().unwrap_or("").to_ascii_lowercase();
    match primary.as_str() { "pt" => Language::Portuguese, "es" => Language::Spanish, _ => Language::English }
}

impl LanguagePreference {
    pub fn resolve(self) -> Language {
        match self { Self::Portuguese => Language::Portuguese, Self::English => Language::English, Self::Spanish => Language::Spanish,
            Self::System => from_system_locale(sys_locale::get_locale().as_deref()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_locale_matches_supported_languages_and_falls_back_to_english() {
        assert_eq!(from_system_locale(Some("pt_BR.UTF-8")), Language::Portuguese);
        assert_eq!(from_system_locale(Some("es-MX")), Language::Spanish);
        assert_eq!(from_system_locale(Some("es_AR.UTF-8")), Language::Spanish);
        assert_eq!(from_system_locale(Some("es-419")), Language::Spanish);
        assert_eq!(from_system_locale(Some("es-ES")), Language::Spanish);
        assert_eq!(from_system_locale(Some("en_US")), Language::English);
        assert_eq!(from_system_locale(Some("fr-FR")), Language::English);
        assert_eq!(from_system_locale(None), Language::English);
    }
    #[test]
    fn language_choices_round_trip_through_preferences() {
        for choice in [LanguagePreference::System, LanguagePreference::Portuguese, LanguagePreference::English, LanguagePreference::Spanish] {
            let value = serde_json::to_string(&choice).unwrap();
            assert_eq!(serde_json::from_str::<LanguagePreference>(&value).unwrap(), choice);
        }
    }
    #[test]
    fn legacy_preferences_default_to_system_language() {
        let preferences: crate::settings::Preferences = serde_json::from_str(r#"{"theme":"Dark"}"#).unwrap();
        assert_eq!(preferences.language, LanguagePreference::System);
    }
    #[test]
    fn translation_catalogues_have_matching_keys_and_placeholders() {
        let data: serde_json::Value = serde_json::from_str(include_str!("../assets/locales/traducoes-ui.json")).unwrap();
        let en = data["en"].as_object().unwrap(); let es = data["es"].as_object().unwrap();
        assert_eq!(en.len(), es.len());
        for (source, value) in en {
            let english = value.as_str().unwrap();
            let spanish = es.get(source).and_then(serde_json::Value::as_str).unwrap();
            assert!(!english.is_empty() && !spanish.is_empty(), "{source}");
            assert_eq!(source.matches("{}").count(), english.matches("{}").count(), "{source}");
            assert_eq!(source.matches("{}").count(), spanish.matches("{}").count(), "{source}");
        }
    }
    #[test]
    fn formatting_preserves_placeholder_like_text_in_arguments() {
        assert_eq!(format("{} / {}", &["a{}b", "c"]), "a{}b / c");
    }
    #[test]
    fn messages_keep_paths_and_details_unchanged() {
        assert_eq!(message_for("Falha ao abrir vídeo: C:/filme.mkv", Language::English), "Failed to open video: C:/filme.mkv");
        assert_eq!(message_for("Falha ao abrir vídeo: C:/filme.mkv", Language::Spanish), "Error al abrir el vídeo: C:/filme.mkv");
        assert_eq!(message_for("A operação foi interrompida.", Language::English), "The operation was interrupted.");
    }
}
