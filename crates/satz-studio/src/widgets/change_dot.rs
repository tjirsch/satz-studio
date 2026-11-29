use dioxus::prelude::*;
use dioxus_primitives::ContentAlign;

use crate::widgets::Tip;

/// A small filled circle beside a name: the thing changed and needs a look. The library
/// has no such part, so the dot is the app's own `span` (`.change-dot`, in the theme's
/// error color) inside the app's `Tip`. `text` says what changed and what that means: it
/// is the tooltip, and the dot's `aria-label`, so the mark is not its color alone. The
/// tooltip grows to the right, since a name stands at the left of its row.
#[component]
pub fn ChangeDot(text: String) -> Element {
    rsx! {
        Tip { text: text.clone(), align: ContentAlign::Start,
            span { class: "change-dot", role: "img", aria_label: text }
        }
    }
}
