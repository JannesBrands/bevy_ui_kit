//! The browser side of the bridge: the hidden elements and their events.

use super::autofill::{AutofillField, AutofillForm, autofill_form};
use super::composition::{SoftKeyboardComposition, composed_range};
use super::dom_element::{Mirror, TextElement, listen};
use super::dom_form::DomForm;
use super::editing::{DomText, apply_dom_change, editor_text};
use super::{SoftKeyboardActive, SoftKeyboardHints};
use crate::input::forms::FormFieldState;
use crate::input::{AutofillGroup, AutofillHints, AutofillSecret, AutofillSystems};
use bevy::app::{App, PostUpdate, PreUpdate};
use bevy::ecs::entity::Entities;
use bevy::ecs::prelude::*;
use bevy::ecs::system::SystemParam;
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
use web_sys::{Document, HtmlElement};

/// A touch that moves further is a drag.
const TAP_SLOP: f64 = 10.0;
/// The editor of a field gets the focus some frames after the field.
const FOCUS_HANDOVER_FRAMES: u8 = 3;
/// The text, its underline and the caret on the screen follow an edit within
/// so many more frames. An app that waits for events does not start them.
const SETTLE_FRAMES: u8 = 2;
/// The smallest touch target of an editor.
const MIN_TOUCH_TARGET: f64 = 48.0;

/// What the user or the browser did in a hidden element.
pub(super) enum DomEvent {
    /// The entity is the editor of an element in a form.
    Changed(Option<Entity>, DomText),
    Key(KeyCode, Key),
}

/// The state that the event listeners share with the systems.
#[derive(Default)]
pub(super) struct Shared {
    events: RefCell<Vec<DomEvent>>,
    /// Starts a frame. An app that waits for events does not see those of
    /// the hidden element.
    wake: OnceCell<Box<dyn Fn()>>,
    /// Whether an editor has the focus and the user works by touch.
    wanted: Cell<bool>,
    /// The element of the focused editor. The entity is the editor if the
    /// element is in a form.
    current: RefCell<Option<(TextElement, Option<Entity>)>>,
    pub(super) composing: Cell<bool>,
    /// The text of the composition.
    pub(super) composed: RefCell<String>,
    touch: Cell<bool>,
    touch_start: Cell<Option<(f64, f64)>>,
    /// Center and size of the focused editor in the viewport.
    editor_rect: Cell<Option<[f64; 4]>>,
}

impl Shared {
    pub(super) fn end_composition(&self) {
        self.composing.set(false);
        self.composed.take();
    }

    pub(super) fn push(&self, event: DomEvent) {
        self.events.borrow_mut().push(event);
        if let Some(wake) = self.wake.get() {
            wake();
        }
    }

    /// Reports text and selection of `element`.
    pub(super) fn push_text(&self, element: &TextElement, editor: Option<Entity>) {
        if let Some(text) = element.read() {
            self.push(DomEvent::Changed(editor, text));
        }
    }

    /// The current element if it has the focus. The caller can change the
    /// focus, because this does not keep the cell borrowed.
    fn focused(&self, document: &Document) -> Option<(TextElement, Option<Entity>)> {
        let current = self.current.borrow().clone();
        current.filter(|(element, _)| document.active_element().as_ref() == Some(element.html()))
    }
}

