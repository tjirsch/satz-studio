use dioxus::prelude::*;
use dioxus_primitives::ContentAlign;

use crate::components::tooltip::{Tooltip, TooltipContent, TooltipTrigger};

/// The library's `Tooltip` around a control: `text` shows on hover and focus, as wide as
/// its words up to a readable measure, whatever the trigger's width (`.tip__content`). The trigger
/// is a `span` rather than the library's default `button`, so a button inside it is not
/// nested in another.
///
/// The library places a tooltip beside its trigger and does not move it back inside the
/// window, so `align` is how a control at an edge keeps its tooltip whole: `End` lets it
/// grow to the left of a control at the right edge, `Start` to the right of one at the
/// left edge. Centered is the library's default.
#[component]
pub fn Tip(
    text: String,
    #[props(default = ContentAlign::Center)] align: ContentAlign,
    children: Element,
) -> Element {
    rsx! {
        Tooltip {
            TooltipTrigger {
                r#as: move |attributes: Vec<Attribute>| rsx! {
                    span { ..attributes, {children.clone()} }
                },
            }
            TooltipContent { class: "tip__content", align, "{text}" }
        }
    }
}
