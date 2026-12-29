//! Helpers shared by the containment widgets (list and form sections,
//! alert dialogs, action sheets, sheets and popups).
//!
//! Holds hairline dividers, section shells, and the common modal
//! spring/action/scaffold machinery so each widget keeps only a thin
//! delegating wrapper.

use super::list_section::{CupertinoListSectionTextRole, CupertinoListSectionVariant};
use super::modal_slide::{
    ModalActionDividerColors, ModalActionMarker, ModalSlideContainer,
    on_modal_action_pointer_cancel, on_modal_action_pointer_press, on_modal_action_pointer_release,
};
use super::on_containment_action_activated;
use crate::components::actions::button_semantics;
use crate::components::shared::{effective_text_style, spawn_text_styled_with_size_and_color};
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::localization::CupertinoLocalizationLabel;
use crate::foundations::theme::{CupertinoBgColor, CupertinoTextStyle, CupertinoThemeData};
use bevy::color::{Alpha, Color};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::tab_navigation::{TabGroup, TabIndex};
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::text::{FontWeight, Justify, LetterSpacing, TextColor, TextFont, TextLayout};
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, BorderRadius, ComputedNode, FlexDirection,
    InteractionDisabled, Node, Overflow, PositionType, UiRect, Val,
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

/// The scaffold colour as dimmed by the modal barrier, flattened
/// to opaque per quadrant: what a presented modal's surface
/// actually blends over in the kit (Flutter blends over the
/// barrier-dimmed, backdrop-filtered page). Inline previews have
/// no barrier, so the plain scaffold stands there.
pub(super) fn modal_dimmed_scaffold(
    theme: &CupertinoThemeData,
    inline_preview: bool,
) -> CupertinoDynamicColor {
    if inline_preview {
        theme.scaffold_background_color
    } else {
        CUPERTINO_MODAL_BARRIER_COLOR.blend_over(theme.scaffold_background_color)
    }
}

/// Applies the popup-surface saturation matrix for one quadrant
/// colour: the barrier-dimmed scaffold passed through the
/// brightness matrix (`_lightSaturationMatrix` /
/// `_darkSaturationMatrix`, `cupertino/dialog.dart:600-680`,
/// applied to premultiplied sRGB with the dark matrix's 0.3
/// additive term). Over the uniform scaffold colour this is
/// computable exactly (white dims to 204 grey and saturates back
/// to about 239); over textured pages it assumes the scaffold,
/// like the other backdrop solves.
fn saturate_color(color: Color, dark: bool) -> Color {
    let c = color.to_srgba();
    let m: [[f32; 3]; 3] = if dark {
        [
            [1.39, -0.56, -0.11],
            [-0.32, 1.14, -0.11],
            [-0.32, -0.56, 1.59],
        ]
    } else {
        [
            [1.74, -0.40, -0.17],
            [-0.26, 1.60, -0.17],
            [-0.26, -0.40, 1.83],
        ]
    };
    let add = if dark { 0.3 } else { 0.0 };
    let channel = |row: usize| {
        m[row][0]
            .mul_add(
                c.red,
                m[row][1].mul_add(c.green, m[row][2].mul_add(c.blue, add)),
            )
            .clamp(0.0, 1.0)
    };
    Color::srgba(channel(0), channel(1), channel(2), c.alpha)
}

