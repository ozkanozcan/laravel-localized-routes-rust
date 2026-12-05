# laravel-localized-routes

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

The Laravel Rust counterpart of [mcamara/laravel-localization](https://github.com/mcamara/laravel-localization) (created
by mcamara and its contributors, MIT licensed): locale URL prefixes with an optional hidden default locale, one set of
routes per locale, translated route segments, `Accept-Language` negotiation, the redirect middleware (session, cookie and
default-locale filter) and the language selector helpers. The core works without the framework.

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x and 0.2.x) is in beta and its API may change before 1.0. All framework
> code in this crate lives in the `integration` module behind the `laravel` feature, so a framework change only
> touches that layer. The locale logic (URL rules, negotiation, redirect decisions) does not depend on the framework.

- `/en/about`, `/es/acerca`, `/tr/hakkinda`: every route is registered once per locale, under the locale's prefix.
- The default locale can be hidden: `/about` instead of `/en/about`.
- Three redirect middleware: `localization_redirect` (`/en/about` to `/about`), `locale_session_redirect` and
  `locale_cookie_redirect` (remember the locale, negotiate it from `Accept-Language`, redirect with a `302`).
- Language selector data, `hreflang` links, `getLocalizedURL` and friends, and MiniJinja functions.

## Installation

```shell
cargo add laravel-localized-routes
```

Use only the locale logic, without Laravel Rust:

```shell
cargo add laravel-localized-routes --no-default-features
```

## Laravel Rust

Register the provider in `src/app.rs` and put the routes of every locale in `routes`. The function is called once per
supported locale, inside a route group with that locale's prefix:

```rust
use laravel::Application;
use laravel::http::MiddlewareGroup;
use laravel_localized_routes::MapTranslator;
use laravel_localized_routes::integration::{
    LocalizationServiceProvider, locale_session_redirect, localization_redirect,
};

Application::configure().with_providers(|providers| {
    providers.add(
        LocalizationServiceProvider::new()
            .translations(
                MapTranslator::new()
                    .with("en", "routes.about", "about")
                    .with("es", "routes.about", "acerca")
                    .with("en", "routes.article", "article/{article}")
                    .with("es", "routes.article", "articulo/{article}"),
            )
            .middleware(MiddlewareGroup::new().with(locale_session_redirect).with(localization_redirect))
            .routes(|routes| {
                routes.get("/", home);
                routes.get_t("routes.about", about);
                routes.get_t("routes.article", article);
            }),
    );
})
```

and configure the locales in `.env`:

```ini
LOCALIZATION_LOCALES=en,es,tr
LOCALIZATION_DEFAULT_LOCALE=en
LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL=true
```

`get_t("routes.about", about)` registers the route at the translated segment of each locale (`/en/about`, `/es/acerca`)
and remembers its key, so the current page can be linked in the other languages. `get`, `post`, `put`, `patch`,
`delete`, `any` and `on` register plain routes; `post_t`, `put_t`, `patch_t`, `delete_t` and `on_t` the translated ones.
`routes.router()` is the framework's router of the group for anything else.

The routes live on the `web` group, which provides the session, the encrypted cookies and the CSRF protection the
redirect middleware use.

### Handlers

Take `Localized` as a handler argument. It is the request side of the PHP facade:

```rust
use laravel_localized_routes::integration::Localized;

async fn about(localized: Localized) -> String {
    format!(
        "{} ({}, {}) - Spanish: {}",
        localized.locale(),     // getCurrentLocale
        localized.native(),     // getCurrentLocaleNative
        localized.direction(),  // getCurrentLocaleDirection
        localized.url("es").unwrap(), // getLocalizedURL('es') for the current page
    )
}
```

`request.localized()` (trait `LocalizedRequest`) returns the same as an `Option`, for code that has a `Request`.

A route parameter can have a different value per language, like a model with a slug in each locale. Implement
`LocalizedRoutable` (`LocalizedUrlRoutable` in PHP) and hand the value to the helper:

```rust
use laravel_localized_routes::{Attribute, LocalizedRoutable};

impl LocalizedRoutable for Article {
    fn localized_route_key(&self, locale: &str) -> String {
        if locale == "es" { self.slug_es.clone() } else { self.slug_en.clone() }
    }
}

async fn show(localized: Localized, article: Article) -> String {
    let localized = localized.with_attribute("article", Attribute::localized(article));
    // /en/article/important-change, /es/articulo/cambio-importante
    localized.alternates().into_iter().map(|a| a.url).collect::<Vec<_>>().join("\n")
}
```