struct Bridge {
    document: Document,
    canvas: HtmlElement,
    /// The elements of the fields without autofill hints.
    input: Mirror,
    textarea: Mirror,
    forms: Vec<DomForm>,
    shared: Rc<Shared>,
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
        .add_systems(
            PostUpdate,
            sync_dom_element
                .after(EditableTextSystems)
                .after(AutofillSystems),
        );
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
        let shared = Rc::<Shared>::default();
        let input = Mirror::new(&document, &shared, false, None)?;
        let textarea = Mirror::new(&document, &shared, true, None)?;
        for mirror in [&input, &textarea] {
            body.append_child(mirror.element.html()).ok()?;
        }
        let bridge = Self {
            document,
            canvas,
            input,
            textarea,
            forms: Vec::new(),
            shared,
            editor: None,
            missing_frames: 0,
            settle_frames: 0,
        };
        bridge.listen_to_selection();
        bridge.listen_to_touch(&browser);
        Some(bridge)
    }

    fn listen_to_selection(&self) {
        let document = self.document.clone();
        listen::<web_sys::Event>(
            &self.document,
            "selectionchange",
            &self.shared,
            move |shared, _| {
                if let Some((element, editor)) = shared.focused(&document) {
                    shared.push_text(&element, editor);
                }
            },
        )
        // The bridge lives as long as the page.
        .forget();
    }

    /// Browsers open the keyboard reliably only from a touch listener.
    fn listen_to_touch(&self, browser: &web_sys::Window) {
        let shared = &self.shared;
        listen::<web_sys::PointerEvent>(browser, "pointerdown", shared, |shared, event| {
            shared.touch.set(event.pointer_type() == "touch");
        })
        .forget();
        listen::<web_sys::TouchEvent>(browser, "touchstart", shared, |shared, event| {
            shared.touch_start.set(touch_point(event));
        })
        .forget();
        let document = self.document.clone();
        listen::<web_sys::TouchEvent>(browser, "touchend", shared, move |shared, event| {
            if !shared.wanted.get() {
                return;
            }
            let Some((element, _)) = shared.current.borrow().clone() else {
                return;
            };
            if shared.focused(&document).is_some() {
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
                let _ = element.html().blur();
            }
            focus(element.html());
        })
        .forget();
    }

    fn has_focus(&self) -> bool {
        self.shared.focused(&self.document).is_some()
    }

    /// The element in the form of `editor`, or the shared one in use.
    fn mirror(&mut self, editor: Option<Entity>) -> Option<&mut Mirror> {
        if editor.is_some() {
            return (self.forms.iter_mut())
                .flat_map(|form| &mut form.fields)
                .find(|own| Some(own.field.editor) == editor)
                .map(|own| &mut own.mirror);
        }
        let multiline = match &*self.shared.current.borrow() {
            Some((element, None)) => element.is_multiline(),
            _ => return None,
        };
        Some(if multiline {
            &mut self.textarea
        } else {
            &mut self.input
        })
    }

    fn field(&self, editor: Entity) -> Option<AutofillField> {
        (self.forms.iter().flat_map(|form| &form.fields))
            .find(|own| own.field.editor == editor)
            .map(|own| own.field)
    }

    /// Selects the element of `editor`.
    fn open(&mut self, editor: Entity, multiline: bool, form: Option<&(AutofillForm, Vec<bool>)>) {
        if let Some((form, multiline)) = form {
            if !self.forms.iter().any(|own| own.id == form.id) {
                self.forms
                    .extend(DomForm::new(&self.document, &self.shared, form.id));
            }
            let fields: Vec<_> = (form.fields.iter().copied())
                .zip(multiline.iter().copied())
                .collect();
            for own in &mut self.forms {
                if own.id == form.id {
                    own.set_fields(&self.document, &self.shared, &fields);
                } else {
                    // The app can move a field to another group.
                    own.retain(|own| !form.fields.contains(&own.field));
                }
            }
        } else {
            // The app can remove the hints.
            for own in &mut self.forms {
                own.retain(|own| own.field.editor != editor);
            }
        }
        let own = self.field(editor).map(|field| field.editor);
        let element = match self.mirror(own).filter(|_| own.is_some()) {
            Some(mirror) => mirror.element.clone(),
            None if multiline => self.textarea.element.clone(),
            None => self.input.element.clone(),
        };
        self.shared.current.replace(Some((element, own)));
        self.shared.end_composition();
    }

    /// Removes the elements of despawned fields and sends the forms of
    /// despawned groups.
    fn remove_despawned(&mut self, entities: &Entities) {
        let had_focus = self.has_focus();
        self.forms.retain_mut(|form| {
            if !entities.contains(form.id) {
                form.submit();
                return false;
            }
            form.retain(|own| entities.contains(own.field.editor));
            true
        });
        if had_focus && !self.has_focus() {
            // The keyboard stays open until the next field gets the focus.
            let element = self.input.element.clone();
            focus(element.html());
            self.shared.current.replace(Some((element, None)));
        }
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
        // The browser can still fill the forms.
        (self.shared.events.borrow_mut())
            .retain(|event| matches!(event, DomEvent::Changed(Some(_), _)));
        self.editor = None;
    }

    /// Moves the elements to their fields, where the browser shows suggestions.
    /// The shared elements follow the caret.
    fn write_positions(&mut self, window: &Window, fields: &Fields, focused: NodeData) {
        let canvas = self.canvas.get_bounding_client_rect();
        let scale = f64::from(window.scale_factor());
        // Center and size.
        let rect = |(node, transform): (&ComputedNode, &UiGlobalTransform)| {
            [
                f64::from(transform.translation.x) / scale + canvas.left(),
                f64::from(transform.translation.y) / scale + canvas.top(),
                f64::from(node.size().x) / scale,
                f64::from(node.size().y) / scale,
            ]
        };
        self.shared
            .editor_rect
            .set(focused.map(rect).map(|[x, y, width, height]| {
                [
                    x,
                    y,
                    width.max(MIN_TOUCH_TARGET),
                    height.max(MIN_TOUCH_TARGET),
                ]
            }));
        if self.shared.composing.get() {
            return;
        }
        for own in self.forms.iter_mut().flat_map(|form| &mut form.fields) {
            let node = (fields.editors.get(own.field.editor).ok()).and_then(|editor| editor.node);
            if let Some([x, y, width, height]) = node.map(rect) {
                (own.mirror).write_rect([x - width / 2.0, y - height / 2.0, width, height]);
            }
        }
        let left = canvas.left() + f64::from(window.ime_position.x);
        let top = canvas.top() + f64::from(window.ime_position.y);
        for mirror in [&mut self.input, &mut self.textarea] {
            mirror.write_rect([left, top, 1.0, 1.0]);
        }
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
                DomEvent::Changed(own, text) => {
                    let secret = own.and_then(|editor| bridge.field(editor)).is_some_and(
                        |AutofillField { root, .. }| world.get::<AutofillSecret>(root).is_some(),
                    );
                    if let Some(editor) = own.or(bridge.editor)
                        && let Some(mirror) = bridge.mirror(own)
                        && text != mirror.agreed
                    {
                        if is_editable(world, editor) {
                            apply_dom_change(world, editor, &mirror.agreed, &text, secret);
                        }
                        // The element gets the text of the editor back if the
                        // editor did not take all of it.
                        mirror.agreed = text;
                    }
                }
                DomEvent::Key(key_code, key) => write_key(world, window, key_code, &key),
            }
        }
    }
    world.non_send_mut::<BridgeSlot>().0 = Some(bridge);
}

