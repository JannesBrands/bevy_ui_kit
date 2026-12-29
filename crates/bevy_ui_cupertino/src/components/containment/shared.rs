//! Helpers shared by the containment widgets (list and form sections,
//! alert dialogs, action sheets, sheets and popups).
//!
//! Holds hairline dividers, section shells, and the common modal
//! spring/action/scaffold machinery so each widget keeps only a thin
//! delegating wrapper.

use super::list_section::{CupertinoListSectionTextRole, CupertinoListSectionVariant};
use super::modal_slide::{
    ModalActionMarker, ModalSlideContainer, on_modal_action_pointer_cancel,
    on_modal_action_pointer_press, on_modal_action_pointer_release,
};
use super::on_containment_action_activated;
use crate::components::actions::button_semantics;
use crate::components::shared::spawn_text_styled_with_size_and_color;
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::localization::CupertinoLocalizationLabel;
use crate::foundations::theme::{CupertinoBgColor, CupertinoTextStyle, CupertinoThemeData};
use bevy::color::{Alpha, Color};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::text::{FontWeight, Justify, LetterSpacing, TextColor, TextLayout};
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, ComputedNode, FlexDirection, InteractionDisabled,
    Node, Overflow, PositionType, UiRect, Val,
};
use bevy::ui_widgets::{Button, ModalDialog, ModalDialogBarrier, RequestClose};
use bevy_ui_foundation::numeric::{non_negative_or, positive_or};
use bevy_ui_foundation::{EasingCurve, SpringScalar};

/// Transparent fill used by list tiles in their idle state.
pub const TRANSPARENT_FILL: CupertinoDynamicColor = CupertinoDynamicColor::new(Color::NONE);

/// Legacy `0.4` black modal-barrier colour.
///
/// Kept for hosts that paint their own overlay. Spawned dialogs and action
/// sheets now paint Flutter's theme resolved barrier
/// ([`CUPERTINO_MODAL_BARRIER_COLOR`]) themselves.
pub const MODAL_SCRIM_COLOR: Color = Color::srgba_u8(0, 0, 0, 102);

/// Flutter's modal barrier colour (`kCupertinoModalBarrierColor`,
/// `cupertino/route.dart`): `0x33000000` in light appearance, `0x7A000000`
/// in dark appearance.
pub const CUPERTINO_MODAL_BARRIER_COLOR: CupertinoDynamicColor = CupertinoDynamicColor::with_dark(
    Color::srgba_u8(0, 0, 0, 0x33),
    Color::srgba_u8(0, 0, 0, 0x7A),
);

/// Stiffness of the standard dialog/action-sheet spring
/// (`_kStandardStiffness`, `cupertino/route.dart`, from `CASpringAnimation`).
pub const DIALOG_SPRING_STIFFNESS: f32 = 522.35;

/// Damping of the standard spring: `2 * sqrt(stiffness)` (critically damped,
/// `_kStandardDamping`).
pub const DIALOG_SPRING_DAMPING: f32 = 45.709_955;

/// Initial scale of an entering alert dialog (`_dialogScaleTween` 1.3 -> 1.0).
pub const DIALOG_ENTRY_SCALE: f32 = 1.3;

/// Evaluates Flutter's `Curves.fastEaseInToSlowEaseOut` (the Cupertino sheet
/// route curve, three-point cubic through `(0.198, 0.541)`).
#[must_use]
pub fn fast_ease_in_to_slow_ease_out(t: f32) -> f32 {
    EasingCurve::FastEaseInToSlowEaseOut.ease(t)
}

/// Creates a settled standard-spring scalar (dialog / action sheet) at
/// `value` heading to `target`.
pub(super) fn standard_spring(value: f32, target: f32) -> SpringScalar {
    let mut spring =
        SpringScalar::new(value).with_params(DIALOG_SPRING_STIFFNESS, DIALOG_SPRING_DAMPING);
    spring.set_target(target);
    spring
}

/// Steps a spring (analytically exact) and snaps under Reduced Motion.
///
/// Kept under this name because the dialog and action-sheet springs
/// share it. The foundation stepper is the exact analytic solution
/// for the standard spring's stiffness, so a single `step` call
/// suffices at any frame `dt` (the former ≤4 ms sub-stepping for the
/// semi-implicit Euler integrator is gone with `step_substepped`).
pub(super) fn step_spring_substeps(
    spring: &mut SpringScalar,
    dt_secs: f32,
    reduced_motion: bool,
) -> bool {
    spring.step(dt_secs, reduced_motion)
}

