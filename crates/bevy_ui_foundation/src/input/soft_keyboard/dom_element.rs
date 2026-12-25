//! The hidden HTML elements that hold the text of the editors.

use super::dom::{DomEvent, Shared};
use super::editing::DomText;
use super::{SoftKeyboardEnterKey, SoftKeyboardHints, SoftKeyboardInputMode};
use crate::TextCapitalization;
use bevy::ecs::entity::Entity;
use bevy::input::keyboard::{Key, KeyCode};
use std::rc::Rc;
use wasm_bindgen::JsCast;
use wasm_bindgen::closure::Closure;
use web_sys::{Document, EventTarget, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

/// The hidden element of an editor, or one of the two shared elements.
#[derive(Clone, PartialEq)]
pub(super) enum TextElement {
    Input(HtmlInputElement),
    TextArea(HtmlTextAreaElement),
}

impl TextElement {
    /// Creates and styles an element; the caller inserts it in the document.
    pub(super) fn create(document: &Document, multiline: bool) -> Option<Self> {
        let element = if multiline {
            let textarea: HtmlTextAreaElement =
                document.create_element("textarea").ok()?.dyn_into().ok()?;
            style(textarea.as_ref());
            Self::TextArea(textarea)
        } else {
            let input: HtmlInputElement = document.create_element("input").ok()?.dyn_into().ok()?;
            style(input.as_ref());
            Self::Input(input)
        };
        Some(element)
    }

    pub(super) fn html(&self) -> &HtmlElement {
        match self {
            Self::Input(element) => element.as_ref(),
            Self::TextArea(element) => element.as_ref(),
        }
    }

    pub(super) const fn is_multiline(&self) -> bool {
        matches!(self, Self::TextArea(_))
    }

    /// The text and selection of the element.
    pub(super) fn read(&self) -> Option<DomText> {
        let (text, start, end) = match self {
            Self::Input(element) => (
                element.value(),
                element.selection_start(),
                element.selection_end(),
            ),
            Self::TextArea(element) => (
                element.value(),
                element.selection_start(),
                element.selection_end(),
            ),
        };
        let (Ok(Some(start)), Ok(Some(end))) = (start, end) else {
            return None;
        };
        Some(DomText {
            text,
            selection: (start as usize, end as usize),
        })
    }

    /// Writes text and selection.
    fn write(&self, text: &DomText) {
        self.write_value(&text.text);
        let (start, end) = (to_u32(text.selection.0), to_u32(text.selection.1));
        let _ = match self {
            Self::Input(element) => element.set_selection_range(start, end),
            Self::TextArea(element) => element.set_selection_range(start, end),
        };
    }

    /// Writes only the text. A selection can move the focus in Safari.
    fn write_value(&self, text: &str) {
        // Writing an equal value would also move the caret.
        match self {
            Self::Input(element) if element.value() != text => element.set_value(text),
            Self::TextArea(element) if element.value() != text => element.set_value(text),
            _ => {}
        }
    }
}

fn style(element: &HtmlElement) {
    // Safari zooms to an input with a smaller font. Some password managers skip
    // elements with an opacity of 0, and Safari draws its own selection from
    // 0.01.
    element.style().set_css_text(
        "position:fixed;top:0;left:0;width:1px;height:1px;padding:0;margin:0;border:0;\
         outline:none;resize:none;overflow:hidden;white-space:pre;opacity:0.005;\
         color:transparent;background:transparent;caret-color:transparent;\
         font-size:16px;pointer-events:none;z-index:-1",
    );
    element.set_tab_index(-1);
    let _ = element.set_attribute("autocomplete", "off");
}

fn to_u32(offset: usize) -> u32 {
    u32::try_from(offset).unwrap_or(u32::MAX)
}

pub(super) type Listener = Closure<dyn FnMut(web_sys::Event)>;

/// One element and what it last got from its editor.
pub(super) struct Mirror {
    pub(super) element: TextElement,
    /// The text that the element and the editor last agreed on.
    pub(super) agreed: DomText,
    hints: Option<SoftKeyboardHints>,
    style: [f64; 4],
    _listeners: Vec<Listener>,
}

impl Mirror {
    /// `editor` is the owner of the element, or `None` for a shared element.
    pub(super) fn new(
        document: &Document,
        shared: &Rc<Shared>,
        multiline: bool,
        editor: Option<Entity>,
    ) -> Option<Self> {
        let element = TextElement::create(document, multiline)?;
        Some(Self {
            _listeners: listen_to_text(&element, shared, editor),
            element,
            agreed: DomText::default(),
            hints: None,
            style: [0.0, 0.0, 1.0, 1.0],
        })
    }

    pub(super) fn write(&mut self, text: DomText) {
        self.element.write(&text);
        self.agreed = text;
    }

    /// Writes the text of an element without the focus.
    pub(super) fn write_value(&mut self, text: DomText) {
        self.element.write_value(&text.text);
        self.agreed = text;
    }

    pub(super) fn write_hints(&mut self, hints: SoftKeyboardHints) {
        if self.hints.replace(hints) == Some(hints) {
            return;
        }
        if let TextElement::Input(input) = &self.element {
            input.set_type(if hints.obscured { "password" } else { "text" });
        }
        let element = self.element.html();
        for (name, value) in [
            ("inputmode", input_mode(hints.input_mode)),
            ("enterkeyhint", enter_key(hints.enter_key)),
            ("autocapitalize", capitalization(hints.capitalization)),
            ("autocorrect", if hints.autocorrect { "on" } else { "off" }),
        ] {
            let _ = if value.is_empty() {
                element.remove_attribute(name)
            } else {
                element.set_attribute(name, value)
            };
        }
    }

    /// Tells the browser which saved value belongs in the element.
    pub(super) fn write_token(&self, token: &str) {
        let element = self.element.html();
        if element.get_attribute("autocomplete").as_deref() != Some(token) {
            for name in ["autocomplete", "name", "id"] {
                let _ = element.set_attribute(name, token);
            }
        }
    }

    /// Left, top, width and height in the viewport.
    pub(super) fn write_rect(&mut self, rect: [f64; 4]) {
        let style = self.element.html().style();
        for (index, name) in ["left", "top", "width", "height"].into_iter().enumerate() {
            if (self.style[index] - rect[index]).abs() > 0.1 {
                let _ = style.set_property(name, &format!("{}px", rect[index]));
                self.style[index] = rect[index];
            }
        }
    }
}

/// Reports what the user does in `element` as events of `editor`.
fn listen_to_text(
    element: &TextElement,
    shared: &Rc<Shared>,
    editor: Option<Entity>,
) -> Vec<Listener> {
    let target: &EventTarget = element.html();
    let mut listeners: Vec<_> = (["input", "compositionend"].into_iter())
        .map(|event| {
            let element = element.clone();
            listen::<web_sys::Event>(target, event, shared, move |shared, event| {
                if event.type_() == "compositionend" {
                    shared.end_composition();
                }
                shared.push_text(&element, editor);
            })
        })
        .collect();
    listeners.push(listen::<web_sys::Event>(
        target,
        "compositionstart",
        shared,
        |shared, _| shared.composing.set(true),
    ));
    listeners.push(listen::<web_sys::CompositionEvent>(
        target,
        "compositionupdate",
        shared,
        |shared, event| {
            shared.composed.replace(event.data().unwrap_or_default());
        },
    ));
    listeners.push(listen::<web_sys::KeyboardEvent>(
        target,
        "keydown",
        shared,
        |shared, event| {
            let (code, key) = match event.key().as_str() {
                "Enter" => (KeyCode::Enter, Key::Enter),
                "Tab" => (KeyCode::Tab, Key::Tab),
                "Escape" => (KeyCode::Escape, Key::Escape),
                _ => return,
            };
            if !event.is_composing() {
                event.prevent_default();
                shared.push(DomEvent::Key(code, key));
            }
        },
    ));
    // Some keyboards report no key for Enter.
    if !element.is_multiline() {
        listeners.push(listen::<web_sys::InputEvent>(
            target,
            "beforeinput",
            shared,
            |shared, event| {
                if event.input_type() == "insertLineBreak" {
                    event.prevent_default();
                    shared.push(DomEvent::Key(KeyCode::Enter, Key::Enter));
                }
            },
        ));
    }
    listeners
}

/// Calls `handler` for each `event`, before the listeners of winit, while the
/// result lives.
#[must_use]
pub(super) fn listen<E: JsCast + 'static>(
    target: &EventTarget,
    event: &str,
    shared: &Rc<Shared>,
    handler: impl Fn(&Shared, &E) + 'static,
) -> Listener {
    let shared = Rc::clone(shared);
    let closure = Listener::new(move |event: web_sys::Event| {
        handler(&shared, event.unchecked_ref());
    });
    let _ = target.add_event_listener_with_callback_and_bool(
        event,
        closure.as_ref().unchecked_ref(),
        true,
    );
    closure
}

