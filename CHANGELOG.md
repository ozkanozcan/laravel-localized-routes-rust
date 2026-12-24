# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.1.4] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.1 to 0.4 (`laravel-rust = ">=0.1, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.1.3] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.1 to 0.3 (`laravel-rust = ">=0.1, <0.5"`). No
  code changes; the package builds and its tests pass on 0.4.

## [0.1.2] - 2026-12-09

### Changed

- The `laravel` feature now accepts Laravel Rust 0.3 as well as 0.1 and 0.2 (`laravel-rust = ">=0.1, <0.4"`). No
  code changes; the package builds and its tests pass on 0.3.

## [0.1.1] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.1.0] - 2026-12-05

### Added

- The framework-independent core: the 297-locale table of `mcamara/laravel-localization`, `Config` (supported locales,
  default locale, `hideDefaultLocaleInURL`, `useAcceptLanguageHeader`, `localesOrder`, `localesMapping`, `urlsIgnored`,
  `httpMethodsIgnored`), `Localization` (locale detection, URL aliases, `localized_url`, `non_localized_url`,
  `localize_url`, `route_url`, `route_key_from_path`, `trans`, `attributes` recovered from route patterns),
  `negotiate` (the `LanguageNegotiator`), `filter_redirect` and `remember` (the decisions of the redirect middleware),
  `alternates` (language selector data), `MapTranslator` with JSON translation files, `LocalizedRoutable` and the
  attribute hook.
- The `laravel` feature: `LocalizationServiceProvider`, the `LocalizationConfig` section (`LOCALIZATION_*`), the route
  group helper (`localized_routes`, `LocaleRoutes` with translated verbs), the middleware `set_locale`,
  `localization_redirect`, `locale_session_redirect`, `locale_cookie_redirect` and `locale_route`, the `Localized`
  handler argument and `LocalizedRequest`, the `localization:locales` and `localization:routes` commands.
- The `minijinja` feature: `locale()`, `locale_name()`, `locale_native()`, `locale_script()`, `locale_regional()`,
  `direction()`, `locales()`, `localized_url()`, `localize_url()`, `non_localized_url()` and `route_url()`.
- NOTICE with the `mcamara/laravel-localization` copyright and license text.
