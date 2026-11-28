#[derive(Clone, Debug)]
pub struct Language { pub name: &'static str, pub iso3: &'static str, pub legacy: &'static str, pub iso1: &'static str }

pub fn all() -> &'static [Language] {
    static LANGUAGES: std::sync::OnceLock<Vec<Language>> = std::sync::OnceLock::new();
    LANGUAGES.get_or_init(|| include_str!("../assets/locales/idiomas.txt").lines().skip(2).filter_map(|line| {
        let mut parts = line.split('|').map(str::trim);
        let name = parts.next()?; let iso3 = parts.next()?; let legacy = parts.next()?; let iso1 = parts.next()?;
        if name.is_empty() || iso3.len() != 3 || !iso3.bytes().all(|b| b.is_ascii_lowercase()) { return None; }
        Some(Language { name, iso3, legacy, iso1 })
    }).collect())
}
impl Language {
    pub fn ietf(&self) -> &str { if self.iso1.is_empty() { self.iso3 } else { self.iso1 } }
    pub fn legacy_code(&self) -> &str { if self.legacy.len() == 3 { self.legacy } else { "und" } }
    pub fn display_name(&self) -> &str { self.display_name_for(crate::i18n::current()) }
    fn display_name_for(&self, language: crate::i18n::Language) -> &str {
        static PT: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
        static EN: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
        static ES: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
        let (data, locale) = match language {
            crate::i18n::Language::Portuguese => (PT.get_or_init(|| serde_json::from_str(include_str!("../assets/locales/idiomas-pt-cldr.json")).expect("CLDR válido")), "pt"),
            crate::i18n::Language::English => (EN.get_or_init(|| serde_json::from_str(include_str!("../assets/locales/idiomas-en-cldr.json")).expect("CLDR válido")), "en"),
            crate::i18n::Language::Spanish => (ES.get_or_init(|| serde_json::from_str(include_str!("../assets/locales/idiomas-es-cldr.json")).expect("CLDR válido")), "es"),
        };
        let names = &data["main"][locale]["localeDisplayNames"]["languages"];
        if self.name.starts_with("Reserved for local use") { return match language { crate::i18n::Language::Portuguese => "reservado para uso local", crate::i18n::Language::Spanish => "reservado para uso local", _ => "reserved for local use" }; }
        if self.iso3 == "mis" { return match language { crate::i18n::Language::Portuguese => "idiomas não codificados", crate::i18n::Language::Spanish => "idiomas sin codificar", _ => "uncoded languages" }; }
        names[self.ietf()].as_str().or_else(|| names[self.iso3].as_str()).or_else(|| names[self.legacy_code()].as_str().filter(|_| !self.legacy.is_empty())).unwrap_or(self.name)
    }
    pub fn label(&self) -> String {
        if self.iso1.is_empty() { format!("{} ({})", self.display_name(), self.iso3) } else { format!("{} ({}; {})", self.display_name(), self.iso1, self.legacy_code()) }
    }
    pub fn matches(&self, query: &str) -> bool {
        let query = normalize(query.trim());
        query.is_empty() || normalize(self.display_name()).contains(&query) || normalize(self.name).contains(&query) || self.iso3.contains(&query) || self.legacy.contains(&query) || self.iso1.contains(&query)
    }
}

