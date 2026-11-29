use dioxus::prelude::*;

use super::Spinner;
use super::field::field_id;
use crate::components::label::Label;
use crate::components::switch::Switch;

/// The library's `Switch` with its `Label` beside it, as one row. A switch that starts a
/// satz command is `running` until the command has ended: disabled, with the spinner
/// after its label (ADR 0042).
#[component]
pub fn SwitchRow(
    label: String,
    checked: bool,
    onchange: EventHandler<bool>,
    #[props(default)] disabled: bool,
    #[props(default)] running: bool,
    #[props(default)] class: String,
) -> Element {
    let id = use_hook(field_id);
    rsx! {
        div { class: "switch-row {class}",
            Switch {
                id: id.clone(),
                checked,
                disabled: disabled || running,
                on_checked_change: move |now: bool| onchange.call(now),
            }
            Label { html_for: id, "{label}" }
            if running {
                Spinner {}
            }
        }
    }
}
