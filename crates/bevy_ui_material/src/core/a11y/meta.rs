//! Semantic roles, accessibility metadata, and minimum touch targets.

use crate::core::interaction::Md3InteractionState;
use crate::core::layout::{Md3LayoutSpec, Md3SizeMode};
use crate::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};
use accesskit::{Invalid, Live, Role, Toggled};
use bevy::ecs::component::Component;
use bevy::math::Vec2;
use bevy_ui_foundation::SemanticsProperties;

/// Minimum touch target size in logical pixels, per Material Design 3.
pub const MIN_TOUCH_TARGET_DP: f32 = 48.0;

/// Stroke width of the Material Design 3 focus indicator in logical pixels.
pub const FOCUS_RING_WIDTH_DP: f32 = 3.0;

/// Gap between a control and its focus ring in logical pixels.
pub const FOCUS_RING_OFFSET_DP: f32 = 2.0;

/// Semantic role of an MD3 widget for accessibility backends.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3A11yRole {
    /// Pressable push or toggle button.
    Button,
    /// Inline hyperlink.
    Link,
    /// Checkbox with checked, unchecked, and mixed states.
    Checkbox,
    /// Radio button inside a group.
    RadioButton,
    /// On/off switch.
    Switch,
    /// Continuous value slider.
    Slider,
    /// Single-line or multi-line text input.
    TextInput,
    /// Search input with suggestions.
    SearchBox,
    /// Tab in a tab list.
    Tab,
    /// Container of a set of [`Self::Tab`] children.
    TabList,
    /// Panel revealed by the selected tab.
    TabPanel,
    /// Item in a menu.
    MenuItem,
    /// Container of a set of [`Self::MenuItem`] children.
    Menu,
    /// Group of related [`Self::RadioButton`] children.
    RadioGroup,
    /// Ordered or unordered collection of [`Self::ListItem`] children.
    List,
    /// Modal or non-modal dialog.
    Dialog,
    /// Alert dialog requiring acknowledgement.
    AlertDialog,
    /// Item in a list.
    ListItem,
    /// Named landmark region of the page or window.
    Region,
    /// Container of a navigation landmark.
    Navigation,
    /// Live status message that is announced without moving focus.
    Status,
    /// Section heading.
    Heading,
    /// Decorative or informative image.
    Image,
    /// Determinate progress bar (Flutter `SemanticsRole.progressBar`).
    ProgressBar,
    /// Indeterminate loading spinner (Flutter
    /// `SemanticsRole.loadingSpinner`, `progress_indicator.dart:146-161`):
    /// a progress indicator without a known value, so it carries a label
    /// but no numeric range. AccessKit has no dedicated spinner role, so
    /// this maps onto [`Role::ProgressIndicator`] without value bounds.
    LoadingSpinner,
    /// Tooltip describing another control.
    Tooltip,
    /// Unspecified or decorative element.
    #[default]
    Generic,
}

impl Md3A11yRole {
    /// Returns `true` for roles that accept keyboard focus and activation.
    ///
    /// Interactive roles are the ones that receive the `AccessKit` `Click` and
    /// `Focus` actions and that the `48 × 48 dp` touch-target rule applies to.
    #[must_use]
    pub const fn is_interactive(self) -> bool {
        matches!(
            self,
            Self::Button
                | Self::Link
                | Self::Checkbox
                | Self::RadioButton
                | Self::Switch
                | Self::Slider
                | Self::TextInput
                | Self::SearchBox
                | Self::Tab
                | Self::MenuItem
        )
    }
}