/// Multiplies an authored font size by the theme's runtime text scale.
///
/// Delegates to the central [`CupertinoThemeData::scaled_font_size`]
/// helper, which sanitises the theme's scale (see `foundations::theme`).
pub(super) const fn scaled(theme: &CupertinoThemeData, font_size: f32) -> f32 {
    theme.scaled_font_size(font_size)
}

/// Logical (density-independent) size of a laid-out UI node: the physical
/// `ComputedNode` size scaled by its `inverse_scale_factor`, the conversion
/// Flutter's intrinsic-width measurements perform implicitly. Returns
/// `None` until a layout pass has run or for degenerate geometry.
pub(super) fn logical_node_size(computed: &ComputedNode) -> Option<Vec2> {
    let inverse = computed.inverse_scale_factor;
    let inverse = if inverse.is_finite() && inverse > 0.0 {
        inverse
    } else {
        return None;
    };
    let size = computed.size() * inverse;
    if size.x.is_finite() && size.y.is_finite() && size.x > 0.0 && size.y > 0.0 {
        Some(size)
    } else {
        None
    }
}

/// Resolves a dynamic colour against the optional ambient theme.
pub(super) fn theme_color(
    theme: Option<&CupertinoThemeData>,
    color: &CupertinoDynamicColor,
) -> Color {
    theme.map_or(color.color, |theme| theme.resolved_color(color))
}

/// Re-solves `color` against the grouped-rows surface
/// (`secondarySystemGroupedBackground`, the surface every section
/// hairline sits on), quadrant by quadrant, so Bevy's linear blend
/// lands on Flutter's sRGB blend there. With `exact` (the theme
/// default separator) the colour+alpha solve lands byte-exactly;
/// an explicit host colour keeps its RGB and only its alpha is
/// re-solved. Solving per appearance quadrant keeps the result
/// correct through light/dark switches via ordinary binding
/// resolution.
pub(super) fn solved_against_group_backdrop(
    color: &CupertinoDynamicColor,
    exact: bool,
) -> CupertinoDynamicColor {
    color.solved_against_backdrop(
        &CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND,
        |fg, bg, _brightness| solved_on_backdrop(fg, bg, exact),
    )
}

/// Solves one quadrant colour against its backdrop: opaque colours
/// paint verbatim on both renderers; translucent theme defaults
/// take the exact colour+alpha solve, explicit host colours keep
/// their RGB and only their alpha is re-solved.
pub(super) fn solved_on_backdrop(fg: Color, bg: Color, exact: bool) -> Color {
    if fg.alpha() >= 1.0 {
        return fg;
    }
    if exact {
        bevy_ui_foundation::srgb_exact_color(fg, bg, fg.alpha())
    } else {
        fg.with_alpha(bevy_ui_foundation::srgb_matched_alpha(fg, bg, fg.alpha()))
    }
}

