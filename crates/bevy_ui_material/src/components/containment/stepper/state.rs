//! Step definitions, stepper state, and geometry constants.

use crate::core::interaction::Md3InteractionState;
use crate::foundations::color::SemanticToken;
use crate::foundations::state_property::Md3StateProperty;
use crate::foundations::typography::TypeScaleToken;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ui::Overflow;

/// Diameter of a step marker in density-independent pixels.
pub const STEPPER_MARKER_SIZE_DP: f32 = 24.0;

/// Length of one connector segment in density-independent pixels.
pub const STEPPER_CONNECTOR_LENGTH_DP: f32 = 16.0;

/// Thickness of a connector line in density-independent pixels.
pub const STEPPER_CONNECTOR_THICKNESS_DP: f32 = 1.0;

/// Horizontal padding of a step header in density-independent pixels.
pub const STEPPER_HEADER_PADDING_DP: f32 = 24.0;

/// Vertical padding around one step icon in density-independent pixels.
///
/// Flutter wraps every step icon in `Padding(vertical: 8.0)`
/// (`stepper.dart:521-522, 553-554`), so the padded icon box is
/// `8 + 24 + 8 = 40 dp` tall before the connector lines are added.
pub const STEPPER_ICON_VERTICAL_PADDING_DP: f32 = 8.0;

/// Default height of one vertical step header in density-independent pixels:
/// connector `16` + icon padding `8` + marker `24` + icon padding `8` +
/// connector `16` (`stepper.dart:480-484, 520-526, 771-778`).
///
/// Uses the default marker size; a custom step icon size changes the actual
/// layout height.
pub const STEPPER_VERTICAL_HEADER_HEIGHT_DP: f32 = 2.0f32.mul_add(
    STEPPER_CONNECTOR_LENGTH_DP + STEPPER_ICON_VERTICAL_PADDING_DP,
    STEPPER_MARKER_SIZE_DP,
);

/// Height of the horizontal stepper header row in density-independent pixels.
///
/// Flutter wraps each horizontal step icon in a `SizedBox(height: 72.0)`
/// (`stepper.dart:894-905`); the surrounding header padding is horizontal only.
pub const STEPPER_HORIZONTAL_HEADER_HEIGHT_DP: f32 = 72.0;

/// Height of the horizontal header row when any step carries a label.
///
/// Flutter uses `height: _isLabel() ? 104.0 : 72.0` (`stepper.dart:895`),
/// where `_isLabel()` is true when *any* step has a non-null `label`
/// (`stepper.dart:464-466`).
pub const STEPPER_HORIZONTAL_HEADER_HEIGHT_WITH_LABEL_DP: f32 = 104.0;

/// Height of one horizontal label slot (above and below the icon) in dp
/// (`stepper.dart:899, 901-902`: `SizedBox(height: 24.0)` twice).
pub const STEPPER_LABEL_SLOT_HEIGHT_DP: f32 = 24.0;

/// Resolves the horizontal header-row height for `has_label`
/// (`_isLabel() ? 104.0 : 72.0`, `stepper.dart:895`).
#[must_use]
pub const fn stepper_horizontal_header_height(has_label: bool) -> f32 {
    if has_label {
        STEPPER_HORIZONTAL_HEADER_HEIGHT_WITH_LABEL_DP
    } else {
        STEPPER_HORIZONTAL_HEADER_HEIGHT_DP
    }
}

/// Height of the default continue/cancel controls row in dp
/// (`SizedBox(height: 48.0)`, `stepper.dart:629-630`).
pub const STEPPER_CONTROLS_HEIGHT_DP: f32 = 48.0;

/// Visual height of a default step-control button in dp: the
/// standard M3 button height painted inside the `48 dp` tap-target
/// row (`stepper.dart:627-677`).
pub const STEPPER_CONTROLS_BUTTON_HEIGHT_DP: f32 = 40.0;

