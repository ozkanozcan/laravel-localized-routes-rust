use ::laravel::axum::extract::FromRequestParts;
use ::laravel::axum::http::request::Parts;
use ::laravel::http::Request;

use crate::integration::state::LocaleState;
use crate::{Alternate, Attribute, Attributes, Context, Error, Locale, Localization, UrlOptions};

/// The localization of the current request: the helpers of the PHP package's `LaravelLocalization` facade that
/// depend on the request.
///
/// Take it as a handler argument. It needs the [`set_locale`](crate::integration::set_locale) middleware, which the
/// route group helper adds; without it, it describes the default locale and builds relative URLs.
///
/// ```ignore
/// async fn about(localized: Localized) -> String {
///     format!("{} ({})", localized.locale(), localized.url("es").unwrap())
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Localized {
    state: LocaleState,
}

impl Localized {
    pub(crate) const fn new(state: LocaleState) -> Self {
        Self { state }
    }

    /// The service (`LaravelLocalization`).
    #[must_use]
    pub fn localization(&self) -> &Localization {
        &self.state.localization
    }

    /// The URL context of the request.
    #[must_use]
    pub fn context(&self) -> &Context {
        &self.state.context
    }

    /// The current locale code (`getCurrentLocale`).
    #[must_use]
    pub fn locale(&self) -> &str {
        &self.state.context.locale
    }

    /// The current locale's data, when it is a configured locale.
    #[must_use]
    pub fn info(&self) -> Option<&Locale> {
        self.localization().locale(self.locale())
    }

    /// The English name of the current locale (`getCurrentLocaleName`).
    #[must_use]
    pub fn name(&self) -> &str {
        self.info().map_or("", |locale| locale.name.as_str())
    }

    /// The native name of the current locale (`getCurrentLocaleNative`).
    #[must_use]
    pub fn native(&self) -> &str {
        self.info().map_or("", |locale| locale.native.as_str())
    }

    /// The script of the current locale (`getCurrentLocaleScript`).
    #[must_use]
    pub fn script(&self) -> &str {
        self.info().map_or("", |locale| locale.script.as_str())
    }

    /// The regional locale of the current locale (`getCurrentLocaleRegional`).
    #[must_use]
    pub fn regional(&self) -> &str {
        self.info().map_or("", |locale| locale.regional.as_str())
    }

    /// `ltr` or `rtl` for the current locale (`getCurrentLocaleDirection`).
    #[must_use]
    pub fn direction(&self) -> &str {
        self.info().map_or("ltr", Locale::direction)
    }

    /// The supported locales in selector order (`getSupportedLocales` with `getLocalesOrder`).
    #[must_use]
    pub fn locales(&self) -> Vec<&Locale> {
        self.localization().ordered()
    }

    /// The current page in `locale` (`getLocalizedURL($locale)`).
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedLocale`] for a locale that is not supported.
    pub fn url(&self, locale: &str) -> Result<String, Error> {
        self.localization().localized_url(self.context(), locale, None)
    }

    /// `url` (the current page for `None`) in `locale` (`getLocalizedURL`).
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedLocale`] for a locale that is not supported.
    pub fn localized_url(&self, locale: &str, url: Option<&str>) -> Result<String, Error> {
        self.localization().localized_url(self.context(), locale, url)
    }

    /// Like [`localized_url`](Self::localized_url) with options, such as `force_default_location`.
    ///
    /// # Errors
    ///
    /// [`Error::UnsupportedLocale`] for a locale that is not supported.
    pub fn localized_url_with(&self, locale: &str, url: Option<&str>, options: &UrlOptions) -> Result<String, Error> {
        self.localization()
            .localized_url_with(self.context(), locale, url, options)
    }

    /// `url` in the current locale (`localizeURL`). Use it for the `action` of a form that posts inside a localized
    /// route group.
    #[must_use]
    pub fn localize_url(&self, url: Option<&str>) -> String {
        self.localization().localize_url(self.context(), url)
    }

    /// `url` (the current page for `None`) without a locale prefix (`getNonLocalizedURL`).
    #[must_use]
    pub fn non_localized_url(&self, url: Option<&str>) -> String {
        self.localization().non_localized_url(self.context(), url)
    }

    /// The current page in every supported locale: the data of a language selector and of `hreflang` links.
    #[must_use]
    pub fn alternates(&self) -> Vec<Alternate> {
        self.localization().alternates(self.context())
    }

    /// Like [`alternates`](Self::alternates) with URL options.
    #[must_use]
    pub fn alternates_with(&self, options: &UrlOptions) -> Vec<Alternate> {
        self.localization().alternates_with(self.context(), options)
    }

    /// The URL of the translated route `key` in `locale` (`getURLFromRouteNameTranslated`).
    #[must_use]
    pub fn route_url(&self, locale: &str, key: &str, attributes: &Attributes) -> Option<String> {
        self.localization()
            .route_url(self.context(), locale, key, attributes, false)
    }

    /// The registered route key for a path or URL (`getRouteNameFromAPath`).
    #[must_use]
    pub fn route_key_from_path(&self, url: &str) -> Option<String> {
        self.localization().route_key_from_path(self.context(), url)
    }

    /// Replaces one route parameter of the current page, usually with a value that has a slug per locale (a
    /// [`LocalizedRoutable`](crate::LocalizedRoutable) model): the page then links to the right slug in every
    /// language.
    ///
    /// ```ignore
    /// let localized = localized.with_attribute("article", Attribute::localized(article));
    /// let links = localized.alternates();
    /// ```
    #[must_use]
    pub fn with_attribute(mut self, name: impl Into<String>, value: impl Into<Attribute>) -> Self {
        self.state.context.attributes.insert(name.into(), value.into());
        self
    }
}

/// Adds [`localized`](LocalizedRequest::localized) to [`Request`].
pub trait LocalizedRequest {
    /// The localization of the request, or `None` when the [`set_locale`](crate::integration::set_locale)
    /// middleware did not run for it.
    fn localized(&self) -> Option<Localized>;
}

impl LocalizedRequest for Request {
    fn localized(&self) -> Option<Localized> {
        self.extension::<LocaleState>().cloned().map(Localized::new)
    }
}

impl<S: Send + Sync> FromRequestParts<S> for Localized {
    type Rejection = ::laravel::Error;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> ::laravel::Result<Self> {
        if let Some(state) = parts.extensions.get::<LocaleState>() {
            return Ok(Self::new(state.clone()));
        }

        let localization = ::laravel::resolve::<Localization>().await?;
        let url = parts.uri.path_and_query().map_or("/", |path| path.as_str());
        let context = Context::new().locale(localization.default_locale()).url(url);

        Ok(Self::new(LocaleState {
            localization: Localization::clone(&localization),
            context,
        }))
    }
}
