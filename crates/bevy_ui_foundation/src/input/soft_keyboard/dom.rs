//! The browser side of the bridge: the hidden elements and their events.

use super::composition::{SoftKeyboardComposition, composed_range};
use super::editing::{DomText, apply_dom_change, editor_text};
use super::{SoftKeyboardActive, SoftKeyboardEnterKey, SoftKeyboardHints, SoftKeyboardInputMode};
use crate::TextCapitalization;
use crate::input::forms::FormFieldState;
use bevy::app::{App, PostUpdate, PreUpdate};
use bevy::ecs::prelude::*;
use bevy::input::keyboard::{Key, KeyCode, KeyboardInput};
use bevy::input::{ButtonState, InputSystems};
use bevy::input_focus::{InputFocus, InputFocusSystems};
use bevy::text::{EditableText, EditableTextSystems, TextReadWriteMode};
use bevy::ui::{ComputedNode, UiGlobalTransform};
use bevy::window::{PrimaryWindow, RequestRedraw, Window};
use bevy_winit::{EventLoopProxyWrapper, WinitUserEvent};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Document, EventTarget, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

/// A touch that moves further is a drag.
const TAP_SLOP: f64 = 10.0;
/// The editor of a field gets the focus some frames after the field.
const FOCUS_HANDOVER_FRAMES: u8 = 3;
/// The text, its underline and the caret on the screen follow an edit within
/// so many more frames. An app that waits for events does not start them.
const SETTLE_FRAMES: u8 = 2;
/// The smallest touch target of an editor.
const MIN_TOUCH_TARGET: f64 = 48.0;

/// What the user did in the hidden element.
enum DomEvent {
    Changed(DomText),
    Key(KeyCode, Key),
}

/// The state that the event listeners share with the systems.
#[derive(Default)]
struct Shared {
    events: RefCell<Vec<DomEvent>>,
    /// Starts a frame. An app that waits for events does not see those of
    /// the hidden element.
    wake: OnceCell<Box<dyn Fn()>>,
    /// Whether an editor has the focus and the user works by touch.
    wanted: Cell<bool>,
    multiline: Cell<bool>,
    composing: Cell<bool>,
    /// The text of the composition.
    composed: RefCell<String>,
    touch: Cell<bool>,
    touch_start: Cell<Option<(f64, f64)>>,
    /// Center and size of the focused editor in the viewport.
    editor_rect: Cell<Option<[f64; 4]>>,
}

impl Shared {
    fn end_composition(&self) {
        self.composing.set(false);
        self.composed.take();
    }

    fn push(&self, event: DomEvent) {
        self.events.borrow_mut().push(event);
        if let Some(wake) = self.wake.get() {
            wake();
        }
    }
}

struct Bridge {
    document: Document,
    canvas: HtmlElement,
    input: HtmlInputElement,
    textarea: HtmlTextAreaElement,
    shared: Rc<Shared>,
    /// The text that the element and the editor last agreed on.
    agreed: DomText,
    hints: Option<SoftKeyboardHints>,
    position: Option<(f64, f64)>,
    editor: Option<Entity>,
    missing_frames: u8,
    settle_frames: u8,
}

/// `None` until the document has the canvas.
#[derive(Default)]
struct BridgeSlot(Option<Bridge>);

pub(super) fn register(app: &mut App) {
    app.init_non_send::<BridgeSlot>()
        .add_systems(
            PreUpdate,
            apply_dom_events
                .after(InputSystems)
                .before(InputFocusSystems::Dispatch),
        )
        .add_systems(PostUpdate, sync_dom_element.after(EditableTextSystems));
}

/// Calls `handler` for each `event`, before the listeners of winit.
fn listen<E: JsCast + 'static>(
    target: &EventTarget,
    event: &str,
    shared: &Rc<Shared>,
    handler: impl Fn(&Shared, &E) + 'static,
) {
    let shared = Rc::clone(shared);
    let closure = Closure::<dyn FnMut(web_sys::Event)>::new(move |event: web_sys::Event| {
        handler(&shared, event.unchecked_ref());
    });
    let _ = target.add_event_listener_with_callback_and_bool(
        event,
        closure.as_ref().unchecked_ref(),
        true,
    );
    // The bridge lives as long as the page.
    closure.forget();
}

fn touch_point(event: &web_sys::TouchEvent) -> Option<(f64, f64)> {
    let touch = event.changed_touches().get(0)?;
    Some((f64::from(touch.client_x()), f64::from(touch.client_y())))
}

fn focus(element: &HtmlElement) {
    let options = web_sys::FocusOptions::new();
    options.set_prevent_scroll(true);
    let _ = element.focus_with_options(&options);
}

