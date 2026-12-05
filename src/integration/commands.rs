use ::laravel::console::{Console, command};
use ::laravel::container::Inject;

use crate::{Context, Localization};

/// List the supported locales and their URL codes.
#[command("localization:locales")]
pub async fn list_locales(console: &mut Console, localization: Inject<Localization>) -> ::laravel::Result<()> {
    let rows = localization.ordered().into_iter().map(|locale| {
        let mut mark = String::new();

        if locale.code == localization.default_locale() {
            mark.push_str("default");

            if localization.hide_default() {
                mark.push_str(", hidden");
            }
        }

        let prefix = localization.prefix(&locale.code);

        [
            locale.code.clone(),
            if prefix.is_empty() {
                "-".to_owned()
            } else {
                prefix.to_owned()
            },
            locale.name.clone(),
            locale.native.clone(),
            locale.script.clone(),
            locale.direction().to_owned(),
            locale.regional.clone(),
            mark,
        ]
    });

    console.table(
        ["Locale", "URL", "Name", "Native", "Script", "Dir", "Regional", ""],
        rows,
    );

    Ok(())
}

/// List the translated route segments for a locale, like `route:trans:list` of the PHP package.
#[command("localization:routes")]
pub async fn list_routes(
    /// The locale to list routes for.
    locale: String,
    console: &mut Console,
    localization: Inject<Localization>,
) -> ::laravel::Result<u8> {
    if localization.locale(&locale).is_none() {
        console.error(format!(
            "Unsupported locale: {locale:?} (supported: {})",
            localization.codes().join(", ")
        ));

        return Ok(1);
    }

    let rows = localization.translated_routes().into_iter().map(|key| {
        let segment = localization.segment(&key, &locale).unwrap_or_else(|| key.clone());
        let url = localization
            .route_url(&Context::new(), &locale, &key, &crate::Attributes::new(), false)
            .unwrap_or_default();

        [key, segment, url]
    });

    console.table(["Key", "Segment", "URL"], rows);

    Ok(0)
}