fn is_editable(world: &World, editor: Entity) -> bool {
    world.get::<EditableText>(editor).is_some()
        && world.get::<TextReadWriteMode>(editor) != Some(&TextReadWriteMode::ReadOnly)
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

type NodeData<'a> = Option<(&'a ComputedNode, &'a UiGlobalTransform)>;

#[derive(bevy::ecs::query::QueryData)]
struct Editor {
    entity: Entity,
    text: &'static EditableText,
    hints: Option<&'static SoftKeyboardHints>,
    mode: Option<&'static TextReadWriteMode>,
    form_field: Option<&'static FormFieldState>,
    node: Option<(&'static ComputedNode, &'static UiGlobalTransform)>,
}

impl EditorItem<'_, '_> {
    fn hints(&self) -> SoftKeyboardHints {
        let mut hints = self.hints.copied().unwrap_or_default();
        hints.obscured |= self.form_field.is_some_and(|field| field.masked);
        hints
    }
}

#[derive(SystemParam)]
struct Fields<'w, 's> {
    editors: Query<'w, 's, Editor>,
    parents: Query<'w, 's, &'static ChildOf>,
    children: Query<'w, 's, &'static Children>,
    hints: Query<'w, 's, &'static AutofillHints>,
    groups: Query<'w, 's, (), With<AutofillGroup>>,
    texts: Query<'w, 's, (), With<EditableText>>,
    secrets: Query<'w, 's, &'static AutofillSecret>,
    entities: &'w Entities,
}

impl Fields<'_, '_> {
    fn secret(&self, field: AutofillField) -> Option<&str> {
        self.secrets.get(field.root).ok().map(AutofillSecret::text)
    }

    /// The form of `editor`, and which of its fields have more than one line.
    fn form(&self, editor: Entity) -> Option<(AutofillForm, Vec<bool>)> {
        let mut form = autofill_form(
            editor,
            &self.parents,
            &self.children,
            &self.hints,
            &self.groups,
            &self.texts,
        )?;
        // Without the real text, the browser would save the mask characters.
        form.fields.retain(|field| {
            (self.editors.get(field.editor))
                .is_ok_and(|editor| !editor.hints().obscured || self.secret(*field).is_some())
        });
        if form.fields.is_empty() {
            return None;
        }
        let multiline = (form.fields.iter())
            .map(|field| {
                (self.editors.get(field.editor)).is_ok_and(|editor| editor.text.allow_newlines)
            })
            .collect();
        Some((form, multiline))
    }

    /// Brings the elements without the focus in step with their fields.
    fn sync_forms(&self, bridge: &mut Bridge, focused: Option<Entity>) {
        for own in bridge.forms.iter_mut().flat_map(|form| &mut form.fields) {
            let Ok(editor) = self.editors.get(own.field.editor) else {
                continue;
            };
            let secret = self.secret(own.field);
            if editor.hints().obscured && secret.is_none() {
                continue;
            }
            own.mirror.write_hints(editor.hints());
            if let Some(hint) = (self.hints.get(own.field.root).ok()).and_then(|own| own.0.first())
            {
                own.mirror.write_token(hint.html_token());
            }
            if focused != Some(editor.entity) && editor.text.pending_edits.is_empty() {
                let text = editor_text(editor.text, secret);
                if text.text != own.mirror.agreed.text {
                    own.mirror.write_value(text);
                }
            }
        }
    }
}

/// Editor to element: follows the focus, the text and the hints.
fn sync_dom_element(
    mut slot: NonSendMut<BridgeSlot>,
    mut active: ResMut<SoftKeyboardActive>,
    mut composition: ResMut<SoftKeyboardComposition>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    input_focus: Res<InputFocus>,
    fields: Fields,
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
    bridge.remove_despawned(fields.entities);
    let focused = (input_focus.get())
        .and_then(|entity| fields.editors.get(entity).ok())
        .filter(|editor| editor.mode != Some(&TextReadWriteMode::ReadOnly))
        .filter(|_| bridge.shared.touch.get());
    let Some(editor) = focused else {
        fields.sync_forms(bridge, None);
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

    let entity = editor.entity;
    let multiline = editor.text.allow_newlines;
    let is_open = bridge.editor == Some(entity)
        && (bridge.shared.current.borrow().as_ref())
            .is_some_and(|(element, _)| element.is_multiline() == multiline);
    if !is_open {
        bridge.open(entity, multiline, fields.form(entity).as_ref());
    }
    fields.sync_forms(bridge, Some(entity));
    let own = bridge.field(entity);
    let secret = own.and_then(|field| fields.secret(field));
    let text = editor_text(editor.text, secret);
    let composing = bridge.shared.composing.get();
    let Some(mirror) = bridge.mirror(own.map(|field| field.editor)) else {
        return;
    };
    mirror.write_hints(editor.hints());
    // A password gets its caret back one frame after an edit. A new selection
    // would end the composition.
    if !is_open
        || (editor.text.pending_edits.is_empty()
            && text != mirror.agreed
            && (!composing || text.text != mirror.agreed.text))
    {
        mirror.write(text);
    }
    let agreed = mirror.agreed.clone();
    if !is_open {
        if bridge.editor.replace(entity).is_none() {
            bridge.keep_canvas_unfocused();
        }
        if let Some(mirror) = bridge.mirror(own.map(|field| field.editor)) {
            focus(mirror.element.html());
        }
        bridge.shared.wanted.set(true);
    }
    let start = (composition.0.as_ref())
        .filter(|(editor, _)| *editor == entity)
        .map(|(_, bytes)| bytes.start);
    // The place of the text is not known between the mask characters.
    let bytes = (secret.is_none())
        .then(|| composed_range(&agreed, &bridge.shared.composed.borrow(), start))
        .flatten();
    composition.set_if_neq(SoftKeyboardComposition(bytes.map(|bytes| (entity, bytes))));
    bridge.write_positions(&window, &fields, editor.node);
    if bridge.has_focus() {
        active.set_if_neq(SoftKeyboardActive(true));
    }
}