impl Bridge {
    fn new(window: &Window) -> Option<Self> {
        let browser = web_sys::window()?;
        let document = browser.document()?;
        let body = document.body()?;
        let selector = window
            .canvas
            .as_deref()
            .unwrap_or("canvas[data-raw-handle]");
        let canvas = document.query_selector(selector).ok()??.dyn_into().ok()?;
        let input: HtmlInputElement = document.create_element("input").ok()?.dyn_into().ok()?;
        let textarea: HtmlTextAreaElement =
            document.create_element("textarea").ok()?.dyn_into().ok()?;
        for element in [input.as_ref() as &HtmlElement, textarea.as_ref()] {
            // Safari zooms to an input with a smaller font.
            element.style().set_css_text(
                "position:fixed;top:0;left:0;width:1px;height:1px;padding:0;margin:0;border:0;\
                 outline:none;resize:none;overflow:hidden;white-space:pre;opacity:0;\
                 color:transparent;background:transparent;caret-color:transparent;\
                 font-size:16px;pointer-events:none;z-index:-1",
            );
            element.set_tab_index(-1);
            let _ = element.set_attribute("autocomplete", "off");
            body.append_child(element).ok()?;
        }
        let bridge = Self {
            document,
            canvas,
            input,
            textarea,
            shared: Rc::default(),
            agreed: DomText::default(),
            hints: None,
            position: None,
            editor: None,
            missing_frames: 0,
            settle_frames: 0,
        };
        bridge.listen_to_text();
        bridge.listen_to_touch(&browser);
        Some(bridge)
    }

    fn listen_to_text(&self) {
        let shared = &self.shared;
        for element in [self.input.as_ref() as &EventTarget, self.textarea.as_ref()] {
            for event in ["input", "compositionend"] {
                let (input, textarea) = (self.input.clone(), self.textarea.clone());
                listen::<web_sys::Event>(element, event, shared, move |shared, event| {
                    if event.type_() == "compositionend" {
                        shared.end_composition();
                    }
                    push_text(shared, &input, &textarea);
                });
            }
            listen::<web_sys::Event>(element, "compositionstart", shared, |shared, _| {
                shared.composing.set(true);
            });
            listen::<web_sys::CompositionEvent>(
                element,
                "compositionupdate",
                shared,
                |shared, event| {
                    shared.composed.replace(event.data().unwrap_or_default());
                },
            );
            listen::<web_sys::KeyboardEvent>(element, "keydown", shared, |shared, event| {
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
            });
        }
        // Some keyboards report no key for Enter.
        listen::<web_sys::InputEvent>(&self.input, "beforeinput", shared, |shared, event| {
            if event.input_type() == "insertLineBreak" {
                event.prevent_default();
                shared.push(DomEvent::Key(KeyCode::Enter, Key::Enter));
            }
        });
        let (document, input, textarea) = (
            self.document.clone(),
            self.input.clone(),
            self.textarea.clone(),
        );
        listen::<web_sys::Event>(
            &self.document,
            "selectionchange",
            shared,
            move |shared, _| {
                let active = document.active_element();
                if active.as_ref() == Some(input.as_ref())
                    || active.as_ref() == Some(textarea.as_ref())
                {
                    push_text(shared, &input, &textarea);
                }
            },
        );
    }

    /// Browsers open the keyboard reliably only from a touch listener.
    fn listen_to_touch(&self, browser: &web_sys::Window) {
        let shared = &self.shared;
        listen::<web_sys::PointerEvent>(browser, "pointerdown", shared, |shared, event| {
            shared.touch.set(event.pointer_type() == "touch");
        });
        listen::<web_sys::TouchEvent>(browser, "touchstart", shared, |shared, event| {
            shared.touch_start.set(touch_point(event));
        });
        let (document, input, textarea) = (
            self.document.clone(),
            self.input.clone(),
            self.textarea.clone(),
        );
        listen::<web_sys::TouchEvent>(browser, "touchend", shared, move |shared, event| {
            if !shared.wanted.get() {
                return;
            }
            let element: &HtmlElement = if shared.multiline.get() {
                textarea.as_ref()
            } else {
                input.as_ref()
            };
            if document.active_element().as_ref() == Some(element.as_ref()) {
                // The user can close the keyboard without a blur. A tap on
                // the editor opens it again.
                let (Some((x, y)), Some(start), Some([left, top, width, height])) = (
                    touch_point(event),
                    shared.touch_start.get(),
                    shared.editor_rect.get(),
                ) else {
                    return;
                };
                let tap = (x - start.0).hypot(y - start.1) <= TAP_SLOP;
                let inside = (x - left).abs() <= width / 2.0 && (y - top).abs() <= height / 2.0;
                if !tap || !inside || shared.composing.get() {
                    return;
                }
                let _ = element.blur();
            }
            focus(element);
        });
    }