/// Maps an MD3 semantic role onto the `AccessKit` role vocabulary
/// (WP-5/A-07: the facade enum converts 1:1; new code should use
/// `accesskit::Role` directly).
impl From<Md3A11yRole> for Role {
    fn from(role: Md3A11yRole) -> Self {
        match role {
            Md3A11yRole::Button => Self::Button,
            Md3A11yRole::Link => Self::Link,
            Md3A11yRole::Checkbox => Self::CheckBox,
            Md3A11yRole::RadioButton => Self::RadioButton,
            Md3A11yRole::Switch => Self::Switch,
            Md3A11yRole::Slider => Self::Slider,
            Md3A11yRole::TextInput => Self::TextInput,
            Md3A11yRole::SearchBox => Self::SearchInput,
            Md3A11yRole::Tab => Self::Tab,
            Md3A11yRole::TabList => Self::TabList,
            Md3A11yRole::TabPanel => Self::TabPanel,
            Md3A11yRole::MenuItem => Self::MenuItem,
            Md3A11yRole::Menu => Self::Menu,
            Md3A11yRole::RadioGroup => Self::RadioGroup,
            Md3A11yRole::List => Self::List,
            Md3A11yRole::Dialog => Self::Dialog,
            Md3A11yRole::AlertDialog => Self::AlertDialog,
            Md3A11yRole::ListItem => Self::ListItem,
            Md3A11yRole::Region => Self::Region,
            Md3A11yRole::Navigation => Self::Navigation,
            Md3A11yRole::Status => Self::Status,
            Md3A11yRole::Heading => Self::Heading,
            Md3A11yRole::Image => Self::Image,
            Md3A11yRole::ProgressBar | Md3A11yRole::LoadingSpinner => Self::ProgressIndicator,
            Md3A11yRole::Tooltip => Self::Tooltip,
            Md3A11yRole::Generic => Self::GenericContainer,
        }
    }
}

/// Three-state toggle value exposed to assistive technology.
///
/// Material checkboxes and switches are binary, but tri-state checkboxes use
/// [`Self::Mixed`] to signal a partially checked group.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3A11yToggled {
    /// The control is currently off.
    #[default]
    False,
    /// The control is currently on.
    True,
    /// The control is partially on, as in a parent checkbox of a mixed group.
    Mixed,
}

/// Urgency with which a live region announces content changes.
///
/// Live regions back snackbars, validation messages, and status text that must
/// be spoken without moving focus.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3LiveRegion {
    /// Announced after the current utterance finishes.
    #[default]
    Polite,
    /// Announced immediately, interrupting the current utterance.
    Assertive,
}

/// Maps the facade toggle onto AccessKit's tri-state (WP-5/A-07).
impl From<Md3A11yToggled> for Toggled {
    fn from(toggled: Md3A11yToggled) -> Self {
        match toggled {
            Md3A11yToggled::False => Self::False,
            Md3A11yToggled::True => Self::True,
            Md3A11yToggled::Mixed => Self::Mixed,
        }
    }
}

/// Maps the facade live region onto AccessKit politeness (WP-5/A-07).
impl From<Md3LiveRegion> for Live {
    fn from(live: Md3LiveRegion) -> Self {
        match live {
            Md3LiveRegion::Polite => Self::Polite,
            Md3LiveRegion::Assertive => Self::Assertive,
        }
    }
}

/// Marker inserted next to [`SemanticsProperties`] that the MD3
/// projection system derived from [`Md3A11yMeta`]: it distinguishes
/// projection-owned properties (kept in sync from the meta) from
/// host-supplied properties (owned by the foundation sync alone,
/// WP-5/A-07).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Md3A11yProjected;

