//! The root component: the stores, the app coroutine, the component library's theme, the
//! app's own layout stylesheet and the Geist typeface,
//! the theme attribute on the document root, the window's title, and the shell around the
//! current view.

use dioxus::prelude::*;
use satz_studio_core::settings::{SETTINGS_DOCS, Settings, Theme, settings_path};

use crate::components::toast::ToastProvider;
use crate::shell::Shell;
use crate::state::{
    AppStore, AppStoreStoreExt, DiagnosticSelection, StudioLookStoreStoreExt, UpdateStoreStoreExt,
    app_coroutine, satz_available, studio_available, window_title,
};

const THEME: Asset = asset!("/assets/dx-components-theme.css");
const APP: Asset = asset!("/assets/app.css");
const GEIST: Asset = asset!("/assets/fonts/Geist-Variable.ttf");

#[component]
pub fn App() -> Element {
    let settings = use_hook(|| {
        Settings::load().map_err(|e| {
            let lines = e
                .refused_lines()
                .into_iter()
                .map(|l| (l.line, l.text, l.why))
                .collect::<Vec<_>>();
            (e.to_string(), lines)
        })
    });
    match settings {
        Ok(settings) => rsx! { Studio { settings } },
        Err((error, lines)) => rsx! { Fatal { error, lines } },
    }
}

/// The settings file did not load: nothing runs on defaults over a broken file. The
/// refusal says where the file is, the lines it refuses and where the keys are documented —
/// and offers nothing else: the file is the operator's to fix.
#[component]
fn Fatal(error: String, lines: Vec<(usize, String, String)>) -> Element {
    let path = settings_path()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|e| e.to_string());
    rsx! {
        document::Stylesheet { href: THEME }
        document::Stylesheet { href: APP }
        main { class: "fatal",
            h1 { "satz-studio cannot start: the settings file does not load" }
            p { "The file: " code { "{path}" } }
            if lines.is_empty() {
                p { "{error}" }
            } else {
                ul { class: "fatal__lines",
                    for (n, text, why) in lines {
                        li { key: "{n}",
                            code { "line {n}: {text}" }
                            span { " — {why}" }
                        }
                    }
                }
            }
            p {
                "The keys it takes: "
                a {
                    href: SETTINGS_DOCS,
                    onclick: move |e: MouseEvent| {
                        e.prevent_default();
                        // the link is also shown as text, to be copied when nothing opens it
                        let _ = open::that(SETTINGS_DOCS);
                    },
                    "{SETTINGS_DOCS}"
                }
            }
        }
    }
}

#[component]
fn Studio(settings: Settings) -> Element {
    let app = use_store(move || AppStore::new(settings));
    use_context_provider(|| app);
    use_context_provider(|| DiagnosticSelection(Signal::new(None)));
    use_coroutine(move |rx| app_coroutine(rx, app));

    // The commands palette opens on ⌘K / Ctrl+K. The listener is the WINDOW's: a
    // keydown inside a text field never reaches a handler above it. It is installed
    // here, in the root, which mounts once, so opening a second estate does not
    // leave a second listener behind.
    use_hook(move || {
        spawn(async move {
            let mut keys = document::eval(
                r#"window.addEventListener("keydown", (e) => {
                       if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
                           e.preventDefault();
                           dioxus.send("palette");
                       }
                   });"#,
            );
            while let Ok(event) = keys.recv::<String>().await {
                if event == "palette" && app.open().read().is_some() {
                    app.palette_open().toggle();
                }
            }
        });
    });

    // The window's title is the app and its version, then what the launch looks found
    // available — the title bar is the one place outside the page an operator sees it.
    use_effect(move || {
        let look = app.studio_look().outcome().cloned();
        let found = app.update().found().cloned();
        let satz = app.satz().cloned();
        let studio = studio_available(look.as_ref()).map(|(v, _)| v.clone());
        let satz_update = satz
            .binary()
            .and_then(|b| satz_available(found.as_ref(), Some(&b.version)))
            .cloned();
        dioxus::desktop::window().set_title(&window_title(studio.as_ref(), satz_update.as_ref()));
    });

    // The component library's theme reads light or dark from `data-theme` on the document
    // root, and follows the system while the attribute is absent.
    use_effect(move || {
        let theme = app.settings().read().theme;
        let script = match theme {
            Theme::System => "document.documentElement.removeAttribute('data-theme')".to_string(),
            Theme::Light => {
                "document.documentElement.setAttribute('data-theme', 'light')".to_string()
            }
            Theme::Dark => {
                "document.documentElement.setAttribute('data-theme', 'dark')".to_string()
            }
        };
        let _ = document::eval(&script);
    });

    let font_face = format!(
        "@font-face {{ font-family: 'Geist'; font-style: normal; font-weight: 100 900; font-display: block; src: url('{GEIST}') format('truetype'); }}"
    );

    rsx! {
        document::Stylesheet { href: THEME }
        document::Stylesheet { href: APP }
        document::Style { "{font_face}" }
        ToastProvider { Shell {} }
    }
}
