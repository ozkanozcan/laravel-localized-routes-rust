//! The MiniJinja view functions, behind the `minijinja` feature.
//!
//! A view function cannot see the request, so [`set_locale`](crate::integration::set_locale) keeps what the
//! functions need as a hidden context value for the rest of the request.

use ::laravel::view::minijinja::{Environment, Error as ViewError, ErrorKind, Value};
use serde::Serialize;

use crate::integration::state::recall;
use crate::{Attribute, Attributes, Context, Locale, Localization};

/// One entry of the `locales()` function, ready for a language selector.
#[derive(Serialize)]
struct SelectorEntry<'a> {
    code: &'a str,
    name: &'a str,
    native: &'a str,
    script: &'a str,
    regional: &'a str,
    direction: &'a str,
    url_code: &'a str,
    url: String,
    current: bool,
}

fn failed(error: impl std::fmt::Display) -> ViewError {
    ViewError::new(ErrorKind::InvalidOperation, error.to_string())
}

fn context() -> Context {
    recall().unwrap_or_default()
}

/// The current locale's data, or the default locale's when the middleware did not run.
fn current<'a>(localization: &'a Localization, context: &Context) -> Option<&'a Locale> {
    localization.locale(&localization.current(context))
}

/// Adds `locale()`, `locale_name()`, `locale_native()`, `locale_script()`, `locale_regional()`, `direction()`,
/// `locales()`, `localized_url()`, `localize_url()`, `non_localized_url()` and `route_url()`.
///
/// ```text
/// <html lang="{{ locale() }}" dir="{{ direction() }}">
/// <link rel="alternate" hreflang="{{ locale() }}" href="{{ localized_url(locale()) }}">
/// {% for entry in locales() %}
///   <a href="{{ entry.url }}"{% if entry.current %} aria-current="true"{% endif %}>{{ entry.native }}</a>
/// {% endfor %}
/// <form action="{{ localize_url("/logout") }}" method="post">
/// ```
pub(crate) fn install(environment: &mut Environment<'static>, localization: &Localization) {
    environment.add_function("locale", || -> Result<String, ViewError> {
        Ok(recall().map_or_else(String::new, |context| context.locale))
    });

    for (name, field) in [
        ("locale_name", Field::Name),
        ("locale_native", Field::Native),
        ("locale_script", Field::Script),
        ("locale_regional", Field::Regional),
        ("direction", Field::Direction),
    ] {
        let localization = localization.clone();

        environment.add_function(name, move || -> Result<String, ViewError> {
            let context = context();
            let locale = current(&localization, &context);

            Ok(match (field, locale) {
                (Field::Direction, None) => "ltr".to_owned(),
                (_, None) => String::new(),
                (Field::Name, Some(locale)) => locale.name.clone(),
                (Field::Native, Some(locale)) => locale.native.clone(),
                (Field::Script, Some(locale)) => locale.script.clone(),
                (Field::Regional, Some(locale)) => locale.regional.clone(),
                (Field::Direction, Some(locale)) => locale.direction().to_owned(),
            })
        });
    }

    let service = localization.clone();
    environment.add_function("locales", move || -> Result<Value, ViewError> {
        let context = context();
        let current_code = service.current(&context);

        let entries: Vec<_> = service
            .ordered()
            .into_iter()
            .filter_map(|locale| {
                let url = service.localized_url(&context, &locale.code, None).ok()?;

                Some(SelectorEntry {
                    code: &locale.code,
                    name: &locale.name,
                    native: &locale.native,
                    script: &locale.script,
                    regional: &locale.regional,
                    direction: locale.direction(),
                    url_code: service.url_code(&locale.code),
                    url,
                    current: locale.code == current_code,
                })
            })
            .collect();

        Ok(Value::from_serialize(&entries))
    });

    let service = localization.clone();
    environment.add_function(
        "localized_url",
        move |locale: String, url: Option<String>| -> Result<String, ViewError> {
            service
                .localized_url(&context(), &locale, url.as_deref())
                .map_err(failed)
        },
    );

    let service = localization.clone();
    environment.add_function(
        "localize_url",
        move |url: Option<String>| -> Result<String, ViewError> {
            Ok(service.localize_url(&context(), url.as_deref()))
        },
    );

    let service = localization.clone();
    environment.add_function(
        "non_localized_url",
        move |url: Option<String>| -> Result<String, ViewError> {
            Ok(service.non_localized_url(&context(), url.as_deref()))
        },
    );

    let service = localization.clone();
    environment.add_function(
        "route_url",
        move |locale: String, key: String, attributes: Option<Value>| -> Result<Option<String>, ViewError> {
            let mut parameters = Attributes::new();

            if let Some(attributes) = attributes.filter(|value| !value.is_undefined() && !value.is_none()) {
                let json = serde_json::to_value(&attributes).map_err(failed)?;
                let serde_json::Value::Object(map) = json else {
                    return Err(failed("the attributes of route_url() must be a map"));
                };

                for (name, value) in map {
                    parameters.insert(
                        name,
                        match value {
                            serde_json::Value::Null => Attribute::Null,
                            serde_json::Value::String(text) => Attribute::Text(text),
                            other => Attribute::Text(other.to_string()),
                        },
                    );
                }
            }

            Ok(service.route_url(&context(), &locale, &key, &parameters, false))
        },
    );
}

#[derive(Clone, Copy)]
enum Field {
    Name,
    Native,
    Script,
    Regional,
    Direction,
}