/// Top padding above the controls row in dp
/// (`Padding(top: 16.0)`, `stepper.dart:627-628`).
pub const STEPPER_CONTROLS_TOP_PADDING_DP: f32 = 16.0;

/// Horizontal padding inside one controls button in dp
/// (`EdgeInsets.symmetric(horizontal: 16.0)`, `stepper.dart:625`).
pub const STEPPER_CONTROLS_BUTTON_PADDING_DP: f32 = 16.0;

/// Corner radius of the default controls buttons in dp
/// (`BorderRadius.all(Radius.circular(2))`, `stepper.dart:622-624`).
pub const STEPPER_CONTROLS_RADIUS_DP: f32 = 2.0;

/// Start gap between the continue and cancel buttons in dp
/// (`EdgeInsetsDirectional.only(start: 8.0)`, `stepper.dart:658-659`).
pub const STEPPER_CONTROLS_GAP_DP: f32 = 8.0;

/// Total height the default controls add to a vertical step body in dp:
/// top padding `16` plus the `48 dp` row (`stepper.dart:627-631`).
pub const STEPPER_CONTROLS_TOTAL_HEIGHT_DP: f32 =
    STEPPER_CONTROLS_TOP_PADDING_DP + STEPPER_CONTROLS_HEIGHT_DP;

/// Gap between the marker and the title block in density-independent pixels.
pub const STEPPER_TITLE_GAP_DP: f32 = 12.0;

/// Leading inset of the expanded step content in density-independent pixels.
pub const STEPPER_CONTENT_START_DP: f32 = 60.0;

/// Trailing inset of the expanded step content in density-independent pixels.
pub const STEPPER_CONTENT_END_DP: f32 = 24.0;

/// Bottom inset of the expanded step content in density-independent pixels.
pub const STEPPER_CONTENT_BOTTOM_DP: f32 = 24.0;

/// Visual state of one step.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3StepState {
    /// Shows the step number.
    #[default]
    Indexed,
    /// Shows a pencil icon.
    Editing,
    /// Shows a checkmark.
    Complete,
    /// Dimmed to 38 % and not interactive.
    Disabled,
    /// Shows an exclamation mark in the `error` role.
    Error,
}

impl Md3StepState {
    /// Every state in stable order.
    pub const ALL: [Self; 5] = [
        Self::Indexed,
        Self::Editing,
        Self::Complete,
        Self::Disabled,
        Self::Error,
    ];

    /// Returns `true` for [`Self::Disabled`].
    #[must_use]
    pub const fn is_disabled(self) -> bool {
        matches!(self, Self::Disabled)
    }

    /// Returns `true` for [`Self::Error`].
    #[must_use]
    pub const fn is_error(self) -> bool {
        matches!(self, Self::Error)
    }
}

/// Main axis of a stepper.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3StepperAxis {
    /// Steps stacked vertically with their content in between.
    #[default]
    Vertical,
    /// Step headers in a row with the active content below.
    Horizontal,
}

impl Md3StepperAxis {
    /// Every axis in stable order.
    pub const ALL: [Self; 2] = [Self::Vertical, Self::Horizontal];

    /// Returns `true` for [`Self::Horizontal`].
    #[must_use]
    pub const fn is_horizontal(self) -> bool {
        matches!(self, Self::Horizontal)
    }
}

/// Content source of one step body (WP-29-1, NAV-05).
///
/// Flutter's `Step.content` is a `Widget` (`stepper.dart:148`); the
/// crate keeps its plain-text convenience and adds a pre-spawned entity
/// slot, mirroring the navigation destinations' custom widget slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Md3StepContentSource {
    /// Plain text rendered with `bodyMedium` in the `onSurface` role.
    Text(String),
    /// Pre-spawned host entity reparented under the step body slot; the
    /// host owns its `Node` layout.
    Entity(Entity),
}