/// Spawns a fixed-size spacer node.
fn spawn_spacer(commands: &mut Commands, parent: Entity, width: Val, height: Val) -> Entity {
    commands
        .spawn((
            Node {
                width,
                height,
                flex_shrink: 0.0,
                ..Node::default()
            },
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a fixed-height vertical spacer.
pub(super) fn spawn_vertical_spacer(
    commands: &mut Commands,
    parent: Entity,
    height_dp: f32,
) -> Entity {
    spawn_spacer(
        commands,
        parent,
        Val::Percent(100.0),
        Val::Px(height_dp.max(0.0)),
    )
}

/// Spawns a fixed-width horizontal spacer.
pub(super) fn spawn_horizontal_spacer(
    commands: &mut Commands,
    parent: Entity,
    width_dp: f32,
) -> Entity {
    spawn_spacer(commands, parent, Val::Px(width_dp.max(0.0)), Val::Px(0.0))
}

/// Marker component of a hairline rule inside a list, form, dialog, or sheet.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoHairline {
    /// Leading inset in logical pixels.
    pub inset_start_dp: f32,
    /// Whether the rule spans the full width (section top/bottom border).
    pub full_width: bool,
    /// Authored thickness in logical pixels before any
    /// inverse-scale-factor adjustment (`1.0` for list dividers, the
    /// Flutter `0.3` dp `_kDividerThickness` for action sheets).
    pub thickness_dp: f32,
    /// Whether the thickness is one physical pixel, rescaled at runtime
    /// by the node's `inverse_scale_factor` (Flutter's
    /// `1.0 / MediaQuery.devicePixelRatioOf(context)` rule for list
    /// dividers, `cupertino/list_section.dart:395`). Fixed-dp rules
    /// (action-sheet dividers) keep their authored thickness.
    pub physical_pixel: bool,
}

/// Spawns a horizontal hairline rule with a leading inset.
pub(super) fn spawn_hairline(
    commands: &mut Commands,
    parent: Entity,
    inset_start_dp: f32,
    full_width: bool,
    color: CupertinoDynamicColor,
    theme: &CupertinoThemeData,
) -> Entity {
    spawn_hairline_sized(
        commands,
        parent,
        inset_start_dp,
        full_width,
        LIST_SECTION_DIVIDER_THICKNESS_DP,
        true,
        color,
        theme,
    )
}

/// Spawns a horizontal hairline rule with an explicit authored thickness.
#[allow(
    clippy::too_many_arguments,
    reason = "the hairline helper mirrors the two divider call-site shapes parameter for parameter"
)]
pub(super) fn spawn_hairline_sized(
    commands: &mut Commands,
    parent: Entity,
    inset_start_dp: f32,
    full_width: bool,
    thickness_dp: f32,
    physical_pixel: bool,
    color: CupertinoDynamicColor,
    theme: &CupertinoThemeData,
) -> Entity {
    let inset = inset_start_dp.max(0.0);
    let thickness = non_negative_or(thickness_dp, 0.0);
    commands
        .spawn((
            CupertinoHairline {
                inset_start_dp: inset,
                full_width,
                thickness_dp: thickness,
                physical_pixel,
            },
            Node {
                // WP-11/C48: an inset divider spans the container
                // width minus its inset (`100% − Insets`, Flutter
                // `list_section.dart:395-406`) instead of `100%`
                // plus a start margin overflowing the end edge;
                // stretch alignment makes the auto width fill the
                // cross axis minus margins. Full-width rules keep
                // the explicit `100%`.
                width: if full_width {
                    Val::Percent(100.0)
                } else {
                    Val::Auto
                },
                align_self: if full_width {
                    bevy::ui::AlignSelf::Auto
                } else {
                    bevy::ui::AlignSelf::Stretch
                },
                height: Val::Px(thickness),
                // The divider inset is a start inset: RTL hosts inset
                // from the right edge instead.
                margin: crate::components::shared::mirror_ui_rect(
                    UiRect::new(Val::Px(inset), Val::ZERO, Val::ZERO, Val::ZERO),
                    theme.direction,
                ),
                flex_shrink: 0.0,
                ..Node::default()
            },
            CupertinoBgColor(color),
            BackgroundColor(theme.resolved_color(&color)),
            Pickable::IGNORE,
            ChildOf(parent),
        ))
        .id()
}

/// Thickness of the hairline divider between rows.
pub const LIST_SECTION_DIVIDER_THICKNESS_DP: f32 = 1.0;

/// Resolves a hairline's laid-out thickness in logical pixels.
///
/// Physical-pixel hairlines (list dividers) are one physical pixel
/// thick: Flutter derives `1.0 / MediaQuery.devicePixelRatioOf(context)`
/// (`cupertino/list_section.dart:395`), which in Bevy is the node's
/// `inverse_scale_factor`, applied unclamped (WP-11, C48; re-audit
/// C-50: at DPR 3 the rule is `0.333…` dp, not floored to `0.5`).
///
/// Only a non-finite or non-positive inverse falls back to `1.0` (no
/// layout scale known yet). Fixed-dp hairlines (action-sheet dividers)
/// keep their authored thickness.
#[must_use]
pub fn hairline_thickness_dp(
    thickness_dp: f32,
    physical_pixel: bool,
    inverse_scale_factor: f32,
) -> f32 {
    let base = non_negative_or(thickness_dp, 0.0);
    if !physical_pixel {
        return base;
    }
    let inverse = positive_or(inverse_scale_factor, 1.0);
    base * inverse
}

/// Re-derives every physical-pixel hairline's node height.
///
/// From its laid-out `inverse_scale_factor` (registered by
/// `CupertinoContainmentPlugin`). Hairlines without a layout pass
/// yet keep their spawned thickness.
pub fn sync_cupertino_hairline_thickness_system(
    mut hairlines: Query<(&CupertinoHairline, &ComputedNode, &mut Node)>,
) {
    for (hairline, computed, mut node) in &mut hairlines {
        let expected = Val::Px(hairline_thickness_dp(
            hairline.thickness_dp,
            hairline.physical_pixel,
            computed.inverse_scale_factor,
        ));
        if node.height != expected {
            node.height = expected;
        }
    }
}