    fn element(&self) -> &HtmlElement {
        if self.shared.multiline.get() {
            self.textarea.as_ref()
        } else {
            self.input.as_ref()
        }
    }

    fn has_focus(&self) -> bool {
        self.document.active_element().as_ref() == Some(self.element().as_ref())
    }

    /// Whether the app has the focus although the canvas has not.
    ///
    /// This is also true until winit reports that the canvas has it again.
    fn is_active(&self, was_active: bool, window_focused: bool) -> bool {
        let handover = was_active
            && !window_focused
            && self.document.active_element().as_ref() == Some(self.canvas.as_ref());
        self.document.has_focus().unwrap_or(false) && (self.has_focus() || handover)
    }

    /// Winit focuses the canvas on each press. That would close the keyboard.
    fn keep_canvas_unfocused(&self) {
        let nothing = Closure::<dyn FnMut()>::new(|| {}).into_js_value();
        let _ = js_sys::Reflect::set(&self.canvas, &JsValue::from_str("focus"), &nothing);
    }

    fn close(&mut self) {
        let _ = js_sys::Reflect::delete_property(&self.canvas, &JsValue::from_str("focus"));
        if self.has_focus() {
            focus(&self.canvas);
        }
        self.shared.wanted.set(false);
        self.shared.end_composition();
        self.shared.events.borrow_mut().clear();
        self.editor = None;
    }

    fn write_text(&mut self, text: DomText) {
        let (start, end) = (to_u32(text.selection.0), to_u32(text.selection.1));
        // Writing an equal value would also move the caret.
        if self.shared.multiline.get() {
            if self.textarea.value() != text.text {
                self.textarea.set_value(&text.text);
            }
            let _ = self.textarea.set_selection_range(start, end);
        } else {
            if self.input.value() != text.text {
                self.input.set_value(&text.text);
            }
            let _ = self.input.set_selection_range(start, end);
        }
        self.agreed = text;
    }

