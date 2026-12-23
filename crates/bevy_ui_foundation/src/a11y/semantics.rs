//! Foundation semantics surface.
//!
//! [`SemanticsProperties`], the [`Semantics`] and [`MergeSemantics`]
//! builders, the action-request events the dispatch in
//! [`crate::a11y::handle_accessibility_action_requests`] emits, the
//! AccessKit sync systems, and the [`announce`] helper.
//!
//! This mirrors the subset of Flutter's `SemanticsProperties` tree
//! (`src/semantics/semantics.dart`) and `MergeSemantics`
//! (`src/widgets/basic.dart`) that AccessKit can carry: a role, labels, a
//! value, the disabled/checked/toggled/selected/expanded flags, slider
//! and text-field markers, and a live-region politeness.
//!
//! WP-28-1/SEM-04 adds the remaining Flutter fields: portable
//! role-forcing flags (`button`, `header`, `image`, `obscured`,
//! `multiline`, `input_type`), `identifier` (AccessKit `author_id`),
//! and `on_tap_hint` / `on_long_press_hint`.
//!
//! The non-carrier fields (keyboard key, route scope/name, traversal
//! ids, sort key, increased/decreased values, attributed strings) are
//! documented data-only in [`crate::a11y::semantics_fields`].
//!
//! The WP-16 sync layer
//! ([`crate::a11y::sync_excluded_semantics_system`],
//! [`crate::a11y::sync_blocked_semantics_system`],
//! [`crate::a11y::sync_merged_semantics_system`]) additionally models:
//!
//! * `ExcludeSemantics`/`BlockSemantics` toggles.
//! * Properties-level merge (including `container: false` upward
//!   annotation merge).
//! * Bounds and text-direction publication.
//! * Text selection.
//! * The [`announce`] TTL override.
//!
//! Platform semantics events (focus feedback,
//! `didGainAccessibilityFocus`) have no AccessKit 0.24 carrier and are
//! deliberately not modelled.

use super::semantics_fields::{AttributedString, SemanticsInputType, SemanticsSortKey};
use crate::core::{AnyUiElement, IntoUiElement, ParentElement, Styled, UiStyle};
use accesskit::{
    Action, CustomAction, Invalid, Live, Node, NodeId, Role, ScrollHint, TextDirection, Toggled,
};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::lifecycle::HookContext;
use bevy::ecs::system::Commands;
use bevy::ecs::world::DeferredWorld;
use bevy_a11y::{AccessibilityNode, AccessibilityRequested};