impl From<&str> for Md3StepContentSource {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

impl From<String> for Md3StepContentSource {
    fn from(text: String) -> Self {
        Self::Text(text)
    }
}

impl From<&String> for Md3StepContentSource {
    fn from(text: &String) -> Self {
        Self::Text(text.clone())
    }
}

impl From<Entity> for Md3StepContentSource {
    fn from(entity: Entity) -> Self {
        Self::Entity(entity)
    }
}

/// Smallest step-icon edge in dp Flutter accepts (`stepper.dart:122, 234-241`).
pub const STEPPER_MIN_ICON_SIZE_DP: f32 = 24.0;

/// Largest step-icon edge in dp Flutter accepts (`stepper.dart:125, 234-241`).
pub const STEPPER_MAX_ICON_SIZE_DP: f32 = 80.0;

/// Sanitises one Flutter `stepIconWidth`/`stepIconHeight` value: finite
/// values inside `24..=80 dp` survive, everything else clears to `None`
/// (the release-mode analogue of Flutter's debug asserts).
const fn sanitise_icon_size(value: Option<f32>) -> Option<f32> {
    match value {
        Some(value)
            if value.is_finite()
                && value >= STEPPER_MIN_ICON_SIZE_DP
                && value <= STEPPER_MAX_ICON_SIZE_DP =>
        {
            Some(value)
        }
        _ => None,
    }
}

/// How a stepper clips its step content (`Stepper.clipBehavior`,
/// `stepper.dart:229, 382-389`, default `Clip.none`).
///
/// The backend only has a rectangular clip, so the three clipping
/// variants all map onto [`Overflow::clip`] (the crate's established
/// portable mapping for Flutter's `Clip` family) while
/// [`Self::None`] maps onto [`Overflow::visible`] bounds.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3StepperClipBehavior {
    /// Do not clip step content to the stepper bounds (Flutter
    /// `Clip.none`, the default).
    #[default]
    None,
    /// Clip with hard edges (Flutter `Clip.hardEdge`).
    HardEdge,
    /// Clip with anti-aliased edges (Flutter `Clip.antiAlias`).
    AntiAlias,
    /// Clip with anti-aliasing and a save layer (Flutter
    /// `Clip.antiAliasWithSaveLayer`).
    AntiAliasWithSaveLayer,
}

impl Md3StepperClipBehavior {
    /// Every clip behaviour in stable declaration order.
    pub const ALL: [Self; 4] = [
        Self::None,
        Self::HardEdge,
        Self::AntiAlias,
        Self::AntiAliasWithSaveLayer,
    ];

    /// Returns `true` when content is clipped to the stepper bounds.
    #[must_use]
    pub const fn clips_content(self) -> bool {
        !matches!(self, Self::None)
    }

    /// `bevy_ui` overflow value for this behaviour on an expanded body.
    #[must_use]
    pub const fn overflow(self) -> Overflow {
        match self {
            Self::None => Overflow::visible(),
            Self::HardEdge | Self::AntiAlias | Self::AntiAliasWithSaveLayer => Overflow::clip(),
        }
    }
}

