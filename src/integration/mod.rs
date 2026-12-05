//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local. The core
//! ([`crate::Localization`], [`crate::Context`], [`crate::Config`]) never depends on it.

mod commands;
mod config;
mod middleware;
mod provider;
mod request;
mod routes;
mod state;
#[cfg(feature = "minijinja")]
mod view;

pub use commands::{list_locales, list_routes};
pub use config::LocalizationConfig;
pub use middleware::{
    locale_cookie_redirect, locale_route, locale_session_redirect, localization_redirect, set_locale,
};
pub use provider::LocalizationServiceProvider;
pub use request::{Localized, LocalizedRequest};
pub use routes::{LocaleRoutes, localized_routes};