/// Exact-solves `fg` so its linear blend over `backdrop` lands on
/// the opaque sRGB `target` (the `srgb_exact_color` algorithm with
/// an explicit target instead of a nominal-alpha blend).
/// Re-solves a translucent pressed fill so it lands on Flutter's
/// result when painted over the kit's surface backdrop.
///
/// Flutter *replaces* a pressed row's background: the translucent
/// pressed colour lies on the bare dimmed backdrop behind the
/// sheet (sheet pressed 0xCAE0E0E0 over 204 grey lands at 220).
/// The kit paints the fill over its own painted surface instead
/// (landing at 228 unsolved), so per quadrant the fill is
/// exact-solved to the Flutter blend over `backdrop` while
/// painting over `surface_backdrop`. Opaque fills are unaffected
/// (their blend is themselves on either backdrop).
pub(super) fn solved_pressed_over_surface(
    pressed: &CupertinoDynamicColor,
    backdrop: &CupertinoDynamicColor,
    surface_backdrop: &CupertinoDynamicColor,
) -> CupertinoDynamicColor {
    use crate::foundations::colors::{CupertinoBrightness, CupertinoUserInterfaceLevel};
    let quadrant = |brightness: CupertinoBrightness, high_contrast: bool, level| {
        let fg = pressed.resolve(brightness, high_contrast, level);
        if fg.alpha() >= 1.0 {
            return fg;
        }
        let behind = backdrop.resolve(brightness, high_contrast, level);
        let target = bevy_ui_foundation::srgb_blended_color(fg, behind, fg.alpha());
        exact_color_to(
            surface_backdrop.resolve(brightness, high_contrast, level),
            target,
        )
    };
    let (light, dark) = (CupertinoBrightness::Light, CupertinoBrightness::Dark);
    let (base, elevated) = (
        CupertinoUserInterfaceLevel::Base,
        CupertinoUserInterfaceLevel::Elevated,
    );
    CupertinoDynamicColor {
        color: quadrant(light, false, base),
        dark_color: quadrant(dark, false, base),
        high_contrast_color: quadrant(light, true, base),
        dark_high_contrast_color: quadrant(dark, true, base),
        elevated_color: quadrant(light, false, elevated),
        dark_elevated_color: quadrant(dark, false, elevated),
        high_contrast_elevated_color: quadrant(light, true, elevated),
        dark_high_contrast_elevated_color: quadrant(dark, true, elevated),
    }
}

/// Per-corner border radius for a pressed modal action fill: the
/// card's clip radius on the corners the fill touches, square
/// elsewhere (interior corners against neighbouring content).
fn exact_color_to(backdrop: Color, target_srgb: Color) -> Color {
    let target = target_srgb.to_linear();
    let bg = backdrop.to_linear();
    let needed = |t: f32, b: f32| {
        if t < b {
            if b > 0.0 { (b - t) / b } else { 0.0 }
        } else if t > b {
            if b < 1.0 { (t - b) / (1.0 - b) } else { 0.0 }
        } else {
            0.0
        }
    };
    let alpha = needed(target.red, bg.red)
        .max(needed(target.green, bg.green))
        .max(needed(target.blue, bg.blue))
        .clamp(0.0, 1.0);
    if alpha <= 0.0 {
        return Color::NONE;
    }
    let channel = |t: f32, b: f32| ((1.0 - alpha).mul_add(-b, t) / alpha).clamp(0.0, 1.0);
    Color::LinearRgba(bevy::color::LinearRgba::new(
        channel(target.red, bg.red),
        channel(target.green, bg.green),
        channel(target.blue, bg.blue),
        alpha,
    ))
}

/// The alert-dialog surface colour solved onto Flutter's fill.
///
/// Flutter blends the translucent fill over the
/// saturation-filtered page (white dims to 204 then saturates to
/// about 239, landing the fill at 241); the kit has no backdrop
/// filter, so the fill is exact-solved to that result over the
/// dimmed scaffold it actually paints over. The uniform-scaffold
/// assumption matches the other backdrop solves.
#[must_use]
pub fn solved_dialog_surface_color(
    theme: &CupertinoThemeData,
    inline_preview: bool,
) -> CupertinoDynamicColor {
    let dimmed = modal_dimmed_scaffold(theme, inline_preview);
    super::dialog::DIALOG_SURFACE_COLOR.solved_against_backdrop(&dimmed, |fg, bg, brightness| {
        let filtered = saturate_color(
            bg,
            brightness == crate::foundations::colors::CupertinoBrightness::Dark,
        );
        let target = bevy_ui_foundation::srgb_blended_color(fg, filtered, fg.alpha());
        exact_color_to(bg, target)
    })
}