/// Computes the `(dt_secs, reduced_motion)` pair shared by the step systems.
///
/// Reduced motion ORs the theme flag with the foundation motion config via
/// [`crate::components::shared::reduced_motion`], so either host preference
/// snaps every containment animation.
pub(super) fn step_timing(
    time: Option<&Time>,
    theme: Option<&CupertinoThemeData>,
    motion: Option<&bevy_ui_foundation::UiMotionConfig>,
) -> (f32, bool) {
    (
        time.map_or_default(Time::delta_secs),
        crate::components::shared::reduced_motion(theme, motion),
    )
}

/// Label padding shared by list- and form-section headers/footers,
/// written as left / top / right / bottom: `20 / 0 / 20 / 6` for base
/// headers, `20 / 16 / 20 / 6` for inset-grouped headers,
/// `20 / 0 / 20 / 0` for base footers, and `20 / 0 / 20 / 10` for
/// inset-grouped footers (Flutter keeps the list-section margins for both).
pub(super) fn section_label_padding(
    variant: CupertinoListSectionVariant,
    role: CupertinoListSectionTextRole,
) -> UiRect {
    match (variant, role) {
        (CupertinoListSectionVariant::Base, _) => UiRect::new(
            Val::Px(20.0),
            Val::Px(20.0),
            Val::ZERO,
            Val::Px(if role == CupertinoListSectionTextRole::Header {
                6.0
            } else {
                0.0
            }),
        ),
        (CupertinoListSectionVariant::InsetGrouped, CupertinoListSectionTextRole::Header) => {
            UiRect::new(Val::Px(20.0), Val::Px(20.0), Val::Px(16.0), Val::Px(6.0))
        }
        (CupertinoListSectionVariant::InsetGrouped, CupertinoListSectionTextRole::Footer) => {
            UiRect::new(Val::Px(20.0), Val::Px(20.0), Val::ZERO, Val::Px(10.0))
        }
    }
}

/// Spawns the shared full-width column root of a grouped section, carrying
/// the section's own root marker component.
pub(super) fn spawn_section_root<Marker>(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
    marker: Marker,
) -> Entity
where
    Marker: Component,
{
    commands
        .spawn((
            marker,
            Node {
                width: Val::Percent(100.0),
                // No percentage height: Flutter's section `Column`
                // (`cupertino/list_section.dart:503`) gives its
                // non-flex children unbounded height, so stacked
                // sections each size to their content even in a
                // definite-height parent. Hosts that want the grouped
                // background to fill the offered height wrap the
                // section in a full-height node of that colour.
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Stretch,
                ..Node::default()
            },
            CupertinoBgColor(CupertinoColors::SYSTEM_GROUPED_BACKGROUND),
            BackgroundColor(theme.resolved_color(&CupertinoColors::SYSTEM_GROUPED_BACKGROUND)),
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a section header/footer label shell: a full-width padded wrapper
/// holding the scaled text node (the caller may add a marker to the result).
pub(super) fn spawn_section_label_shell(
    commands: &mut Commands,
    parent: Entity,
    content: &str,
    padding: UiRect,
    style: &CupertinoTextStyle,
    font_size_px: f32,
    color: CupertinoDynamicColor,
    theme: &CupertinoThemeData,
) -> Entity {
    let wrapper = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                padding,
                // WP-11/C49: the label starts at the logical start
                // edge (right in RTL) instead of the physical left.
                flex_direction: crate::components::shared::rtl_row_direction(theme.direction),
                ..Node::default()
            },
            ChildOf(parent),
        ))
        .id();
    let text = spawn_text_styled_with_size_and_color(
        commands,
        wrapper,
        content,
        style,
        theme,
        font_size_px,
        color,
    );
    // Bound the label to the padded wrapper so long header/footer
    // text wraps at word boundaries inside the section instead of
    // running past the right edge (audit T03-1/X10-F1): the styled
    // spawn's `flex_shrink: 0` + auto width would otherwise size the
    // row child to its full intrinsic (single-line) width.
    commands.entity(text).insert(Node {
        width: Val::Percent(100.0),
        flex_shrink: 1.0,
        min_width: Val::Px(0.0),
        ..Node::default()
    });
    text
}

