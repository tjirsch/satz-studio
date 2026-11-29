use dioxus::prelude::*;
use dioxus_icons::lucide::LoaderCircle;
use dioxus_primitives::dioxus_attributes::attributes;
use dioxus_primitives::merge_attributes;

use crate::components::button::{Button, ButtonSize, ButtonVariant};

/// The spinner that says a command runs: Lucide's `LoaderCircle`, turned by `app.css`'s
/// `.spin`, `size` pixels square.
#[component]
pub fn Spinner(#[props(default = 16)] size: u32) -> Element {
    rsx! {
        LoaderCircle { size, class: "spin" }
    }
}

/// The library's `Button` for a control that starts a satz command (ADR 0042). While
/// `running` — the command this control started has not ended — the spinner stands in
/// place of `icon`, the label stays, and the button is disabled and `aria-busy`, so a
/// second click does nothing. An icon-only button has no children: its icon becomes the
/// spinner. `disabled` is everything else that keeps the command from starting — another
/// command that would conflict with it, a form that is not filled in.
#[component]
pub fn CommandButton(
    running: bool,
    onclick: EventHandler<MouseEvent>,
    /// a button inside a row that takes the keyboard stops its own key here
    onkeydown: Option<EventHandler<KeyboardEvent>>,
    #[props(default)] disabled: bool,
    #[props(default = VNode::empty())] icon: Element,
    #[props(default = 16)] icon_size: u32,
    #[props(default)] variant: ButtonVariant,
    #[props(default)] size: ButtonSize,
    #[props(extends = GlobalAttributes)]
    #[props(extends = button)]
    attributes: Vec<Attribute>,
    children: Element,
) -> Element {
    let own = attributes!(button {
        disabled: disabled || running,
        "aria-busy": if running { "true" } else { "false" },
    });
    let attributes = merge_attributes(vec![own, attributes]);
    rsx! {
        Button {
            variant,
            size,
            attributes,
            onclick: move |e| {
                if !running && !disabled {
                    onclick.call(e);
                }
            },
            onkeydown: move |e| {
                if let Some(f) = &onkeydown {
                    f.call(e);
                }
            },
            if running {
                Spinner { size: icon_size }
            } else {
                {icon}
            }
            {children}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus_icons::lucide::Play;

    #[component]
    fn Shown(running: bool, disabled: bool, label: bool) -> Element {
        rsx! {
            CommandButton { running, disabled, onclick: move |_| {}, icon: rsx! { Play { size: 16 } },
                if label { "Run" }
            }
        }
    }

    fn rendered(running: bool, disabled: bool, label: bool) -> String {
        let mut dom = VirtualDom::new_with_props(
            Shown,
            ShownProps {
                running,
                disabled,
                label,
            },
        );
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// While its command runs the button keeps its label, shows the spinner in place of
    /// its icon and is disabled; before and after, it is the plain button.
    #[test]
    fn a_running_command_puts_the_spinner_in_place_of_the_icon_and_disables_the_button() {
        let idle = rendered(false, false, true);
        assert!(idle.contains("Run"), "{idle}");
        assert!(!idle.contains("spin"), "{idle}");
        assert!(!idle.contains("disabled"), "{idle}");
        assert!(idle.contains("aria-busy=\"false\""), "{idle}");

        let running = rendered(true, false, true);
        assert!(running.contains("Run"), "the label stays: {running}");
        assert!(running.contains("class=\"spin\""), "{running}");
        assert!(running.contains("disabled"), "{running}");
        assert!(running.contains("aria-busy=\"true\""), "{running}");
    }

    /// An icon-only button swaps its icon for the spinner, and a button another command
    /// holds back is disabled with no spinner of its own.
    #[test]
    fn an_icon_button_swaps_its_icon_and_a_held_back_one_only_disables() {
        let icon = rendered(true, false, false);
        assert!(icon.contains("class=\"spin\""), "{icon}");
        assert!(!icon.contains("Run"), "{icon}");
        let held = rendered(false, true, true);
        assert!(held.contains("disabled"), "{held}");
        assert!(!held.contains("spin"), "{held}");
    }
}