/// Semantics metadata attached to an entity and synced onto its AccessKit
/// node by [`crate::a11y::sync_semantics_properties_system`].
///
/// The `slider`, `text_field`, `button`, `header`, `image`, `obscured`,
/// `multiline`, and `input_type` markers mirror Flutter's semantics
/// flags/input type: when set they force the matching AccessKit role
/// (`effective_role` documents the precedence), because AccessKit
/// carries the distinction as the role rather than as flags.
///
/// [`Self::checked`] and [`Self::toggled`] map onto AccessKit's tri-state
/// `Toggled` (Flutter's `checked` plus `mixed`, and the separate
/// switch/toggle-button `toggled` flag).
///
/// The `identifier`, the action-hint overrides, and the documented
/// data-only fields (keyboard key, route flags, traversal ids, sort
/// key, increased/decreased and attributed values) complete the
/// WP-28-1/SEM-04 surface.
///
/// Direct field assignment is supported (like `Md3A11yMeta` in
/// `bevy_ui_material`); the fluent setters cover the common cases.
///
/// The sync system only rewrites the node when the computed node
/// actually differs, and it preserves a pre-existing hidden marker
/// (set by `ExcludeSemantics`/`MergeSemantics`/`Offstage`) so excluded
/// subtrees stay excluded across property changes.
///
/// Removing these properties removes the synced `AccessibilityNode`
/// with them (an `on_remove` hook; a `Button`'s required node is
/// re-inserted by Bevy and belongs to the button again).
#[derive(Component, Debug, Clone, PartialEq)]
#[component(on_remove = remove_accessibility_node)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "disabled/selected/slider/text_field/container/explicit_child_nodes/exclude_semantics/block_user_actions are independent AccessKit/Flutter flags mirroring SemanticsProperties state; grouping them into enums would break direct field assignment downstream"
)]
pub struct SemanticsProperties {
    /// AccessKit role of the node (see [`Self::with_slider`] /
    /// [`Self::with_text_field`] for the flag overrides).
    pub role: Role,
    /// Accessible name; empty strings are dropped at sync time.
    pub label: Option<String>,
    /// Supplementary description or hint; empty strings are dropped.
    pub description: Option<String>,
    /// Textual value of the control (for example a picker's formatted
    /// value); empty strings are dropped.
    pub value: Option<String>,
    /// Current numeric value of a ranged control (slider, progress bar).
    ///
    /// Non-finite values are dropped at sync time.
    pub numeric_value: Option<f64>,
    /// Lower bound of a ranged control; non-finite values are dropped and
    /// inverted bounds are swapped.
    pub numeric_min: Option<f64>,
    /// Upper bound of a ranged control; non-finite values are dropped and
    /// inverted bounds are swapped.
    pub numeric_max: Option<f64>,
    /// Whether the control disallows input; `Some(true)` marks the node
    /// disabled and `Some(false)`/`None` leave it enabled (AccessKit
    /// carries disabled as a presence flag, so explicit-false and unset
    /// are observationally identical there).
    ///
    /// Advertised actions are withheld from disabled nodes except
    /// `ScrollIntoView` (Flutter's `showOnScreen` is not enabled-gated,
    /// `semantics.dart`).
    pub disabled: Option<bool>,
    /// Tri-state checked value for checkboxes, switches, and toggle
    /// buttons; `None` omits the property entirely.
    pub checked: Option<Toggled>,
    /// Whether the control is the selected item of its set; `None`
    /// omits the property, `Some(false)` publishes an explicit
    /// not-selected state (Flutter `selected: bool?` plus
    /// `inMutuallyExclusiveGroup` members, which always expose a value).
    pub selected: Option<bool>,
    /// Expanded state for disclosures, menus, and combo boxes; `None`
    /// omits the property and the expand/collapse actions.
    pub expanded: Option<bool>,
    /// Live-region politeness for announcements on this node; `None`
    /// keeps the node outside the live-region protocol.
    pub live: Option<Live>,
    /// Heading level (Flutter `headingLevel`, conventionally `1..=6`);
    /// mapped to AccessKit `set_level`. `None` omits the property.
    pub heading_level: Option<usize>,
    /// Link target URL (Flutter `linkUrl`); mapped to AccessKit
    /// `set_url`. Empty strings are dropped at sync time.
    pub link_url: Option<String>,
    /// Whether a text input is read-only (Flutter `readOnly: bool?`);
    /// `Some(true)` publishes AccessKit `set_read_only`, anything else
    /// clears it.
    pub read_only: Option<bool>,
    /// Tooltip text (Flutter `tooltip`); mapped to AccessKit
    /// `set_tooltip`. Distinct from [`Self::description`]: a tooltip is
    /// the hover/long-press text, not the node's description. Empty
    /// strings are dropped at sync time.
    pub tooltip: Option<String>,
    /// Whether providing a value is required (Flutter `isRequired`);
    /// `Some(true)` publishes AccessKit `set_required`.
    pub required: Option<bool>,
    /// Validation state (Flutter `validationResult`); mapped to
    /// AccessKit `set_invalid`. `None` clears the property, so a valid
    /// or unvalidated field publishes nothing (Flutter's `none`).
    pub invalid: Option<Invalid>,
    /// IETF language tag for the node (Flutter `locale`); mapped to
    /// AccessKit `set_language`. Empty strings are dropped at sync time.
    pub language: Option<String>,
    /// Nodes this node controls (Flutter `controlsNodes`, the
    /// `aria-controls` relation); mapped to AccessKit `set_controls`.
    /// An empty vec omits the property.
    pub controls: Vec<NodeId>,
    /// Brief hint about the result of acting on the node (Flutter
    /// `hint`); kept distinct from [`Self::description`] (Flutter's
    /// `hint` vs `label`/`value` description text).
    ///
    /// AccessKit 0.24 has no dedicated hint carrier, so this maps to
    /// `set_state_description` — a documented deviation: assistive
    /// technologies that honour state descriptions speak it in the
    /// hint slot, others ignore it. Empty strings are dropped.
    pub hint: Option<String>,
    /// Whether the control belongs to a mutually-exclusive selection
    /// group (Flutter `inMutuallyExclusiveGroup`, carried over from
    /// `Md3A11yMeta` in WP-5/A-07): members always expose an explicit
    /// selected value, so an unset [`Self::selected`] publishes
    /// `Some(false)` instead of omitting the property.
    pub mutually_exclusive: bool,
    /// Current text length in graphemes (Flutter `currentValueLength`,
    /// carried over from `Md3A11yMeta` in WP-5/A-07). AccessKit 0.24 has
    /// no length property, so this is data-only — preserved for parity
    /// drivers and host consumers, exactly as the former MD3 node
    /// builder ignored it — and never published onto the node.
    pub current_length: Option<usize>,
    /// Maximum text length when a limit is set (Flutter
    /// `maxValueLength`). Data-only like [`Self::current_length`]:
    /// AccessKit 0.24 carries no maximum-length property.
    pub max_length: Option<usize>,
    /// Validation error hint announced with the control (carried over
    /// from `Md3A11yMeta` in WP-5/A-07). Data-only: AccessKit has no
    /// error-hint carrier, and the former MD3 builder ignored this
    /// field (validation state travels via [`Self::invalid`]), so the
    /// 1:1 mapping preserves it here without publishing it.
    pub error_hint: Option<String>,
    /// Character-counter text such as `3/8` (carried over from
    /// `Md3A11yMeta` in WP-5/A-07). Data-only, like
    /// [`Self::current_length`]: preserved for parity drivers/hosts,
    /// never published onto the node.
    pub counter_text: Option<String>,
    /// Placeholder text displayed for an empty field (carried over
    /// from `Md3A11yMeta` in WP-5/A-07). Published onto the node via
    /// AccessKit's `placeholder` property when non-empty (the
    /// Cupertino text field syncs it there; WP-5/A-07) — but never
    /// used as a label fallback, exactly as the former MD3 builder
    /// treated it.
    pub placeholder_text: Option<String>,
    /// Whether the ranged control can increment (WP-5/A-07: the
    /// Cupertino picker wheel withdraws `Increment` at its upper
    /// bound, mirroring Flutter's null `onIncreased` handler).
    /// `None` advertises the action on ranged controls; `Some(false)`
    /// withholds it.
    pub can_increment: Option<bool>,
    /// Whether the ranged control can decrement; see
    /// [`Self::can_increment`].
    pub can_decrement: Option<bool>,
    /// Step for ranged-control increments (AccessKit
    /// `numeric_value_step`, used by the Cupertino slider: Flutter's
    /// `describeSemanticsConfiguration` increment). Non-finite or
    /// non-positive steps are dropped at sync time.
    pub numeric_value_step: Option<f64>,
    /// Text direction of the node's content (AccessKit
    /// `text_direction`); the Cupertino slider publishes its RTL
    /// state here so the mirrored value reads in the right direction.
    pub text_direction: Option<TextDirection>,
    /// Flutter's `slider` flag: forces [`Role::Slider`] and (with a
    /// numeric value) advertises increment/decrement/set-value actions.
    pub slider: bool,
    /// Flutter's `textField` flag: forces [`Role::TextInput`] and
    /// advertises the set-value action.
    pub text_field: bool,
    /// Custom actions advertised on the node; each entry's `id` is what
    /// [`SemanticsCustomAction`] reports back from the platform.
    pub custom_actions: Vec<CustomAction>,
    /// Whether this node is a semantics boundary (Flutter's
    /// `container`, `basic.dart` `Semantics({container})`): `true`
    /// keeps the node standalone, `false` makes it a pure annotation
    /// whose properties merge upward into the nearest boundary
    /// ancestor and whose own node is hidden (WP-16/SEM-04,
    /// `sync_merged_semantics_system`).
    ///
    /// The component default here stays `true` (WP-23-5/SEM-02: `::new`
    /// serves component/preset use, e.g. the MD3 projection, where
    /// widgets are boundaries); the [`Semantics`] builder mirrors
    /// Flutter's annotation widget and forces `false` unless
    /// re-enabled via its `container` setter.
    pub container: bool,
    /// Whether descendants must introduce their own explicit nodes
    /// instead of annotating this node (Flutter's `explicitChildNodes`,
    /// `basic.dart:4290`, `semantics.dart:5528-5534`).
    ///
    /// The merge walks stop at this node — a `MergeSemantics` walk
    /// merges this node's own properties but does not descend into its
    /// children, and a `container: false` annotation below does not
    /// merge upward past it (Flutter's `absorb` asserts
    /// `!explicitChildNodes`, `semantics.dart:7062`). Defaults to
    /// `false`.
    pub explicit_child_nodes: bool,
    /// Whether this node replaces all child semantics (Flutter's
    /// `excludeSemantics`, `basic.dart:4308`).
    ///
    /// The published node is hidden, so AccessKit drops it and —
    /// through the passthrough chain (`sync_semantics_passthrough_system`)
    /// — its whole subtree, while layout and painting are untouched,
    /// exactly like an excluding
    /// [`ExcludeSemanticsNode`](crate::a11y::ExcludeSemanticsNode).
    ///
    /// Defaults to `false`.
    pub exclude_semantics: bool,
    /// Whether pointer-related user actions are blocked for this node
    /// (Flutter's `blockUserActions`, `basic.dart:4383`).
    ///
    /// The node stays focusable by assistive technology, but `Click`,
    /// custom, ranged, text-editing, and expand/collapse actions are
    /// withheld (Flutter keeps only the accessibility-focus actions,
    /// `_kUnblockedUserActions`, `semantics.dart:157-159`;
    /// `ScrollIntoView` also stays, as it does on disabled nodes).
    /// Defaults to `false`.
    pub block_user_actions: bool,
    /// Per-grapheme byte lengths of [`Self::value`] (AccessKit
    /// `character_lengths`: UTF-8 code units per selectable character;
    /// the sum must equal the published value's byte length and each
    /// entry must fit `u8`). The form-field bridge fills this from the
    /// field's grapheme clusters; invalid lengths are dropped at sync
    /// time instead of reaching the node.
    pub character_lengths: Vec<usize>,
    /// Text selection as `(anchor, focus)` grapheme indices into
    /// [`Self::character_lengths`] (Flutter's `textSelection`,
    /// `semantics.dart`).
    ///
    /// Published by the sync layer — which knows the entity's
    /// AccessKit `NodeId` — onto text nodes carrying valid
    /// [`Self::character_lengths`]; the pure
    /// [`Self::to_accesskit_node`] conversion stays geometry- and
    /// identity-free and never sets it.
    pub text_selection: Option<(usize, usize)>,
    /// Whether assistive technology may set this node as the
    /// sequential-focus navigation starting point (AccessKit
    /// `SetSequentialFocusNavigationStartingPoint`, WP-16/SEM-05 as
    /// the `sortKey` anchor — AccessKit 0.24 has no sortKey carrier).
    ///
    /// The action is advertised on the node; honouring it records the
    /// entity's focus ID on
    /// [`FocusScopeState`](crate::input::FocusScopeState) as
    /// `sequential_focus_starting_point`, from where the next
    /// sequential Tab/Shift+Tab starts.
    pub sequential_focus_anchor: bool,
    /// Flutter's `toggled` flag (switch/toggle-button on/off state),
    /// kept separate from tri-state [`Self::checked`]. `Some(true)` /
    /// `Some(false)` publish AccessKit `toggled`; `checked` wins when
    /// both are set (WP-28-1/SEM-04).
    pub toggled: Option<bool>,
    /// Flutter's `button` flag; `Some(true)` forces [`Role::Button`]
    /// independently of [`Self::toggled`] (a toggled button carries
    /// both). See [`Self::effective_role`].
    pub button: Option<bool>,
    /// Flutter's `header` flag; `Some(true)` forces [`Role::Header`]
    /// (WP-28-1/SEM-04).
    pub header: Option<bool>,
    /// Flutter's `keyboardKey` flag. Data-only: AccessKit 0.24 has no
    /// keyboard-key flag or role.
    pub keyboard_key: Option<bool>,
    /// Flutter's `image` flag; `Some(true)` forces [`Role::Image`]
    /// (WP-28-1/SEM-04).
    pub image: Option<bool>,
    /// Flutter's `obscured` flag; `Some(true)` forces
    /// [`Role::PasswordInput`] and masks the published value with one
    /// `•` per grapheme (the raw [`Self::value`] stays data-side only).
    pub obscured: Option<bool>,
    /// Flutter's `multiline` flag; `Some(true)` forces
    /// [`Role::MultilineTextInput`] (WP-28-1/SEM-04).
    pub multiline: Option<bool>,
    /// Flutter's `scopesRoute` flag. Data-only: AccessKit 0.24 has no
    /// route-scope carrier.
    pub scopes_route: Option<bool>,
    /// Flutter's `namesRoute` flag. Data-only: AccessKit 0.24 has no
    /// route-name carrier (the label still publishes normally).
    pub names_route: Option<bool>,
    /// Flutter's `identifier` (native accessibility test id); published
    /// through AccessKit's `author_id` property when non-empty. Like
    /// Flutter, a non-empty identifier also makes the node a semantic
    /// boundary even with [`Self::container`] `false`.
    pub identifier: Option<String>,
    /// Flutter's `traversalParentIdentifier`. Data-only: AccessKit 0.24
    /// has no traversal-graft carrier (deferred with `sort_key`).
    pub traversal_parent_identifier: Option<String>,
    /// Flutter's `traversalChildIdentifier`. Data-only, like
    /// [`Self::traversal_parent_identifier`].
    pub traversal_child_identifier: Option<String>,
    /// Flutter's `sortKey` ([`SemanticsSortKey`] / `OrdinalSortKey`).
    /// Data-only: AccessKit 0.24 has no sort-key carrier;
    /// [`Self::sequential_focus_anchor`] remains the Action-based
    /// substitute.
    pub sort_key: Option<SemanticsSortKey>,
    /// Flutter's `onTapHint` hint override. Published through
    /// `state_description` when [`Self::hint`] is unset/empty (see
    /// [`Self::on_long_press_hint`] for the single-carrier fallback
    /// order).
    pub on_tap_hint: Option<String>,
    /// Flutter's `onLongPressHint`; published through
    /// `state_description` when [`Self::hint`] and
    /// [`Self::on_tap_hint`] are unset/empty (AccessKit 0.24 has no
    /// per-action hint carrier).
    pub on_long_press_hint: Option<String>,
    /// Flutter's `inputType` ([`SemanticsInputType`]); forces the
    /// matching AccessKit input role.
    pub input_type: Option<SemanticsInputType>,
    /// Flutter's `increasedValue` (value after `Increment`).
    /// Data-only: AccessKit 0.24 has no before/after-increment value
    /// carrier.
    pub increased_value: Option<String>,
    /// Flutter's `decreasedValue` (value after `Decrement`).
    /// Data-only, like [`Self::increased_value`].
    pub decreased_value: Option<String>,
    /// Flutter's `attributedLabel` ([`AttributedString`]). Data-only:
    /// AccessKit carries plain strings; [`Self::label`] stays the
    /// published text.
    pub attributed_label: Option<AttributedString>,
    /// Flutter's `attributedValue`. Data-only, like
    /// [`Self::attributed_label`].
    pub attributed_value: Option<AttributedString>,
    /// Flutter's `attributedHint`. Data-only, like
    /// [`Self::attributed_label`].
    pub attributed_hint: Option<AttributedString>,
    /// Flutter's `attributedIncreasedValue`. Data-only, like
    /// [`Self::attributed_label`].
    pub attributed_increased_value: Option<AttributedString>,
    /// Flutter's `attributedDecreasedValue`. Data-only, like
    /// [`Self::attributed_label`].
    pub attributed_decreased_value: Option<AttributedString>,
}