/// Spawns the grouped-rows shell shared by list and form sections: the
/// margin wrapper, the clipped rounded group surface (with its own rows
/// marker), the base hairlines, the divider-separated row loop, and the
/// optional extra-content hook (preceded by a divider when rows exist).
#[allow(
    clippy::too_many_arguments,
    reason = "the shared shell mirrors the two section spawns field for field"
)]
pub(super) fn spawn_grouped_section_rows<Marker, RowFn, ContentFn>(
    commands: &mut Commands,
    root: Entity,
    theme: &CupertinoThemeData,
    variant: CupertinoListSectionVariant,
    margin: UiRect,
    divider_start: f32,
    separator_color: CupertinoDynamicColor,
    group_overflow: Overflow,
    group_marker: Marker,
    stretch_group: bool,
    row_count: usize,
    has_content: bool,
    mut spawn_row: RowFn,
    spawn_content: ContentFn,
) where
    Marker: Component,
    RowFn: FnMut(&mut Commands, Entity, usize),
    ContentFn: FnOnce(&mut Commands, Entity),
{
    if row_count == 0 && !has_content {
        return;
    }
    let wrapper = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                padding: margin,
                flex_direction: FlexDirection::Column,
                ..Node::default()
            },
            ChildOf(root),
        ))
        .id();

    let group = commands
        .spawn((
            group_marker,
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: if stretch_group {
                    AlignItems::Stretch
                } else {
                    AlignItems::DEFAULT
                },
                border_radius: BorderRadius::all(Val::Px(variant.group_radius_dp())),
                overflow: group_overflow,
                ..Node::default()
            },
            CupertinoBgColor(CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND),
            BackgroundColor(
                theme.resolved_color(&CupertinoColors::SECONDARY_SYSTEM_GROUPED_BACKGROUND),
            ),
            ChildOf(wrapper),
        ))
        .id();

    let is_base = variant == CupertinoListSectionVariant::Base;
    if is_base {
        let _ = spawn_hairline(commands, group, 0.0, true, separator_color, theme);
    }

    let last = row_count.saturating_sub(1);
    for index in 0..row_count {
        spawn_row(commands, group, index);
        if index != last {
            let _ = spawn_hairline(
                commands,
                group,
                divider_start,
                false,
                separator_color,
                theme,
            );
        }
    }

    if has_content {
        if row_count > 0 {
            let _ = spawn_hairline(
                commands,
                group,
                divider_start,
                false,
                separator_color,
                theme,
            );
        }
        spawn_content(commands, group);
    }

    if is_base {
        let _ = spawn_hairline(commands, group, 0.0, true, separator_color, theme);
    }
}

// ── Shared modal (dialog / action sheet) machinery ─────────────────────
//
// The alert dialog and the action sheet are the same modal shape in
// Flutter (`CupertinoAlertDialog` vs `CupertinoActionSheet` over a
// `CupertinoModalPopupRoute`): a shared action-spec (label, default /
// destructive / enabled flags), identical press/release fill observers,
// an identical `RequestClose` dismiss path, and the same standard-spring
// progress/barrier state. Those pieces live here once; each widget keeps
// a thin delegating wrapper (its public builder type, its marker, its
// spawn geometry, and its step system, which paints different targets).

/// Standard-spring modal progress + barrier colour shared by the alert
/// dialog and the action sheet states.
///
/// The widget states keep their public `progress_spring` /
/// `barrier_color` fields and delegate their progress/barrier/dismiss/
/// present/advance methods to a copy of this struct, so the spring
/// semantics exist in exactly one place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ModalSpringState {
    /// Standard-spring entry progress in `0.0..=1.0` (unclamped value).
    pub(super) progress_spring: SpringScalar,
    /// Resolved barrier colour at its full alpha.
    pub(super) barrier_color: Color,
}

impl ModalSpringState {
    /// Creates an entering state (progress 0, springing to presented).
    pub(super) fn entering(barrier_color: Color) -> Self {
        Self {
            progress_spring: standard_spring(0.0, 1.0),
            barrier_color,
        }
    }

    /// Creates a settled presented state (no entry animation).
    pub(super) fn settled(barrier_color: Color) -> Self {
        Self {
            progress_spring: standard_spring(1.0, 1.0),
            barrier_color,
        }
    }

    /// Current entry progress in `0.0..=1.0`.
    #[must_use]
    pub(super) const fn progress(&self) -> f32 {
        self.progress_spring.value.clamp(0.0, 1.0)
    }

    /// Barrier colour at the current progress.
    #[must_use]
    pub(super) fn barrier(&self) -> Color {
        self.barrier_color
            .with_alpha(self.barrier_color.alpha() * self.progress())
    }

    /// Starts the fade-only reverse exit.
    pub(super) const fn dismiss(&mut self) {
        self.progress_spring.set_target(0.0);
    }

    /// Restarts the spring entry.
    pub(super) const fn present(&mut self) {
        self.progress_spring.set_target(1.0);
    }

