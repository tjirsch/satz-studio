use dioxus::prelude::*;
use dioxus_icons::lucide::{
    ArrowLeftRight, CircleCheck, ClipboardList, LoaderCircle, RefreshCw, SearchCheck, X,
};

use crate::components::badge::{Badge, BadgeVariant};
use crate::components::button::{Button, ButtonSize, ButtonVariant};
use crate::components::sidebar::SidebarTrigger;
use crate::state::{
    AppStore, AppStoreStoreExt, EstateAction, EstateStoreStoreExt, View, close_refusal_now,
    messages_now,
};
use crate::views::overview::owed_now;

/// The top bar: the button that folds the sidebar, the open estate's name and directory,
/// what acts on that estate beside them — reload, "Switch estate", "Close estate" — and at
/// the far end the estate's status, whether it still owes anything, and the drawer toggle
/// with the count of the messages the drawer lists. "Switch estate" and "Close estate" are
/// disabled while a command runs in the estate, and their tooltip then names the command:
/// closing would kill it with no check and no restore.
///
/// It carries the estate's ADDRESS and one status: whether the estate still owes anything,
/// a button showing a check mark in the theme's success color when nothing is owed and
/// a list icon with the count otherwise, which opens the Overview, where the list
/// is. Hidden on the Start screen. Nothing else about the estate is here. What it IS — the
/// customer it stands for, whom its commands run as, its deployment mode, its schema, how
/// far its HCL has been taken — is the Overview's identity card, so each fact has one
/// place. The versions are not here either: the window title carries satz-studio's, a
/// newer release of either is the banner's business, and Settings holds the satz binary
/// with its update buttons.
#[component]
pub fn TopBar() -> Element {
    let app = use_context::<Store<AppStore>>();
    let estate_handle = try_use_context::<Coroutine<EstateAction>>();
    let open = app.open().cloned();
    let loading = app.estate().loading().cloned();
    // what the drawer lists: the estate's messages, the reviewed pack's and the window's
    let messages = messages_now(app).len();
    // why the estate cannot be left now: what runs in it, named
    let busy = close_refusal_now(app);
    let drawer_open = app.drawer_open().cloned();
    // `None` on the Start screen: the status is an open estate's
    let owes = owed_now(app).map(|owed| owed.len());

    let (title, subtitle) = match &open {
        Some(o) => (o.name.clone(), o.dir.display().to_string()),
        None => ("satz-studio".to_string(), String::new()),
    };

    rsx! {
        header { class: "top-bar",
            SidebarTrigger {}
            div { class: "top-bar__title",
                strong { "{title}" }
                if !subtitle.is_empty() {
                    span { class: "top-bar__subtitle", "{subtitle}" }
                }
            }
            if let Some(estate_handle) = estate_handle {
                div { class: "top-bar__estate",
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Icon,
                        title: "Reload estate",
                        "aria-label": "Reload estate",
                        onclick: move |_| estate_handle.send(EstateAction::Reload),
                        RefreshCw { size: 16 }
                    }
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Icon,
                        disabled: busy.is_some(),
                        title: leave_title("Switch estate", busy.as_deref()),
                        "aria-label": "Switch estate",
                        onclick: move |_| estate_handle.send(EstateAction::Switch),
                        ArrowLeftRight { size: 16 }
                    }
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Icon,
                        disabled: busy.is_some(),
                        title: leave_title("Close estate", busy.as_deref()),
                        "aria-label": "Close estate",
                        onclick: move |_| estate_handle.send(EstateAction::Close),
                        X { size: 16 }
                    }
                    if loading {
                        LoaderCircle { size: 16, class: "spin" }
                    }
                }
            }
            div { class: "top-bar__actions",
                if let Some(owes) = owes {
                    Button {
                        variant: ButtonVariant::Ghost,
                        title: status_label(owes),
                        "aria-label": status_label(owes),
                        onclick: move |_| app.nav().set(View::Overview),
                        if owes == 0 {
                            CircleCheck { size: 16, stroke: "var(--secondary-success-color)" }
                        } else {
                            ClipboardList { size: 16 }
                            Badge { variant: BadgeVariant::Secondary, "{owes}" }
                        }
                    }
                }
                Button {
                    variant: if drawer_open { ButtonVariant::Secondary } else { ButtonVariant::Ghost },
                    title: "Messages",
                    "aria-label": "Messages",
                    "aria-pressed": if drawer_open { "true" } else { "false" },
                    onclick: move |_| app.drawer_open().toggle(),
                    SearchCheck { size: 16 }
                    if messages > 0 {
                        Badge { variant: BadgeVariant::Secondary, "{messages}" }
                    }
                }
            }
        }
    }
}

/// The tooltip of "Switch estate" and "Close estate": the action's name, and while a
/// command keeps the estate open, why the button is disabled.
fn leave_title(action: &str, busy: Option<&str>) -> String {
    match busy {
        Some(why) => format!("{action} — {why}"),
        None => action.to_string(),
    }
}

/// The status button's name, read as its tooltip and by a screen reader.
fn status_label(owes: usize) -> String {
    match owes {
        0 => "Nothing still to do".to_string(),
        1 => "1 item still to do".to_string(),
        n => format!("{n} items still to do"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leave_button_says_why_it_is_disabled_while_a_command_runs() {
        assert_eq!(leave_title("Close estate", None), "Close estate");
        let busy = crate::state::close_refusal(&crate::state::InFlight {
            running: true,
            last_command: Some("satz adopt"),
            ..Default::default()
        })
        .unwrap();
        let title = leave_title("Close estate", Some(&busy));
        assert!(
            title.starts_with("Close estate — satz adopt is running"),
            "{title}"
        );
    }

    #[test]
    fn the_status_names_how_many_items_are_still_to_do() {
        assert_eq!(status_label(0), "Nothing still to do");
        assert_eq!(status_label(1), "1 item still to do");
        assert_eq!(status_label(4), "4 items still to do");
    }
}