/// Exact-solves a translucent theme-default colour against a
/// backdrop dynamic colour, quadrant by quadrant.
pub(super) fn solved_against_backdrop_exact(
    color: &CupertinoDynamicColor,
    backdrop: &CupertinoDynamicColor,
) -> CupertinoDynamicColor {
    color.solved_against_backdrop(backdrop, |fg, bg, _brightness| {
        solved_on_backdrop(fg, bg, true)
    })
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
/// layout scale known yet). Fixed-dp hairlines (the 0.3 dp modal
/// dividers) keep their authored thickness, raised to one physical
/// pixel when that is thicker: Bevy's layout rounds sub-pixel node
/// sizes to zero, which would erase the divider entirely.
#[must_use]
pub fn hairline_thickness_dp(
    thickness_dp: f32,
    physical_pixel: bool,
    inverse_scale_factor: f32,
) -> f32 {
    let base = non_negative_or(thickness_dp, 0.0);
    let inverse = positive_or(inverse_scale_factor, 1.0);
    if !physical_pixel {
        // Fixed-dp hairlines (the 0.3 dp modal dividers) keep their
        // authored thickness, but Bevy's layout rounds sub-pixel
        // node sizes down to zero, so the laid-out size is at least
        // one physical pixel; the sync compensates the colour for
        // the coverage difference (see the sync below).
        return base.max(inverse);
    }
    base * inverse
}

/// The barrier-dimmed scaffold after the popup saturation matrix.
///
/// This is the backdrop a dialog divider lies on: the card's
/// neighbours end at the divider strip and the gap shows the
/// filtered page (`_lightSaturationMatrix` /
/// `_darkSaturationMatrix`, `cupertino/dialog.dart:600-680`).
#[must_use]
pub fn saturated_modal_backdrop(
    theme: &CupertinoThemeData,
    inline_preview: bool,
) -> CupertinoDynamicColor {
    let dimmed = modal_dimmed_scaffold(theme, inline_preview);
    let saturate = |color: Color, dark: bool| saturate_color(color, dark);
    CupertinoDynamicColor {
        color: saturate(dimmed.color, false),
        dark_color: saturate(dimmed.dark_color, true),
        high_contrast_color: saturate(dimmed.high_contrast_color, false),
        dark_high_contrast_color: saturate(dimmed.dark_high_contrast_color, true),
        elevated_color: saturate(dimmed.elevated_color, false),
        dark_elevated_color: saturate(dimmed.dark_elevated_color, true),
        high_contrast_elevated_color: saturate(dimmed.high_contrast_elevated_color, false),
        dark_high_contrast_elevated_color: saturate(dimmed.dark_high_contrast_elevated_color, true),
    }
}

/// The idle paint colour of a fixed-dp divider raised to one
/// physical pixel, modelling Flutter's antialiased strip.
///
/// Every neighbour (content, each button) paints its OWN
/// translucent background, so no common surface lies under the
/// divider: the strip lies on the bare dimmed/blurred backdrop
/// `B`, and the neighbours' antialiased edges cover the rest of
/// the pixel — the upper one before the divider, the lower one
/// after it. With `c = min(1, thickness × dpr)` and
/// `e = (1 − c) / 2`, one physical pixel in sRGB is
/// `p = B; p = lerp(p, S, e·as); p = lerp(p, D, c·ad); p = lerp(p, S, e·as)`
/// where `S`/`as` is the neighbour surface and `D`/`ad` the
/// divider colour. At `c = 1` this is the plain divider colour
/// over `B`. The kit paints one full pixel over its own surface
/// backdrop, so the returned colour is exact-solved to land on
/// `p` over that backdrop.
#[must_use]
pub(super) fn divider_paint_color(
    theme: &CupertinoThemeData,
    colors: &ModalActionDividerColors,
    thickness_dp: f32,
    inverse_scale_factor: f32,
) -> Color {
    let inverse = positive_or(inverse_scale_factor, 1.0);
    let dpr = 1.0 / inverse;
    let divider_c = theme.resolved_color(&colors.normal);
    let surface_s = theme.resolved_color(&colors.hidden);
    let backdrop_b = theme.resolved_color(&colors.backdrop);
    let coverage = (thickness_dp * dpr).clamp(0.0, 1.0);
    let edge = (1.0 - coverage) / 2.0;
    let lerp = |from: Color, toward: Color, t: f32| -> Color {
        let a = from.to_srgba();
        let b = toward.to_srgba();
        Color::srgba(
            (b.red - a.red).mul_add(t, a.red),
            (b.green - a.green).mul_add(t, a.green),
            (b.blue - a.blue).mul_add(t, a.blue),
            1.0,
        )
    };
    let mut pixel = backdrop_b;
    pixel = lerp(pixel, surface_s, edge * surface_s.alpha());
    pixel = lerp(pixel, divider_c, coverage * divider_c.alpha());
    pixel = lerp(pixel, surface_s, edge * surface_s.alpha());
    let kit_backdrop = theme.resolved_color(&colors.surface_backdrop);
    exact_color_to(kit_backdrop, pixel)
}

/// Re-derives every hairline's laid-out thickness from its node's
/// `inverse_scale_factor` and paints its model colour.
///
/// Vertical dialog dividers resolve width instead of height;
/// the dialog actions container's top rule only repaints its
/// border colour. Writes land only on a difference, so settled
/// frames stay quiet.
#[allow(
    clippy::too_many_arguments,
    reason = "the sync reads the same hairline/divider queries the slide paint owns"
)]
pub fn sync_cupertino_hairline_thickness_system(
    theme: Option<Res<CupertinoThemeData>>,
    mut hairlines: Query<(
        &CupertinoHairline,
        &ComputedNode,
        &mut Node,
        Option<&super::dialog::CupertinoDialogActionDivider>,
        Option<&ModalActionDividerColors>,
        Option<&mut BackgroundColor>,
        Option<&super::dialog::CupertinoDialogActions>,
        Option<&mut BorderColor>,
    )>,
) {
    for (
        hairline,
        computed,
        mut node,
        dialog_divider,
        colors,
        mut background,
        dialog_actions,
        mut border,
    ) in &mut hairlines
    {
        // The dialog actions container's top rule is a border, not a
        // divider node: only its colour is model-painted.
        if dialog_actions.is_some() {
            if let (Some(colors), Some(theme), Some(border)) =
                (colors, theme.as_deref(), border.as_mut())
            {
                let adjusted = divider_paint_color(
                    theme,
                    colors,
                    hairline.thickness_dp,
                    computed.inverse_scale_factor,
                );
                if border.top != adjusted {
                    border.top = adjusted;
                }
            }
            continue;
        }
        let expected = Val::Px(hairline_thickness_dp(
            hairline.thickness_dp,
            hairline.physical_pixel,
            computed.inverse_scale_factor,
        ));
        if dialog_divider.is_some_and(|divider| divider.vertical) {
            if node.width != expected {
                node.width = expected;
            }
        } else if node.height != expected {
            node.height = expected;
        }
        if hairline.physical_pixel {
            continue;
        }
        let (Some(colors), Some(theme), Some(background)) =
            (colors, theme.as_deref(), background.as_mut())
        else {
            continue;
        };
        let adjusted = divider_paint_color(
            theme,
            colors,
            hairline.thickness_dp,
            computed.inverse_scale_factor,
        );
        // Paint unless the divider is currently hidden for a press
        // (its colour is the hidden surface colour) or already
        // carries the adjusted idle colour. This also repairs
        // stale adjustments computed before the first layout
        // scale was known and theme-sync clobbers of the binding.
        if background.0 != adjusted && background.0 != theme.resolved_color(&colors.hidden) {
            background.0 = adjusted;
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
    ///
    /// Flutter drives the barrier through `ModalRoute.barrierCurve`
    /// (`Curves.ease`, `widgets/routes.dart:1869,2302-2309`): the
    /// colour tween's alpha follows `ease(progress)` in both
    /// directions, ahead of the raw spring value the card fade uses.
    #[must_use]
    pub(super) fn barrier(&self) -> Color {
        let eased = EasingCurve::Ease.ease(self.progress());
        self.barrier_color
            .with_alpha(self.barrier_color.alpha() * eased)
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
    label_style: CupertinoTextStyle,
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
    // The label binds the caller's bespoke action style (dialog.dart's
    // `_kCupertinoDialogActionStyle` / `_kActionSheetActionStyle`:
    // no letter-spacing term, unlike the theme `action` style's
    // -0.41) with the modal weight override (semibold for the
    // default action) and the widget colour (red / primary).
    let mut label_style = label_style;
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
    // The barrier is a translucent black scrim over the page:
    // Bevy blends it in linear space while Flutter blends in sRGB
    // (white shows 231 against Flutter's 204), so the default is
    // solved exactly against the scaffold colour and an explicit
    // host colour keeps its RGB with only its alpha re-solved.
    let backdrop = theme.resolved_scaffold_background_color();
    explicit.map_or_else(
        || {
            if inline_preview {
                Color::NONE
            } else {
                theme.resolved_color(&CUPERTINO_MODAL_BARRIER_COLOR.solved_against_backdrop(
                    &theme.scaffold_background_color,
                    |fg, bg, _brightness| bevy_ui_foundation::srgb_exact_color(fg, bg, fg.alpha()),
                ))
            }
        },
        |color| {
            if inline_preview {
                color
            } else {
                color.with_alpha(bevy_ui_foundation::srgb_matched_alpha(
                    color,
                    backdrop,
                    color.alpha(),
                ))
            }
        },
    )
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
/// Binds the registry font for `style`'s family name onto a modal
/// text node (the spawn-time projection cannot reach the registry
/// resource), writing only on a difference so idle frames stay
/// quiet. Size, weight and tracking stay as spawned; the dialog and
/// action-sheet font syncs call this for their title, message and
/// action-label texts.
pub(super) fn bind_registry_font(
    font: &mut TextFont,
    style: &CupertinoTextStyle,
    theme: &CupertinoThemeData,
    registry: Option<&CupertinoFontRegistry>,
) {
    let effective = effective_text_style(style, theme);
    let expected = effective.font_source_with_registry(registry);
    if font.font != expected {
        font.font = expected;
    }
}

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
    use super::super::modal_slide::ModalActionDividerColors;
    use super::{
        divider_paint_color, hairline_thickness_dp, modal_dimmed_scaffold, saturated_modal_backdrop,
    };
    use crate::foundations::colors::{
        CupertinoBrightness, CupertinoDynamicColor, alpha_blend_color,
    };
    use crate::foundations::theme::CupertinoThemeData;
    use bevy::color::{Alpha as _, Color};

    /// The neighbour-edge model pixel for `colors` under `theme`
    /// (the spec `divider_paint_color` implements): backdrop,
    /// surface edge, divider strip, surface edge.
    fn model_pixel(
        theme: &CupertinoThemeData,
        colors: &ModalActionDividerColors,
        thickness_dp: f32,
        inverse_scale_factor: f32,
    ) -> Color {
        let coverage = (thickness_dp / inverse_scale_factor).clamp(0.0, 1.0);
        let edge = (1.0 - coverage) / 2.0;
        let surface = theme.resolved_color(&colors.hidden);
        let divider = theme.resolved_color(&colors.normal);
        let lerp = |from: Color, toward: Color, t: f32| -> Color {
            let a = from.to_srgba();
            let b = toward.to_srgba();
            Color::srgba(
                (b.red - a.red).mul_add(t, a.red),
                (b.green - a.green).mul_add(t, a.green),
                (b.blue - a.blue).mul_add(t, a.blue),
                1.0,
            )
        };
        let mut pixel = theme.resolved_color(&colors.backdrop);
        pixel = lerp(pixel, surface, edge * surface.alpha());
        pixel = lerp(pixel, divider, coverage * divider.alpha());
        pixel = lerp(pixel, surface, edge * surface.alpha());
        pixel
    }

    fn synthetic_colors() -> ModalActionDividerColors {
        let grey = |v: u8, a: f32| {
            let c = f32::from(v) / 255.0;
            Color::srgba(c, c, c, a)
        };
        let quad = |l: (u8, f32), d: (u8, f32), hl: (u8, f32), hd: (u8, f32)| {
            CupertinoDynamicColor::with_brightness_and_contrast(
                grey(l.0, l.1),
                grey(d.0, d.1),
                grey(hl.0, hl.1),
                grey(hd.0, hd.1),
            )
        };
        ModalActionDividerColors {
            normal: quad((201, 0.83), (120, 0.83), (180, 0.9), (100, 0.9)),
            hidden: quad((252, 0.784), (44, 0.75), (255, 0.85), (60, 0.85)),
            surface_backdrop: quad((242, 1.0), (40, 1.0), (250, 1.0), (55, 1.0)),
            backdrop: quad((204, 1.0), (30, 1.0), (220, 1.0), (10, 1.0)),
        }
    }

    fn assert_model_lands(
        theme: &CupertinoThemeData,
        colors: &ModalActionDividerColors,
        thickness_dp: f32,
        inverse_scale_factor: f32,
    ) {
        let painted = divider_paint_color(theme, colors, thickness_dp, inverse_scale_factor);
        let kit_backdrop = theme.resolved_color(&colors.surface_backdrop);
        // Bevy paints in linear space: blend the painted colour's
        // linear channels over the kit backdrop at its alpha.
        let pl = painted.to_linear();
        let bl = kit_backdrop.to_linear();
        let landed = [
            pl.red.mul_add(pl.alpha, (1.0 - pl.alpha) * bl.red),
            pl.green.mul_add(pl.alpha, (1.0 - pl.alpha) * bl.green),
            pl.blue.mul_add(pl.alpha, (1.0 - pl.alpha) * bl.blue),
        ];
        let expected = model_pixel(theme, colors, thickness_dp, inverse_scale_factor).to_linear();
        let e = [expected.red, expected.green, expected.blue];
        let l = landed;
        for (channel, got, want) in [
            ("red", l[0], e[0]),
            ("green", l[1], e[1]),
            ("blue", l[2], e[2]),
        ] {
            assert!(
                (got - want).abs() < 0.01,
                "{channel}: landed {got} vs model {want} (theme brightness {:?}, hc {}, inverse {})",
                theme.brightness,
                theme.high_contrast,
                inverse_scale_factor
            );
        }
    }

    #[test]
    fn divider_paint_matches_neighbour_edge_model_across_appearances_and_dpr() {
        let colors = synthetic_colors();
        for (brightness, high_contrast) in [
            (None, false),
            (Some(CupertinoBrightness::Dark), false),
            (None, true),
            (Some(CupertinoBrightness::Dark), true),
        ] {
            let theme = CupertinoThemeData {
                brightness,
                high_contrast,
                ..CupertinoThemeData::default()
            };
            for inverse in [1.0, 0.5, 1.0 / 3.0] {
                assert_model_lands(&theme, &colors, 0.3, inverse);
            }
        }
    }

    #[test]
    fn divider_paint_at_full_coverage_is_plain_divider_over_backdrop() {
        // c = 1 (no edge terms): the model pixel is exactly the
        // divider colour blended over the bare backdrop, and the
        // kit paint lands on it over its own surface backdrop.
        let colors = synthetic_colors();
        let theme = CupertinoThemeData::default();
        assert_model_lands(&theme, &colors, 0.5, 0.5);
        let backdrop = theme.resolved_color(&colors.backdrop);
        let divider = theme.resolved_color(&colors.normal);
        let expected = alpha_blend_color(divider, backdrop).to_linear();
        let painted = divider_paint_color(&theme, &colors, 0.5, 0.5);
        let pl = painted.to_linear();
        let bl = theme.resolved_color(&colors.surface_backdrop).to_linear();
        let landed = [
            pl.red.mul_add(pl.alpha, (1.0 - pl.alpha) * bl.red),
            pl.green.mul_add(pl.alpha, (1.0 - pl.alpha) * bl.green),
            pl.blue.mul_add(pl.alpha, (1.0 - pl.alpha) * bl.blue),
        ];
        assert!(
            (landed[0] - expected.red).abs() < 0.01,
            "red {} vs {}",
            landed[0],
            expected.red
        );
        assert!(
            (landed[1] - expected.green).abs() < 0.01,
            "green {} vs {}",
            landed[1],
            expected.green
        );
        assert!(
            (landed[2] - expected.blue).abs() < 0.01,
            "blue {} vs {}",
            landed[2],
            expected.blue
        );
    }

    #[test]
    fn solved_pressed_lands_on_the_backdrop_blend_in_every_quadrant() {
        use super::solved_pressed_over_surface;
        use crate::foundations::colors::CupertinoUserInterfaceLevel;
        // Distinct quadrant values so a quadrant mix-up fails loudly.
        let grey = |v: u8, a: f32| {
            let c = f32::from(v) / 255.0;
            Color::srgba(c, c, c, a)
        };
        let quad = |l: (u8, f32), d: (u8, f32), hl: (u8, f32), hd: (u8, f32)| {
            CupertinoDynamicColor::with_brightness_and_contrast(
                grey(l.0, l.1),
                grey(d.0, d.1),
                grey(hl.0, hl.1),
                grey(hd.0, hd.1),
            )
        };
        let pressed = quad((224, 0.792), (90, 0.8), (210, 0.85), (70, 0.85));
        let backdrop = quad((204, 1.0), (30, 1.0), (220, 1.0), (10, 1.0));
        let surface = quad((242, 1.0), (40, 1.0), (250, 1.0), (55, 1.0));
        let solved = solved_pressed_over_surface(&pressed, &backdrop, &surface);
        for brightness in [CupertinoBrightness::Light, CupertinoBrightness::Dark] {
            for high_contrast in [false, true] {
                for level in [
                    CupertinoUserInterfaceLevel::Base,
                    CupertinoUserInterfaceLevel::Elevated,
                ] {
                    let fg = pressed.resolve(brightness, high_contrast, level);
                    let behind = backdrop.resolve(brightness, high_contrast, level);
                    let target = bevy_ui_foundation::srgb_blended_color(fg, behind, fg.alpha());
                    let painted = solved.resolve(brightness, high_contrast, level);
                    let pl = painted.to_linear();
                    let bl = surface
                        .resolve(brightness, high_contrast, level)
                        .to_linear();
                    let landed = [
                        pl.red.mul_add(pl.alpha, (1.0 - pl.alpha) * bl.red),
                        pl.green.mul_add(pl.alpha, (1.0 - pl.alpha) * bl.green),
                        pl.blue.mul_add(pl.alpha, (1.0 - pl.alpha) * bl.blue),
                    ];
                    let want = target.to_linear();
                    for (got, expected) in landed.iter().zip([want.red, want.green, want.blue]) {
                        assert!(
                            (got - expected).abs() < 0.01,
                            "brightness {brightness:?} hc {high_contrast} level {level:?}: landed {got} vs target {expected}"
                        );
                    }
                }
            }
        }
        // Opaque pressed fills pass through verbatim.
        let opaque = quad((225, 1.0), (64, 1.0), (225, 1.0), (64, 1.0));
        let solved_opaque = solved_pressed_over_surface(&opaque, &backdrop, &surface);
        assert_eq!(solved_opaque.color, opaque.color);
        assert_eq!(solved_opaque.dark_color, opaque.dark_color);
    }

    #[test]
    fn modal_backdrops_follow_the_barrier_and_saturation() {
        // Light: dimmed white is 204 grey; saturated it rises to
        // about 239. Dark: dimmed black stays black; saturated it
        // gains the matrix's 0.3 additive term.
        let light = CupertinoThemeData::default();
        let dimmed = light.resolved_color(&modal_dimmed_scaffold(&light, false));
        let saturated = light.resolved_color(&saturated_modal_backdrop(&light, false));
        assert!((dimmed.to_srgba().red - 0.8).abs() < 0.01);
        assert!((saturated.to_srgba().red - 0.936).abs() < 0.01);
        let dark = CupertinoThemeData {
            brightness: Some(CupertinoBrightness::Dark),
            ..CupertinoThemeData::default()
        };
        let dimmed_dark = dark.resolved_color(&modal_dimmed_scaffold(&dark, false));
        let saturated_dark = dark.resolved_color(&saturated_modal_backdrop(&dark, false));
        assert!(dimmed_dark.to_srgba().red < 0.01);
        assert!((saturated_dark.to_srgba().red - 0.3).abs() < 0.01);
    }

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
        // Fixed-dp hairlines (the 0.3 dp modal dividers) keep their
        // authored thickness, raised to one physical pixel when
        // that is thicker (Bevy layout floors sub-pixel sizes to 0).
        assert_eq!(hairline_thickness_dp(0.3, false, 0.5), 0.5);
        assert!((hairline_thickness_dp(0.3, false, 1.0 / 3.0) - 1.0 / 3.0).abs() < 1e-6);
        assert_eq!(hairline_thickness_dp(0.3, false, 1.0), 1.0);
        assert_eq!(hairline_thickness_dp(2.0, false, 0.5), 2.0);
    }
}