    /// Whether the reverse exit is running (target `0.0`).
    ///
    /// From the moment this holds, the modal's picking and tab trap
    /// are inert (the step systems enforce it); the settled-dismissed
    /// event fires only once [`Self::is_settled_closed`] holds.
    #[must_use]
    pub(super) const fn is_dismissing(&self) -> bool {
        self.progress_spring.target == 0.0
    }

    /// Whether the spring has settled at the dismissed end (`0.0`):
    /// the reverse exit is complete and the settled-dismissed event
    /// is due.
    #[must_use]
    pub(super) fn is_settled_closed(&self) -> bool {
        self.is_dismissing() && self.progress_spring.is_settled()
    }

    /// Advances the spring and reports whether progress changed.
    #[must_use]
    pub(super) fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        step_spring_substeps(&mut self.progress_spring, dt_secs, reduced_motion)
    }
}

/// Shared action specification behind `CupertinoDialogAction` and
/// `CupertinoActionSheetAction` (label + default/destructive/enabled
/// flags).
///
/// The public builders are thin wrappers delegating to this core, so a
/// flag behaves identically on both widgets — including storing
/// `is_default_action` on the spawned marker in both cases (the action
/// sheet previously dropped it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CupertinoModalAction {
    label: String,
    // Fields are `pub(super)` so the delegating wrappers can mutate
    // them in place inside their `const fn` builders (moving the spec
    // by value would trip the const-destructor restriction).
    pub(super) is_default_action: bool,
    pub(super) is_destructive_action: bool,
    pub(super) enabled: bool,
}

impl CupertinoModalAction {
    /// Creates an enabled, non-destructive action.
    pub(super) fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            is_default_action: false,
            is_destructive_action: false,
            enabled: true,
        }
    }

    /// The action label.
    pub(super) fn label(&self) -> &str {
        &self.label
    }

    /// Returns `true` for the default action.
    pub(super) const fn is_default_action(&self) -> bool {
        self.is_default_action
    }

    /// Returns `true` for a destructive action.
    pub(super) const fn is_destructive_action(&self) -> bool {
        self.is_destructive_action
    }

    /// Returns `true` when the action is enabled.
    pub(super) const fn is_enabled(&self) -> bool {
        self.enabled
    }
}

/// Barrier marker contract for the shared `RequestClose` observer: the
/// modal root the barrier wraps.
pub(super) trait ModalBarrierMarker: Component {
    /// The modal root entity this barrier belongs to.
    fn modal_root(&self) -> Entity;

    /// Whether a barrier `RequestClose` (outside tap or Escape) may
    /// dismiss the modal.
    ///
    /// Defaults to `true` (the modal-popup route default,
    /// `cupertino/route.dart:1319`, which the action sheet keeps); the
    /// alert dialog overrides it from its `barrier_dismissible` builder
    /// field, whose default is `false` like `showCupertinoDialog`
    /// (`cupertino/route.dart:1414`).
    fn barrier_dismissible(&self) -> bool {
        true
    }
}

/// Dismiss contract for the shared `RequestClose` observer: start the
/// reverse exit without swallowing the event.
pub(super) trait ModalDismiss:
    Component<Mutability = bevy::ecs::component::Mutable>
{
    /// Starts the modal's dismiss animation.
    fn request_dismiss(&mut self);
}

/// Observer: a `RequestClose` (barrier press or Escape via
/// `ModalDialogPlugin`) starts the modal's reverse exit. The event is
/// deliberately not swallowed, so a host observer can still despawn the
/// modal subtree.
///
/// Modal lifecycle contract (dialog, action sheet, and sheet alike):
/// `RequestClose` only *starts* the exit — no settled-dismissed event
/// fires yet, and the step systems make the modal non-pickable and
/// drop its modal tab group for the duration of the exit.
///
/// The settled-dismissed event (`CupertinoAlertDialogDismissed`,
/// `CupertinoActionSheetDismissed`, `CupertinoSheetDismissed`) fires
/// exactly once when the reverse animation settles at `0`, and the
/// widget is *not* auto-despawned. Hosts that despawn on
/// `RequestClose` (skipping the exit) suppress the settled event;
/// hosts that despawn on the settled event keep the exit animation.
pub(super) fn on_modal_request_close<B: ModalBarrierMarker, S: ModalDismiss>(
    request: On<RequestClose>,
    barriers: Query<&B>,
    mut states: Query<&mut S>,
) {
    let target = if let Ok(barrier) = barriers.get(request.source) {
        if !barrier.barrier_dismissible() {
            return;
        }
        barrier.modal_root()
    } else if states.get(request.source).is_ok() {
        request.source
    } else {
        return;
    };
    if let Ok(mut state) = states.get_mut(target) {
        state.request_dismiss();
    }
}

