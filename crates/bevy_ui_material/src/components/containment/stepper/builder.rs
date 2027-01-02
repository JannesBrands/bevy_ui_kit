//! Stepper builder and spawning orchestration.
//!
//! Every step's content body stays mounted from spawn, collapsed to zero
//! height while inactive: Flutter's vertical stepper cross-fades each step's
//! content in place (`stepper.dart:791-841`) and the horizontal layout keeps
//! every panel mounted behind a `Visibility` (`stepper.dart:933-942`), so the
//! bodies are never spawned/despawned on a step change — the transition only
//! un-collapses the entering body and collapses the exiting one.

use super::controls::{
    mount_custom_controls, spawn_default_step_controls, spawn_stepper_scroll_view,
};
use super::state::{
    Md3Step, Md3StepStatus, Md3StepperAxis, Md3StepperClipBehavior, Md3StepperConfiguration,
    Md3StepperControls, Md3StepperState, Md3StepperSteps, STEPPER_CONNECTOR_THICKNESS_DP,
    STEPPER_CONTENT_BOTTOM_DP, STEPPER_CONTENT_END_DP, STEPPER_CONTENT_START_DP,
    STEPPER_CONTROLS_TOP_PADDING_DP, STEPPER_CONTROLS_TOTAL_HEIGHT_DP, STEPPER_HEADER_PADDING_DP,
    STEPPER_ICON_VERTICAL_PADDING_DP, STEPPER_MAX_ICON_SIZE_DP, STEPPER_MIN_ICON_SIZE_DP,
    STEPPER_TITLE_GAP_DP, stepper_horizontal_header_height,
};
use super::transition::Md3StepperTransition;
use super::widgets::{
    Md3StepConnectorKind, StepBodyContent, StepBodyLine, spawn_horizontal_connector,
    spawn_horizontal_step_label, spawn_label_slot_spacer, spawn_step_body, spawn_step_header,
    spawn_step_label, spawn_step_label_block, spawn_step_marker, spawn_vertical_connector,
};
use crate::components::containment::{directional_padding, insets_to_rect};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::layout::{Md3Align, Md3Direction, Md3EdgeInsets, Md3LayoutSpec, Md3SizeMode};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::ThemeElevation;
use crate::foundations::state_property::Md3StateProperty;
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor};
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::picking::Pickable;
use bevy::ui::{AlignItems, BackgroundColor, FlexDirection, Node, UiRect, Val};
use bevy_ui_foundation::ScrollPhysics;
use bevy_ui_foundation::numeric::positive_or;

/// Flutter's default horizontal `Stepper` header `Material.elevation`
/// (`material/stepper.dart:947`, `widget.elevation ?? 2`).
const STEPPER_DEFAULT_HORIZONTAL_ELEVATION_DP: f32 = 2.0;

/// Sanitises one `stepIconWidth`/`stepIconHeight` value to Flutter's
/// accepted `24..=80 dp` range (`stepper.dart:234-241`).
const fn sanitize_icon_size(value: f32) -> Option<f32> {
    if value.is_finite() && value >= STEPPER_MIN_ICON_SIZE_DP && value <= STEPPER_MAX_ICON_SIZE_DP {
        Some(value)
    } else {
        None
    }
}

/// Sanitises every edge of a stepper padding/margin override.
const fn sanitize_insets(insets: Md3EdgeInsets) -> Md3EdgeInsets {
    Md3EdgeInsets::new(
        positive_or(insets.top, 0.0),
        positive_or(insets.right, 0.0),
        positive_or(insets.bottom, 0.0),
        positive_or(insets.left, 0.0),
    )
}

