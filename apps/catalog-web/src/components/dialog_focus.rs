//! Dialog keyboard boundary, inert background, and restoration to the trigger.
use leptos::prelude::*;
use wasm_bindgen::JsCast;

pub fn use_focus(open: ReadSignal<bool>, node: NodeRef<leptos::html::Section>) {
    let previous = StoredValue::new_local(None::<web_sys::HtmlElement>);
    let background = StoredValue::new_local(Vec::<web_sys::Element>::new());
    let restore = move || {
        background.update_value(|elements| {
            for element in elements.drain(..) {
                let _ = element.remove_attribute("inert");
            }
        });
        if let Some(element) = previous.get_value() {
            previous.set_value(None);
            if element.is_connected() {
                let _ = element.focus();
            }
        }
    };
    Effect::new(move |_| {
        if open.get() {
            if let Some(section) = node.get() {
                if previous.with_value(|value| value.is_some()) {
                    return;
                }
                previous.set_value(
                    web_sys::window()
                        .and_then(|w| w.document())
                        .and_then(|d| d.active_element())
                        .and_then(|e| e.dyn_into().ok()),
                );
                // Inert siblings at each ancestor level, never the dialog's ancestors.
                // Preserve pre-existing inert state and undo only our own attributes.
                let mut branch: web_sys::Element =
                    section.unchecked_ref::<web_sys::Element>().clone();
                while let Some(parent) = branch.parent_element() {
                    let mut sibling = parent.first_element_child();
                    while let Some(element) = sibling {
                        sibling = element.next_element_sibling();
                        if element != branch && !element.has_attribute("inert")
                        {
                            let _ = element.set_attribute("inert", "");
                            background.update_value(|elements| {
                                elements.push(element)
                            });
                        }
                    }
                    if parent.tag_name() == "BODY" {
                        break;
                    }
                    branch = parent;
                }
                let initial = section
                    .query_selector(
                        "[data-dialog-initial-focus]:not([disabled])",
                    )
                    .ok()
                    .flatten()
                    .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
                if let Some(initial) = initial {
                    let _ = initial.focus();
                } else {
                    let _ = section.focus();
                }
            }
        } else {
            restore();
        }
    });
    on_cleanup(restore);
}

pub fn trap(event: &web_sys::KeyboardEvent) {
    if event.key() != "Tab" {
        return;
    }
    let Some(element) = event
        .current_target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
    else {
        return;
    };
    let Ok(nodes) = element.query_selector_all(concat!(
        "button:not([disabled]),input:not([disabled]),select:not([disabled]),",
        "textarea:not([disabled]),a[href],[tabindex='0']",
    )) else {
        return;
    };
    let tabbable = (0..nodes.length())
        .filter_map(|i| nodes.item(i))
        .filter_map(|n| n.dyn_into::<web_sys::HtmlElement>().ok())
        .filter(|e| e.tab_index() >= 0 && e.get_client_rects().length() > 0)
        .collect::<Vec<_>>();
    let current = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element());
    let current_index = tabbable
        .iter()
        .position(|candidate| current.as_ref() == Some(candidate.as_ref()));
    let target_index = match (event.shift_key(), current_index) {
        (true, Some(0)) | (true, None) => tabbable.len().checked_sub(1),
        (true, Some(index)) => Some(index - 1),
        (false, Some(index)) => Some((index + 1) % tabbable.len()),
        (false, None) => Some(0),
    };
    event.prevent_default();
    if let Some(target) = target_index.and_then(|index| tabbable.get(index)) {
        let _ = target.focus();
    } else if let Some(container) = element.dyn_ref::<web_sys::HtmlElement>() {
        let _ = container.focus();
    }
}