/// Per-step visual overrides (`Step.stepStyle`, `stepper.dart:181, 1051-1094`).
///
/// Every slot is optional and defaults to the stepper's state-derived
/// paint:
///
/// - `color`/`error_color`: marker circle fill and error triangle
///   (`StepStyle.color`/`errorColor`).
/// - `connector_color`/`connector_thickness_dp`: the horizontal connector
///   after this step (`StepStyle.connectorColor`/`connectorThickness`,
///   horizontal-only in Flutter).
/// - `index_color`/`index_style`: marker content ink and type scale (the
///   portable parts of `StepStyle.indexStyle`).
/// - `title_color`/`subtitle_color`/`label_color`: the header texts.
/// - `shape_radius_dp`: marker circle radius (default half the icon edge).
///
/// Border, shadow and gradient slots have no Bevy-portable equivalent on
/// the marker node and stay unmodelled.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct Md3StepStyle {
    /// Marker circle fill override (`StepStyle.color`).
    pub color: Option<SemanticToken>,
    /// Error triangle colour override (`StepStyle.errorColor`).
    pub error_color: Option<SemanticToken>,
    /// Horizontal connector after this step (`StepStyle.connectorColor`).
    pub connector_color: Option<SemanticToken>,
    /// Horizontal connector thickness override in dp
    /// (`StepStyle.connectorThickness`).
    pub connector_thickness_dp: Option<f32>,
    /// Marker content ink override (index number / glyph).
    pub index_color: Option<SemanticToken>,
    /// Marker content type scale (`StepStyle.indexStyle` scale part).
    pub index_style: Option<TypeScaleToken>,
    /// Title ink override.
    pub title_color: Option<SemanticToken>,
    /// Subtitle ink override.
    pub subtitle_color: Option<SemanticToken>,
    /// Horizontal under-icon label ink override.
    pub label_color: Option<SemanticToken>,
    /// Marker corner radius override in dp; default is half the
    /// smaller icon edge (a circle).
    pub shape_radius_dp: Option<f32>,
}

impl Md3StepStyle {
    /// Creates an empty style (every slot inherits the defaults).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            color: None,
            error_color: None,
            connector_color: None,
            connector_thickness_dp: None,
            index_color: None,
            index_style: None,
            title_color: None,
            subtitle_color: None,
            label_color: None,
            shape_radius_dp: None,
        }
    }

    /// Overrides the marker circle fill (`StepStyle.color`).
    #[must_use]
    pub const fn color(mut self, token: SemanticToken) -> Self {
        self.color = Some(token);
        self
    }

    /// Overrides the error triangle colour (`StepStyle.errorColor`).
    #[must_use]
    pub const fn error_color(mut self, token: SemanticToken) -> Self {
        self.error_color = Some(token);
        self
    }

    /// Overrides the horizontal connector after this step
    /// (`StepStyle.connectorColor`).
    #[must_use]
    pub const fn connector_color(mut self, token: SemanticToken) -> Self {
        self.connector_color = Some(token);
        self
    }

    /// Overrides the horizontal connector thickness in dp.
    #[must_use]
    pub const fn connector_thickness_dp(mut self, thickness_dp: f32) -> Self {
        self.connector_thickness_dp = if thickness_dp.is_finite() && thickness_dp >= 0.0 {
            Some(thickness_dp)
        } else {
            None
        };
        self
    }

    /// Overrides the marker content ink.
    #[must_use]
    pub const fn index_color(mut self, token: SemanticToken) -> Self {
        self.index_color = Some(token);
        self
    }

    /// Overrides the marker content type scale.
    #[must_use]
    pub const fn index_style(mut self, style: TypeScaleToken) -> Self {
        self.index_style = Some(style);
        self
    }

    /// Overrides the title ink.
    #[must_use]
    pub const fn title_color(mut self, token: SemanticToken) -> Self {
        self.title_color = Some(token);
        self
    }

    /// Overrides the subtitle ink.
    #[must_use]
    pub const fn subtitle_color(mut self, token: SemanticToken) -> Self {
        self.subtitle_color = Some(token);
        self
    }

    /// Overrides the horizontal under-icon label ink.
    #[must_use]
    pub const fn label_color(mut self, token: SemanticToken) -> Self {
        self.label_color = Some(token);
        self
    }

    /// Overrides the marker corner radius in dp.
    #[must_use]
    pub const fn shape_radius_dp(mut self, radius_dp: f32) -> Self {
        self.shape_radius_dp = if radius_dp.is_finite() && radius_dp >= 0.0 {
            Some(radius_dp)
        } else {
            None
        };
        self
    }

    /// Resolves the marker corner radius for an icon box of
    /// `width_dp` × `height_dp`: the configured radius wins, otherwise
    /// half the smaller edge (the default circle).
    #[must_use]
    pub const fn resolved_shape_radius_dp(self, width_dp: f32, height_dp: f32) -> f32 {
        match self.shape_radius_dp {
            Some(radius) if radius.is_finite() && radius >= 0.0 => radius,
            _ => {
                let edge = if width_dp < height_dp {
                    width_dp
                } else {
                    height_dp
                };
                edge / 2.0
            }
        }
    }
}