/// Builder for a Material Design 3 stepper.
///
/// Step contents are snapshotted at spawn: the transition keeps its own
/// copy of every step's content text for the deterministic fallback body
/// heights it lerps between. Mutating a [`Md3Step`] after spawn therefore
/// has no effect on a spawned stepper — respawn the stepper to change
/// content.
///
/// Selection (`current_step`) is runtime state and does move without
/// respawning.
///
/// WP-29-1 (NAV-05) adds Flutter's step configuration surface:
/// `margin`/`margin_dp`, `stepIconMargin`/`step_icon_margin_dp`,
/// `headerPadding`/`header_padding_dp`,
/// `contentPadding`/`content_padding_dp`, horizontal `elevation`/
/// `elevation_dp`, and the `onStepTapped` gate (`on_step_tapped(false)`
/// leaves headers non-interactive).
///
/// [`Md3Step::content`] accepts either plain text or a pre-spawned host
/// entity ([`Md3Step::content_entity`]).
///
/// WP-31 (NAV-02) completes the remaining Flutter surface: per-step
/// [`Md3Step::style`] (`Step.stepStyle`), the global connector colour
/// property (`connector_color`), the step-icon box constraints
/// (`step_icon_width_dp`/`step_icon_height_dp`/`step_icon_size_dp`,
/// Flutter's `24..=80 dp` range), and `clip_behavior`
/// (`Stepper.clipBehavior`).
///
/// Optional custom title/subtitle entities on [`Md3Step`] stay
/// supported too (plain strings remain the default).
///
/// The resolved configuration lands on the root as
/// [`Md3StepperConfiguration`] for hosts/tests to inspect.
///
/// Like Flutter's `Stepper` it never moves by itself: header taps,
/// Continue and Cancel only report ([`Md3StepTapped`](super::Md3StepTapped),
/// [`Md3StepContinue`](super::Md3StepContinue),
/// [`Md3StepCancelled`](super::Md3StepCancelled)). The app writes
/// [`Md3StepperState::current_step`], and [`Md3StepperSteps`] to change a
/// step's state or active paint.
///
/// ```ignore
/// Md3Stepper::new()
///     .step(Md3Step::new("Address").active(true).content("Street"))
///     .step(Md3Step::new("Payment"))
///     .spawn(parent, theme);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Md3Stepper {
    steps: Vec<Md3Step>,
    axis: Md3StepperAxis,
    current_step: usize,
    connector_thickness_dp: f32,
    show_connector: bool,
    label: Option<String>,
    physics: ScrollPhysics,
    show_controls: bool,
    controls_enabled: Md3StepperControls,
    custom_controls: Option<Entity>,
    margin: Option<Md3EdgeInsets>,
    step_icon_margin: Option<Md3EdgeInsets>,
    header_padding: Option<Md3EdgeInsets>,
    content_padding: Option<Md3EdgeInsets>,
    elevation: Option<ThemeElevation>,
    on_step_tapped: bool,
    connector_color: Option<Md3StateProperty<SemanticToken>>,
    step_icon_width_dp: Option<f32>,
    step_icon_height_dp: Option<f32>,
    clip_behavior: Md3StepperClipBehavior,
}

