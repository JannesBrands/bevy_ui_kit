//! The HTML forms of the fields with autofill hints.

use super::autofill::AutofillField;
use super::dom::Shared;
use super::dom_element::{Listener, Mirror, TextElement, listen};
use bevy::ecs::entity::Entity;
use std::rc::Rc;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, HtmlFormElement, HtmlInputElement};

/// A field with an element of its own.
pub(super) struct DomField {
    pub(super) field: AutofillField,
    pub(super) mirror: Mirror,
}

/// The browser fills the fields of a form together and saves their values.
pub(super) struct DomForm {
    pub(super) id: Entity,
    pub(super) fields: Vec<DomField>,
    form: HtmlFormElement,
    submit: HtmlInputElement,
    _listener: Listener,
}

impl DomForm {
    pub(super) fn new(document: &Document, shared: &Rc<Shared>, id: Entity) -> Option<Self> {
        let form: HtmlFormElement = document.create_element("form").ok()?.dyn_into().ok()?;
        form.set_no_validate(true);
        form.set_method("post");
        form.set_action("#");
        let listener = listen::<web_sys::Event>(&form, "submit", shared, |_, event| {
            event.prevent_default();
        });
        let TextElement::Input(submit) = TextElement::create(document, false)? else {
            return None;
        };
        submit.set_type("submit");
        form.append_child(&submit).ok()?;
        document.body()?.append_child(&form).ok()?;
        Some(Self {
            id,
            fields: Vec::new(),
            form,
            submit,
            _listener: listener,
        })
    }

    /// Gives each field an element, in the order of `fields`.
    ///
    /// Elements that stay are not moved, because this would take their focus.
    pub(super) fn set_fields(
        &mut self,
        document: &Document,
        shared: &Rc<Shared>,
        fields: &[(AutofillField, bool)],
    ) {
        self.retain(|own| {
            (fields.iter()).any(|(field, multiline)| {
                *field == own.field && *multiline == own.mirror.element.is_multiline()
            })
        });
        for (index, (field, multiline)) in fields.iter().enumerate() {
            if (self.fields.get(index)).is_some_and(|own| own.field == *field) {
                continue;
            }
            // The order changed. This is rare, so the element starts again.
            self.retain(|own| own.field != *field);
            let editor = Some(field.editor);
            let Some(mirror) = Mirror::new(document, shared, *multiline, editor) else {
                return;
            };
            let next = (self.fields.get(index))
                .map_or_else(|| self.submit.as_ref(), |own| own.mirror.element.html());
            let _ = (self.form).insert_before(mirror.element.html(), Some(next));
            let field = *field;
            self.fields.insert(index, DomField { field, mirror });
        }
    }

    /// Removes the fields that do not pass `keep`.
    pub(super) fn retain(&mut self, keep: impl Fn(&DomField) -> bool) {
        self.fields.retain(|field| {
            let keep = keep(field);
            if !keep {
                field.mirror.element.html().remove();
            }
            keep
        });
    }

    /// Sends the form, so that the browser offers to save the values.
    ///
    /// The app stays on the page. Chrome only takes this as a login if the
    /// page also navigates without the form, so the form goes first.
    pub(super) fn submit(&self) {
        self.submit.click();
        self.form.remove();
        if let Some(history) = web_sys::window().and_then(|window| window.history().ok()) {
            // The address stays the same.
            let state = history.state().unwrap_or(JsValue::NULL);
            let _ = history.replace_state(&state, "");
        }
    }
}