/// Resolved global stepper configuration carried on the spawned root.
///
/// Mirrors Flutter's `Stepper.connectorColor` (`WidgetStateProperty`,
/// selected/disabled states, `stepper.dart:360, 472-478`),
/// `stepIconWidth`/`stepIconHeight` (`:226-227, 373-377`) and
/// `clipBehavior` (`:229, 389`).
///
/// The builder sanitises on entry; the `resolved_*` helpers re-sanitise so
/// hand-built configurations stay in Flutter's accepted ranges.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct Md3StepperConfiguration {
    /// Connector colour property resolved against the selected
    /// (active segment) / disabled (inactive segment) states.
    pub connector_color: Option<Md3StateProperty<SemanticToken>>,
    /// Requested step-icon width in dp (`Stepper.stepIconWidth`).
    pub step_icon_width_dp: Option<f32>,
    /// Requested step-icon height in dp (`Stepper.stepIconHeight`).
    pub step_icon_height_dp: Option<f32>,
    /// Step-content clipping (`Stepper.clipBehavior`).
    pub clip_behavior: Md3StepperClipBehavior,
}

impl Default for Md3StepperConfiguration {
    fn default() -> Self {
        Self {
            connector_color: None,
            step_icon_width_dp: None,
            step_icon_height_dp: None,
            clip_behavior: Md3StepperClipBehavior::None,
        }
    }
}

impl Md3StepperConfiguration {
    /// Creates the default configuration (Flutter defaults).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            connector_color: None,
            step_icon_width_dp: None,
            step_icon_height_dp: None,
            clip_behavior: Md3StepperClipBehavior::None,
        }
    }

    /// Resolves the configured connector token for one segment:
    /// `active` segments resolve the selected state, inactive ones the
    /// disabled state (Flutter `_connectorColor`, `stepper.dart:472-478`).
    #[must_use]
    pub fn connector_token(&self, active: bool) -> Option<SemanticToken> {
        let property = self.connector_color.as_ref()?;
        let state = if active {
            Md3InteractionState {
                selected: true,
                ..Md3InteractionState::new()
            }
        } else {
            Md3InteractionState {
                disabled: true,
                ..Md3InteractionState::new()
            }
        };
        property.resolve(state).copied()
    }

    /// Resolves the effective step-icon width in dp: the configured
    /// width wins, then the height (Flutter requires both equal when
    /// both are set; the crate mirrors a lone value onto the other
    /// axis), otherwise the 24 dp default.
    #[must_use]
    pub const fn resolved_icon_width_dp(&self) -> f32 {
        match sanitise_icon_size(self.step_icon_width_dp) {
            Some(size) => size,
            None => match sanitise_icon_size(self.step_icon_height_dp) {
                Some(size) => size,
                None => STEPPER_MARKER_SIZE_DP,
            },
        }
    }

    /// Resolves the effective step-icon height in dp (see
    /// [`Self::resolved_icon_width_dp`]).
    #[must_use]
    pub const fn resolved_icon_height_dp(&self) -> f32 {
        match sanitise_icon_size(self.step_icon_height_dp) {
            Some(size) => size,
            None => match sanitise_icon_size(self.step_icon_width_dp) {
                Some(size) => size,
                None => STEPPER_MARKER_SIZE_DP,
            },
        }
    }
}