impl Default for SemanticsProperties {
    /// The empty properties: [`Role::Unknown`], no labels or flags,
    /// and `container: true` (see [`SemanticsProperties::container`] —
    /// a derived `Default` would flip it to `false` and silently turn
    /// every spread-constructed property set into an upward annotation).
    fn default() -> Self {
        Self::new(Role::Unknown)
    }
}

/// Removes the foundation-owned `AccessibilityNode` when the
/// properties go away (`on_remove` hook, WP-16/SEM-04): without it a
/// stale node outlived its properties forever. On entities whose node
/// is Bevy-required (a widgets `Button`), Bevy re-inserts its own node
/// right after, which is the correct owner.
///
/// `on_remove` also runs during a despawn, so no `on_despawn` hook is
/// needed (running both queued the same removal twice). The removal is
/// silent because by the time the queued command applies the entity may
/// already be despawned.
fn remove_accessibility_node(mut world: DeferredWorld, context: HookContext) {
    world
        .commands()
        .entity(context.entity)
        .try_remove::<AccessibilityNode>();
}

/// Reserved `CustomAction` id of the long-press preset.
///
/// WP-16/SEM-07: AccessKit 0.24 has no native long-press action, so
/// Flutter's `onLongPress` semantics handler rides a custom action.
/// Hosts should keep this negative range (`-1001..=-1005`) free for
/// the presets.
pub const SEMANTICS_ACTION_LONG_PRESS_ID: i32 = -1001;
/// Reserved `CustomAction` id of the dismiss preset (Flutter's
/// `onDismiss`); see [`SEMANTICS_ACTION_LONG_PRESS_ID`].
pub const SEMANTICS_ACTION_DISMISS_ID: i32 = -1002;
/// Reserved `CustomAction` id of the copy preset (Flutter's `onCopy`);
/// see [`SEMANTICS_ACTION_LONG_PRESS_ID`].
pub const SEMANTICS_ACTION_COPY_ID: i32 = -1003;
/// Reserved `CustomAction` id of the cut preset (Flutter's `onCut`);
/// see [`SEMANTICS_ACTION_LONG_PRESS_ID`].
pub const SEMANTICS_ACTION_CUT_ID: i32 = -1004;
/// Reserved `CustomAction` id of the paste preset (Flutter's
/// `onPaste`); see [`SEMANTICS_ACTION_LONG_PRESS_ID`].
pub const SEMANTICS_ACTION_PASTE_ID: i32 = -1005;

/// Builds the long-press [`CustomAction`] preset (`onLongPress`,
/// WP-16/SEM-07).
#[must_use]
pub fn long_press_custom_action() -> CustomAction {
    CustomAction {
        id: SEMANTICS_ACTION_LONG_PRESS_ID,
        description: "Long press".into(),
    }
}

/// Builds the dismiss [`CustomAction`] preset (`onDismiss`,
/// WP-16/SEM-07).
#[must_use]
pub fn dismiss_custom_action() -> CustomAction {
    CustomAction {
        id: SEMANTICS_ACTION_DISMISS_ID,
        description: "Dismiss".into(),
    }
}

/// Builds the copy [`CustomAction`] preset (`onCopy`, WP-16/SEM-07).
#[must_use]
pub fn copy_custom_action() -> CustomAction {
    CustomAction {
        id: SEMANTICS_ACTION_COPY_ID,
        description: "Copy".into(),
    }
}

/// Builds the cut [`CustomAction`] preset (`onCut`, WP-16/SEM-07).
#[must_use]
pub fn cut_custom_action() -> CustomAction {
    CustomAction {
        id: SEMANTICS_ACTION_CUT_ID,
        description: "Cut".into(),
    }
}

/// Builds the paste [`CustomAction`] preset (`onPaste`, WP-16/SEM-07).
#[must_use]
pub fn paste_custom_action() -> CustomAction {
    CustomAction {
        id: SEMANTICS_ACTION_PASTE_ID,
        description: "Paste".into(),
    }
}

impl SemanticsProperties {
    /// Creates properties for `role` with no labels and enabled state.
    #[must_use]
    pub const fn new(role: Role) -> Self {
        Self {
            role,
            label: None,
            description: None,
            value: None,
            numeric_value: None,
            numeric_min: None,
            numeric_max: None,
            disabled: None,
            checked: None,
            selected: None,
            expanded: None,
            live: None,
            heading_level: None,
            link_url: None,
            read_only: None,
            tooltip: None,
            required: None,
            invalid: None,
            language: None,
            controls: Vec::new(),
            hint: None,
            mutually_exclusive: false,
            current_length: None,
            max_length: None,
            error_hint: None,
            counter_text: None,
            placeholder_text: None,
            numeric_value_step: None,
            text_direction: None,
            can_increment: None,
            can_decrement: None,
            slider: false,
            text_field: false,
            custom_actions: Vec::new(),
            container: true,
            explicit_child_nodes: false,
            exclude_semantics: false,
            block_user_actions: false,
            character_lengths: Vec::new(),
            text_selection: None,
            sequential_focus_anchor: false,
            toggled: None,
            button: None,
            header: None,
            keyboard_key: None,
            image: None,
            obscured: None,
            multiline: None,
            scopes_route: None,
            names_route: None,
            identifier: None,
            traversal_parent_identifier: None,
            traversal_child_identifier: None,
            sort_key: None,
            on_tap_hint: None,
            on_long_press_hint: None,
            input_type: None,
            increased_value: None,
            decreased_value: None,
            attributed_label: None,
            attributed_value: None,
            attributed_hint: None,
            attributed_increased_value: None,
            attributed_decreased_value: None,
        }
    }

    /// Creates slider properties with a label and a clamped numeric range.
    #[must_use]
    pub fn slider(label: impl Into<String>, value: f64, min: f64, max: f64) -> Self {
        Self::new(Role::Slider)
            .label(label)
            .with_slider(true)
            .numeric_range(value, min, max)
    }

    /// Creates text-field properties with a label.
    #[must_use]
    pub fn text_field(label: impl Into<String>) -> Self {
        Self::new(Role::TextInput)
            .label(label)
            .with_text_field(true)
    }

    /// Creates progress-indicator properties with a label and a clamped
    /// numeric range.
    ///
    /// A progress indicator announces its value but is not adjustable:
    /// the sync layer withholds the ranged-control actions for this role
    /// (see `advertise_enabled_actions`), so only the label and the
    /// numeric value/bounds are published.
    #[must_use]
    pub fn progress_indicator(label: impl Into<String>, value: f64, min: f64, max: f64) -> Self {
        Self::new(Role::ProgressIndicator)
            .label(label)
            .numeric_range(value, min, max)
    }

    /// Sets the accessible name.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the accessible description.
    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Sets the textual value of the control.
    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Sets value and bounds of a ranged control.
    ///
    /// Non-finite pieces are dropped, inverted bounds are swapped, and a
    /// finite value is clamped into the normalised bounds (mirroring
    /// `Md3A11yMeta::with_numeric_range`).
    #[must_use]
    pub const fn numeric_range(mut self, value: f64, min: f64, max: f64) -> Self {
        if value.is_finite() {
            self.numeric_value = Some(value);
        }
        if min.is_finite() {
            self.numeric_min = Some(min);
        }
        if max.is_finite() {
            self.numeric_max = Some(max);
        }
        if let (Some(lo), Some(hi)) = (self.numeric_min, self.numeric_max)
            && lo > hi
        {
            self.numeric_min = Some(hi);
            self.numeric_max = Some(lo);
        }
        if let Some(value) = self.numeric_value {
            self.numeric_value = Some(clamp_numeric(value, self.numeric_min, self.numeric_max));
        }
        self
    }