pub fn regional_label(code: &str) -> String { regional_label_for(code, crate::i18n::current()) }
fn regional_label_for(code: &str, language: crate::i18n::Language) -> String {
    static PT: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    static EN: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    static ES: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();
    let (data, locale) = match language {
        crate::i18n::Language::Portuguese => (PT.get_or_init(|| serde_json::from_str(include_str!("../assets/locales/territorios-pt-cldr.json")).expect("CLDR válido")), "pt"),
        crate::i18n::Language::English => (EN.get_or_init(|| serde_json::from_str(include_str!("../assets/locales/territorios-en-cldr.json")).expect("CLDR válido")), "en"),
        crate::i18n::Language::Spanish => (ES.get_or_init(|| serde_json::from_str(include_str!("../assets/locales/territorios-es-cldr.json")).expect("CLDR válido")), "es"),
    };
    let (lang, region) = code.split_once('-').unwrap_or((code, ""));
    let name = all().iter().find(|item| item.ietf() == lang).map(|item| item.display_name_for(language)).unwrap_or(lang);
    let region_name = data["main"][locale]["localeDisplayNames"]["territories"][region].as_str().unwrap_or(region);
    let legacy = if lang == "pt" { "por" } else { "spa" };
    format!("{name} ({region_name}) ({code}; {legacy})")
}
fn normalize(value: &str) -> String {
    value.to_lowercase().chars().map(|c| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i', 'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', _ => c,
    }).collect()
}
pub const REGIONAL: &[(&str, &str, &str)] = &[
    ("português (Brasil) (pt-BR; por)", "pt-BR", "portuguese brasil brasileiro por"),
    ("português (Portugal) (pt-PT; por)", "pt-PT", "portuguese portugal europeu por"),
    ("espanhol (América Latina) (es-419; spa)", "es-419", "spanish latino latam america latina spa"),
    ("espanhol (Argentina) (es-AR; spa)", "es-AR", "spanish argentina spa"),
    ("espanhol (Bolívia) (es-BO; spa)", "es-BO", "spanish bolivia spa"),
    ("espanhol (Chile) (es-CL; spa)", "es-CL", "spanish chile spa"),
    ("espanhol (Colômbia) (es-CO; spa)", "es-CO", "spanish colombia spa"),
    ("espanhol (Costa Rica) (es-CR; spa)", "es-CR", "spanish costa rica spa"),
    ("espanhol (Cuba) (es-CU; spa)", "es-CU", "spanish cuba spa"),
    ("espanhol (República Dominicana) (es-DO; spa)", "es-DO", "spanish republica dominicana spa"),
    ("espanhol (Equador) (es-EC; spa)", "es-EC", "spanish equador spa"),
    ("espanhol (Espanha) (es-ES; spa)", "es-ES", "spanish espanha europa spa"),
    ("espanhol (Guatemala) (es-GT; spa)", "es-GT", "spanish guatemala spa"),
    ("espanhol (Honduras) (es-HN; spa)", "es-HN", "spanish honduras spa"),
    ("espanhol (México) (es-MX; spa)", "es-MX", "spanish mexico spa"),
    ("espanhol (Nicarágua) (es-NI; spa)", "es-NI", "spanish nicaragua spa"),
    ("espanhol (Panamá) (es-PA; spa)", "es-PA", "spanish panama spa"),
    ("espanhol (Paraguai) (es-PY; spa)", "es-PY", "spanish paraguai spa"),
    ("espanhol (Peru) (es-PE; spa)", "es-PE", "spanish peru spa"),
    ("espanhol (Porto Rico) (es-PR; spa)", "es-PR", "spanish porto rico spa"),
    ("espanhol (El Salvador) (es-SV; spa)", "es-SV", "spanish el salvador spa"),
    ("espanhol (Estados Unidos) (es-US; spa)", "es-US", "spanish estados unidos spa"),
    ("espanhol (Uruguai) (es-UY; spa)", "es-UY", "spanish uruguai spa"),
    ("espanhol (Venezuela) (es-VE; spa)", "es-VE", "spanish venezuela spa"),
];
pub fn regional_matches(label: &str, code: &str, aliases: &str, query: &str) -> bool {
    let query = normalize(query.trim());
    let searchable = format!("{} {} {}", normalize(label), code.to_lowercase(), aliases);
    query.split_whitespace().all(|term| searchable.contains(term))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regional_search_accepts_portuguese_and_latam() {
        let (label, code, aliases) = REGIONAL.iter().copied().find(|(_, code, _)| *code == "es-419").unwrap();
        assert!(regional_matches(label, code, aliases, "espanhol latam"));
        assert!(regional_matches(label, code, aliases, "america latina"));
        let (label, code, aliases) = REGIONAL[0];
        assert!(regional_matches(label, code, aliases, "portugues brasil"));
        assert!(regional_matches("español (México)", "es-MX", "", "espanol mexico"));
    }
    #[test]
    fn list_has_common_and_rare_languages_with_valid_fallback() {
        assert!(all().len() > 8000);
        let portuguese = all().iter().find(|l| l.name == "Portuguese").unwrap();
        assert_eq!((portuguese.ietf(), portuguese.legacy_code()), ("pt", "por"));
        let rare = all().iter().find(|l| l.iso3 == "alu").unwrap();
        assert_eq!((rare.ietf(), rare.legacy_code()), ("alu", "und"));
        assert_eq!(portuguese.display_name(), "português");
        assert!(portuguese.matches("portugues") && portuguese.matches("PORTUGUESE") && portuguese.matches("por"));
        assert_eq!(rare.display_name(), rare.name);
    }
    #[test]
    fn language_names_and_regions_follow_interface_language() {
        use crate::i18n::Language as Ui;
        let spanish = all().iter().find(|l| l.iso3 == "spa").unwrap();
        assert_eq!(spanish.display_name_for(Ui::English), "Spanish");
        assert_eq!(spanish.display_name_for(Ui::Spanish), "español");
        assert!(regional_label_for("es-MX", Ui::English).contains("Mexico"));
        assert!(regional_label_for("es-MX", Ui::Spanish).contains("México"));
        assert!(regional_label_for("es-419", Ui::Spanish).contains("Latinoamérica"));
    }
}