/// Spawns one modal action button (shared by dialog and action-sheet
/// actions).
///
/// It spawns the marker + caller-supplied layout node, the
/// enabled/disabled button surface (`Button` + `TabIndex(0)` +
/// labelled accessibility node, or `InteractionDisabled` + disabled
/// node), the activation/press/release observers, and the centred
/// label (semibold for the default action, red when destructive,
/// half-alpha when disabled).
///
/// Returns `(button, label)` so the caller can decorate the label
/// entity (the dialog adds its label marker).
#[allow(
    clippy::too_many_arguments,
    reason = "the shared spawn mirrors the two widget action spawns parameter for parameter"
)]
pub(super) fn spawn_modal_action_button<M: ModalActionMarker, C: ModalSlideContainer>(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
    action: &CupertinoModalAction,
    marker: M,
    node: Node,
    font_size: f32,
) -> (Entity, Entity) {
    let mut button = commands.spawn((
        marker,
        node,
        CupertinoBgColor(TRANSPARENT_FILL),
        BackgroundColor(Color::NONE),
        ChildOf(parent),
    ));
    if action.is_enabled() {
        button.insert((
            Button,
            TabIndex(0),
            button_semantics(Some(action.label()), false),
        ));
    } else {
        button.insert((
            InteractionDisabled,
            button_semantics(Some(action.label()), true),
        ));
    }
    let button_entity = button.id();
    if action.is_enabled() {
        commands
            .entity(button_entity)
            .observe(on_containment_action_activated)
            .observe(on_modal_action_pointer_press::<M, C>)
            .observe(on_modal_action_pointer_release::<M, C>)
            .observe(on_modal_action_pointer_cancel::<M, C>);
    }

    let color = if action.is_destructive_action() {
        CupertinoColors::SYSTEM_RED
    } else {
        theme.primary_color
    };
    // WP-26-5/CUP-F01: the label binds the theme `action` style
    // (slant/features/variations/font ride it) with the modal
    // weight override (semibold for the default action) and the
    // widget colour (destructive red / primary).
    let mut label_style = theme.text_theme.action.clone();
    label_style.font_weight = if action.is_default_action() {
        FontWeight::SEMIBOLD.0
    } else {
        FontWeight::NORMAL.0
    };
    let label = spawn_text_styled_with_size_and_color(
        commands,
        button_entity,
        action.label(),
        &label_style,
        theme,
        scaled(theme, font_size),
        color,
    );
    if !action.is_enabled() {
        commands
            .entity(label)
            .insert(TextColor(theme.resolved_color(&color).with_alpha(0.5)));
    }
    (button_entity, label)
}

/// Resolves a presented modal's barrier colour: the explicit override
/// when set, transparent for inline previews, else Flutter's theme
/// resolved modal barrier colour.
pub(super) fn resolve_modal_barrier_color(
    theme: &CupertinoThemeData,
    explicit: Option<Color>,
    inline_preview: bool,
) -> Color {
    explicit.unwrap_or_else(|| {
        if inline_preview {
            Color::NONE
        } else {
            theme.resolved_color(&CUPERTINO_MODAL_BARRIER_COLOR)
        }
    })
}