/// One step of an `Md3Stepper`.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3Step {
    /// Step title.
    pub title: String,
    /// Optional subtitle below the title.
    pub subtitle: Option<String>,
    /// Optional content; every step's body stays mounted and collapses
    /// while the step is inactive, like Flutter's cross-fade /
    /// `Visibility` panels (`stepper.dart:791-841, 933-942`).
    pub content: Option<String>,
    /// Optional pre-spawned host-built content entity (WP-29-1, NAV-05).
    ///
    /// Flutter's `Step.content` is an arbitrary widget; when set, this
    /// entity is reparented under the step body slot (keeping its own
    /// `Node` layout) *instead of* the plain text [`Self::content`],
    /// exactly like `Md3NavigationDestination::custom_widget`.
    ///
    /// The body still cross-fades and collapses with the step; each entity
    /// can be placed in one step only and is owned by the stepper tree
    /// afterwards.
    pub content_widget: Option<Entity>,
    /// Optional label rendered under the icon in the horizontal layout
    /// (`Step.label`, `stepper.dart:899-902`). When *any* step carries a
    /// label the horizontal header row grows from `72 dp` to `104 dp`
    /// (`_isLabel()`, `stepper.dart:464-466, 895`); vertical headers do
    /// not render the label.
    pub label: Option<String>,
    /// Visual state of the marker.
    pub state: Md3StepState,
    /// Whether the step starts painted active (`Step.isActive`).
    pub active: bool,
    /// Explicit marker text overriding the state-derived marker content.
    ///
    /// This is the data-form counterpart of Flutter's
    /// `Stepper.stepIconBuilder` returning a `Text` widget
    /// (`stepper.dart:489-501`): the vendored gallery passes `Text('!')`
    /// for the error step (`containment.dart:2032, 2146-2147`), while the
    /// crate default for [`Md3StepState::Error`] stays the `warning` icon
    /// glyph.
    ///
    /// The override renders as ordinary text inside the marker circle;
    /// `None` keeps the state-derived marker (index number, edit/check
    /// glyph, or the warning glyph for error steps).
    pub marker_text: Option<String>,
    /// Optional pre-spawned host-built title entity (`Step.title` as a
    /// widget, `stepper.dart:146, 156`). When set, it is reparented
    /// into the header's title slot *instead of* the plain-text
    /// [`Self::title`] (which still feeds the header's accessibility
    /// label); the host owns its `Node` layout.
    pub title_widget: Option<Entity>,
    /// Optional pre-spawned host-built subtitle entity
    /// (`Step.subtitle` as a widget, `stepper.dart:147, 162`). When
    /// set, it replaces the plain-text [`Self::subtitle`] under the
    /// title, exactly like [`Self::title_widget`] for the title.
    pub subtitle_widget: Option<Entity>,
    /// Per-step visual overrides (`Step.stepStyle`,
    /// `stepper.dart:181`); empty keeps every state-derived default.
    pub style: Md3StepStyle,
}