    fn write_hints(&mut self, hints: SoftKeyboardHints) {
        if self.hints.replace(hints) == Some(hints) {
            return;
        }
        let element = self.element();
        if !self.shared.multiline.get() {
            self.input
                .set_type(if hints.obscured { "password" } else { "text" });
        }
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

    /// The browser scrolls to the element and shows suggestions next to it.
    fn write_position(
        &mut self,
        window: &Window,
        node: Option<(&ComputedNode, &UiGlobalTransform)>,
    ) {
        let canvas = self.canvas.get_bounding_client_rect();
        let scale = f64::from(window.scale_factor());
        self.shared.editor_rect.set(node.map(|(node, transform)| {
            [
                f64::from(transform.translation.x) / scale + canvas.left(),
                f64::from(transform.translation.y) / scale + canvas.top(),
                (f64::from(node.size().x) / scale).max(MIN_TOUCH_TARGET),
                (f64::from(node.size().y) / scale).max(MIN_TOUCH_TARGET),
            ]
        }));
        let position = (
            canvas.left() + f64::from(window.ime_position.x),
            canvas.top() + f64::from(window.ime_position.y),
        );
        if self.shared.composing.get() || self.position == Some(position) {
            return;
        }
        self.position = Some(position);
        for element in [self.input.as_ref() as &HtmlElement, self.textarea.as_ref()] {
            let style = element.style();
            let _ = style.set_property("left", &format!("{}px", position.0));
            let _ = style.set_property("top", &format!("{}px", position.1));
        }
    }
}

fn to_u32(offset: usize) -> u32 {
    u32::try_from(offset).unwrap_or(u32::MAX)
}

/// Records text and selection of the element that is in use.
fn push_text(shared: &Shared, input: &HtmlInputElement, textarea: &HtmlTextAreaElement) {
    let (text, start, end) = if shared.multiline.get() {
        (
            textarea.value(),
            textarea.selection_start(),
            textarea.selection_end(),
        )
    } else {
        (
            input.value(),
            input.selection_start(),
            input.selection_end(),
        )
    };
    if let (Ok(Some(start)), Ok(Some(end))) = (start, end) {
        let selection = (start as usize, end as usize);
        let text = DomText { text, selection };
        shared.push(DomEvent::Changed(text));
    }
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

/// Element to editor: applies what the user did since the last frame.
fn apply_dom_events(world: &mut World) {
    // The edits need the world, so the bridge leaves it meanwhile.
    let Some(mut bridge) = world.non_send_mut::<BridgeSlot>().0.take() else {
        return;
    };
    let mut windows = world.query_filtered::<(Entity, &Window), With<PrimaryWindow>>();
    if let Ok((window, focused)) = windows
        .single(world)
        .map(|(id, window)| (id, window.focused))
    {
        let mut active = world.resource_mut::<SoftKeyboardActive>();
        let is_active = bridge.is_active(active.0, focused);
        active.set_if_neq(SoftKeyboardActive(is_active));
        if let Some(editor) = bridge.editor {
            let events = bridge.shared.events.take();
            bridge.settle_frames = if events.is_empty() {
                bridge.settle_frames.saturating_sub(1)
            } else {
                SETTLE_FRAMES
            };
            if bridge.settle_frames > 0 {
                world.write_message(RequestRedraw);
            }
            for event in events {
                match event {
                    DomEvent::Changed(text) if text != bridge.agreed => {
                        apply_dom_change(world, editor, &bridge.agreed, &text, false);
                        bridge.agreed = text;
                    }
                    DomEvent::Changed(_) => {}
                    DomEvent::Key(key_code, key) => write_key(world, window, key_code, &key),
                }
            }
        }
    }
    world.non_send_mut::<BridgeSlot>().0 = Some(bridge);
}

fn write_key(world: &mut World, window: Entity, key_code: KeyCode, key: &Key) {
    for state in [ButtonState::Pressed, ButtonState::Released] {
        world.write_message(KeyboardInput {
            key_code,
            logical_key: key.clone(),
            state,
            text: None,
            repeat: false,
            window,
        });
    }
}

type EditorData = (
    Entity,
    &'static EditableText,
    Option<&'static SoftKeyboardHints>,
    Option<&'static TextReadWriteMode>,
    Option<&'static FormFieldState>,
    Option<(&'static ComputedNode, &'static UiGlobalTransform)>,
);

/// Editor to element: follows the focus, the text and the hints.
fn sync_dom_element(
    mut slot: NonSendMut<BridgeSlot>,
    mut active: ResMut<SoftKeyboardActive>,
    mut composition: ResMut<SoftKeyboardComposition>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    input_focus: Res<InputFocus>,
    editors: Query<EditorData>,
    event_loop: Option<Res<EventLoopProxyWrapper>>,
) {
    let Some(window) = window else {
        return;
    };
    if slot.0.is_none() {
        slot.0 = Bridge::new(&window);
        if let (Some(bridge), Some(event_loop)) = (&slot.0, event_loop) {
            let event_loop = (*event_loop).clone();
            let _ = bridge.shared.wake.set(Box::new(move || {
                // This fails only after the end of the app.
                let _ = event_loop.send_event(WinitUserEvent::WakeUp);
            }));
        }
    }
    let Some(bridge) = slot.0.as_mut() else {
        return;
    };
    let focused = input_focus
        .get()
        .and_then(|entity| editors.get(entity).ok())
        .filter(|(_, _, _, mode, ..)| !matches!(mode, Some(TextReadWriteMode::ReadOnly)));
    let Some((entity, editable, hints, _, form_field, node)) =
        focused.filter(|_| bridge.shared.touch.get())
    else {
        if bridge.editor.is_some() {
            bridge.missing_frames += 1;
            if !bridge.shared.touch.get() || bridge.missing_frames > FOCUS_HANDOVER_FRAMES {
                bridge.close();
            }
        }
        composition.set_if_neq(SoftKeyboardComposition(None));
        return;
    };
    bridge.missing_frames = 0;

    let mut hints = hints.copied().unwrap_or_default();
    hints.obscured |= form_field.is_some_and(|field| field.masked);
    if bridge.shared.multiline.replace(editable.allow_newlines) != editable.allow_newlines {
        bridge.hints = None;
        bridge.editor = None;
    }
    bridge.write_hints(hints);
    let text = editor_text(editable, None);
    if bridge.editor != Some(entity) {
        bridge.shared.end_composition();
        bridge.write_text(text);
        if bridge.editor.replace(entity).is_none() {
            bridge.keep_canvas_unfocused();
        }
        focus(bridge.element());
        bridge.shared.wanted.set(true);
    } else if text != bridge.agreed
        // A new selection would end the composition.
        && (!bridge.shared.composing.get() || text.text != bridge.agreed.text)
    {
        bridge.write_text(text);
    }
    let start = (composition.0.as_ref())
        .filter(|(editor, _)| *editor == entity)
        .map(|(_, bytes)| bytes.start);
    let bytes = composed_range(&bridge.agreed, &bridge.shared.composed.borrow(), start);
    composition.set_if_neq(SoftKeyboardComposition(bytes.map(|bytes| (entity, bytes))));
    bridge.write_position(&window, node);
    if bridge.has_focus() {
        active.set_if_neq(SoftKeyboardActive(true));
    }
}