/// Accessibility metadata attached to an MD3 widget entity.
///
/// Preset facade (WP-5/A-07): MD3 widgets spawn this component as
/// their declarative a11y data (the parity driver reads it), and the
/// projection system converts it onto foundation
/// [`SemanticsProperties`], whose sync is the single
/// `AccessibilityNode` writer. New code should spawn
/// `SemanticsProperties` directly; this facade and its role/toggle/
/// live enums remain for one deprecation cycle and convert via the
/// `From` impls and [`Md3A11yMeta::to_semantics_properties`]. All
/// labels are optional; widgets fall back to their visible text.
#[derive(Component, Debug, Default, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public a11y metadata mirrors independent Flutter semantics flags (disabled/selected/mutually-exclusive/read-only)"
)]
pub struct Md3A11yMeta {
    /// Semantic role exposed to the accessibility tree.
    pub role: Md3A11yRole,
    /// Accessible name overriding visible text.
    pub label: Option<String>,
    /// Supplementary description or hint.
    pub description: Option<String>,
    /// Whether the widget is disabled for accessibility purposes.
    pub disabled: bool,
    /// Whether a text field is read-only for accessibility purposes
    /// (found-text-input WP-9/T28): published as read-only, which
    /// withholds the `SetValue`/`ReplaceSelectedText` actions from
    /// the node (Flutter `isReadOnly`, `rendering/editable.dart:1375,1384-1386`).
    pub read_only: bool,
    /// Per-grapheme byte lengths of the published text value
    /// (found-text-input WP-9/T28; AccessKit `character_lengths`):
    /// the text-input syncs fill this from the *display* text
    /// (masked for obscured fields), and the projection copies it
    /// onto the node properties so assistive-technology selection
    /// positions index the same grapheme clusters the handlers set.
    pub character_lengths: Vec<usize>,
    /// Text selection as `(anchor, focus)` grapheme indices into
    /// [`Self::character_lengths`] (found-text-input WP-9/T28;
    /// Flutter's `textSelection`, `rendering/editable.dart:1388`).
    pub text_selection: Option<(usize, usize)>,
    /// Whether the widget is currently selected or checked.
    pub selected: bool,
    /// Whether the widget belongs to a group where exactly one member is
    /// selected at a time (Flutter `inMutuallyExclusiveGroup`,
    /// `segmented_button.dart:634`). Members always expose an explicit
    /// selected value to assistive technology.
    pub mutually_exclusive: bool,
    /// Expanded state for disclosures, menus, and combination boxes.
    ///
    /// `None` means the concept does not apply and the `AccessKit` property is
    /// omitted, matching the platform convention.
    pub expanded: Option<bool>,
    /// Toggle state for checkboxes, switches, and toggle buttons.
    ///
    /// `None` omits the property so non-toggle widgets are not announced as
    /// "not checked".
    pub toggled: Option<Md3A11yToggled>,
    /// Current value of a ranged control, such as a slider or progress bar.
    pub numeric_value: Option<f64>,
    /// Lower bound of a ranged control.
    pub numeric_min: Option<f64>,
    /// Upper bound of a ranged control.
    pub numeric_max: Option<f64>,
    /// Textual value of a control, such as the formatted value of a picker.
    pub value_text: Option<String>,
    /// Formatted value after one increment action
    /// (Flutter `SemanticsConfiguration.increasedValue`, e.g. the
    /// slider's next percent/step text).
    ///
    /// Data-only (INT-01/INT-04): AccessKit 0.24 has no
    /// before/after-increment carrier, so this value is **not
    /// published to AccessKit nodes** — it is copied verbatim onto
    /// the foundation `SemanticsProperties` as portable data for
    /// custom a11y adapters/tests until AccessKit upgrades.
    pub increased_value: Option<String>,
    /// Formatted value after one decrement action
    /// (Flutter `SemanticsConfiguration.decreasedValue`).
    ///
    /// Data-only, exactly like [`Self::increased_value`]: no
    /// AccessKit 0.24 carrier exists, so this is not published to
    /// AccessKit nodes and remains portable data for custom a11y
    /// adapters/tests until AccessKit upgrades.
    pub decreased_value: Option<String>,
    /// Current text length in graphemes (WP-4/T12, `max/currentValueLength`).
    pub current_length: Option<usize>,
    /// Maximum text length when a limit is set (WP-4/T12).
    pub max_length: Option<usize>,
    /// Validation error hint announced with the control (WP-4/T12).
    pub error_hint: Option<String>,
    /// Character-counter text such as `3/8` (WP-4/T12).
    pub counter_text: Option<String>,
    /// Placeholder text, used as the label fallback for empty fields
    /// without a label (WP-4/T12).
    pub placeholder_text: Option<String>,
    /// Live-region urgency for announcements triggered by this widget.
    ///
    /// `None` leaves the widget outside the live-region protocol.
    pub live: Option<Md3LiveRegion>,
    /// Whether this widget is a single semantic container whose child
    /// semantics merge into it (Flutter `Card.semanticContainer`,
    /// `card.dart:91,253-267`), or `false` to keep child nodes explicit
    /// (`Semantics(explicitChildNodes: true)` there).
    ///
    /// `None` keeps the foundation default
    /// (`SemanticsProperties::container == true`).
    pub semantic_container: Option<bool>,
}

impl Md3A11yMeta {
    /// Creates metadata for `role` with no labels and enabled state.
    #[must_use]
    pub const fn new(role: Md3A11yRole) -> Self {
        Self {
            role,
            label: None,
            description: None,
            disabled: false,
            read_only: false,
            character_lengths: Vec::new(),
            text_selection: None,
            selected: false,
            mutually_exclusive: false,
            expanded: None,
            toggled: None,
            numeric_value: None,
            numeric_min: None,
            numeric_max: None,
            value_text: None,
            increased_value: None,
            decreased_value: None,
            current_length: None,
            max_length: None,
            error_hint: None,
            counter_text: None,
            placeholder_text: None,
            live: None,
            semantic_container: None,
        }
    }