impl Md3Stepper {
    /// Creates an empty vertical stepper.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            steps: Vec::new(),
            axis: Md3StepperAxis::Vertical,
            current_step: 0,
            connector_thickness_dp: STEPPER_CONNECTOR_THICKNESS_DP,
            show_connector: true,
            label: None,
            physics: ScrollPhysics::Clamping,
            show_controls: true,
            controls_enabled: Md3StepperControls {
                continue_enabled: true,
                cancel_enabled: true,
            },
            custom_controls: None,
            margin: None,
            step_icon_margin: None,
            header_padding: None,
            content_padding: None,
            elevation: None,
            on_step_tapped: true,
            connector_color: None,
            step_icon_width_dp: None,
            step_icon_height_dp: None,
            clip_behavior: Md3StepperClipBehavior::None,
        }
    }

    /// Appends one step.
    #[must_use]
    pub fn step(mut self, step: Md3Step) -> Self {
        self.steps.push(step);
        self
    }

    /// Appends several steps.
    #[must_use]
    pub fn steps<I>(mut self, steps: I) -> Self
    where
        I: IntoIterator<Item = Md3Step>,
    {
        self.steps.extend(steps);
        self
    }

    /// Sets the main axis.
    #[must_use]
    pub const fn axis(mut self, axis: Md3StepperAxis) -> Self {
        self.axis = axis;
        self
    }

    /// Sets the active step.
    #[must_use]
    pub const fn current_step(mut self, current_step: usize) -> Self {
        self.current_step = current_step;
        self
    }

    /// Sets the connector line thickness.
    #[must_use]
    pub const fn connector_thickness(mut self, thickness_dp: f32) -> Self {
        self.connector_thickness_dp = thickness_dp;
        self
    }

    /// Shows or hides the connector lines.
    #[must_use]
    pub const fn show_connector(mut self, show_connector: bool) -> Self {
        self.show_connector = show_connector;
        self
    }

    /// Sets the accessible label of the stepper region.
    #[must_use]
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the scroll physics of the step list (`Stepper.physics`,
    /// `stepper.dart:848, 959`; default clamping).
    #[must_use]
    pub const fn physics(mut self, physics: ScrollPhysics) -> Self {
        self.physics = physics;
        self
    }

    /// Shows or hides the default Continue/Cancel controls.
    ///
    /// Flutter always renders `_buildVerticalControls` unless a custom
    /// `controlsBuilder` replaces it (`stepper.dart:600-611, 830, 967`),
    /// so the default is visible; hide it to mirror a
    /// `controlsBuilder` that returns an empty box (as the vendored
    /// gallery does).
    #[must_use]
    pub const fn show_controls(mut self, show_controls: bool) -> Self {
        self.show_controls = show_controls;
        self
    }

    /// Sets which default controls start enabled
    /// ([`Md3StepperControls`]).
    #[must_use]
    pub const fn controls_enabled(mut self, enabled: Md3StepperControls) -> Self {
        self.controls_enabled = enabled;
        self
    }

    /// Sets a host-built controls subtree, replacing the default
    /// Continue/Cancel row (`Stepper.controlsBuilder`,
    /// `stepper.dart:600-611`).
    ///
    /// One pre-spawned entity can only mount once: a vertical stepper
    /// places it in the spawn-active step's body and re-parents it into
    /// the active step's body on every step change (WP-25-4, NAV-12),
    /// a horizontal stepper mounts it in its single controls row below
    /// the panels.
    ///
    /// The entity's own buttons are host-owned — drive the stepper by
    /// writing [`Md3StepperState`]; the built-in `Md3StepContinue` /
    /// `Md3StepCancelled` events only fire from the default controls.
    #[must_use]
    pub const fn custom_controls(mut self, controls: Entity) -> Self {
        self.custom_controls = Some(controls);
        self
    }

    /// Overrides the outer margin of the stepper
    /// (`Stepper.margin`, `stepper.dart:222, 350`; Flutter only
    /// documents it for the vertical layout). Directional start/end
    /// edges resolve with the theme direction; negative or non-finite
    /// edges collapse to `0.0`.
    #[must_use]
    pub const fn margin(mut self, margin: Md3EdgeInsets) -> Self {
        self.margin = Some(sanitize_insets(margin));
        self
    }

    /// Sets a uniform outer margin in density-independent pixels
    /// (see [`Self::margin`]).
    #[must_use]
    pub const fn margin_dp(mut self, margin_dp: f32) -> Self {
        self.margin = Some(Md3EdgeInsets::all(positive_or(margin_dp, 0.0)));
        self
    }

    /// Overrides the step icon margin (`Stepper.stepIconMargin`,
    /// `stepper.dart:228, 522, 554, 792-799, 907, 916`).
    ///
    /// Unset uses Flutter's per-site defaults: vertical `8 dp` icon
    /// padding, `12 dp` horizontal title start gap, `8 dp` horizontal
    /// connector padding, and no vertical body start adjustment. When
    /// set, the same insets pad every marker wrapper, the horizontal
    /// title/connector padding, and add their `left` edge to the
    /// vertical content start padding.
    #[must_use]
    pub const fn step_icon_margin(mut self, margin: Md3EdgeInsets) -> Self {
        self.step_icon_margin = Some(sanitize_insets(margin));
        self
    }

    /// Sets a uniform step icon margin in density-independent pixels
    /// (see [`Self::step_icon_margin`]).
    #[must_use]
    pub const fn step_icon_margin_dp(mut self, margin_dp: f32) -> Self {
        self.step_icon_margin = Some(Md3EdgeInsets::all(positive_or(margin_dp, 0.0)));
        self
    }

    /// Overrides the padding around every step header
    /// (`Stepper.headerPadding`, `stepper.dart:230, 442, 768, 949`;
    /// Flutter default `EdgeInsets.symmetric(horizontal: 24.0)`).
    #[must_use]
    pub const fn header_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.header_padding = Some(sanitize_insets(padding));
        self
    }

    /// Sets the header padding in density-independent pixels; the value
    /// is the horizontal padding (Flutter's default shape, vertical
    /// zero).
    #[must_use]
    pub const fn header_padding_dp(mut self, padding_dp: f32) -> Self {
        self.header_padding = Some(Md3EdgeInsets::axes(0.0, positive_or(padding_dp, 0.0)));
        self
    }

    /// Overrides the padding around every step content body
    /// (`Stepper.contentPadding`, `stepper.dart:231, 798, 881`).
    ///
    /// Unset uses Flutter's axis defaults: horizontal
    /// `EdgeInsets.all(24.0)`, vertical
    /// `EdgeInsetsDirectional.only(start: 60.0, end: 24.0, bottom: 24.0)`.
    /// With [`Self::step_icon_margin`] set, its `left` edge is added to
    /// the vertical start padding, like Flutter's
    /// `effectiveVerticalContentPadding`.
    #[must_use]
    pub const fn content_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.content_padding = Some(sanitize_insets(padding));
        self
    }

    /// Sets the same content padding on all four sides in
    /// density-independent pixels (see [`Self::content_padding`]).
    #[must_use]
    pub const fn content_padding_dp(mut self, padding_dp: f32) -> Self {
        self.content_padding = Some(Md3EdgeInsets::all(positive_or(padding_dp, 0.0)));
        self
    }

    /// Overrides the horizontal header elevation
    /// (`Stepper.elevation`, `stepper.dart:221, 947`) with a discrete
    /// M3 level ([`ElevationLevel`](crate::foundations::elevation::ElevationLevel))
    /// or a continuous dp height. The default is Flutter's `2 dp`
    /// `Material(elevation: 2)` on the horizontal header row; vertical
    /// steppers ignore it.
    #[must_use]
    pub fn elevation(mut self, elevation: impl Into<ThemeElevation>) -> Self {
        self.elevation = Some(elevation.into());
        self
    }

    /// Overrides the horizontal header elevation with a continuous
    /// height in density-independent pixels (Flutter's `elevation` is a
    /// free `double`; default `2 dp`).
    #[must_use]
    pub const fn elevation_dp(mut self, elevation_dp: f32) -> Self {
        self.elevation = Some(ThemeElevation::at_dp(elevation_dp));
        self
    }

    /// Gates header taps (`Stepper.onStepTapped`, `stepper.dart:217,
    /// 865, 888`).
    ///
    /// The crate exposes `onStepTapped` as the [`super::Md3StepTapped`]
    /// entity event and keeps headers tappable by default for backwards
    /// compatibility; `false` mirrors Flutter's absent callback by
    /// dropping the button/focus/tap observer contract from every
    /// header (clicking, activating, or tab-focusing does nothing).
    #[must_use]
    pub const fn on_step_tapped(mut self, enabled: bool) -> Self {
        self.on_step_tapped = enabled;
        self
    }

    /// Alias for [`Self::on_step_tapped`] naming the header interaction.
    #[must_use]
    pub const fn header_tappable(self, enabled: bool) -> Self {
        self.on_step_tapped(enabled)
    }

    /// Overrides the connector line colour in every segment
    /// (`Stepper.connectorColor`, `stepper.dart:360, 472-478`): active
    /// segments resolve the selected entry, inactive ones the disabled
    /// entry of the property (see [`Self::connector_color_property`]
    /// for the per-state form). Unset keeps `primary`/`outlineVariant`.
    /// A per-step [`Md3StepStyle::connector_color`](super::state::Md3StepStyle)
    /// still wins on its horizontal connector.
    #[must_use]
    pub const fn connector_color(mut self, token: SemanticToken) -> Self {
        self.connector_color = Some(Md3StateProperty::constant(token));
        self
    }

    /// Sets the connector colour as a full state property
    /// (`Stepper.connectorColor` as `WidgetStateProperty<Color>`,
    /// `stepper.dart:352-360`): the selected entry paints active
    /// segments, the disabled entry inactive ones, and the default
    /// entry any segment neither state claims.
    #[must_use]
    pub const fn connector_color_property(
        mut self,
        property: Md3StateProperty<SemanticToken>,
    ) -> Self {
        self.connector_color = Some(property);
        self
    }

    /// Overrides the step-icon width in dp (`Stepper.stepIconWidth`,
    /// `stepper.dart:226-227, 376-377`). Flutter accepts `24..=80 dp`
    /// and requires the width to equal the height when both are set;
    /// out-of-range values clear back to the 24 dp default, and a lone
    /// width mirrors onto the height (see
    /// [`Md3StepperConfiguration::resolved_icon_height_dp`]).
    #[must_use]
    pub const fn step_icon_width_dp(mut self, width_dp: f32) -> Self {
        self.step_icon_width_dp = sanitize_icon_size(width_dp);
        self
    }

    /// Overrides the step-icon height in dp (`Stepper.stepIconHeight`;
    /// see [`Self::step_icon_width_dp`]).
    #[must_use]
    pub const fn step_icon_height_dp(mut self, height_dp: f32) -> Self {
        self.step_icon_height_dp = sanitize_icon_size(height_dp);
        self
    }

    /// Pins the step-icon box to a square of `size_dp` (Flutter's
    /// equal width/height form of `stepIconWidth`/`stepIconHeight`).
    #[must_use]
    pub const fn step_icon_size_dp(mut self, size_dp: f32) -> Self {
        self.step_icon_width_dp = sanitize_icon_size(size_dp);
        self.step_icon_height_dp = sanitize_icon_size(size_dp);
        self
    }

    /// Sets how step content clips to the stepper bounds
    /// (`Stepper.clipBehavior`, `stepper.dart:229, 382-389`; default
    /// [`Md3StepperClipBehavior::None`], Flutter's `Clip.none`).
    /// Collapsed step bodies always clip regardless, so their mounted
    /// content stays hidden at zero height.
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: Md3StepperClipBehavior) -> Self {
        self.clip_behavior = clip_behavior;
        self
    }

    /// Spawns the stepper as a child of `parent` and returns its root entity.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            steps,
            axis,
            current_step,
            connector_thickness_dp,
            show_connector,
            label,
            physics,
            show_controls,
            controls_enabled,
            custom_controls,
            margin,
            step_icon_margin,
            header_padding,
            content_padding,
            elevation,
            on_step_tapped,
            connector_color,
            step_icon_width_dp,
            step_icon_height_dp,
            clip_behavior,
        } = self;

        let step_count = steps.len();
        let current_step = current_step.min(step_count.saturating_sub(1));
        let statuses = Md3StepperSteps(
            steps
                .iter()
                .map(|step| Md3StepStatus {
                    state: step.state,
                    active: step.active,
                })
                .collect(),
        );
        let thickness = connector_thickness_dp.max(0.0);
        // WP-31 (NAV-02): resolve the Flutter configuration surface
        // once — the icon box drives every marker node below, the two
        // connector colours paint active/inactive segments (global
        // `connectorColor` property over the primary/outlineVariant
        // defaults), and `clip_behavior` bounds expanded bodies.
        let configuration = Md3StepperConfiguration {
            connector_color,
            step_icon_width_dp,
            step_icon_height_dp,
            clip_behavior,
        };
        let icon_width_dp = configuration.resolved_icon_width_dp();
        let icon_height_dp = configuration.resolved_icon_height_dp();
        let active_connector = configuration
            .connector_token(true)
            .unwrap_or(SemanticToken::Primary);
        // Without a `connectorColor` override the inactive segments
        // paint Flutter's grey-400 fallback, not a scheme role
        // (`stepper.dart:478`); `None` carries that fallback through
        // the connector paint recipe.
        let inactive_connector = configuration.connector_token(false);

        let mut a11y = Md3A11yMeta::new(Md3A11yRole::Region);
        if let Some(label) = &label {
            a11y = a11y.with_label(label.clone());
        }

        // WP-29-1 (NAV-05): resolve the Flutter padding/margin surface
        // before spawning so spawn and the transition restore share one
        // exact padding rectangle.
        let header_insets =
            header_padding.unwrap_or_else(|| Md3EdgeInsets::axes(0.0, STEPPER_HEADER_PADDING_DP));
        let header_padding_rect = directional_padding(
            theme.direction,
            header_insets.left,
            header_insets.top,
            header_insets.right,
            header_insets.bottom,
        );
        let content_insets = content_padding.unwrap_or_else(|| {
            if axis.is_horizontal() {
                Md3EdgeInsets::all(STEPPER_HEADER_PADDING_DP)
            } else {
                Md3EdgeInsets::new(
                    0.0,
                    STEPPER_CONTENT_END_DP,
                    STEPPER_CONTENT_BOTTOM_DP,
                    STEPPER_CONTENT_START_DP,
                )
            }
        });
        let start_extra = if axis.is_horizontal() {
            0.0
        } else {
            step_icon_margin.map_or(0.0, |insets| insets.left)
        };
        let content_padding_rect = directional_padding(
            theme.direction,
            content_insets.left + start_extra,
            content_insets.top,
            content_insets.right,
            content_insets.bottom,
        );
        // Horizontal panels sit in the content `ListView` whose padding
        // wraps panels and controls together (`stepper.dart:956-970`):
        // the panel itself has no bottom padding, so the controls row
        // below it starts right after the panel's top padding.
        let body_padding_rect = if axis.is_horizontal() {
            UiRect {
                bottom: Val::ZERO,
                ..content_padding_rect
            }
        } else {
            content_padding_rect
        };
        let icon_margin = step_icon_margin.map_or_else(
            || UiRect::vertical(Val::Px(STEPPER_ICON_VERTICAL_PADDING_DP)),
            insets_to_rect,
        );
        let horizontal_title_margin = step_icon_margin.map_or_else(
            || {
                UiRect::new(
                    Val::Px(STEPPER_TITLE_GAP_DP),
                    Val::ZERO,
                    Val::ZERO,
                    Val::ZERO,
                )
            },
            insets_to_rect,
        );
        let horizontal_connector_margin =
            step_icon_margin.map_or_else(|| UiRect::axes(Val::Px(8.0), Val::ZERO), insets_to_rect);
        let root_margin = margin.map_or(UiRect::ZERO, |insets| {
            directional_padding(
                theme.direction,
                insets.left,
                insets.top,
                insets.right,
                insets.bottom,
            )
        });

        // Snapshot the step contents for the transition's fallback heights
        // (see `Md3StepperTransition`): plain text keeps its line count
        // estimate, while a host-built content entity keeps its own
        // identity so the transition can read its explicit/measured height
        // (falling back to one body line when layout has nothing yet).
        let step_contents: Vec<Option<String>> =
            steps.iter().map(|step| step.content.clone()).collect();
        let step_content_widgets: Vec<Option<Entity>> =
            steps.iter().map(|step| step.content_widget).collect();
        // Default vertical controls live inside every body (Flutter
        // `_buildVerticalControls` in each cross-fade second child,
        // `stepper.dart:825-832`), so their `64 dp` count toward the
        // fallback body heights; horizontal controls sit below the
        // panels and hidden/custom controls have no deterministic height.
        let controls_height_dp =
            if !axis.is_horizontal() && show_controls && custom_controls.is_none() {
                STEPPER_CONTROLS_TOTAL_HEIGHT_DP
            } else {
                0.0
            };
        let transition = Md3StepperTransition::spawned(
            step_contents,
            step_content_widgets,
            !axis.is_horizontal(),
            controls_height_dp,
            body_padding_rect,
            current_step,
            custom_controls,
        );

        let mut root = parent.spawn((
            Md3StepperState {
                current_step,
                step_count,
            },
            configuration,
            controls_enabled,
            statuses,
            transition,
            BackgroundColor(bevy::color::Color::NONE),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                margin: root_margin,
                ..Node::default()
            },
            Md3LayoutSpec {
                width: Md3SizeMode::Percent(100.0),
                direction: Md3Direction::Column,
                align: Md3Align::Stretch,
                ..Md3LayoutSpec::default()
            },
            a11y,
        ));

        let stepper_entity = root.id();
        root.with_children(|child| {
            if axis.is_horizontal() {
                // Flutter's horizontal header row is 72 dp tall (104 dp when
                // any step carries a label) and padded 24 dp horizontally;
                // each step is a Row of the centred icon column and the
                // title to its right (`stepper.dart:878-931, 944-955`).
                // `Material(elevation: widget.elevation ?? 2)` wraps it
                // (`stepper.dart:947`).
                let has_label = steps.iter().any(Md3Step::has_label);
                let header_elevation = elevation.unwrap_or_else(|| {
                    ThemeElevation::at_dp(STEPPER_DEFAULT_HORIZONTAL_ELEVATION_DP)
                });
                // Flutter's header `Material(elevation: 2)` paints the
                // surface colour under its shadow (`stepper.dart:947`);
                // without its own background the elevation shadow would
                // show through the transparent row.
                let mut headers = child.spawn((
                    ThemeBackgroundColor::new(SemanticToken::Surface),
                    BackgroundColor(theme.color_scheme().color(SemanticToken::Surface)),
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(stepper_horizontal_header_height(has_label)),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        padding: header_padding_rect,
                        ..Node::default()
                    },
                    header_elevation,
                ));
                headers.with_children(|row| {
                    for (index, step) in steps.iter().enumerate() {
                        let is_active = index == current_step;
                        let header = spawn_step_header(
                            row,
                            stepper_entity,
                            index,
                            step,
                            is_active,
                            Node {
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                flex_shrink: 0.0,
                                ..Node::default()
                            },
                            on_step_tapped,
                        );
                        row.commands().entity(header).with_children(|step_row| {
                            // Flutter centres a column of [24 dp spacer,
                            // icon, 24 dp label box] in the header row when
                            // the step has a label, and just the icon
                            // otherwise (`stepper.dart:894-905`).
                            let mut icon_column = step_row.spawn((
                                Node {
                                    width: Val::Px(icon_width_dp),
                                    flex_direction: FlexDirection::Column,
                                    align_items: AlignItems::Center,
                                    flex_shrink: 0.0,
                                    ..Node::default()
                                },
                                // Inside the tappable header: a blocking
                                // layout node would keep the header out
                                // of the picking hover map.
                                Pickable::IGNORE,
                            ));
                            icon_column.with_children(|column| {
                                if step.has_label() {
                                    spawn_label_slot_spacer(column);
                                }
                                spawn_step_marker(
                                    column,
                                    theme,
                                    stepper_entity,
                                    index,
                                    step,
                                    step.active,
                                    icon_margin,
                                    icon_width_dp,
                                    icon_height_dp,
                                );
                                if step.has_label() {
                                    spawn_horizontal_step_label(
                                        column,
                                        theme,
                                        stepper_entity,
                                        index,
                                        step,
                                    );
                                }
                            });
                            spawn_step_label(
                                step_row,
                                theme,
                                stepper_entity,
                                index,
                                step,
                                horizontal_title_margin,
                            );
                        });
                        if index + 1 < step_count && show_connector {
                            // `StepStyle.connectorColor`/`connectorThickness`
                            // (horizontal-only) win over the global
                            // property for the segment after this step.
                            let (line_active, line_inactive) = step
                                .style
                                .connector_color
                                .map_or((active_connector, inactive_connector), |token| {
                                    (token, Some(token))
                                });
                            let line_thickness = step
                                .style
                                .connector_thickness_dp
                                .filter(|value| value.is_finite() && *value >= 0.0)
                                .unwrap_or(thickness);
                            spawn_horizontal_connector(
                                row,
                                theme,
                                stepper_entity,
                                index,
                                line_thickness,
                                line_active,
                                line_inactive,
                                step.active,
                                horizontal_connector_margin,
                            );
                        }
                    }
                });
                // Flutter mounts every step panel behind a `Visibility`
                // (`stepper.dart:933-942`) in the content `ListView`, with
                // the single controls row for the current step below them
                // (`stepper.dart:956-970`); the inactive panels stay
                // collapsed to zero height in step order.
                let panels_id = spawn_stepper_scroll_view(child, physics);
                child.commands().entity(panels_id).with_children(|panels| {
                    for (index, step) in steps.iter().enumerate() {
                        if let Some(content) = step_body_content(step) {
                            spawn_step_body(
                                panels,
                                theme,
                                stepper_entity,
                                index,
                                content,
                                body_padding_rect,
                                index != current_step,
                                clip_behavior,
                                None,
                                false,
                            );
                        }
                    }
                    if let Some(custom) = custom_controls {
                        mount_custom_controls(panels, panels_id, custom);
                    } else if show_controls {
                        // Share the horizontal body's start inset so the
                        // controls align with the panel text (audit X13-2);
                        // derived from the resolved content padding, not
                        // a second hard-coded 24 dp.
                        let controls_padding = directional_padding(
                            theme.direction,
                            content_insets.left,
                            STEPPER_CONTROLS_TOP_PADDING_DP,
                            0.0,
                            0.0,
                        );
                        spawn_default_step_controls(
                            panels,
                            theme,
                            stepper_entity,
                            controls_enabled,
                            controls_padding,
                        );
                    }
                });
            } else {
                // Flutter lays the vertical steps out in a shrink-wrapped
                // `ListView` (`stepper.dart:844-876`); every header/body
                // pair lives inside the one scroll container.
                let list_id = spawn_stepper_scroll_view(child, physics);
                child.commands().entity(list_id).with_children(|list| {
                    for (index, step) in steps.iter().enumerate() {
                        let is_active = index == current_step;
                        // The segment above this marker paints active
                        // with the previous step (`stepper.dart:771-778`).
                        let previous_active = index > 0 && steps[index - 1].active;
                        let header = spawn_step_header(
                            list,
                            stepper_entity,
                            index,
                            step,
                            is_active,
                            Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Row,
                                align_items: AlignItems::Center,
                                padding: header_padding_rect,
                                ..Node::default()
                            },
                            on_step_tapped,
                        );
                        list.commands().entity(header).with_children(|row| {
                            let mut marker_column = row.spawn((
                                Node {
                                    flex_direction: FlexDirection::Column,
                                    align_items: AlignItems::Center,
                                    width: Val::Px(icon_width_dp),
                                    flex_shrink: 0.0,
                                    ..Node::default()
                                },
                                Pickable::IGNORE,
                            ));
                            marker_column.with_children(|markers| {
                                // Flutter always lays out *both* 16 dp line
                                // segments; the first and last ones are merely
                                // zero-width (`stepper.dart:480-484, 771-778`).
                                // Reserving them (plus the 8 dp icon padding
                                // on the marker) keeps every header at 72 dp.
                                spawn_vertical_connector(
                                    markers,
                                    theme,
                                    stepper_entity,
                                    index,
                                    Md3StepConnectorKind::Above,
                                    thickness,
                                    active_connector,
                                    inactive_connector,
                                    previous_active,
                                    show_connector && index > 0,
                                );
                                spawn_step_marker(
                                    markers,
                                    theme,
                                    stepper_entity,
                                    index,
                                    step,
                                    step.active,
                                    icon_margin,
                                    icon_width_dp,
                                    icon_height_dp,
                                );
                                spawn_vertical_connector(
                                    markers,
                                    theme,
                                    stepper_entity,
                                    index,
                                    Md3StepConnectorKind::Below,
                                    thickness,
                                    active_connector,
                                    inactive_connector,
                                    step.active,
                                    show_connector && index + 1 < step_count,
                                );
                            });
                            let mut label_block = row.spawn((
                                Node {
                                    flex_direction: FlexDirection::Column,
                                    flex_grow: 1.0,
                                    row_gap: Val::Px(2.0),
                                    padding: UiRect::new(
                                        Val::Px(STEPPER_TITLE_GAP_DP),
                                        Val::ZERO,
                                        Val::ZERO,
                                        Val::ZERO,
                                    ),
                                    ..Node::default()
                                },
                                Pickable::IGNORE,
                            ));
                            label_block.with_children(|labels| {
                                spawn_step_label_block(labels, theme, stepper_entity, index, step);
                            });
                        });

                        // Flutter cross-fades every step's content in its own
                        // slot (`stepper.dart:791-871`); inactive bodies stay
                        // mounted at zero height right after their header.
                        if let Some(content) = step_body_content(step) {
                            // The connector line through the body sits
                            // at the marker column's centre: the header
                            // start padding plus half the icon box
                            // (`stepper.dart:796-806`).
                            let body_line = StepBodyLine {
                                x_dp: (if theme.direction.is_rtl() {
                                    header_insets.right
                                } else {
                                    header_insets.left
                                } + icon_width_dp / 2.0)
                                    .max(0.0),
                                from_right: theme.direction.is_rtl(),
                                thickness_dp: if show_connector && index + 1 < step_count {
                                    thickness
                                } else {
                                    0.0
                                },
                                active_token: active_connector,
                                inactive_token: inactive_connector,
                                active_now: step.active,
                            };
                            let body_id = spawn_step_body(
                                list,
                                theme,
                                stepper_entity,
                                index,
                                content,
                                body_padding_rect,
                                !is_active,
                                clip_behavior,
                                Some(body_line),
                                true,
                            );
                            // Flutter puts the controls inside the cross-fade
                            // second child, below the content
                            // (`stepper.dart:825-839`); a custom controls
                            // entity mounts in the spawn-active body here
                            // and the transition system re-parents it into
                            // each newly active body (WP-25-4, NAV-12).
                            if let Some(custom) = custom_controls.filter(|_| is_active) {
                                list.commands().entity(body_id).with_children(|body| {
                                    mount_custom_controls(body, body_id, custom);
                                });
                            } else if show_controls && custom_controls.is_none() {
                                // Vertical rows live inside the body, which
                                // already carries the content start padding:
                                // top padding only, no extra start inset.
                                let controls_padding = directional_padding(
                                    theme.direction,
                                    0.0,
                                    STEPPER_CONTROLS_TOP_PADDING_DP,
                                    0.0,
                                    0.0,
                                );
                                list.commands().entity(body_id).with_children(|body| {
                                    spawn_default_step_controls(
                                        body,
                                        theme,
                                        stepper_entity,
                                        controls_enabled,
                                        controls_padding,
                                    );
                                });
                            }
                        }
                    }
                });
            }
        });

        root.id()
    }
}

impl Default for Md3Stepper {
    fn default() -> Self {
        Self::new()
    }
}

/// Resolves one step's body payload (entity slot wins over plain text).
fn step_body_content(step: &Md3Step) -> Option<StepBodyContent<'_>> {
    step.content_widget.map_or_else(
        || step.content.as_deref().map(StepBodyContent::Text),
        |entity| Some(StepBodyContent::Entity(entity)),
    )
}

/// Spawns an empty stepper with the default Material Design 3 configuration.
#[must_use]
pub fn md_stepper(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
    Md3Stepper::new().spawn(parent, theme)
}