Looking the model up by its slug (the route model binding of the PHP README) is your handler's job. The `attribute_hook`
of the provider is the counterpart of the `routes.translation` event: it receives the target locale and the current
attributes, and returns the ones to replace.

### The language selector

```rust
for alternate in localized.alternates() {
    // alternate.locale: code, name, native, script, regional, direction()
    // alternate.url:    the current page in that locale, with its query string
    // alternate.current
}
```

In a MiniJinja view (needs the `minijinja` feature, on by default):

```html
<html lang="{{ locale() }}" dir="{{ direction() }}">
<link rel="alternate" hreflang="es" href="{{ localized_url("es") }}">
{% for entry in locales() %}
  <a href="{{ entry.url }}"{% if entry.current %} aria-current="true"{% endif %}>{{ entry.native }}</a>
{% endfor %}
<form action="{{ localize_url("/logout") }}" method="post">
```

| Function | PHP |
| --- | --- |
| `locale()`, `locale_name()`, `locale_native()`, `locale_script()`, `locale_regional()`, `direction()` | `getCurrentLocale*` |
| `locales()` (a list of `code`, `name`, `native`, `script`, `regional`, `direction`, `url_code`, `url`, `current`) | `getSupportedLocales`, `getLocalesOrder` |
| `localized_url(locale, url?)` | `getLocalizedURL` |
| `localize_url(url?)` | `localizeURL` |
| `non_localized_url(url?)` | `getNonLocalizedURL` |
| `route_url(locale, key, attributes?)` | `getURLFromRouteNameTranslated` |

### Redirect middleware

The redirect middleware depend on `LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL` and
`LOCALIZATION_USE_ACCEPT_LANGUAGE_HEADER`. They are `#[middleware]` functions: add them to the `middleware` group of the
provider, or to your own route groups.

| PHP middleware | Rust | What it does |
| --- | --- | --- |
| `LaravelLocalizationRoutes` (`localize`) | `set_locale` | Detects the locale from the first URL segment. The route helper adds it first. |
| `LaravelLocalizationRedirectFilter` | `localization_redirect` | `/en/about` to `/about` when `en` is the hidden default locale. |
| `LocaleSessionRedirect` | `locale_session_redirect` | Stores a locale of the URL in the session; redirects to the stored one, or to the negotiated one. |
| `LocaleCookieRedirect` | `locale_cookie_redirect` | The same with a cookie (400 days). |

All redirects answer `302` with `Vary: Accept-Language`, as the PHP middleware do. Ignored requests (`urls_ignored` and
`http_methods_ignored`) pass through untouched.

The session and cookie rules:

1. A locale in the URL is stored (the URL segment, as PHP stores it) and the request continues.
2. With nothing stored, when the default locale is hidden and `Accept-Language` is used, the negotiated locale is stored.
3. The stored locale (or else the current one) is redirected to unless it is the hidden default locale.

The cookie is encrypted by `EncryptCookies`, like every cookie of the `web` group; the session needs `StartSession`,
which runs before route middleware.

The default locale's routes get one extra copy so the redirects can run: a hidden default locale is also registered under
its prefix (so `/en/about` can be redirected to `/about`), a visible default locale is also registered without a prefix
(so `/about` can be redirected to `/en/about`, as the README of the PHP package describes). `routes.redirecting()` is
`true` while that copy is registered.

### Configuration

All values come from the environment (the PHP package keeps them in `config/laravellocalization.php`):

