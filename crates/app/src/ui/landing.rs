//! Public landing page: the design system prototype (munsifim-design
//! landing.html / landing-en.html) ported as-is. The markup, classes and copy
//! come verbatim from the prototype via `tools/import-design.py`; only links
//! are rewired to app routes. Styles: tokens.css + design/components.css +
//! design/landing.css (chosen by the shell for `/` and `/en`).

use crate::i18n::{t, Lang};
use leptos::prelude::*;
use leptos_meta::{Meta, Title};

const LANDING_AZ: &str = include_str!("landing_az.html");
const LANDING_EN: &str = include_str!("landing_en.html");

#[component]
pub fn LandingView() -> impl IntoView {
    landing(Lang::Az)
}

#[component]
pub fn LandingEnView() -> impl IntoView {
    provide_context(Lang::En);
    landing(Lang::En)
}

fn landing(l: Lang) -> impl IntoView {
    let html = match l {
        Lang::Az => LANDING_AZ,
        Lang::En => LANDING_EN,
    };
    view! {
        <Title text=t(l, "land.meta_title") />
        <Meta name="description" content=t(l, "land.meta_desc") />
        <div class="site" inner_html=html></div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fragments_are_imported_and_clean() {
        for html in [LANDING_AZ, LANDING_EN] {
            assert!(html.contains("site-header"));
            assert!(html.contains(r#"href="/login" rel="external""#));
            assert!(!html.contains(".html\""), "prototype links must be rewired");
            for bad in ['\u{2014}', '\u{2013}', '\u{201C}', '\u{201D}'] {
                assert!(!html.contains(bad));
            }
        }
    }
}