    /// Sets whether the control is disabled (publishes `Some(disabled)`
    /// so an explicit `false` is distinguishable in the properties even
    /// though AccessKit renders it like unset).
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = Some(disabled);
        self
    }

    /// Whether the control is disabled (`Some(true)`); used to gate
    /// advertised actions in [`Self::to_accesskit_node`].
    #[must_use]
    pub const fn is_disabled(&self) -> bool {
        matches!(self.disabled, Some(true))
    }

    /// Sets the tri-state checked value.
    #[must_use]
    pub const fn checked(mut self, checked: Toggled) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Sets whether the control is selected (publishes an explicit
    /// `Some(selected)`, including `Some(false)` for mutually-exclusive
    /// group members that must always expose a value).
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }

    /// Sets the expanded state for a disclosure or popup.
    #[must_use]
    pub const fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Marks the node as a live region with the given politeness.
    #[must_use]
    pub const fn live(mut self, live: Live) -> Self {
        self.live = Some(live);
        self
    }

    /// Sets the heading level (AccessKit `level`; Flutter asserts
    /// `0..=6`, callers follow the `1..=6` convention).
    #[must_use]
    pub const fn heading_level(mut self, heading_level: usize) -> Self {
        self.heading_level = Some(heading_level);
        self
    }

    /// Sets the link target URL (AccessKit `url`).
    #[must_use]
    pub fn link_url(mut self, link_url: impl Into<String>) -> Self {
        self.link_url = Some(link_url.into());
        self
    }

    /// Sets whether a text input is read-only (AccessKit `read_only`).
    #[must_use]
    pub const fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = Some(read_only);
        self
    }

    /// Sets the tooltip text (AccessKit `tooltip`), kept distinct from
    /// [`Self::description`].
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<String>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Sets whether providing a value is required (AccessKit
    /// `required`).
    #[must_use]
    pub const fn required(mut self, required: bool) -> Self {
        self.required = Some(required);
        self
    }

    /// Sets the validation state (AccessKit `invalid`).
    #[must_use]
    pub const fn invalid(mut self, invalid: Invalid) -> Self {
        self.invalid = Some(invalid);
        self
    }

    /// Sets the IETF language tag (AccessKit `language`).
    #[must_use]
    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.language = Some(language.into());
        self
    }

    /// Sets the nodes this node controls (AccessKit `controls`,
    /// Flutter `controlsNodes`).
    #[must_use]
    pub fn controls(mut self, controls: Vec<NodeId>) -> Self {
        self.controls = controls;
        self
    }

    /// Sets the action-result hint (see [`Self::hint`]).
    #[must_use]
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Alias for [`Self::hint`]: the same field under the name the
    /// WP-15 plan uses for the value/state hint carrier.
    #[must_use]
    pub fn value_hint(self, hint: impl Into<String>) -> Self {
        self.hint(hint)
    }

    /// Marks the control as a member of a mutually-exclusive selection
    /// group (see [`Self::mutually_exclusive`]).
    #[must_use]
    pub const fn mutually_exclusive(mut self, mutually_exclusive: bool) -> Self {
        self.mutually_exclusive = mutually_exclusive;
        self
    }

    /// Sets the current text length in graphemes (data-only; see
    /// [`Self::current_length`]).
    #[must_use]
    pub const fn current_length(mut self, current_length: usize) -> Self {
        self.current_length = Some(current_length);
        self
    }

    /// Sets the maximum text length (data-only; see
    /// [`Self::max_length`]).
    #[must_use]
    pub const fn max_length(mut self, max_length: usize) -> Self {
        self.max_length = Some(max_length);
        self
    }

    /// Sets the validation error hint (data-only; see
    /// [`Self::error_hint`]).
    #[must_use]
    pub fn error_hint(mut self, error_hint: impl Into<String>) -> Self {
        self.error_hint = Some(error_hint.into());
        self
    }

    /// Sets the character-counter text (data-only; see
    /// [`Self::counter_text`]).
    #[must_use]
    pub fn counter_text(mut self, counter_text: impl Into<String>) -> Self {
        self.counter_text = Some(counter_text.into());
        self
    }

    /// Sets the placeholder text (published via AccessKit's
    /// `placeholder` property; see [`Self::placeholder_text`]).
    #[must_use]
    pub fn placeholder_text(mut self, placeholder_text: impl Into<String>) -> Self {
        self.placeholder_text = Some(placeholder_text.into());
        self
    }

    /// Sets the ranged-control step (AccessKit `numeric_value_step`).
    #[must_use]
    pub const fn numeric_value_step(mut self, step: f64) -> Self {
        self.numeric_value_step = Some(step);
        self
    }

    /// Sets the text direction published onto the node.
    #[must_use]
    pub const fn text_direction(mut self, text_direction: TextDirection) -> Self {
        self.text_direction = Some(text_direction);
        self
    }

    /// Sets whether the ranged control can increment (see
    /// [`Self::can_increment`]).
    #[must_use]
    pub const fn can_increment(mut self, can_increment: bool) -> Self {
        self.can_increment = Some(can_increment);
        self
    }

    /// Sets whether the ranged control can decrement (see
    /// [`Self::can_decrement`]).
    #[must_use]
    pub const fn can_decrement(mut self, can_decrement: bool) -> Self {
        self.can_decrement = Some(can_decrement);
        self
    }

    /// Sets the slider flag (named `with_*` because [`Self::slider`] is
    /// the preset constructor).
    #[must_use]
    pub const fn with_slider(mut self, slider: bool) -> Self {
        self.slider = slider;
        self
    }

    /// Sets the text-field flag (named `with_*` because
    /// [`Self::text_field`] is the preset constructor).
    #[must_use]
    pub const fn with_text_field(mut self, text_field: bool) -> Self {
        self.text_field = text_field;
        self
    }

    /// Adds one custom action advertised on the node.
    #[must_use]
    pub fn custom_action(mut self, action: CustomAction) -> Self {
        self.custom_actions.push(action);
        self
    }

    /// Advertises the long-press preset action (Flutter `onLongPress`,
    /// WP-16/SEM-07); see [`long_press_custom_action`].
    #[must_use]
    pub fn long_press_action(self) -> Self {
        self.custom_action(long_press_custom_action())
    }

    /// Advertises the dismiss preset action (Flutter `onDismiss`,
    /// WP-16/SEM-07); see [`dismiss_custom_action`].
    #[must_use]
    pub fn dismiss_action(self) -> Self {
        self.custom_action(dismiss_custom_action())
    }

    /// Advertises the copy preset action (Flutter `onCopy`,
    /// WP-16/SEM-07); see [`copy_custom_action`].
    #[must_use]
    pub fn copy_action(self) -> Self {
        self.custom_action(copy_custom_action())
    }

    /// Advertises the cut preset action (Flutter `onCut`,
    /// WP-16/SEM-07); see [`cut_custom_action`].
    #[must_use]
    pub fn cut_action(self) -> Self {
        self.custom_action(cut_custom_action())
    }

    /// Advertises the paste preset action (Flutter `onPaste`,
    /// WP-16/SEM-07); see [`paste_custom_action`].
    #[must_use]
    pub fn paste_action(self) -> Self {
        self.custom_action(paste_custom_action())
    }

    /// Sets whether this node is a semantics boundary (see
    /// [`Self::container`]).
    #[must_use]
    pub const fn container(mut self, container: bool) -> Self {
        self.container = container;
        self
    }

    /// Sets whether descendants must introduce explicit nodes instead
    /// of annotating this node (see [`Self::explicit_child_nodes`]).
    #[must_use]
    pub const fn explicit_child_nodes(mut self, explicit_child_nodes: bool) -> Self {
        self.explicit_child_nodes = explicit_child_nodes;
        self
    }

    /// Sets whether this node replaces all child semantics (see
    /// [`Self::exclude_semantics`]).
    #[must_use]
    pub const fn exclude_semantics(mut self, exclude_semantics: bool) -> Self {
        self.exclude_semantics = exclude_semantics;
        self
    }

    /// Sets whether pointer-related user actions are blocked on this
    /// node (see [`Self::block_user_actions`]).
    #[must_use]
    pub const fn block_user_actions(mut self, block_user_actions: bool) -> Self {
        self.block_user_actions = block_user_actions;
        self
    }

    /// Sets the per-grapheme byte lengths of the value (see
    /// [`Self::character_lengths`]).
    #[must_use]
    pub fn character_lengths(mut self, character_lengths: Vec<usize>) -> Self {
        self.character_lengths = character_lengths;
        self
    }

    /// Sets the text selection as `(anchor, focus)` grapheme indices
    /// (see [`Self::text_selection`]).
    #[must_use]
    pub const fn text_selection(mut self, anchor: usize, focus: usize) -> Self {
        self.text_selection = Some((anchor, focus));
        self
    }

    /// Marks the node as a sequential-focus navigation starting point
    /// (see [`Self::sequential_focus_anchor`]).
    #[must_use]
    pub const fn sequential_focus_anchor(mut self, anchor: bool) -> Self {
        self.sequential_focus_anchor = anchor;
        self
    }

    /// Builds the AccessKit node for these properties.
    ///
    /// Ranged values are normalised here as well as in
    /// [`Self::numeric_range`] because the fields are public: inverted
    /// bounds swap, the value clamps into them, and non-finite pieces are
    /// dropped.
    ///
    /// Advertised actions follow the same rule `bevy_ui_material`
    /// uses for interactive roles, plus the additions below:
    ///
    /// * `Click`/`Focus` when enabled for interactive roles.
    /// * `Increment`/`Decrement`/`SetValue` on ranged controls.
    /// * `SetValue`/`SetTextSelection`/`ReplaceSelectedText` on text
    ///   fields (edit actions withheld when [`Self::read_only`] is
    ///   `Some(true)`, WP-16/SEM-07).
    /// * Exactly one of `Expand`/`Collapse` when an expanded state
    ///   is present.
    /// * `CustomAction` when custom actions exist.
    /// * `ScrollIntoView` on every node, disabled included (the
    ///   Flutter `showOnScreen` default: assistive-tech navigation to
    ///   an offscreen node must be answerable by scrolling even when
    ///   the control itself is disabled).
    ///
    /// [`Self::block_user_actions`] withholds every user action except
    /// `Focus`/`ScrollIntoView`, and [`Self::exclude_semantics`]
    /// publishes the node hidden (WP-23-5/SEM-02).
    #[must_use]
    pub fn to_accesskit_node(&self) -> Node {
        let role = self.effective_role();
        let mut node = Node::new(role);

        if let Some(label) = self.label.as_deref().filter(|label| !label.is_empty()) {
            node.set_label(label);
        }
        if let Some(description) = self
            .description
            .as_deref()
            .filter(|description| !description.is_empty())
        {
            node.set_description(description);
        }

        if self.is_disabled() {
            node.set_disabled();
        } else {
            node.clear_disabled();
        }

        // Mutually-exclusive group members always expose an explicit
        // value (WP-5/A-07: the former MD3 `mutually_exclusive`
        // mapping), so an unset selection publishes `false` for them.
        let effective_selected = match self.selected {
            Some(selected) => Some(selected),
            None if self.mutually_exclusive => Some(false),
            None => None,
        };
        match effective_selected {
            Some(selected) => node.set_selected(selected),
            None => node.clear_selected(),
        }

        if let Some(checked) = super::semantics_fields::effective_toggled(self) {
            node.set_toggled(checked);
        } else {
            node.clear_toggled();
        }

        if let Some(expanded) = self.expanded {
            node.set_expanded(expanded);
        } else {
            node.clear_expanded();
        }

        let min = self.numeric_min.filter(|value| value.is_finite());
        let max = self.numeric_max.filter(|value| value.is_finite());
        let (min, max) = match (min, max) {
            (Some(lo), Some(hi)) if lo > hi => (Some(hi), Some(lo)),
            (lo, hi) => (lo, hi),
        };
        let numeric_value = self
            .numeric_value
            .filter(|value| value.is_finite())
            .map(|value| clamp_numeric(value, min, max));
        if let Some(value) = numeric_value {
            node.set_numeric_value(value);
        } else {
            node.clear_numeric_value();
        }
        if let Some(min) = min {
            node.set_min_numeric_value(min);
        } else {
            node.clear_min_numeric_value();
        }
        if let Some(max) = max {
            node.set_max_numeric_value(max);
        } else {
            node.clear_max_numeric_value();
        }

        let published_value = super::semantics_fields::published_value(self);
        if let Some(value) = published_value.as_deref() {
            node.set_value(value);
        } else {
            node.clear_value();
        }

        if let Some(live) = self.live {
            node.set_live(live);
        } else {
            node.clear_live();
        }

        self.apply_extended_properties(&mut node, published_value.as_deref());

        if !self.custom_actions.is_empty() {
            node.set_custom_actions(self.custom_actions.clone());
        }

        self.advertise_actions(&mut node, role, numeric_value.is_some());

        // `excludeSemantics` (WP-23-5/SEM-02): the node replaces its
        // children's semantics, so it is published hidden — AccessKit
        // drops the whole subtree under a hidden node.
        if self.exclude_semantics {
            node.set_hidden();
        }

        node
    }

    /// Writes the extended (WP-15/SEM-02, WP-28-1/SEM-04) properties
    /// onto `node`.
    ///
    /// This covers heading level, link URL, read-only, tooltip,
    /// required, validation state, language, controlled nodes, the
    /// state-description hint/overrides, the `identifier` test id, and
    /// the character lengths — each set when present, cleared when
    /// absent (empty strings count as absent).
    fn apply_extended_properties(&self, node: &mut Node, published_value: Option<&str>) {
        if let Some(heading_level) = self.heading_level {
            node.set_level(heading_level);
        } else {
            node.clear_level();
        }
        if let Some(link_url) = self.link_url.as_deref().filter(|url| !url.is_empty()) {
            node.set_url(link_url);
        } else {
            node.clear_url();
        }
        if matches!(self.read_only, Some(true)) {
            node.set_read_only();
        } else {
            node.clear_read_only();
        }
        if let Some(tooltip) = self.tooltip.as_deref().filter(|text| !text.is_empty()) {
            node.set_tooltip(tooltip);
        } else {
            node.clear_tooltip();
        }
        if matches!(self.required, Some(true)) {
            node.set_required();
        } else {
            node.clear_required();
        }
        if let Some(invalid) = self.invalid {
            node.set_invalid(invalid);
        } else {
            node.clear_invalid();
        }
        if let Some(language) = self.language.as_deref().filter(|tag| !tag.is_empty()) {
            node.set_language(language);
        } else {
            node.clear_language();
        }
        if self.controls.is_empty() {
            node.clear_controls();
        } else {
            node.set_controls(self.controls.clone());
        }
        if let Some(hint) = super::semantics_fields::published_state_description(self) {
            node.set_state_description(hint);
        } else {
            node.clear_state_description();
        }
        // Ranged step and text direction (WP-5: the Cupertino slider
        // publishes both; the former node sync owned these two writes).
        if let Some(step) = self
            .numeric_value_step
            .filter(|step| step.is_finite() && *step > 0.0)
        {
            node.set_numeric_value_step(step);
        } else {
            node.clear_numeric_value_step();
        }
        if let Some(direction) = self.text_direction {
            node.set_text_direction(direction);
        } else {
            node.clear_text_direction();
        }
        // Placeholder (WP-5/A-07): AccessKit carries it natively; the
        // Cupertino text field publishes its placeholder here when an
        // explicit label takes the label slot.
        if let Some(placeholder) = self
            .placeholder_text
            .as_deref()
            .filter(|placeholder| !placeholder.is_empty())
        {
            node.set_placeholder(placeholder);
        } else {
            node.clear_placeholder();
        }
        // Character lengths (WP-16/SEM-07, WP-28-1/SEM-04): AccessKit
        // requires each entry to fit `u8` and the entries to sum to the
        // published value's byte length; anything else is dropped rather
        // than published malformed. Obscured fields recompute the
        // lengths over their masked published value.
        let lengths = super::semantics_fields::published_character_lengths(self, published_value);
        match lengths {
            Some(lengths) => node.set_character_lengths(lengths),
            None => node.clear_character_lengths(),
        }
        super::semantics_fields::apply_extended_fields(self, node);
    }

    /// Adds the platform actions this control can honour (see
    /// [`Self::to_accesskit_node`]).
    ///
    /// Disabled nodes advertise only `ScrollIntoView`: Flutter's
    /// `showOnScreen` is not gated on the enabled flag, so
    /// assistive-tech navigation must still be able to scroll a
    /// disabled node into view.
    ///
    /// Blocked nodes ([`Self::block_user_actions`], WP-23-5/SEM-02)
    /// advertise only `Focus` (interactive roles) plus `ScrollIntoView`:
    /// Flutter masks every pointer-related user action off a blocked
    /// node (`_kUnblockedUserActions`, `semantics.dart:157-159`),
    /// keeping accessibility focus reachable.
    fn advertise_actions(&self, node: &mut Node, role: Role, has_numeric_value: bool) {
        if self.block_user_actions {
            if is_interactive_role(role) {
                node.add_action(Action::Focus);
            }
        } else {
            if !self.is_disabled() {
                self.advertise_enabled_actions(node, role, has_numeric_value);
            }
            // The sequential-focus anchor stays advertised on disabled
            // nodes: the anchor need not be focusable itself, it only
            // marks where sequential navigation resumes (WP-16/SEM-05).
            if self.sequential_focus_anchor {
                node.add_action(Action::SetSequentialFocusNavigationStartingPoint);
            }
        }
        node.add_action(Action::ScrollIntoView);
    }

    /// Adds the actions an enabled control can honour (everything
    /// except the always-advertised `ScrollIntoView`).
    fn advertise_enabled_actions(&self, node: &mut Node, role: Role, has_numeric_value: bool) {
        if is_interactive_role(role) {
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
        }
        // A progress indicator announces a value but is not adjustable:
        // Flutter wires no increase/decrease handlers onto it, so it
        // stays out of the ranged whitelist even with a numeric value.
        let ranged = role != Role::ProgressIndicator
            && (has_numeric_value || matches!(role, Role::Slider | Role::SpinButton));
        if ranged {
            // Boundary-aware ranged controls (the Cupertino picker
            // wheel) withdraw the direction they cannot move in
            // (WP-5/A-07: Flutter's null `onIncreased`/`onDecreased`).
            if self.can_increment != Some(false) {
                node.add_action(Action::Increment);
            }
            if self.can_decrement != Some(false) {
                node.add_action(Action::Decrement);
            }
            node.add_action(Action::SetValue);
        } else if matches!(
            role,
            Role::TextInput
                | Role::MultilineTextInput
                | Role::SearchInput
                | Role::NumberInput
                | Role::PasswordInput
                | Role::EmailInput
                | Role::PhoneNumberInput
                | Role::UrlInput
        ) {
            // Assistive-tech text editing (found-text-input WP-8,
            // completed by WP-9/T28): the foundation handler applies
            // these to a `FormFieldState` on the node; the MD3 and
            // Cupertino handlers (registered by their text-input
            // plugins, reading the same request stream) apply them
            // to their field states.
            // A read-only field (WP-16/SEM-07) advertises no editing
            // actions — neither `SetValue` nor `ReplaceSelectedText`
            // (Flutter wires no text setters onto read-only fields) —
            // but caret/selection review stays available.
            node.add_action(Action::SetTextSelection);
            if !matches!(self.read_only, Some(true)) {
                node.add_action(Action::SetValue);
                node.add_action(Action::ReplaceSelectedText);
            }
        }
        // Exactly one of Expand/Collapse: a collapsed node offers
        // Expand, an expanded node offers Collapse (Flutter asserts a
        // node cannot carry both, `semantics.dart` `_semanticsGeneral`).
        match self.expanded {
            Some(true) => node.add_action(Action::Collapse),
            Some(false) => node.add_action(Action::Expand),
            None => {}
        }
        if !self.custom_actions.is_empty() {
            node.add_action(Action::CustomAction);
        }
    }
}