impl Md3Step {
    /// Creates an indexed step with the given title.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            content: None,
            content_widget: None,
            label: None,
            state: Md3StepState::Indexed,
            active: false,
            marker_text: None,
            title_widget: None,
            subtitle_widget: None,
            style: Md3StepStyle::new(),
        }
    }

    /// Sets the subtitle.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Sets the step content from plain text or a pre-spawned entity
    /// ([`Md3StepContentSource`], WP-29-1/NAV-05).
    #[must_use]
    pub fn content(mut self, content: impl Into<Md3StepContentSource>) -> Self {
        match content.into() {
            Md3StepContentSource::Text(text) => {
                self.content = Some(text);
                self.content_widget = None;
            }
            Md3StepContentSource::Entity(entity) => {
                self.content_widget = Some(entity);
                self.content = None;
            }
        }
        self
    }

    /// Sets a pre-spawned host-built content `entity` for this step
    /// (WP-29-1, NAV-05; see [`Self::content_widget`]).
    #[must_use]
    pub fn content_entity(mut self, entity: Entity) -> Self {
        self.content_widget = Some(entity);
        self.content = None;
        self
    }

    /// Sets a pre-spawned host-built content `entity` for this step
    /// (alias for [`Self::content_entity`] matching the field name).
    #[must_use]
    pub fn content_widget(self, entity: Entity) -> Self {
        self.content_entity(entity)
    }

    /// Sets a pre-spawned host-built content `entity` for this step
    /// (alias for [`Self::content_entity`]).
    #[must_use]
    pub fn custom_content(self, entity: Entity) -> Self {
        self.content_entity(entity)
    }

    /// Returns `true` when this step carries plain-text or entity content.
    #[must_use]
    pub const fn has_content(&self) -> bool {
        self.content.is_some() || self.content_widget.is_some()
    }

    /// Sets the horizontal-layout label rendered under the icon
    /// (`Step.label`, `stepper.dart:753-762, 899-902`).
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Returns `true` when this step carries a horizontal label.
    #[must_use]
    pub const fn has_label(&self) -> bool {
        self.label.is_some()
    }

    /// Sets the visual state.
    #[must_use]
    pub const fn state(mut self, state: Md3StepState) -> Self {
        self.state = state;
        self
    }

    /// Paints the step active (`Step.isActive`); see [`Md3StepStatus`].
    #[must_use]
    pub const fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Sets a pre-spawned host-built title `entity` (`Step.title` as a
    /// widget). The plain-text title still feeds the header's
    /// accessibility label; the entity keeps its own `Node`.
    #[must_use]
    pub const fn title_entity(mut self, entity: Entity) -> Self {
        self.title_widget = Some(entity);
        self
    }

    /// Alias for [`Self::title_entity`] matching the field name.
    #[must_use]
    pub const fn title_widget(self, entity: Entity) -> Self {
        self.title_entity(entity)
    }

    /// Sets a pre-spawned host-built subtitle `entity`
    /// (`Step.subtitle` as a widget).
    #[must_use]
    pub const fn subtitle_entity(mut self, entity: Entity) -> Self {
        self.subtitle_widget = Some(entity);
        self
    }

    /// Alias for [`Self::subtitle_entity`] matching the field name.
    #[must_use]
    pub const fn subtitle_widget(self, entity: Entity) -> Self {
        self.subtitle_entity(entity)
    }

    /// Sets the per-step visual overrides (`Step.stepStyle`).
    #[must_use]
    pub const fn style(mut self, style: Md3StepStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets explicit marker text, replacing the state-derived marker
    /// content (index number, edit/check glyph, or — for error steps —
    /// the `warning` icon glyph).
    ///
    /// Mirrors a Flutter `stepIconBuilder` that returns a `Text` widget
    /// for this step, e.g. the gallery's `Text('!')` for the error step
    /// (`containment.dart:2032, 2146-2147`).
    #[must_use]
    pub fn marker_text(mut self, text: impl Into<String>) -> Self {
        self.marker_text = Some(text.into());
        self
    }
}

/// The part of one step an app changes while the stepper lives.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3StepStatus {
    /// Marker content and interactivity (`Step.state`).
    pub state: Md3StepState,
    /// Paints the marker and connector active (`Step.isActive`). It does
    /// not select the step; [`Md3StepperState::current_step`] does.
    pub active: bool,
}

/// [`Md3StepStatus`] of every step, on the stepper root. Filled from the
/// steps at spawn; write to it to change a step later.
#[derive(Component, Debug, Default, Clone, PartialEq, Eq, Hash)]
pub struct Md3StepperSteps(pub Vec<Md3StepStatus>);

impl Md3StepperSteps {
    /// Whether the step at `index` is painted active.
    #[must_use]
    pub fn is_active(&self, index: usize) -> bool {
        self.0.get(index).is_some_and(|step| step.active)
    }
}

/// Runtime state of a spawned `Md3Stepper`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3StepperState {
    /// Index of the active step.
    pub current_step: usize,
    /// Number of steps.
    pub step_count: usize,
}