    /// Sets the accessible name.
    #[must_use]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the accessible description.
    #[must_use]
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Marks the widget as read-only for accessibility purposes
    /// (found-text-input WP-9/T28).
    #[must_use]
    pub const fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Sets the per-grapheme byte lengths and `(anchor, focus)`
    /// grapheme selection of a text value (found-text-input
    /// WP-9/T28; see [`Self::character_lengths`]).
    #[must_use]
    pub fn with_text_selection(
        mut self,
        character_lengths: Vec<usize>,
        anchor: usize,
        focus: usize,
    ) -> Self {
        self.character_lengths = character_lengths;
        self.text_selection = Some((anchor, focus));
        self
    }

    /// Marks the widget as disabled.
    #[must_use]
    pub const fn with_disabled(mut self) -> Self {
        self.disabled = true;
        self
    }

    /// Marks the widget as selected or checked.
    #[must_use]
    pub const fn with_selected(mut self) -> Self {
        self.selected = true;
        self
    }

    /// Marks the widget as a member of a mutually exclusive selection
    /// group (Flutter `inMutuallyExclusiveGroup`).
    #[must_use]
    pub const fn with_mutually_exclusive(mut self) -> Self {
        self.mutually_exclusive = true;
        self
    }

    /// Sets the expanded state for a disclosure or popup.
    #[must_use]
    pub const fn with_expanded(mut self, expanded: bool) -> Self {
        self.expanded = Some(expanded);
        self
    }

    /// Sets the toggle state for a checkbox, switch, or toggle button.
    #[must_use]
    pub const fn with_toggled(mut self, toggled: Md3A11yToggled) -> Self {
        self.toggled = Some(toggled);
        self
    }