/// Clamps a finite ranged-control `value` into `[min, max]` bounds;
/// non-finite bounds are ignored and inverted bounds are normalised by
/// swapping (copied from `Md3A11yMeta`'s clamp in `bevy_ui_material`).
const fn clamp_numeric(value: f64, min: Option<f64>, max: Option<f64>) -> f64 {
    let (lo, hi) = match (min, max) {
        (Some(lo), Some(hi)) if lo <= hi => (Some(lo), Some(hi)),
        (Some(lo), Some(hi)) => (Some(hi), Some(lo)),
        (lo, hi) => (lo, hi),
    };
    let mut clamped = value;
    if let Some(lo) = lo
        && clamped < lo
    {
        clamped = lo;
    }
    if let Some(hi) = hi
        && clamped > hi
    {
        clamped = hi;
    }
    clamped
}

/// Roles that accept keyboard focus and activation (advertised `Click` /
/// `Focus` actions).
///
/// This is `bevy_ui_material`'s interactive set plus spin buttons,
/// multiline/search/number/password/email/phone/url text inputs, and
/// the selectable option roles (`MenuItemCheckBox`, `MenuItemRadio`,
/// `ListBoxOption`, `TreeItem`).
///
/// It also covers editable combo boxes/disclosure triangles, which
/// Flutter wires tap/focus handlers onto just like plain menu items
/// and options.
const fn is_interactive_role(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::Link
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::Slider
            | Role::SpinButton
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::NumberInput
            | Role::PasswordInput
            | Role::EmailInput
            | Role::PhoneNumberInput
            | Role::UrlInput
            | Role::Tab
            | Role::MenuItem
            | Role::MenuItemCheckBox
            | Role::MenuItemRadio
            | Role::ListBoxOption
            | Role::TreeItem
            | Role::ComboBox
            | Role::EditableComboBox
            | Role::DisclosureTriangle
    )
}