impl Md3StepperState {
    /// Creates a stepper state positioned on step `current_step`.
    #[must_use]
    pub const fn new(current_step: usize, step_count: usize) -> Self {
        Self {
            current_step,
            step_count,
        }
    }

    /// Returns `true` when `index` is the active step.
    #[must_use]
    pub const fn is_current(self, index: usize) -> bool {
        index == self.current_step
    }

    /// Returns `true` when another step can be reached.
    #[must_use]
    pub const fn can_continue(self) -> bool {
        self.current_step + 1 < self.step_count
    }

    /// Advances to the next step. Returns `true` when the index changed.
    pub const fn next(&mut self) -> bool {
        if self.can_continue() {
            self.current_step += 1;
            true
        } else {
            false
        }
    }

    /// Returns to the previous step. Returns `true` when the index changed.
    pub const fn back(&mut self) -> bool {
        if self.current_step > 0 {
            self.current_step -= 1;
            true
        } else {
            false
        }
    }

    /// Moves to `index`, clamped into range. Returns `true` on change.
    pub const fn go_to(&mut self, index: usize) -> bool {
        let target = if self.step_count == 0 {
            0
        } else if index < self.step_count {
            index
        } else {
            self.step_count - 1
        };
        if target == self.current_step {
            false
        } else {
            self.current_step = target;
            true
        }
    }
}

/// Marks the header row of one step.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3StepHeader(pub usize);

/// Marks the content area of the active step.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3StepContent(pub usize);

/// Marks the scrollable container of a spawned stepper.
///
/// Flutter lays the vertical steps out in a `ListView`
/// (`stepper.dart:844-876`, `shrinkWrap: true`, `physics: widget.physics`)
/// and the horizontal panels plus controls in a second `ListView`
/// (`stepper.dart:956-970`).
///
/// The crate mirrors both with one foundation scroll bundle: this marker
/// sits on the `Overflow::scroll_y` node that carries `ScrollPosition`,
/// `ScrollViewState` (with the builder's
/// [`bevy_ui_foundation::ScrollPhysics`]), and `ScrollConfig`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3StepperScrollView;

/// Which default stepper control a button represents.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3StepControlKind {
    /// Advances to the next step (`onStepContinue`, `stepper.dart:600-610`).
    #[default]
    Continue,
    /// Returns to the previous step (`onStepCancel`, `stepper.dart:600-610`).
    Cancel,
}

/// Back-reference from a default continue/cancel button to its stepper.
///
/// Activation moves [`Md3StepperState`] (`next`/`back`) and emits
/// [`super::Md3StepContinue`] / [`super::Md3StepCancelled`] with the
/// step index that was current at activation, mirroring the header-tap
/// observer contract.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3StepControlButton {
    /// Stepper root entity.
    pub owner: Entity,
    /// Continue or cancel.
    pub kind: Md3StepControlKind,
}

/// Which default controls of a stepper are enabled.
///
/// The counterpart of Flutter leaving `onStepContinue`/`onStepCancel`
/// `null`, which disables the button on every step (`stepper.dart`,
/// `_buildVerticalControls`). Both are enabled by default; an app changes
/// the component on the stepper root at any time, for example to disable
/// Cancel on the first step.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3StepperControls {
    /// Whether the Continue button can be activated.
    pub continue_enabled: bool,
    /// Whether the Cancel button can be activated.
    pub cancel_enabled: bool,
}

impl Default for Md3StepperControls {
    fn default() -> Self {
        Self {
            continue_enabled: true,
            cancel_enabled: true,
        }
    }
}

impl Md3StepperControls {
    /// Whether the control `kind` is disabled.
    #[must_use]
    pub const fn disables(self, kind: Md3StepControlKind) -> bool {
        match kind {
            Md3StepControlKind::Continue => !self.continue_enabled,
            Md3StepControlKind::Cancel => !self.cancel_enabled,
        }
    }
}
