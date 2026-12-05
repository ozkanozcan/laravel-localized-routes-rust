//! The core without the framework: locale prefixes, translated routes, negotiation and redirect decisions.
//!
//! ```shell
//! cargo run --example plain --no-default-features
//! ```

use laravel_localized_routes::{Config, Context, Localization, MapTranslator, pick};

fn main() -> laravel_localized_routes::Result<()> {
    let (locales, _) = pick(&["en", "es", "tr"]);
    let config = Config::new(locales)
        .hide_default_locale_in_url(true)
        .locales_order(["en", "tr", "es"]);
    let translator = MapTranslator::new()
        .with("en", "routes.about", "about")
        .with("es", "routes.about", "acerca")
        .with("tr", "routes.about", "hakkinda")
        .with("en", "routes.article", "article/{article}")
        .with("es", "routes.article", "articulo/{article}")
        .with("tr", "routes.article", "makale/{article}");

    let localization = Localization::builder(config).translator(translator).build()?;

    // Register the translated route keys, as the route group helper does for each translated route.
    for key in ["routes.about", "routes.article"] {
        let _ = localization.trans(key, "en");
    }

    let context = Context::new().locale("en").root("https://example.com");

    // getLocalizedURL, getNonLocalizedURL
    println!(
        "{}",
        localization.localized_url(&context, "es", Some("https://example.com/about"))?
    );
    println!(
        "{}",
        localization.localized_url(&context, "en", Some("https://example.com/es/acerca"))?
    );
    println!(
        "{}",
        localization.non_localized_url(&context, Some("https://example.com/tr/hakkinda?x=1"))
    );

    // getURLFromRouteNameTranslated
    let article = [("article".to_owned(), "hello".into())].into_iter().collect();
    println!(
        "{:?}",
        localization.route_url(&context, "tr", "routes.article", &article, false)
    );

    // LanguageNegotiator
    println!("{}", localization.negotiate("tr-TR,tr;q=0.9,en;q=0.5", ""));

    // The language selector of the current page.
    let page = context.clone().url("https://example.com/about?page=2");
    for alternate in localization.alternates(&page) {
        println!(
            "{:<4} {} {}",
            alternate.locale.code,
            alternate.url,
            if alternate.current { "(current)" } else { "" }
        );
    }

    // The decision of the session and cookie redirect middleware.
    let home = Context::new().root("https://example.com").url("https://example.com/");
    let decision = localization.remember(&home, "GET", "/", Some("es"));
    println!("redirect to {:?}, store {}", decision.redirect, decision.store);

    Ok(())
}