/// Whether the semantics sync systems should run this frame.
///
/// Gating rule (WP-15 step 5): with no [`AccessibilityRequested`]
/// resource (headless hosts that never installed `bevy_a11y`'s plugin)
/// sync always runs.
///
/// With the resource present, a windowed app syncs only once
/// assistive technology has requested accessibility (`requested.get()`),
/// matching `bevy_a11y`'s contract that tree updates are only produced
/// on request.
///
/// Windowless hosts keep syncing unconditionally: there is no
/// platform tree to spend the saved string allocations on, and
/// headless tests / parity drivers read the ECS nodes directly (the
/// same reason upstream Bevy widgets write their nodes ungated).
pub(crate) fn accessibility_sync_enabled(
    requested: Option<&AccessibilityRequested>,
    has_primary_window: bool,
) -> bool {
    requested.is_none_or(|requested| requested.get() || !has_primary_window)
}

/// Assistive technology asked to increment a ranged control by one step
/// (for example a slider's `Increment` action).
///
/// AccessKit carries no payload for `Increment`; `value` is the numeric
/// payload when an adapter does send one (`ActionData::NumericValue`),
/// `None` otherwise. The host widget owns the step size and the clamping.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct SemanticsIncrement {
    /// The control to increment.
    pub entity: Entity,
    /// Optional numeric payload from the request, when the adapter sent one.
    pub value: Option<f64>,
}

/// Assistive technology asked to decrement a ranged control by one step.
///
/// See [`SemanticsIncrement`] for the payload convention.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq)]
pub struct SemanticsDecrement {
    /// The control to decrement.
    pub entity: Entity,
    /// Optional numeric payload from the request, when the adapter sent one.
    pub value: Option<f64>,
}

/// Assistive technology asked to set a control's value (`SetValue`).
///
/// Exactly one payload is present: `numeric_value` for ranged controls
/// (`ActionData::NumericValue`, finite only) or `text_value` for text
/// controls (`ActionData::Value`). Requests with missing, mistyped, or
/// non-finite payloads are dropped by the dispatch and never emit this
/// event.
#[derive(EntityEvent, Debug, Clone, PartialEq)]
pub struct SemanticsSetValue {
    /// The control whose value should be replaced.
    pub entity: Entity,
    /// Requested numeric value for ranged controls.
    pub numeric_value: Option<f64>,
    /// Requested textual value for text controls.
    pub text_value: Option<String>,
}

/// Assistive technology navigated to an offscreen node and asked for it
/// to be scrolled into view (`ScrollIntoView`, Flutter's `showOnScreen`).
///
/// AccessKit 0.24 carries an optional [`ScrollHint`] for this action
/// (there is no rect payload in `ActionData`); `hint` is that hint when
/// the adapter sent one. The observer scrolls the node's container.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SemanticsScrollIntoView {
    /// The node that should become visible.
    pub entity: Entity,
    /// Optional placement hint from the request.
    pub hint: Option<ScrollHint>,
}

/// Assistive technology asked to expand a disclosure (`Expand`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SemanticsExpand {
    /// The disclosure to expand.
    pub entity: Entity,
}

/// Assistive technology asked to collapse a disclosure (`Collapse`).
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SemanticsCollapse {
    /// The disclosure to collapse.
    pub entity: Entity,
}

/// Assistive technology invoked one of the node's custom actions
/// (`CustomAction`).
///
/// `action_id` is the `CustomAction::id` from the request payload
/// (`ActionData::CustomAction`); requests without that payload are
/// dropped by the dispatch and never emit this event.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SemanticsCustomAction {
    /// The node carrying the custom action.
    pub entity: Entity,
    /// The `id` of the invoked custom action.
    pub action_id: i32,
}

/// How long an [`announce`] override stays in force.
///
/// WP-16/SEM-06: the sync layer restores the node's own label/live
/// politeness after this TTL. Flutter's
/// `SemanticsService.sendAnnouncement` is a one-shot platform event
/// (`semantics_service.dart:81-104`) and Bevy has no equivalent channel,
/// so the announcement is modelled as a short-lived live-region
/// override instead.
pub const ANNOUNCE_TTL_SECS: f32 = 3.0;

/// A live [`announce`] override on an entity.
///
/// WP-16/SEM-06: while it is present, `sync_announce_overrides_system`
/// keeps the announced message and politeness on the entity's
/// `AccessibilityNode` (winning against same-frame properties/merge
/// rewrites), then restores the properties-derived label/live when
/// [`Self::remaining_secs`] expires.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct AnnounceOverride {
    /// The announced message.
    pub message: String,
    /// The announced live-region politeness.
    pub live: Live,
    /// Seconds left before the override expires and the node's own
    /// label/live are restored.
    pub remaining_secs: f32,
}

/// Announces `message` on `entity` without moving focus.
///
/// This is the supported subset of Flutter's
/// `SemanticsService.sendAnnouncement`.
///
/// Bevy has no platform announcement service, so this writes the
/// label and live politeness onto the entity's [`AccessibilityNode`]
/// (creating a [`Role::Status`] node when none exists yet).
///
/// It also records an [`AnnounceOverride`] so the sync layer
/// re-applies the announcement after same-frame properties rewrites
/// and restores the node's own label/live after [`ANNOUNCE_TTL_SECS`]
/// (the TTL length is a documented local choice: Flutter's platform
/// announcement is one-shot and has no dwell).
///
/// Re-announcing on an entity replaces the override and restarts the
/// TTL.
///
/// An empty `message` is a no-op (WP-16/SEM-06): it neither clears the
/// node's label nor touches an existing override — the previous
/// behaviour of silently erasing the label made transient empty
/// announcements destructive.
pub fn announce(commands: &mut Commands, entity: Entity, message: &str, live: Live) {
    if message.is_empty() {
        return;
    }
    let message = message.to_owned();
    let node_message = message.clone();
    commands
        .entity(entity)
        .entry::<AccessibilityNode>()
        .or_insert_with(|| AccessibilityNode(Node::new(Role::Status)))
        .and_modify(move |mut node| {
            node.0.set_label(node_message.as_str());
            node.0.set_live(live);
        });
    commands.entity(entity).insert(AnnounceOverride {
        message,
        live,
        remaining_secs: ANNOUNCE_TTL_SECS,
    });
}

/// Annotates its children with semantics (Flutter's `Semantics`).
///
/// Spawns a node carrying `properties` (also inserted as a
/// [`SemanticsProperties`] component so hosts can mutate it later) and
/// parents the children under it.
///
/// Like Flutter's widget (`Semantics({container = false})`,
/// `basic.dart:7878-7879`), the carried properties default to
/// `container: false` — a pure annotation merging upward into the
/// nearest boundary — unless re-enabled with
/// [`Semantics::container`].
///
/// The component constructor [`SemanticsProperties::new`] keeps
/// `container: true` for direct component/preset use (WP-23-5/SEM-02).
pub struct Semantics {
    style: UiStyle,
    properties: SemanticsProperties,
    children: Vec<AnyUiElement>,
}

impl Semantics {
    /// Creates a semantics annotation carrying `properties`.
    ///
    /// Mirrors Flutter's `Semantics` widget default: the carried
    /// properties become a `container: false` annotation (see the
    /// struct docs); call the builder's `container(true)` afterwards
    /// for a standalone boundary node.
    #[must_use]
    pub fn new(mut properties: SemanticsProperties) -> Self {
        properties.container = false;
        Self {
            style: UiStyle::default(),
            properties,
            children: Vec::new(),
        }
    }

    /// Replaces the properties carried by this annotation.
    ///
    /// Unlike [`Semantics::new`] this replacement is taken verbatim
    /// (no `container` forcing), so a boundary can be installed in
    /// one call.
    #[must_use]
    pub fn properties(mut self, properties: SemanticsProperties) -> Self {
        self.properties = properties;
        self
    }

    /// Sets the accessible name on the carried properties.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.properties = std::mem::take(&mut self.properties).label(label);
        self
    }

    /// Sets whether this annotation is a semantics boundary (see
    /// [`SemanticsProperties::container`]); defaults to `false` like
    /// Flutter's `Semantics` widget.
    #[must_use]
    pub const fn container(mut self, container: bool) -> Self {
        self.properties.container = container;
        self
    }

    /// Sets whether descendants must introduce explicit nodes instead
    /// of annotating this node (see
    /// [`SemanticsProperties::explicit_child_nodes`]).
    #[must_use]
    pub const fn explicit_child_nodes(mut self, explicit_child_nodes: bool) -> Self {
        self.properties.explicit_child_nodes = explicit_child_nodes;
        self
    }

    /// Sets whether this node replaces all child semantics (see
    /// [`SemanticsProperties::exclude_semantics`]).
    #[must_use]
    pub const fn exclude_semantics(mut self, exclude_semantics: bool) -> Self {
        self.properties.exclude_semantics = exclude_semantics;
        self
    }

    /// Sets whether pointer-related user actions are blocked on this
    /// node (see [`SemanticsProperties::block_user_actions`]).
    #[must_use]
    pub const fn block_user_actions(mut self, block_user_actions: bool) -> Self {
        self.properties.block_user_actions = block_user_actions;
        self
    }
}

