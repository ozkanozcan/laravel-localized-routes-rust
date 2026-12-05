//! Locale URL prefixes, translated routes, `Accept-Language` negotiation and language selector helpers for
//! [Laravel Rust](https://laravel.com/rust): a port of [`mcamara/laravel-localization`]
//! (https://github.com/mcamara/laravel-localization).
//!
//! The crate has two layers:
//!
//! - The core works without the framework (`--no-default-features`): the locale table, the [`Localization`] service
//!   that detects the locale of a URL, builds localized and non-localized URLs (hidden default locale, locale aliases,
//!   translated route segments), negotiates `Accept-Language` and decides the redirects of the session, cookie and
//!   default-locale middlewares.
//! - The `laravel` feature (on by default) adds the service provider, the `localization` config section, the
//!   per-locale route group helper, the middleware, request helpers, MiniJinja functions and console commands in the
//!   `integration` module.
//!
//! ```
//! use laravel_localized_routes::{Config, Context, Localization, MapTranslator, pick};
//!
//! let (locales, _) = pick(&["en", "es"]);
//! let config = Config::new(locales).hide_default_locale_in_url(true);
//! let translator = MapTranslator::new()
//!     .with("en", "routes.about", "about")
//!     .with("es", "routes.about", "acerca");
//! let localization = Localization::builder(config).translator(translator).build().unwrap();
//! localization.trans("routes.about", "en");
//!
//! let context = Context::new().locale("en").root("https://example.com");
//! assert_eq!(
//!     localization.localized_url(&context, "es", Some("https://example.com/about")).unwrap(),
//!     "https://example.com/es/acerca"
//! );
//! assert_eq!(
//!     localization.non_localized_url(&context, Some("https://example.com/es/acerca")),
//!     "https://example.com/acerca"
//! );
//! assert_eq!(localization.negotiate("es-ES,es;q=0.9", ""), "es");
//! ```

mod attributes;
mod config;
mod error;
mod known_data;
mod locale;
mod localization;
mod negotiator;
mod redirect;
mod text;
mod translator;
mod url;

pub use attributes::{Attribute, AttributeHook, Attributes, LocalizedRoutable};
pub use config::Config;
pub use error::{Error, Result};
pub use locale::{Locale, known, known_codes, pick};
pub use localization::{Localization, LocalizationBuilder};
pub use redirect::{Alternate, Decision};
pub use translator::{MapTranslator, Translator};
pub use url::{Context, UrlOptions};

#[cfg(feature = "laravel")]
pub mod integration;
