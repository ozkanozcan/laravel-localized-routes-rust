use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::error::{Error, Result};

/// The source of translated route segments, the part of Laravel's translator that the PHP package uses
/// (`routes.about` is `acerca` in `es`).
pub trait Translator: Send + Sync + 'static {
    /// Whether `key` has a translation in `locale`.
    fn has(&self, key: &str, locale: &str) -> bool;

    /// The translation of `key` in `locale`. A missing key returns the key.
    fn get(&self, key: &str, locale: &str) -> String;
}

/// An in-memory [`Translator`]: locale, then key, then segment.
///
/// ```
/// use laravel_localized_routes::{MapTranslator, Translator};
///
/// let translator = MapTranslator::new().with("es", "routes.about", "acerca");
/// assert_eq!(translator.get("routes.about", "es"), "acerca");
/// assert!(!translator.has("routes.about", "en"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapTranslator {
    locales: BTreeMap<String, BTreeMap<String, String>>,
}

impl MapTranslator {
    /// An empty translator.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds one translation.
    #[must_use]
    pub fn with(mut self, locale: impl Into<String>, key: impl Into<String>, segment: impl Into<String>) -> Self {
        self.insert(locale, key, segment);
        self
    }

    /// Adds one translation in place.
    pub fn insert(&mut self, locale: impl Into<String>, key: impl Into<String>, segment: impl Into<String>) {
        self.locales
            .entry(locale.into())
            .or_default()
            .insert(key.into(), segment.into());
    }

    /// Adds the translations of `other`, which win over the ones already here.
    pub fn merge(&mut self, other: Self) {
        for (locale, keys) in other.locales {
            self.locales.entry(locale).or_default().extend(keys);
        }
    }

    /// Reads translations from a directory laid out like Laravel's `lang` directory with JSON files:
    /// `dir/<locale>/<file>.json`. Nested objects are flattened with dots and every key is prefixed by the file name,
    /// so `lang/es/routes.json` with `{"about": "acerca"}` gives `routes.about`. Only the listed locales are read; a
    /// locale without a directory is skipped.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] when a file cannot be read or is not a JSON object.
    pub fn from_dir<S: AsRef<str>>(dir: impl AsRef<Path>, locales: &[S]) -> Result<Self> {
        let mut out = Self::new();

        for locale in locales {
            let locale = locale.as_ref();
            let folder = dir.as_ref().join(locale);

            let Ok(entries) = fs::read_dir(&folder) else {
                continue;
            };

            let mut files: Vec<_> = entries
                .filter_map(std::result::Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|extension| extension == "json"))
                .collect();
            files.sort();

            for file in files {
                let failed = |what: &str, error: &dyn std::fmt::Display| {
                    Error::InvalidConfig(format!("translations: {what} {}: {error}", file.display()))
                };

                let data = fs::read_to_string(&file).map_err(|error| failed("reading", &error))?;
                let tree: serde_json::Value = serde_json::from_str(&data).map_err(|error| failed("parsing", &error))?;
                let serde_json::Value::Object(tree) = tree else {
                    return Err(failed("parsing", &"expected a JSON object"));
                };

                let prefix = file.file_stem().and_then(|stem| stem.to_str()).unwrap_or_default();
                let target = out.locales.entry(locale.to_owned()).or_default();

                flatten(target, prefix, &tree);
            }
        }

        Ok(out)
    }
}

fn flatten(into: &mut BTreeMap<String, String>, prefix: &str, tree: &serde_json::Map<String, serde_json::Value>) {
    for (key, value) in tree {
        let key = format!("{prefix}.{key}");

        match value {
            serde_json::Value::String(text) => {
                into.insert(key, text.clone());
            }
            serde_json::Value::Object(nested) => flatten(into, &key, nested),
            _ => {}
        }
    }
}

impl Translator for MapTranslator {
    fn has(&self, key: &str, locale: &str) -> bool {
        self.locales.get(locale).is_some_and(|keys| keys.contains_key(key))
    }

    fn get(&self, key: &str, locale: &str) -> String {
        self.locales
            .get(locale)
            .and_then(|keys| keys.get(key))
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("laravel-localized-routes-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        dir
    }

    #[test]
    fn a_missing_key_returns_the_key() {
        let translator = MapTranslator::new().with("es", "routes.about", "acerca");

        assert_eq!(translator.get("routes.zz", "es"), "routes.zz");
        assert_eq!(translator.get("routes.about", "de"), "routes.about");
        assert!(translator.has("routes.about", "es"));
    }

    #[test]
    fn merge_lets_the_other_side_win() {
        let mut translator = MapTranslator::new().with("es", "routes.about", "acerca");
        translator.merge(
            MapTranslator::new()
                .with("es", "routes.about", "sobre")
                .with("en", "routes.about", "about"),
        );

        assert_eq!(translator.get("routes.about", "es"), "sobre");
        assert!(translator.has("routes.about", "en"));
    }

    #[test]
    fn from_dir_flattens_json_files_like_laravels_lang_directory() {
        let dir = temp_dir("lang");
        fs::create_dir_all(dir.join("es")).unwrap();
        fs::create_dir_all(dir.join("en")).unwrap();
        fs::write(
            dir.join("es/routes.json"),
            r#"{"about":"acerca","nested":{"deep":"x"},"n":1}"#,
        )
        .unwrap();
        fs::write(dir.join("en/routes.json"), r#"{"about":"about"}"#).unwrap();
        fs::write(dir.join("es/notes.txt"), "ignored").unwrap();

        let translator = MapTranslator::from_dir(&dir, &["en", "es", "de"]).unwrap();

        assert_eq!(translator.get("routes.about", "es"), "acerca");
        assert_eq!(translator.get("routes.nested.deep", "es"), "x");
        assert!(translator.has("routes.about", "en"));
        assert!(!translator.has("routes.n", "es"));
        assert!(!translator.has("routes.about", "de"));

        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn from_dir_reports_broken_json() {
        let dir = temp_dir("broken");
        fs::create_dir_all(dir.join("fr")).unwrap();
        fs::write(dir.join("fr/bad.json"), "{").unwrap();
        fs::create_dir_all(dir.join("it")).unwrap();
        fs::write(dir.join("it/list.json"), "[]").unwrap();

        assert!(matches!(
            MapTranslator::from_dir(&dir, &["fr"]),
            Err(Error::InvalidConfig(_))
        ));
        assert!(matches!(
            MapTranslator::from_dir(&dir, &["it"]),
            Err(Error::InvalidConfig(_))
        ));

        let _ = fs::remove_dir_all(dir);
    }
}