impl Styled for Semantics {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for Semantics {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for Semantics {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let root = self.style.spawn_node_entity(commands, parent);
        let node = self.properties.to_accesskit_node();
        commands
            .entity(root)
            .insert((self.properties, AccessibilityNode(node)));
        for child in self.children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

/// Marker inserted on a [`MergeSemantics`] root entity and queried by
/// [`crate::a11y::sync_merged_semantics_system`].
///
/// Removing the marker unhides the merged descendants and rebuilds the
/// root node from its own properties (WP-16/SEM-04 `on_remove` hook in
/// [`crate::a11y::sync`]).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
#[component(
    on_remove = crate::a11y::sync::unhide_merged_descendants_removed,
    on_despawn = crate::a11y::sync::unhide_merged_descendants_removed
)]
pub struct MergeSemanticsNode;

/// Merges descendant semantics into its own node (Flutter's
/// `MergeSemantics`).
///
/// [`crate::a11y::sync_merged_semantics_system`] merges descendant
/// properties into this widget's node (WP-16/SEM-04, mirroring
/// Flutter's `SemanticsNode.getSemanticsData` merge,
/// `semantics.dart:4002-4102`).
///
/// * Labels and hints concatenate in hierarchy order (joined with a
///   newline, wrapping a direction-mismatched part in RLE/LRE + PDF)
///   behind this widget's own.
/// * Scalar values/descriptions/tooltip/language/link are first-wins.
/// * Flags combine (disabled and read-only are OR-ed, checked
///   prefers mixed, validation prefers invalid).
/// * Controls and custom actions union.
/// * Heading level keeps the target's unless unset.
/// * The role is adopted from the first descendant when this root's
///   role is a placeholder (`Group`/`Unknown`/`GenericContainer`).
///
/// The merged properties build the root node, so descendant values
/// and advertised actions (for example a child's slider increment)
/// are carried by the root, and descendant nodes are hidden.
///
/// A descendant label comes from its [`SemanticsProperties`] first,
/// then its `AccessibilityNode` label, then plain
/// [`Text`](bevy::ui::widget::Text) content for descendants without
/// semantics of their own (the text fallback is skipped under an
/// already-labelled ancestor, so a label wrapping its own text merges
/// only once).
///
/// Descendants without any of those contribute no label, but their
/// flags/values still merge when they carry properties. Subtrees
/// under an excluding `ExcludeSemanticsNode` are pruned (nothing
/// merges out of an excluded subtree).
///
/// Nested merge roots merge frame-synchronously: roots are processed
/// deepest-first from cached effective properties, so an outer root
/// sees the inner root's fully merged node in the same frame instead
/// of lagging one frame behind.
///
/// Removing this marker (an `on_remove` hook) unhides the descendants
/// and rebuilds the root node from its own properties. Requires
/// `sync_merged_semantics_system` after the properties sync
/// (registered by `UiFoundationPlugin` in that order).
pub struct MergeSemantics {
    style: UiStyle,
    properties: SemanticsProperties,
    children: Vec<AnyUiElement>,
}

impl MergeSemantics {
    /// Creates a merge container with default (group) properties.
    #[must_use]
    pub fn new() -> Self {
        Self {
            style: UiStyle::default(),
            properties: SemanticsProperties::new(Role::Group),
            children: Vec::new(),
        }
    }

    /// Replaces the properties carried by the merged node.
    #[must_use]
    pub fn properties(mut self, properties: SemanticsProperties) -> Self {
        self.properties = properties;
        self
    }

    /// Sets the node's own label, announced before the merged descendant
    /// labels.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.properties = std::mem::take(&mut self.properties).label(label);
        self
    }
}

impl Default for MergeSemantics {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for MergeSemantics {
    fn style_mut(&mut self) -> &mut UiStyle {
        &mut self.style
    }
}

impl ParentElement for MergeSemantics {
    fn children_mut(&mut self) -> &mut Vec<AnyUiElement> {
        &mut self.children
    }
}

impl IntoUiElement for MergeSemantics {
    fn spawn_into(self, commands: &mut Commands, parent: Option<Entity>) -> Entity {
        let root = self.style.spawn_node_entity(commands, parent);
        let node = self.properties.to_accesskit_node();
        commands.entity(root).insert((
            self.properties,
            AccessibilityNode(node),
            MergeSemanticsNode,
        ));
        for child in self.children {
            child.spawn_into(commands, Some(root));
        }
        root
    }
}

#[cfg(test)]
mod tests {
    use accesskit::{Action, Invalid, Live, NodeId, Role, Toggled};
    use bevy_a11y::AccessibilityRequested;

    use super::{SemanticsProperties, accessibility_sync_enabled};

    #[test]
    fn slider_properties_build_ranged_node_with_actions() {
        let properties = SemanticsProperties::slider("Volume", 2.5, 10.0, 0.0);
        let node = properties.to_accesskit_node();
        assert_eq!(node.role(), Role::Slider);
        assert_eq!(node.label(), Some("Volume"));
        // Inverted bounds normalise and the value clamps into them.
        assert_eq!(node.numeric_value(), Some(2.5));
        assert_eq!(node.min_numeric_value(), Some(0.0));
        assert_eq!(node.max_numeric_value(), Some(10.0));
        assert!(node.supports_action(Action::Increment));
        assert!(node.supports_action(Action::Decrement));
        assert!(node.supports_action(Action::SetValue));
        assert!(node.supports_action(Action::ScrollIntoView));
        assert!(!node.is_disabled());
    }

    #[test]
    fn text_field_flag_overrides_role_and_advertises_set_value() {
        let properties = SemanticsProperties::new(Role::GenericContainer).with_text_field(true);
        let node = properties.to_accesskit_node();
        assert_eq!(node.role(), Role::TextInput);
        assert!(node.supports_action(Action::SetValue));
        assert!(node.supports_action(Action::SetTextSelection));
        assert!(node.supports_action(Action::ReplaceSelectedText));
        assert!(node.supports_action(Action::Click));
    }

    #[test]
    fn flags_map_onto_node_and_disabled_withholds_actions() {
        let properties = SemanticsProperties::new(Role::CheckBox)
            .checked(Toggled::Mixed)
            .selected(true)
            .expanded(false)
            .live(Live::Assertive)
            .disabled(true);
        let node = properties.to_accesskit_node();
        assert_eq!(node.toggled(), Some(Toggled::Mixed));
        assert_eq!(node.is_selected(), Some(true));
        assert_eq!(node.is_expanded(), Some(false));
        assert_eq!(node.live(), Some(Live::Assertive));
        assert!(node.is_disabled());
        assert!(!node.supports_action(Action::Click));
        assert!(!node.supports_action(Action::Expand));
        // Flutter `showOnScreen` is not enabled-gated: a disabled node
        // still advertises ScrollIntoView (SEM-03).
        assert!(node.supports_action(Action::ScrollIntoView));
    }

    #[test]
    fn block_user_actions_strips_user_actions_but_keeps_focus() {
        // SEM-02 (`blockUserActions`, semantics.dart:157-159): only
        // the accessibility-focus actions survive masking, plus the
        // always-advertised ScrollIntoView.
        let node = SemanticsProperties::slider("Volume", 2.5, 0.0, 10.0)
            .block_user_actions(true)
            .long_press_action()
            .to_accesskit_node();
        assert!(node.supports_action(Action::Focus));
        assert!(node.supports_action(Action::ScrollIntoView));
        assert!(!node.supports_action(Action::Click));
        assert!(!node.supports_action(Action::Increment));
        assert!(!node.supports_action(Action::Decrement));
        assert!(!node.supports_action(Action::SetValue));
        assert!(!node.supports_action(Action::CustomAction));

        let button = SemanticsProperties::new(Role::Button)
            .block_user_actions(true)
            .expanded(false)
            .to_accesskit_node();
        assert!(button.supports_action(Action::Focus));
        assert!(!button.supports_action(Action::Click));
        assert!(!button.supports_action(Action::Expand));
    }

    #[test]
    fn exclude_semantics_publishes_hidden_node() {
        // SEM-02 (`excludeSemantics`, basic.dart:4308): the node is
        // hidden so AccessKit drops it and its subtree.
        let node = SemanticsProperties::new(Role::Button)
            .label("Save")
            .exclude_semantics(true)
            .to_accesskit_node();
        assert!(node.is_hidden());
        assert_eq!(node.label(), Some("Save"));
    }

    #[test]
    fn unset_selected_and_disabled_omit_their_properties() {
        // SEM-03: plain `bool` fields used to publish an explicit
        // false for every node; `Option<bool>` leaves unset unset
        // (Flutter `selected: bool?`, `semantics.dart`).
        let node = SemanticsProperties::new(Role::Button).to_accesskit_node();
        assert_eq!(node.is_selected(), None);
        assert!(!node.is_disabled());
        assert!(!SemanticsProperties::new(Role::Button).is_disabled());

        // Explicit false stays distinguishable for selected (mutually
        // exclusive group members always expose a value).
        let node = SemanticsProperties::new(Role::Tab)
            .selected(false)
            .to_accesskit_node();
        assert_eq!(node.is_selected(), Some(false));
    }

    #[test]
    fn expand_and_collapse_are_exclusive() {
        // Flutter `_semanticsGeneral`: an expanded node cannot have an
        // expand action and vice versa (`semantics.dart:656-668`).
        let collapsed = SemanticsProperties::new(Role::ComboBox)
            .expanded(false)
            .to_accesskit_node();
        assert!(collapsed.supports_action(Action::Expand));
        assert!(!collapsed.supports_action(Action::Collapse));

        let expanded = SemanticsProperties::new(Role::ComboBox)
            .expanded(true)
            .to_accesskit_node();
        assert!(expanded.supports_action(Action::Collapse));
        assert!(!expanded.supports_action(Action::Expand));
    }

    #[test]
    fn progress_indicator_is_not_adjustable() {
        // SEM-03: a progress bar announces its numeric value but
        // advertises no Increment/Decrement/SetValue actions.
        let node = SemanticsProperties::new(Role::ProgressIndicator)
            .numeric_range(0.5, 0.0, 1.0)
            .to_accesskit_node();
        assert_eq!(node.numeric_value(), Some(0.5));
        assert!(!node.supports_action(Action::Increment));
        assert!(!node.supports_action(Action::Decrement));
        assert!(!node.supports_action(Action::SetValue));
        assert!(node.supports_action(Action::ScrollIntoView));
    }