| Variable | PHP key | Default | Meaning |
| --- | --- | --- | --- |
| `LOCALIZATION_LOCALES` | `supportedLocales` | the default locale | Comma-separated codes of the built-in table of 297 locales. The first one answers `*`. |
| `LOCALIZATION_DEFAULT_LOCALE` | `app.locale` | `APP_LOCALE`, then `en` | Must be a supported locale. |
| `LOCALIZATION_USE_ACCEPT_LANGUAGE_HEADER` | `useAcceptLanguageHeader` | `true` | Negotiate the locale from `Accept-Language`. |
| `LOCALIZATION_HIDE_DEFAULT_LOCALE_IN_URL` | `hideDefaultLocaleInURL` | `false` | No prefix for the default locale. |
| `LOCALIZATION_LOCALES_ORDER` | `localesOrder` | configuration order | Order of language selectors. |
| `LOCALIZATION_LOCALES_MAPPING` | `localesMapping` | none | `locale:urlcode` pairs, for example `en-GB:en`. |
| `LOCALIZATION_URLS_IGNORED` | `urlsIgnored` | none (PHP: `/skipped`) | Paths that are never localized, with `*` wildcards. |
| `LOCALIZATION_HTTP_METHODS_IGNORED` | `httpMethodsIgnored` | `POST,PUT,PATCH,DELETE` | Methods that are never localized. |
| `LOCALIZATION_COOKIE_NAME` | | `locale` | The cookie of `locale_cookie_redirect`. |
| `LOCALIZATION_SESSION_KEY` | | `locale` | The session key of `locale_session_redirect`. |
| `LOCALIZATION_TRANSLATIONS_PATH` | | `lang` | Where `lang/<locale>/<file>.json` translations are read from (see below). |

Locales that are not in the built-in table, or need other names, are given in code, and any setting can be changed after the
environment was read:

```rust
LocalizationServiceProvider::new()
    .locales([known("en").unwrap(), Locale::new("xx", "Custom").native("Kasutaja").script("Latn")])
    .configure(|config| config.locales_order = vec!["xx".into(), "en".into()])
```

To change a single field of the section in `src/app.rs` use `config.section_mut::<LocalizationConfig>()`.

### Translated routes

The PHP package reads `lang/<locale>/routes.php`. A Rust crate cannot run PHP, so the segments come from JSON files with
the same layout (`lang/<locale>/<file>.json`, nested keys flattened with dots, prefixed by the file name) or from code:

```json
// lang/es/routes.json
{ "about": "acerca", "article": "articulo/{article}" }
```

gives `routes.about` and `routes.article` for `es`. Segments may hold `{name}` and `{name?}` parameters. Translations in
code (`.translations(..)`) win over files; `.translator(..)` replaces both with your own `Translator`.

### Console commands

| Command | Meaning |
| --- | --- |
| `localization:locales` | The supported locales with their URL codes, direction and the default marker. |
| `localization:routes {locale}` | The translated route segments of a locale (the counterpart of `route:trans:list`). |

## Plain Rust

The URL rules, the negotiation and the redirect decisions have no framework dependency:

```rust
use laravel_localized_routes::{Config, Context, Localization, MapTranslator, pick};

let (locales, _) = pick(&["en", "es", "tr"]);
let config = Config::new(locales).hide_default_locale_in_url(true);
let translator = MapTranslator::new().with("en", "routes.about", "about").with("es", "routes.about", "acerca");
let localization = Localization::builder(config).translator(translator).build()?;
localization.trans("routes.about", "en"); // registers the translated route key

let context = Context::new().locale("en").root("https://example.com");

localization.localized_url(&context, "es", Some("https://example.com/about"))?;    // https://example.com/es/acerca
localization.non_localized_url(&context, Some("https://example.com/es/acerca"));   // https://example.com/acerca
localization.negotiate("es-ES,es;q=0.9,en;q=0.5", "");                             // "es"
localization.alternates(&context.clone().url("https://example.com/about"));        // selector and hreflang data

// The decision of the session and cookie redirect middleware
let decision = localization.remember(&context, "GET", "/", Some("es"));
assert_eq!(decision.redirect.as_deref(), Some("https://example.com/es"));
```

## PHP to Rust

