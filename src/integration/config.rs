use ::laravel::config::Section;

use crate::{Config, Error, Locale, known, pick};

/// The methods the PHP package ignores by default.
const DEFAULT_IGNORED_METHODS: [&str; 4] = ["POST", "PUT", "PATCH", "DELETE"];

fn default_ignored_methods() -> Vec<String> {
    DEFAULT_IGNORED_METHODS
        .iter()
        .map(|method| (*method).to_owned())
        .collect()
}

/// The `localization` configuration section, read from the environment (the PHP package keeps these in
/// `config/laravellocalization.php`).
///
/// `supportedLocales` comes from the built-in table of the PHP package: name the codes in `LOCALIZATION_LOCALES`.
/// Locales that are not in the table (or have other names) are given in code with
/// [`LocalizationServiceProvider::locales`](crate::integration::LocalizationServiceProvider::locales).
///
/// Change single fields in `src/app.rs` with `config.section_mut::<LocalizationConfig>().hide_default_locale_in_url
/// = true`.
#[derive(Debug, Clone, Section)]
pub struct LocalizationConfig {
    /// Comma-separated locale codes of the built-in table, in order: `en,es,tr` (`supportedLocales`). The first one
    /// is what a `*` `Accept-Language` answers. When empty, only the default locale is supported.
    #[env("LOCALIZATION_LOCALES", separator = ",")]
    pub locales: Vec<String>,
    /// The default locale (`app.locale` in PHP). Falls back to `APP_LOCALE`, then `en`.
    #[env("LOCALIZATION_DEFAULT_LOCALE")]
    pub default_locale: Option<String>,
    /// Negotiate the locale from `Accept-Language` when the URL names none (`useAcceptLanguageHeader`).
    #[env("LOCALIZATION_USE_ACCEPT_LANGUAGE_HEADER", default = true)]
    pub use_accept_language_header: bool,
    /// Leave the prefix off URLs of the default locale (`hideDefaultLocaleInURL`).
    #[env("LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL", default = false)]
    pub hide_default_locale_in_url: bool,
    /// Comma-separated locale codes in the order language selectors show them (`localesOrder`).
    #[env("LOCALIZATION_LOCALES_ORDER", separator = ",")]
    pub locales_order: Vec<String>,
    /// Comma-separated `locale:urlcode` pairs (`localesMapping`), for example `en-GB:en`.
    #[env("LOCALIZATION_LOCALES_MAPPING", separator = ",")]
    pub locales_mapping: Vec<String>,
    /// Comma-separated paths that are never localized, with `*` wildcards (`urlsIgnored`). The PHP file ignores the
    /// example path `/skipped`; the default here is none.
    #[env("LOCALIZATION_URLS_IGNORED", separator = ",")]
    pub urls_ignored: Vec<String>,
    /// Comma-separated methods that are never localized (`httpMethodsIgnored`).
    #[env("LOCALIZATION_HTTP_METHODS_IGNORED", separator = ",", default = default_ignored_methods())]
    pub http_methods_ignored: Vec<String>,
    /// The cookie of [`locale_cookie_redirect`](crate::integration::locale_cookie_redirect). It follows the
    /// framework's cookie rules: it is encrypted unless excluded from `EncryptCookies`.
    #[env("LOCALIZATION_COOKIE_NAME", default = "locale")]
    pub cookie_name: String,
    /// The session key of [`locale_session_redirect`](crate::integration::locale_session_redirect).
    #[env("LOCALIZATION_SESSION_KEY", default = "locale")]
    pub session_key: String,
    /// The directory of the translated route segments, relative to the application's base path:
    /// `lang/<locale>/<file>.json`, for example `lang/es/routes.json` with `{"about": "acerca"}` for `routes.about`.
    #[env("LOCALIZATION_TRANSLATIONS_PATH", default = "lang")]
    pub translations_path: String,
}

impl LocalizationConfig {
    /// The core settings for this section. `locales` replaces the table lookup of `LOCALIZATION_LOCALES`.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] for a code that the built-in table does not have, a malformed mapping entry, or a
    /// default locale that is neither listed nor in the table.
    pub fn to_config(&self, locales: Option<Vec<Locale>>) -> Result<Config, Error> {
        let default_locale = self.default_locale.clone().unwrap_or_else(|| "en".to_owned());
        let invalid = |message: String| Error::InvalidConfig(message);

        let locales = match locales {
            Some(locales) => locales,
            None if !self.locales.is_empty() => {
                let (locales, missing) = pick(&self.locales);

                if !missing.is_empty() {
                    return Err(invalid(format!(
                        "LOCALIZATION_LOCALES names {}, which the built-in table does not have",
                        missing.join(", ")
                    )));
                }

                locales
            }
            None => vec![known(&default_locale).ok_or_else(|| {
                invalid(format!(
                    "default locale {default_locale:?} is not in the built-in table, set the supported locales"
                ))
            })?],
        };

        let mut config = Config::new(locales)
            .default_locale(default_locale)
            .use_accept_language_header(self.use_accept_language_header)
            .hide_default_locale_in_url(self.hide_default_locale_in_url)
            .locales_order(self.locales_order.iter().map(|code| code.trim()))
            .urls_ignored(
                self.urls_ignored
                    .iter()
                    .map(|pattern| pattern.trim())
                    .filter(|pattern| !pattern.is_empty()),
            );

        let methods: Vec<&str> = self
            .http_methods_ignored
            .iter()
            .map(|method| method.trim())
            .filter(|method| !method.is_empty())
            .collect();
        config = if methods.is_empty() {
            config
        } else {
            config.http_methods_ignored(methods)
        };

        for pair in &self.locales_mapping {
            let (code, url) = pair.split_once(':').ok_or_else(|| {
                invalid(format!(
                    "LOCALIZATION_LOCALES_MAPPING entry {pair:?} must be locale:urlcode"
                ))
            })?;

            config = config.map_locale(code.trim(), url.trim());
        }

        Ok(config)
    }
}
