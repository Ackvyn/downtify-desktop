use unicode_general_category::{get_general_category, GeneralCategory};
use unicode_normalization::UnicodeNormalization;

/// Accent- and case-insensitive matching for searching the local library.
pub struct TextSearch;

impl TextSearch {
    pub fn normalize(text: &str) -> String {
        normalize(text)
    }
    pub fn matches(query: &str, fields: &[&str]) -> bool {
        matches(query, fields)
    }
}

pub fn normalize(text: &str) -> String {
    // Most titles are plain ASCII; skip the Unicode decomposition for them.
    if text.is_ascii() {
        return text.trim().to_ascii_lowercase();
    }
    text.nfd()
        .filter(|c| {
            !matches!(
                get_general_category(*c),
                GeneralCategory::NonspacingMark | GeneralCategory::SpacingMark | GeneralCategory::EnclosingMark
            )
        })
        .collect::<String>()
        .to_lowercase()
        .trim()
        .to_string()
}

/// Every word of `query` appears in one of `fields`.
pub fn matches(query: &str, fields: &[&str]) -> bool {
    let words: Vec<String> = normalize(query).split(' ').filter(|w| !w.is_empty()).map(String::from).collect();
    if words.is_empty() {
        return false;
    }
    let haystack = fields.iter().map(|f| normalize(f)).collect::<Vec<_>>().join(" ");
    words.iter().all(|w| haystack.contains(w))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accent_and_case_insensitive() {
        assert_eq!(normalize("Beyoncé"), "beyonce");
        assert!(matches("cafe", &["Café Tacvba"]));
        assert!(!matches("", &["anything"]));
    }
}