    /// Sets the current value and the bounds of a ranged control.
    ///
    /// Non-finite values are dropped so a degenerate range never reaches
    /// `AccessKit`. Inverted bounds are swapped, and a finite value is
    /// clamped into the (normalised) bounds here as well as at node-build
    /// time, so directly-assigned fields stay the only unvalidated path.
    #[must_use]
    pub const fn with_numeric_range(mut self, value: f64, min: f64, max: f64) -> Self {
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

    /// Sets the textual value of a control.
    #[must_use]
    pub fn with_value_text(mut self, text: impl Into<String>) -> Self {
        self.value_text = Some(text.into());
        self
    }

    /// Sets the formatted value announced for one increment action.
    /// Data-only (see [`Self::increased_value`]): not published to
    /// AccessKit 0.24, which has no carrier for it.
    #[must_use]
    pub fn with_increased_value(mut self, text: impl Into<String>) -> Self {
        self.increased_value = Some(text.into());
        self
    }

    /// Sets the formatted value announced for one decrement action.
    /// Data-only (see [`Self::decreased_value`]): not published to
    /// AccessKit 0.24, which has no carrier for it.
    #[must_use]
    pub fn with_decreased_value(mut self, text: impl Into<String>) -> Self {
        self.decreased_value = Some(text.into());
        self
    }

    /// Marks the widget as a live region with the given announcement urgency.
    #[must_use]
    pub const fn with_live(mut self, live: Md3LiveRegion) -> Self {
        self.live = Some(live);
        self
    }

    /// Sets whether child semantics merge into this node (Flutter
    /// `semanticContainer`, `card.dart:219-230`): `true` (the default
    /// when unset) makes the node a single semantic container, `false`
    /// keeps child nodes explicit.
    #[must_use]
    pub const fn with_semantic_container(mut self, semantic_container: bool) -> Self {
        self.semantic_container = Some(semantic_container);
        self
    }

    /// Preset adapter onto the foundation semantics surface (WP-15,
    /// SEM-01): builds the [`SemanticsProperties`] this metadata (plus
    /// the optional interaction state) represents, so node building
    /// has exactly one implementation — the foundation's.
    ///
    /// Parity with the former MD3 hand-built node: disabled is
    /// `meta.disabled || interaction.disabled`, selected is explicit
    /// for mutually-exclusive members and only-true otherwise — but
    /// only on roles that carry a genuine selected flag (md-inputs
    /// WP-3/T13): checkboxes and switches publish `toggled`/`checked`
    /// only (`checkbox.dart:615-618`, `switch.dart:1075-1076`), so a
    /// stray `interaction.selected` (the visual checked mirror) or a
    /// host-set mutually-exclusive flag never leaks a `selected`
    /// property onto their nodes. `interaction.error` publishes
    /// `Invalid::True`, and ranged
    /// values copy verbatim (the foundation normalises bounds/clamps
    /// at node-build time). The text-counter fields
    /// (`current_length`, `max_length`, `error_hint`, `counter_text`)
    /// have no AccessKit carrier; since WP-5 they ride along as
    /// data-only foundation fields (no node output, exactly as the
    /// old builder ignored them), so parity-driver data survives the
    /// conversion — `increased_value`/`decreased_value` ride along
    /// the same way (INT-01/INT-04: AccessKit 0.24 has no
    /// before/after-increment carrier, so they are portable data
    /// for custom a11y adapters/tests, never node output).
    /// `placeholder_text` does publish (AccessKit's
    /// `placeholder` property, WP-5/A-07). Foundation-only differences
    /// versus the old MD3 node are the intended SEM-03 corrections:
    /// every node advertises `ScrollIntoView`, sliders/spin buttons
    /// advertise the ranged actions, text inputs advertise the
    /// text-edit actions, and expand/collapse are exclusive.
    #[must_use]
    pub fn to_semantics_properties(
        &self,
        interaction: Option<&Md3InteractionState>,
    ) -> SemanticsProperties {
        let mut properties = SemanticsProperties::new(self.role.into());
        properties.label.clone_from(&self.label);
        properties.description.clone_from(&self.description);
        if self.disabled || interaction.is_some_and(|state| state.disabled) {
            properties.disabled = Some(true);
        }
        let selected = self.selected || interaction.is_some_and(|state| state.selected);
        if role_publishes_selected(self.role) {
            if self.mutually_exclusive {
                properties.selected = Some(selected);
                properties.mutually_exclusive = true;
            } else if selected {
                properties.selected = Some(true);
            }
        }
        properties.current_length = self.current_length;
        properties.max_length = self.max_length;
        properties.error_hint.clone_from(&self.error_hint);
        properties.counter_text.clone_from(&self.counter_text);
        properties
            .placeholder_text
            .clone_from(&self.placeholder_text);
        properties.expanded = self.expanded;
        properties.checked = self.toggled.map(Toggled::from);
        properties.numeric_value = self.numeric_value;
        properties.numeric_min = self.numeric_min;
        properties.numeric_max = self.numeric_max;
        properties.value.clone_from(&self.value_text);
        properties.increased_value.clone_from(&self.increased_value);
        properties.decreased_value.clone_from(&self.decreased_value);
        // WP-9/T28: read-only and the grapheme geometry ride along
        // so text-field nodes advertise exactly the actions their
        // handlers honour and publish the selection AT sees.
        if self.read_only {
            properties.read_only = Some(true);
        }
        properties
            .character_lengths
            .clone_from(&self.character_lengths);
        properties.text_selection = self.text_selection;
        properties.live = self.live.map(Live::from);
        if let Some(semantic_container) = self.semantic_container {
            properties.container = semantic_container;
        }
        if interaction.is_some_and(|state| state.error) {
            properties.invalid = Some(Invalid::True);
        }
        if self.role == Md3A11yRole::Slider {
            properties.slider = true;
        }
        properties
    }

    /// Consuming form of [`Self::to_semantics_properties`].
    #[must_use]
    pub fn into_semantics_properties(
        self,
        interaction: Option<&Md3InteractionState>,
    ) -> SemanticsProperties {
        self.to_semantics_properties(interaction)
    }

    /// Returns `true` when both dimensions satisfy [`MIN_TOUCH_TARGET_DP`].
    #[must_use]
    pub const fn meets_min_touch_target(width_dp: f32, height_dp: f32) -> bool {
        width_dp >= MIN_TOUCH_TARGET_DP && height_dp >= MIN_TOUCH_TARGET_DP
    }
}

/// Facade conversion (WP-5/A-07): the metadata without an interaction
/// state, as foundation properties.
impl From<&Md3A11yMeta> for SemanticsProperties {
    fn from(meta: &Md3A11yMeta) -> Self {
        meta.to_semantics_properties(None)
    }
}

/// Consuming facade conversion (WP-5/A-07).
impl From<Md3A11yMeta> for SemanticsProperties {
    fn from(meta: Md3A11yMeta) -> Self {
        meta.to_semantics_properties(None)
    }
}

/// Returns `true` for the roles that carry a genuine `selected`
/// property (md-inputs WP-3/T13).
///
/// Toggle buttons/chips (Flutter `Button` with `selected`), tabs,
/// menu items, list items, and radio buttons publish `selected`;
/// checkboxes and switches never do — they publish `toggled` only
/// (`checkbox.dart:615-618`, `switch.dart:1075-1076`), and radios
/// additionally mark their mutually-exclusive group membership
/// (`raw_radio.dart:225-227`).
const fn role_publishes_selected(role: Md3A11yRole) -> bool {
    matches!(
        role,
        Md3A11yRole::Button
            | Md3A11yRole::Tab
            | Md3A11yRole::MenuItem
            | Md3A11yRole::ListItem
            | Md3A11yRole::RadioButton
    )
}

/// Clamps a finite ranged-control `value` into `[min, max]` bounds.
///
/// Non-finite bounds are ignored (treated as unbounded on that side) and
/// inverted bounds are normalised by swapping, so directly-assigned
/// [`Md3A11yMeta`] fields can never produce an inverted or out-of-range
/// `AccessKit` node. The caller drops non-finite values before calling.
pub(super) const fn clamp_numeric(value: f64, min: Option<f64>, max: Option<f64>) -> f64 {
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

/// Returns how far a measured control is below the minimum touch target.
///
/// The result carries the missing width and height in logical pixels per axis;
/// an axis that already meets the minimum reports `0.0`. A control that
/// satisfies both axes returns `None`.
#[must_use]
pub const fn min_touch_target_deficit(size_dp: Vec2) -> Option<Vec2> {
    if Md3A11yMeta::meets_min_touch_target(size_dp.x, size_dp.y) {
        return None;
    }
    Some(Vec2::new(
        (MIN_TOUCH_TARGET_DP - size_dp.x).max(0.0),
        (MIN_TOUCH_TARGET_DP - size_dp.y).max(0.0),
    ))
}

/// Raises a minimum-size slot to `target_dp`.
///
/// Returns `true` when the value changed.
pub(super) fn raise_minimum_to(slot: &mut Option<f32>, target_dp: f32) -> bool {
    if slot.is_none_or(|value| value < target_dp) {
        *slot = Some(target_dp);
        true
    } else {
        false
    }
}

/// Raises a fixed length request to `target_dp`.
///
/// Returns `true` when the value changed.
pub(super) const fn raise_fixed_length_to(mode: &mut Md3SizeMode, target_dp: f32) -> bool {
    if let Md3SizeMode::Fixed(value) = *mode
        && value < target_dp
    {
        *mode = Md3SizeMode::Fixed(target_dp);
        true
    } else {
        false
    }
}

/// Enforces the density-adjusted minimum touch target on a layout specification.
///
/// With [`Md3MaterialTapTargetSize::Padded`], both minimum bounds are raised
/// to the density's per-axis padded tap targets ([`Md3VisualDensity::tap_target_width_dp`]
/// / [`Md3VisualDensity::tap_target_height_dp`]: 48 dp standard, 44 dp
/// comfortable, 40 dp compact — Flutter `kMinInteractiveDimension`
/// (`constants.dart:27`) adjusted by `VisualDensity.baseSizeAdjustment`,
/// `theme_data.dart:3307-3314`), and explicit [`Md3SizeMode::Fixed`]
/// requests below the minimum are promoted per axis. With
/// [`Md3MaterialTapTargetSize::ShrinkWrap`] no minimum is enforced and the
/// specification is returned unchanged (Flutter `shrinkWrap`,
/// `theme_data.dart:407-409`). Percentage and intrinsic requests are left
/// to the layout engine because their resolved size is not known before
/// layout. The function is idempotent and returns `true` when it changed
/// the specification.
#[must_use]
pub fn enforce_min_touch_target_with_density(
    spec: &mut Md3LayoutSpec,
    density: Md3VisualDensity,
    tap_target_size: Md3MaterialTapTargetSize,
) -> bool {
    if tap_target_size.is_shrink_wrap() {
        return false;
    }
    let target_width_dp = density.tap_target_width_dp();
    let target_height_dp = density.tap_target_height_dp();
    let min_width_changed = raise_minimum_to(&mut spec.min_width, target_width_dp);
    let fixed_width_changed = raise_fixed_length_to(&mut spec.width, target_width_dp);
    let min_height_changed = raise_minimum_to(&mut spec.min_height, target_height_dp);
    let fixed_height_changed = raise_fixed_length_to(&mut spec.height, target_height_dp);
    min_width_changed || fixed_width_changed || min_height_changed || fixed_height_changed
}

/// Enforces the `48 × 48 dp` minimum touch target on a layout specification.
///
/// Compatibility façade over [`enforce_min_touch_target_with_density`] with
/// standard density and a padded tap target — exactly the historical
/// behaviour. Prefer the density-aware form with the active theme's
/// [`Md3VisualDensity`] and [`Md3MaterialTapTargetSize`].
#[must_use]
pub fn enforce_min_touch_target(spec: &mut Md3LayoutSpec) -> bool {
    enforce_min_touch_target_with_density(
        spec,
        Md3VisualDensity::STANDARD,
        Md3MaterialTapTargetSize::Padded,
    )
}

#[cfg(test)]
mod tests {
    use super::enforce_min_touch_target_with_density;
    use crate::core::layout::{Md3LayoutSpec, Md3SizeMode};
    use crate::foundations::visual_density::{Md3MaterialTapTargetSize, Md3VisualDensity};

    /// A spec with undersized fixed requests on both axes.
    fn undersized_spec() -> Md3LayoutSpec {
        Md3LayoutSpec::default()
            .with_width(Md3SizeMode::Fixed(32.0))
            .with_height(Md3SizeMode::Fixed(24.0))
    }

    #[test]
    fn padded_standard_density_enforces_the_48dp_minimum() {
        let mut spec = undersized_spec();
        assert!(enforce_min_touch_target_with_density(
            &mut spec,
            Md3VisualDensity::STANDARD,
            Md3MaterialTapTargetSize::Padded,
        ));
        assert_eq!(spec.width, Md3SizeMode::Fixed(48.0));
        assert_eq!(spec.height, Md3SizeMode::Fixed(48.0));
        assert_eq!(spec.min_width, Some(48.0));
        assert_eq!(spec.min_height, Some(48.0));
        // Idempotent: a second pass changes nothing.
        assert!(!enforce_min_touch_target_with_density(
            &mut spec,
            Md3VisualDensity::STANDARD,
            Md3MaterialTapTargetSize::Padded,
        ));
    }

    #[test]
    fn padded_compact_density_enforces_the_40dp_minimum() {
        // Compact preset (-2/-2): 48 - 8 = 40 dp per axis
        // (theme_data.dart:3225 + constants.dart:27).
        let mut spec = undersized_spec();
        assert!(enforce_min_touch_target_with_density(
            &mut spec,
            Md3VisualDensity::COMPACT,
            Md3MaterialTapTargetSize::Padded,
        ));
        assert_eq!(spec.width, Md3SizeMode::Fixed(40.0));
        assert_eq!(spec.height, Md3SizeMode::Fixed(40.0));
        assert_eq!(spec.min_width, Some(40.0));
        assert_eq!(spec.min_height, Some(40.0));
    }

    #[test]
    fn padded_asymmetric_density_enforces_per_axis_targets() {
        // custom(+1, -2): width target 48 + 4 = 52, height target 48 - 8 = 40.
        let mut spec = undersized_spec();
        assert!(enforce_min_touch_target_with_density(
            &mut spec,
            Md3VisualDensity::custom(1.0, -2.0),
            Md3MaterialTapTargetSize::Padded,
        ));
        assert_eq!(spec.width, Md3SizeMode::Fixed(52.0));
        assert_eq!(spec.height, Md3SizeMode::Fixed(40.0));
        assert_eq!(spec.min_width, Some(52.0));
        assert_eq!(spec.min_height, Some(40.0));
    }

    #[test]
    fn shrink_wrap_enforces_no_minimum() {
        // theme_data.dart:407-409 (desktop default): the spec is untouched.
        let mut spec = undersized_spec();
        assert!(!enforce_min_touch_target_with_density(
            &mut spec,
            Md3VisualDensity::STANDARD,
            Md3MaterialTapTargetSize::ShrinkWrap,
        ));
        assert_eq!(spec, undersized_spec());
    }

    #[test]
    fn percentage_and_intrinsic_requests_are_left_alone() {
        let mut spec = Md3LayoutSpec::default();
        assert!(enforce_min_touch_target_with_density(
            &mut spec,
            Md3VisualDensity::STANDARD,
            Md3MaterialTapTargetSize::Padded,
        ));
        assert_eq!(spec.width, Md3SizeMode::Fit);
        assert_eq!(spec.min_width, Some(48.0));
    }
}
