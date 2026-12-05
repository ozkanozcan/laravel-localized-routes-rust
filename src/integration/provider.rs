use std::path::Path;
use std::sync::Arc;

use ::laravel::config::{Config as AppConfig, Env};
use ::laravel::container::{Container, Registrar};
use ::laravel::foundation::ServiceProvider;
use ::laravel::http::MiddlewareGroup;

use crate::integration::config::LocalizationConfig;
use crate::integration::routes::{LocaleRoutes, localized_routes};
use crate::{Attributes, Config, Error, Locale, Localization, MapTranslator, Translator};

type Tweak = Arc<dyn Fn(&mut Config) + Send + Sync>;
type Routes = Arc<dyn for<'a> Fn(&mut LocaleRoutes<'a>) + Send + Sync>;

/// Registers the `localization` config section, the [`Localization`] service, the per-locale routes, the console
/// commands and, with the `minijinja` feature, the view functions.
///
/// ```ignore
/// use laravel_localized_routes::MapTranslator;
/// use laravel_localized_routes::integration::{LocalizationServiceProvider, localization_redirect};
///
/// Application::configure().with_providers(|providers| {
///     providers.add(
///         LocalizationServiceProvider::new()
///             .translations(MapTranslator::new().with("es", "routes.about", "acerca"))
///             .middleware(MiddlewareGroup::new().with(localization_redirect))
///             .routes(|routes| {
///                 routes.get("/", home);
///                 routes.get_t("routes.about", about);
///             }),
///     );
/// })
/// ```
///
/// The supported locales and options come from the `LOCALIZATION_*` variables of [`LocalizationConfig`]; the builder
/// methods add what the environment cannot hold (custom locales, translations, hooks). Booting fails when the
/// configuration is invalid, for example a default locale that is not supported.
#[derive(Clone, Default)]
pub struct LocalizationServiceProvider {
    locales: Option<Vec<Locale>>,
    translations: MapTranslator,
    translator: Option<Arc<dyn Translator>>,
    hook: Option<crate::AttributeHook>,
    tweaks: Vec<Tweak>,
    middleware: MiddlewareGroup,
    routes: Option<Routes>,
}

impl LocalizationServiceProvider {
    /// A provider that registers the service from the environment only.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the supported locales in code, instead of `LOCALIZATION_LOCALES`: for locales that are not in the
    /// built-in table, or have other names.
    #[must_use]
    pub fn locales(mut self, locales: impl IntoIterator<Item = Locale>) -> Self {
        self.locales = Some(locales.into_iter().collect());
        self
    }

    /// Adds translated route segments, over the ones read from `lang/<locale>/<file>.json`.
    #[must_use]
    pub fn translations(mut self, translations: MapTranslator) -> Self {
        self.translations.merge(translations);
        self
    }

    /// Replaces the source of translated route segments (the JSON files and [`translations`](Self::translations)).
    #[must_use]
    pub fn translator(mut self, translator: impl Translator) -> Self {
        self.translator = Some(Arc::new(translator));
        self
    }

    /// Sets the hook that translates route attributes (the `routes.translation` event of the PHP package).
    #[must_use]
    pub fn attribute_hook(mut self, hook: impl Fn(&str, &Attributes) -> Attributes + Send + Sync + 'static) -> Self {
        self.hook = Some(Arc::new(hook));
        self
    }

    /// Changes the core settings after the environment was read.
    #[must_use]
    pub fn configure(mut self, tweak: impl Fn(&mut Config) + Send + Sync + 'static) -> Self {
        self.tweaks.push(Arc::new(tweak));
        self
    }

    /// The middleware that follow [`set_locale`](crate::integration::set_locale) in every locale group of
    /// [`routes`](Self::routes).
    #[must_use]
    pub fn middleware(mut self, middleware: MiddlewareGroup) -> Self {
        self.middleware = middleware;
        self
    }

    /// Registers the routes of every locale on the `web` group: `routes` is called once per supported locale, see
    /// [`localized_routes`].
    #[must_use]
    pub fn routes(mut self, routes: impl for<'a> Fn(&mut LocaleRoutes<'a>) + Send + Sync + 'static) -> Self {
        self.routes = Some(Arc::new(routes));
        self
    }

    fn build(&self, section: &LocalizationConfig, base_path: &Path) -> Result<Localization, Error> {
        let mut config = section.to_config(self.locales.clone())?;

        for tweak in &self.tweaks {
            tweak(&mut config);
        }

        let mut builder = Localization::builder(config.clone());

        if let Some(translator) = &self.translator {
            builder = builder.translator(SharedTranslator(Arc::clone(translator)));
        } else {
            let codes: Vec<&str> = config.locales.iter().map(|locale| locale.code.as_str()).collect();
            let mut translations = MapTranslator::from_dir(base_path.join(&section.translations_path), &codes)?;
            translations.merge(self.translations.clone());

            builder = builder.translator(translations);
        }

        if let Some(hook) = &self.hook {
            let hook = Arc::clone(hook);
            builder = builder.attribute_hook(move |locale, attributes| hook(locale, attributes));
        }

        builder.build()
    }
}

/// Lets the builder own a translator that the provider shares between boots.
struct SharedTranslator(Arc<dyn Translator>);

impl Translator for SharedTranslator {
    fn has(&self, key: &str, locale: &str) -> bool {
        self.0.has(key, locale)
    }

    fn get(&self, key: &str, locale: &str) -> String {
        self.0.get(key, locale)
    }
}

impl ServiceProvider for LocalizationServiceProvider {
    fn config(&self, config: &mut AppConfig, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);

        // The PHP package reads the default locale from `app.locale`.
        let section = config.section_mut::<LocalizationConfig>();
        if section.default_locale.is_none() {
            section.default_locale = env.get::<String>("APP_LOCALE").filter(|locale| !locale.is_empty());
        }
    }

    fn register(&self, app: &mut Registrar) {
        let section = app.config().section::<LocalizationConfig>().clone();
        let base_path = app.config().app.base_path.clone();

        match self.build(&section, &base_path) {
            Ok(localization) => {
                app.instance(localization.clone());

                #[cfg(feature = "minijinja")]
                {
                    let service = localization.clone();

                    app.views().minijinja(move |environment| {
                        crate::integration::view::install(environment, &service);
                    });
                }

                if let Some(routes) = &self.routes {
                    let routes = Arc::clone(routes);
                    let middleware = self.middleware.clone();

                    app.routing().web(move |router| {
                        localized_routes(router, &localization, &middleware, |locale_routes| {
                            routes(locale_routes)
                        });
                    });
                }
            }
            Err(error) => {
                let message = error.to_string();

                app.singleton(move |_app| {
                    let message = message.clone();

                    async move { Err::<Localization, _>(::laravel::Error::msg(message)) }
                });
            }
        }

        app.discover(env!("CARGO_CRATE_NAME"));
    }

    async fn boot(&self, app: &Container) -> ::laravel::Result<()> {
        app.resolve::<Localization>().await.map(|_| ())
    }
}