/// Spawns the presented-modal scaffold shared by the alert dialog and
/// the action sheet: the full-screen `ModalDialogBarrier` wrapper (in
/// presented mode only), the pick-transparent root under it, the
/// barrier back-reference, the modal `TabGroup`, and the shared
/// `RequestClose` observers on both wrapper and root.
///
/// Returns `(root, wrapper)`; `wrapper` is `None` for inline previews
/// (the caller may still spawn its own inline barrier entity, as the
/// action sheet does). `make_barrier` builds the widget's barrier
/// marker from the root entity (the back-reference is fixed up once
/// the root exists).
#[allow(
    clippy::too_many_arguments,
    reason = "the scaffold mirrors the two modal spawns parameter for parameter"
)]
pub(super) fn spawn_modal_scaffold<M, B, S>(
    commands: &mut Commands,
    parent: Entity,
    inline_preview: bool,
    root_marker: M,
    root_node: Node,
    root_background: Option<Color>,
    make_barrier: impl FnOnce(Entity) -> B,
) -> (Entity, Option<Entity>)
where
    M: Component,
    B: ModalBarrierMarker,
    S: ModalDismiss,
{
    // Presented = `ModalDialog` under a `ModalDialogBarrier` wrapper
    // (barrier press/Escape raise `RequestClose` -> dismiss).
    let wrapper = (!inline_preview).then(|| {
        commands
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..Node::default()
                },
                BackgroundColor(Color::NONE),
                Pickable {
                    should_block_lower: true,
                    is_hoverable: true,
                },
                ChildOf(parent),
            ))
            .id()
    });
    let root_parent = wrapper.unwrap_or(parent);
    let mut root_cmd = commands.spawn((
        root_marker,
        root_node,
        Pickable::IGNORE,
        ChildOf(root_parent),
    ));
    if let Some(background) = root_background {
        root_cmd.insert(BackgroundColor(background));
    }
    let root = root_cmd.id();

    if let Some(wrapper) = wrapper {
        let barrier = make_barrier(root);
        let dismissible = barrier.barrier_dismissible();
        commands.entity(wrapper).insert((
            barrier,
            ModalDialogBarrier,
            // Flutter announces a dismissible modal barrier to
            // assistive tech (`modalBarrierDismissLabel`); the
            // localization sync writes the label from the resource.
            CupertinoLocalizationLabel::modal_barrier(dismissible),
        ));
        commands
            .entity(wrapper)
            .observe(on_modal_request_close::<B, S>);
        commands
            .entity(root)
            .insert((ModalDialog, TabGroup::modal()));
        // `Dialog`'s required `TabGroup` must not win over the modal one.
        commands.entity(root).insert(TabGroup::modal());
        commands
            .entity(root)
            .observe(on_modal_request_close::<B, S>);
    }
    (root, wrapper)
}

/// Alert-dialog title letter spacing, in logical pixels
/// (`_kCupertinoDialogTitleStyle.letterSpacing`, `cupertino/dialog.dart:42`).
pub const DIALOG_TITLE_LETTER_SPACING_DP: f32 = -0.5;

/// Alert-dialog content letter spacing, in logical pixels
/// (`_kCupertinoDialogContentStyle.letterSpacing`, `cupertino/dialog.dart:52`).
pub const DIALOG_CONTENT_LETTER_SPACING_DP: f32 = -0.2;

/// Spawns one centred modal title/message text with its role marker
/// (Flutter centres both widgets' title and message text).
///
/// The caller's bespoke role style carries the size, weight, letter
/// spacing, and the Flutter `TextStyle.height` multiplier (applied
/// as Bevy's `LineHeight::RelativeToFont`).
///
/// The alert-dialog styles carry heights 1.3 (title) and 1.35
/// (content) (`cupertino/dialog.dart:41,51`); the action-sheet content
/// style sets none (`cupertino/dialog.dart:74-82`) and keeps Bevy's
/// default-font line height.
pub(super) fn spawn_modal_text<M: Component>(
    commands: &mut Commands,
    parent: Entity,
    content: &str,
    style: &CupertinoTextStyle,
    color: CupertinoDynamicColor,
    theme: &CupertinoThemeData,
    marker: M,
) -> Entity {
    // WP-26-5/CUP-F01: the bespoke dialog/action-sheet styles ride
    // the styled spawn — size at the theme scale, tracking and the
    // line-height ratio from the style itself.
    let text = spawn_text_styled_with_size_and_color(
        commands,
        parent,
        content,
        style,
        theme,
        scaled(theme, style.font_size),
        color,
    );
    commands.entity(text).insert((
        marker,
        TextLayout::justify(Justify::Center),
        LetterSpacing::Px(style.letter_spacing),
    ));
    text
}

#[cfg(test)]
mod tests {
    use super::hairline_thickness_dp;

    #[test]
    fn physical_pixel_hairline_scales_by_inverse_scale_factor() {
        // Flutter: `1.0 / devicePixelRatio` (list_section.dart:395)
        // — unclamped (WP-11/C48, re-audit C-50): DPR 3 is 1/3 dp,
        // not the former 0.5 dp floor.
        assert_eq!(hairline_thickness_dp(1.0, true, 1.0), 1.0);
        assert_eq!(hairline_thickness_dp(1.0, true, 0.5), 0.5);
        assert!((hairline_thickness_dp(1.0, true, 1.0 / 3.0) - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(hairline_thickness_dp(1.0, true, 2.0), 2.0);
        assert_eq!(hairline_thickness_dp(1.0, true, 0.25), 0.25);
        // Degenerate inverses fall back to the authored thickness.
        assert_eq!(hairline_thickness_dp(1.0, true, 0.0), 1.0);
        assert_eq!(hairline_thickness_dp(1.0, true, f32::NAN), 1.0);
        // Fixed-dp hairlines (action-sheet 0.3 dp) never rescale.
        assert_eq!(hairline_thickness_dp(0.3, false, 0.5), 0.3);
    }
}
