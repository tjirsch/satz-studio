use dioxus::prelude::*;
use dioxus_primitives::dioxus_attributes::attributes;
use dioxus_primitives::merge_attributes;

use crate::components::item::{Item, ItemSize, ItemVariant};
use crate::state::{AppStore, ToastKind, toast};

/// What a row is to the keyboard and to a screen reader.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum RowRole {
    /// a row that does something: `role="button"`, and `aria-current="true"` on the one
    /// that is selected
    #[default]
    Button,
    /// one choice of a list that holds a selection, inside an `ItemGroup` given
    /// `role: "listbox"`: `role="option"` with `aria-selected`
    Option,
}

/// Whether a key activates a row: Enter and Space, the keys that press a button.
pub fn activates(key: &Key) -> bool {
    match key {
        Key::Enter => true,
        Key::Character(c) => c == " ",
        _ => false,
    }
}

/// The library's `Item` as a row that is clicked: the pointer and the keyboard do the
/// same thing. The row is a tab stop (`tabindex="0"`), has a role ([`RowRole`]), runs
/// `onaction` on a click and on Enter and Space, and says whether it is the selected one
/// — `aria-selected` or `aria-current` by its role, and `data-selected`, which the
/// stylesheet reads. Every other attribute goes to the `Item`. With `focus` the row takes
/// the keyboard focus when it is mounted, which is how a dialog opens on its list.
///
/// The `Item` is not edited: it is rendered through its own `as`, which hands back the
/// attributes it would write — its class and `data-slot` among them — for the element
/// this widget puts the handlers on. A control inside the row that has a key of its own
/// stops the key there, as it stops its click.
#[component]
pub fn ActionRow(
    onaction: EventHandler<()>,
    #[props(default)] role: RowRole,
    /// whether the row is the selected one; left out for a list that holds no selection
    selected: Option<bool>,
    #[props(default)] focus: bool,
    #[props(default)] size: ItemSize,
    #[props(default)] variant: ItemVariant,
    #[props(extends = GlobalAttributes)]
    #[props(extends = div)]
    attributes: Vec<Attribute>,
    children: Element,
) -> Element {
    let flag = |on: bool| if on { "true" } else { "false" };
    let own = match role {
        RowRole::Button => attributes!(div {
            tabindex: "0",
            role: "button",
            "aria-current": selected.filter(|on| *on).map(|_| "true"),
            "data-selected": selected.map(flag),
        }),
        RowRole::Option => attributes!(div {
            tabindex: "0",
            role: "option",
            "aria-selected": flag(selected.unwrap_or(false)),
            "data-selected": selected.map(flag),
        }),
    };
    let attributes = merge_attributes(vec![own, attributes]);
    rsx! {
        Item {
            size,
            variant,
            attributes,
            r#as: move |attributes: Vec<Attribute>| rsx! {
                div {
                    onclick: move |_| onaction.call(()),
                    onkeydown: move |e: KeyboardEvent| {
                        if activates(&e.key()) {
                            // Space would scroll the list under the row
                            e.prevent_default();
                            onaction.call(());
                        }
                    },
                    onmounted: move |e: MountedEvent| {
                        if focus {
                            let app = consume_context::<Store<AppStore>>();
                            spawn(async move {
                                if let Err(err) = e.set_focus(true).await {
                                    toast(
                                        app,
                                        ToastKind::Warning,
                                        format!("the list did not take the keyboard focus: {err}"),
                                    );
                                }
                            });
                        }
                    },
                    ..attributes,
                    {children.clone()}
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::item::ItemTitle;

    /// One row as the window would render it; a handler is made inside a Dioxus component, so
    /// the row stands in one.
    #[component]
    fn Row(role: RowRole, selected: Option<bool>) -> Element {
        rsx! {
            ActionRow { role, selected, onaction: move |_| {}, id: "row-acme",
                ItemTitle { "acme" }
            }
        }
    }

    fn rendered(role: RowRole, selected: Option<bool>) -> String {
        let mut dom = VirtualDom::new_with_props(Row, RowProps { role, selected });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    /// A row that does something is a button the keyboard reaches, and the selected one
    /// is the current one.
    #[test]
    fn a_row_is_a_tab_stop_with_the_role_of_a_button_and_names_the_current_one() {
        let plain = rendered(RowRole::Button, None);
        for attribute in [
            "tabindex=\"0\"",
            "role=\"button\"",
            "id=\"row-acme\"",
            "data-slot=\"item\"",
        ] {
            assert!(plain.contains(attribute), "{attribute}: {plain}");
        }
        assert!(plain.contains("acme"), "{plain}");
        for absent in ["aria-current", "aria-selected", "data-selected"] {
            assert!(!plain.contains(absent), "{absent}: {plain}");
        }
        let selected = rendered(RowRole::Button, Some(true));
        assert!(selected.contains("aria-current=\"true\""), "{selected}");
        assert!(selected.contains("data-selected=\"true\""), "{selected}");
        let other = rendered(RowRole::Button, Some(false));
        assert!(!other.contains("aria-current"), "{other}");
        assert!(other.contains("data-selected=\"false\""), "{other}");
    }

    /// A choice of a list that holds a selection is an option, and every option says
    /// whether it is the selected one.
    #[test]
    fn a_choice_of_a_list_is_an_option_that_says_whether_it_is_selected() {
        let selected = rendered(RowRole::Option, Some(true));
        for attribute in [
            "tabindex=\"0\"",
            "role=\"option\"",
            "aria-selected=\"true\"",
            "data-selected=\"true\"",
        ] {
            assert!(selected.contains(attribute), "{attribute}: {selected}");
        }
        let other = rendered(RowRole::Option, Some(false));
        assert!(other.contains("aria-selected=\"false\""), "{other}");
        assert!(!other.contains("role=\"button\""), "{other}");
    }

    /// Enter and Space press a row; no other key does.
    #[test]
    fn enter_and_space_activate_a_row_and_no_other_key_does() {
        assert!(activates(&Key::Enter));
        assert!(activates(&Key::Character(" ".to_string())));
        for key in [
            Key::Tab,
            Key::Escape,
            Key::ArrowDown,
            Key::Character("k".to_string()),
        ] {
            assert!(!activates(&key), "{key:?}");
        }
    }
}
