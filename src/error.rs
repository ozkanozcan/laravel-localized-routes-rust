//! The errors of the core.

/// What can go wrong when building a [`Localization`](crate::Localization) or a localized URL.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The configuration is not usable: a bad locale code, a duplicate, a bad mapping or order entry.
    #[error("localization: invalid config: {0}")]
    InvalidConfig(String),
    /// No supported locale is configured.
    #[error("localization: supported locales are not defined")]
    NoSupportedLocales,
    /// A locale is not in the list of supported locales.
    #[error("localization: locale {0:?} is not in the list of supported locales")]
    UnsupportedLocale(String),
}

/// The result of the core.
pub type Result<T, E = Error> = std::result::Result<T, E>;