const fn input_mode(mode: SoftKeyboardInputMode) -> &'static str {
    match mode {
        SoftKeyboardInputMode::Text | SoftKeyboardInputMode::Multiline => "",
        SoftKeyboardInputMode::None => "none",
        SoftKeyboardInputMode::Number => "numeric",
        SoftKeyboardInputMode::Decimal => "decimal",
        SoftKeyboardInputMode::Tel => "tel",
        SoftKeyboardInputMode::Email => "email",
        SoftKeyboardInputMode::Url => "url",
        SoftKeyboardInputMode::Search => "search",
    }
}

const fn enter_key(key: SoftKeyboardEnterKey) -> &'static str {
    match key {
        SoftKeyboardEnterKey::Default => "",
        SoftKeyboardEnterKey::Done => "done",
        SoftKeyboardEnterKey::Go => "go",
        SoftKeyboardEnterKey::Next => "next",
        SoftKeyboardEnterKey::Previous => "previous",
        SoftKeyboardEnterKey::Search => "search",
        SoftKeyboardEnterKey::Send => "send",
    }
}

const fn capitalization(capitalization: TextCapitalization) -> &'static str {
    match capitalization {
        TextCapitalization::None => "off",
        TextCapitalization::Characters => "characters",
        TextCapitalization::Words => "words",
        TextCapitalization::Sentences => "sentences",
    }
}