| PHP (`LaravelLocalization`) | Rust |
| --- | --- |
| `setLocale()` | `Localization::resolve`, the `set_locale` middleware |
| `getSupportedLocales()`, `getSupportedLanguagesKeys()` | `Localization::locales()`, `codes()` |
| `getLocalesOrder()` | `Localization::ordered()` |
| `getCurrentLocale()` and `*Name`, `*Native`, `*Script`, `*Regional`, `*Direction` | `Localized::locale()`, `name()`, `native()`, `script()`, `regional()`, `direction()` |
| `getDefaultLocale()`, `hideDefaultLocaleInURL()`, `isHiddenDefault()` | `default_locale()`, `hide_default()`, `is_hidden_default()` |
| `checkLocaleInSupportedLocales()` | `is_supported()` |
| `getLocaleFromMapping()`, `getInversedLocaleFromMapping()` | `url_code()`, `from_url_code()` |
| `getLocalizedURL($locale, $url, $attributes, $forceDefaultLocation)` | `localized_url()`, `localized_url_with(.., &UrlOptions)` |
| `localizeURL($url)` | `localize_url()` |
| `getNonLocalizedURL($url)` | `non_localized_url()` |
| `getURLFromRouteNameTranslated($locale, $key, $attributes)` | `route_url()` |
| `getRouteNameFromAPath($path)` | `route_key_from_path()` |
| `transRoute($key)` | `trans()`, `LocaleRoutes::path()`, `get_t()` and the other translated verbs |
| `getLanguageNegotiator()->negotiateLanguage()` | `negotiate()` |
| `LocalizedUrlRoutable::getLocalizedRouteKey()` | `LocalizedRoutable::localized_route_key()`, `Attribute::localized()` |
| `routes.translation` event | `attribute_hook` |
| `supportedLocales` and the other config keys | `Config`, `LocalizationConfig` |
| `Route::group(['prefix' => setLocale(), 'middleware' => ['localize']])` | `LocalizationServiceProvider::routes()`, `localized_routes()` |
| the redirect middleware | `localization_redirect`, `locale_session_redirect`, `locale_cookie_redirect` |

## Coverage

Of mcamara/laravel-localization: about 85% of the package, including its Laravel integration.

| Feature | Status |
| --- | --- |
| Supported locales, default locale, order, mapping, hidden default, the 297-locale table | Done |
| Locale name, native, script, regional, direction | Done |
| `getLocalizedURL`, `getNonLocalizedURL`, `localizeURL`, force default locale | Done |
| Translated routes (`transRoute`, `getURLFromRouteNameTranslated`, `getRouteNameFromAPath`) | Done, translations from JSON files or code |
| `LocalizedUrlRoutable`, `routes.translation` event | Done (`LocalizedRoutable`, `attribute_hook`) |
| `LanguageNegotiator` | Done |
| Redirect filter, session redirect, cookie redirect | Done |
| Ignored URLs and HTTP methods | Done |
| Blade helpers | Done as MiniJinja functions |
| `lang/**/routes.php` files | Not done: JSON files or code (PHP files cannot be executed) |
| `setLocale()` of the application, `setlocale()` and the UTF-8 suffix, `ROUTING_LOCALE` | Not applicable: Laravel Rust has no application locale, translator or `setlocale` |
| `LaravelLocalizationViewPath` (`localeViewPath`) | Not done: Laravel Rust views have no per-locale search path |
| Route cache support and its `route:trans:*` commands | Not applicable: routes are compiled at boot (`localization:routes` lists the translated segments) |
| Route model binding by translated slug | Your handler's job: `Attribute::localized()` builds the links |
| intl `acceptFromHttp` fallback of the negotiator | Not done: redundant after the explicit matching |

Differences: the default ignored URL list is empty (the PHP file ignores the example path `/skipped`); locale URL aliases are
also used when translated route URLs are built; route parameter values are URL-escaped; routes are identified by a key
(`routes.about`), because Laravel Rust routes have no names; the locale of a request is not copied to a framework-wide
application locale.

## Feature flags

| Feature | Default | Enables |
| --- | --- | --- |
| `laravel` | yes | The `integration` module: provider, config section, route helper, middleware, `Localized`, commands. No database backend is needed. |
| `minijinja` | yes | The view functions of `laravel-rust`'s MiniJinja engine (needs `laravel`). |

With `--no-default-features` you get the locale table, `Config`, `Localization`, `Context`, `MapTranslator` and the
redirect decisions only.

## Testing

```shell
cargo test                       # core and the in-process Laravel Rust application
cargo test --no-default-features # the framework-free core
```

The core is covered by unit tests (the vectors of the PHP package's `getLocalizedURL` and negotiation tests, hidden
default, aliases, translated routes, redirect decisions). The integration tests boot a small Laravel Rust application
in-process and assert real HTTP behavior: prefixed routes, redirects (302), session and cookie persistence,
`Accept-Language` negotiation, translated routes and ignored URLs. No network is used.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-localized-routes-rust): I reply within one working day.

## License

MIT. See [LICENSE](LICENSE). The API mirrors `mcamara/laravel-localization` (MIT, Copyright (c) 2013 mcamara); its notice is in
[NOTICE](NOTICE).