    #[test]
    fn new_semantics_fields_map_onto_accesskit_setters() {
        // SEM-02: headingLevel/linkUrl/readOnly/tooltip/isRequired/
        // validationResult/locale/controlsNodes/hint carriers
        // (`semantics.dart` SemanticsProperties -> AccessKit 0.24).
        let properties = SemanticsProperties::new(Role::Link)
            .heading_level(2)
            .link_url("https://example.invalid/docs")
            .read_only(true)
            .tooltip("Open the docs")
            .required(true)
            .invalid(Invalid::Grammar)
            .language("de-DE")
            .controls(vec![NodeId(11), NodeId(12)])
            .value_hint("Opens in a new tab");
        let node = properties.to_accesskit_node();
        assert_eq!(node.level(), Some(2));
        assert_eq!(node.url(), Some("https://example.invalid/docs"));
        assert!(node.is_read_only());
        assert_eq!(node.tooltip(), Some("Open the docs"));
        assert!(node.is_required());
        assert_eq!(node.invalid(), Some(Invalid::Grammar));
        assert_eq!(node.language(), Some("de-DE"));
        assert_eq!(node.controls(), [NodeId(11), NodeId(12)].as_slice());
        // No dedicated hint carrier in AccessKit 0.24: the hint lands
        // in state_description and never in description (SEM-02 trennt
        // `hint` von `description`).
        assert_eq!(node.state_description(), Some("Opens in a new tab"));
        assert_eq!(node.description(), None);
    }

    #[test]
    fn md3_extra_fields_map_and_data_only_fields_stay_off_the_node() {
        // WP-5/A-07: the fields carried over from `Md3A11yMeta`.
        // `mutually_exclusive` publishes an explicit unselected value;
        // the text-counter fields have no AccessKit carrier (the
        // former MD3 builder ignored them 1:1) and stay data-only;
        // step/text-direction do publish (Cupertino slider).
        let properties = SemanticsProperties::new(Role::RadioButton)
            .mutually_exclusive(true)
            .current_length(3)
            .max_length(8)
            .error_hint("Too short")
            .counter_text("3/8")
            .placeholder_text("Name")
            .numeric_value_step(0.5)
            .text_direction(accesskit::TextDirection::RightToLeft);
        let node = properties.to_accesskit_node();
        assert_eq!(node.is_selected(), Some(false));
        assert_eq!(node.numeric_value_step(), Some(0.5));
        assert_eq!(
            node.text_direction(),
            Some(accesskit::TextDirection::RightToLeft)
        );
        assert_eq!(node.value(), None, "counter/error data is not a value");
        assert_eq!(node.label(), None, "placeholder is not a label fallback");
        // AccessKit carries a placeholder natively (the Cupertino
        // text field publishes it there, WP-5/A-07).
        assert_eq!(node.placeholder(), Some("Name"));
        assert_eq!(node.state_description(), None);
        // The data round-trips on the properties for drivers/hosts.
        assert_eq!(properties.current_length, Some(3));
        assert_eq!(properties.max_length, Some(8));
        assert_eq!(properties.error_hint.as_deref(), Some("Too short"));
        assert_eq!(properties.counter_text.as_deref(), Some("3/8"));
        assert_eq!(properties.placeholder_text.as_deref(), Some("Name"));

        // Non-positive steps drop instead of reaching the node (the
        // slider sync's former guard).
        let node = SemanticsProperties::new(Role::Slider)
            .numeric_value_step(0.0)
            .to_accesskit_node();
        assert_eq!(node.numeric_value_step(), None);

        // Boundary-aware ranged controls withdraw the direction they
        // cannot move in (WP-5/A-07: the Cupertino picker wheel at
        // its last item offers no Increment, like Flutter's null
        // `onIncreased`).
        let node = SemanticsProperties::new(Role::SpinButton)
            .numeric_range(3.0, 0.0, 3.0)
            .can_increment(false)
            .to_accesskit_node();
        assert!(!node.supports_action(Action::Increment));
        assert!(node.supports_action(Action::Decrement));
        assert!(node.supports_action(Action::SetValue));
    }

    #[test]
    fn selectable_option_roles_advertise_click_and_focus() {
        // SEM-03 whitelist: menu checkbox/radio items and list-box
        // options are focusable/activatable like plain menu items.
        for role in [
            Role::MenuItemCheckBox,
            Role::MenuItemRadio,
            Role::ListBoxOption,
        ] {
            let node = SemanticsProperties::new(role).to_accesskit_node();
            assert!(node.supports_action(Action::Click), "{role:?} clicks");
            assert!(node.supports_action(Action::Focus), "{role:?} focuses");
        }
    }

    #[test]
    fn sync_gating_honours_requested_only_in_windowed_apps() {
        assert!(accessibility_sync_enabled(None, true));
        assert!(accessibility_sync_enabled(None, false));

        let requested = AccessibilityRequested::default();
        assert!(!requested.get(), "resource defaults to not-requested");
        assert!(
            !accessibility_sync_enabled(Some(&requested), true),
            "windowed + not requested pauses sync"
        );
        assert!(
            accessibility_sync_enabled(Some(&requested), false),
            "headless hosts keep syncing for tests/diagnostics"
        );

        requested.set(true);
        assert!(accessibility_sync_enabled(Some(&requested), true));
    }

    #[test]
    fn read_only_text_field_advertises_no_edit_actions() {
        // SEM-07: `readOnly` fields keep selection review but offer no
        // `SetValue`/`ReplaceSelectedText` (Flutter wires no text
        // setters onto read-only editable text).
        let node = SemanticsProperties::text_field("Name")
            .read_only(true)
            .to_accesskit_node();
        assert!(node.is_read_only());
        assert!(!node.supports_action(Action::SetValue));
        assert!(!node.supports_action(Action::ReplaceSelectedText));
        assert!(node.supports_action(Action::SetTextSelection));

        // Explicitly writable fields keep the full editing set.
        let node = SemanticsProperties::text_field("Name")
            .read_only(false)
            .to_accesskit_node();
        assert!(node.supports_action(Action::SetValue));
        assert!(node.supports_action(Action::ReplaceSelectedText));
    }

    #[test]
    fn character_lengths_publish_only_when_valid_for_the_value() {
        // SEM-07: AccessKit `character_lengths` are per-grapheme byte
        // lengths summing to the value's byte length ("e\u{301}x" is
        // 3 + 1 bytes over two grapheme clusters).
        let value = "e\u{301}x";
        let node = SemanticsProperties::text_field("Name")
            .value(value)
            .character_lengths(vec![3, 1])
            .to_accesskit_node();
        assert_eq!(node.character_lengths(), &[3, 1]);

        // A sum mismatch (stale lengths after an edit) drops the
        // property instead of publishing malformed lengths.
        let node = SemanticsProperties::text_field("Name")
            .value(value)
            .character_lengths(vec![1, 1])
            .to_accesskit_node();
        assert_eq!(node.character_lengths(), [0u8; 0]);

        // Zero-length entries are malformed too.
        let node = SemanticsProperties::text_field("Name")
            .value(value)
            .character_lengths(vec![0, 4])
            .to_accesskit_node();
        assert_eq!(node.character_lengths(), [0u8; 0]);
    }

    #[test]
    fn container_defaults_true_including_spread_construction() {
        // SEM-04: `container: false` is the opt-in upward-annotation
        // path; the default (and `..Default` spreads) must stay
        // standalone boundaries or every spread-built property set
        // would silently merge upward.
        assert!(SemanticsProperties::default().container);
        assert!(SemanticsProperties::new(Role::Button).container);
        let spread = SemanticsProperties {
            label: Some("x".to_owned()),
            ..SemanticsProperties::default()
        };
        assert!(spread.container);
        assert!(
            !SemanticsProperties::new(Role::Button)
                .container(false)
                .container
        );
    }

    #[test]
    fn custom_action_presets_carry_reserved_ids_and_labels() {
        // SEM-07 presets: LongPress/Dismiss/Copy/Cut/Paste ride
        // CustomAction because AccessKit 0.24 has no native carriers
        // (Flutter `onLongPress`/`onDismiss`/`onCopy`/`onCut`/`onPaste`,
        // `semantics.dart` SemanticsAction set).
        let properties = SemanticsProperties::new(Role::TextInput)
            .long_press_action()
            .dismiss_action()
            .copy_action()
            .cut_action()
            .paste_action();
        let node = properties.to_accesskit_node();
        assert!(node.supports_action(Action::CustomAction));
        let ids: Vec<i32> = node
            .custom_actions()
            .iter()
            .map(|action| action.id)
            .collect();
        assert_eq!(ids, vec![-1001, -1002, -1003, -1004, -1005]);
        let descriptions: Vec<&str> = node
            .custom_actions()
            .iter()
            .map(|action| action.description.as_ref())
            .collect();
        assert_eq!(
            descriptions,
            vec!["Long press", "Dismiss", "Copy", "Cut", "Paste"]
        );
    }

    #[test]
    fn sequential_focus_anchor_advertises_starting_point_action() {
        // SEM-05: the anchor action is the sortKey substitute
        // (AccessKit 0.24 has no sortKey carrier); it stays advertised
        // even on disabled nodes, like ScrollIntoView.
        let node = SemanticsProperties::new(Role::Button)
            .sequential_focus_anchor(true)
            .to_accesskit_node();
        assert!(node.supports_action(Action::SetSequentialFocusNavigationStartingPoint));

        let node = SemanticsProperties::new(Role::Button)
            .sequential_focus_anchor(true)
            .disabled(true)
            .to_accesskit_node();
        assert!(node.supports_action(Action::SetSequentialFocusNavigationStartingPoint));
        assert!(!node.supports_action(Action::Click));
    }
}
