//! Dialog surface spawn: the `ModalDialog` surface below the modal
//! scrim, its sections, and its actions row.
//!
//! Split out of `dialog.rs` (WP-27-1) so the builder file stays under
//! the 1,000-line limit; the dismissal/opened observers remain in
//! `dialog.rs` next to the public `dismiss`/`open_dialog` helpers.

use super::dialog::{
    DIALOG_BASIC_MIN_WIDTH_DP, DIALOG_CORNER_RADIUS_DP, Md3DialogClipBehavior, Md3DialogState,
    on_md3_dialog_dismissed, on_md3_dialog_opened, on_md3_dialog_transition_completed,
};
use super::dialog_actions::{Md3DialogAction, Md3DialogActionsConfig, spawn_dialog_actions};
use super::dialog_sections::{
    Md3DialogPaddingOverrides, dialog_section_paddings, spawn_dialog_custom_content_section,
    spawn_dialog_header_sections, spawn_dialog_supporting_section, spawn_dialog_text_sections,
};
use super::dialog_viewport::Md3DialogViewportPolicy;
use super::scrim::{
    DIALOG_FADE_REVERSED_POINTS, DIALOG_FADE_SECS, Md3DialogInsetPadding, md3_dialog_fade,
    md3_surface_visibility,
};
use crate::components::containment::shape_to_border_radius;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole};
use crate::core::assets::Md3IconId;
use crate::core::layout::{
    Md3Align, Md3Direction, Md3EdgeInsets, Md3LayoutSpec, Md3ScrollViewport, Md3SizeMode,
};
use crate::foundations::color::SemanticToken;
use crate::foundations::elevation::{
    ElevationLevel, ThemeElevation, ThemeShadowColor, apply_surface_tint,
};
use crate::foundations::shape::{ShapeSpec, ThemeShape};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeContext};
use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::math::Vec2;
use bevy::ui::{
    AlignSelf, BackgroundColor, Display, FlexDirection, Node, Overflow, RelativeCursorPosition,
    ScrollPosition, UiRect, Val,
};
use bevy::ui_widgets::{Dialog, ModalDialog};
use bevy_ui_foundation::{
    AnimatedVisibilityState, AnimatedVisibilityTimed, EasingCurve, ScrollAxis, ScrollViewState,
    SpringScalar, TimedCurve, UiOpacity,
};

/// Spawns a dialog surface below a modal scrim.
#[allow(
    clippy::too_many_lines,
    reason = "cohesive spawn of the widget subtree and its observers"
)]
#[allow(
    clippy::too_many_arguments,
    reason = "cohesive spawn of the dialog sections (icon/title/content/actions)"
)]
pub(super) fn spawn_dialog_surface<F>(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    state: Md3DialogState,
    width_dp: Option<f32>,
    max_width_dp: Option<f32>,
    inset_padding: Md3EdgeInsets,
    title: Option<String>,
    supporting: Option<String>,
    icon: Option<Md3IconId>,
    actions: Vec<Md3DialogAction>,
    scrollable: bool,
    use_safe_area: bool,
    inset_animation_duration_secs: Option<f32>,
    inset_animation_curve: Option<EasingCurve>,
    shadow_color: Option<Color>,
    background_token_override: Option<SemanticToken>,
    elevation_override: Option<ThemeElevation>,
    shape_override: Option<ShapeSpec>,
    surface_tint_color: Option<Color>,
    clip_behavior: Md3DialogClipBehavior,
    scrim_color: Color,
    min_width_dp: Option<f32>,
    min_height_dp: Option<f32>,
    max_height_dp: Option<f32>,
    padding_overrides: Md3DialogPaddingOverrides,
    actions_config: Md3DialogActionsConfig,
    traversal_edge_behavior: Option<bevy_ui_foundation::TraversalEdgeBehavior>,
    has_custom_content: bool,
    content: F,
) -> Entity
where
    F: FnOnce(&mut ChildSpawnerCommands<'_>, Entity),
{
    let scheme = theme.color_scheme();
    // WP-20-1/F03: an explicit widget/theme token (already resolved
    // widget > theme by the caller) wins over the kind default.
    let background_token = background_token_override.unwrap_or_else(|| {
        if state.kind.is_full_screen() {
            SemanticToken::Surface
        } else {
            SemanticToken::SurfaceContainerHigh
        }
    });
    // WP-21-1/D1: the dialog fill is a final M3 component default and
    // paints its exact token (basic `surfaceContainerHigh`,
    // `dialog.dart:1947`; full-screen `surface`,
    // `_DialogFullscreenDefaultsM3`), never the `ThemeContext::Dialog`
    // escalation of `surface` to `surfaceContainerHighest`.
    let background = scheme.color(background_token);
    // WP-27-1/F07: `surfaceTintColor` composites over the fill at the
    // resolved elevation (`dialog.dart:293-297`); full-screen dialogs
    // resolve elevation 0, so the tint is a no-op there, like
    // Flutter's fullscreen `Material` which carries no tint at all.
    let tint_elevation_dp = elevation_override.as_ref().map_or_else(
        || {
            if state.kind.is_full_screen() {
                ElevationLevel::Level0.dp()
            } else {
                ElevationLevel::Level3.dp()
            }
        },
        |elevation| elevation.dp(),
    );
    let background = apply_surface_tint(background, surface_tint_color, tint_elevation_dp);
    let shape = shape_override.unwrap_or_else(|| {
        if state.kind.is_full_screen() {
            ShapeSpec::symmetrical(0.0)
        } else {
            ShapeSpec::symmetrical(DIALOG_CORNER_RADIUS_DP)
        }
    });

    // Loose width (F05): Flutter defaults to `minWidth: 280` with no tight
    // width and no maximum (`dialog.dart:255-275`); the M3 560 dp figure is
    // only a recommendation (`dialog.dart:49-57`), so the cap applies solely
    // when a host opts in via `.max_width(dp)`. An explicit `.width(dp)`
    // request stays tight (still floored by the 280 dp minimum) but is not
    // clamped at 560 dp unless that opt-in is present too.
    let explicit_width = width_dp.filter(|dp| dp.is_finite());
    let explicit_max_width = max_width_dp
        .filter(|dp| dp.is_finite())
        .map(|dp| dp.max(0.0));
    // WP-27-1/F06: the height/width constraint overrides (Flutter's
    // `BoxConstraints`, `dialog.dart:255-275`) resolve widget > theme
    // by the caller; non-finite values are ignored and negatives clamp
    // to 0, like the width path above. The 280 dp minimum width stays
    // the basic-dialog default.
    let sanitize_dp = |dp: Option<f32>| dp.filter(|dp| dp.is_finite()).map(|dp| dp.max(0.0));
    let explicit_min_width = sanitize_dp(min_width_dp);
    let explicit_min_height = sanitize_dp(min_height_dp);
    let explicit_max_height = sanitize_dp(max_height_dp);
    let basic_min_width = explicit_min_width.unwrap_or(DIALOG_BASIC_MIN_WIDTH_DP);
    let (width, height) = if state.kind.is_full_screen() {
        (Val::Percent(100.0), Val::Percent(100.0))
    } else {
        (
            explicit_width.map_or(Val::Auto, |dp| Val::Px(dp.max(0.0))),
            Val::Auto,
        )
    };
    let layout_width = if state.kind.is_full_screen() {
        Md3SizeMode::Percent(100.0)
    } else {
        explicit_width.map_or(Md3SizeMode::Fit, |dp| Md3SizeMode::Fixed(dp.max(0.0)))
    };

    // AlertDialog-shaped dialogs (icon/actions) take the `AlertDialog`
    // a11y role; the label falls back to the localised `alertDialogLabel`
    // ("Alert", `material_localizations.dart`) when there is no title,
    // mirroring Flutter's `semanticLabel ?? alertDialogLabel`.
    let alert_shaped = icon.is_some() || !actions.is_empty();
    let role = if alert_shaped {
        Md3A11yRole::AlertDialog
    } else {
        Md3A11yRole::Dialog
    };
    let mut a11y = Md3A11yMeta::new(role);
    if let Some(headline) = &title {
        a11y = a11y.with_label(headline.clone());
    } else if !state.kind.is_full_screen() {
        a11y = a11y.with_label(md3_builtin_label(
            &theme.locale,
            Md3BuiltInLabel::AlertDialog,
        ));
    }

    // Entry fade (F06): an initially open dialog starts at progress 0 and
    // fades in over the 150 ms `Curves.easeOut` clock shared with its
    // barrier, exactly like Flutter's `DialogRoute` entry transition.
    // Reduced Motion collapses the duration to zero so it snaps open.
    let (entry_duration, entry_curve) = md3_dialog_fade(theme.reduced_motion);
    let entry_spring = if state.open {
        let mut spring = SpringScalar::new(0.0);
        spring.target = 1.0;
        spring
    } else {
        SpringScalar::new(0.0)
    };
    let entry_timed = if state.open {
        TimedCurve::new(0.0, 1.0, entry_duration, entry_curve)
    } else {
        TimedCurve::settled_at(0.0)
    };
    // Section paddings (WP-3/M03): Flutter pads each section inside the
    // surface instead of padding the surface itself (`dialog.dart:798-895`),
    // so the surface padding/gap below are zero and every section wrapper
    // carries its table entry. Custom content counts as the content
    // section for the table (a title above it ends flush).
    let has_content = supporting.is_some() || has_custom_content;
    let paddings = dialog_section_paddings(
        icon.is_some(),
        title.is_some(),
        has_content,
        !actions.is_empty(),
        theme.effective_text_scale(),
        padding_overrides,
    );
    // WP-28-2/F08 + WP-29-1/F39: Flutter pads every `AlertDialog.content`
    // widget (`dialog.dart:856-878`); an explicit `content_padding`
    // override also pads custom `spawn_with_content` subtrees in the same
    // content wrapper. The wrapper only opens for an actually spawned
    // custom subtree: string-only dialogs already carry the content
    // padding on their supporting wrapper, so an empty wrapper would add
    // its top and bottom insets a second time in the column. Unset keeps
    // the historical unpadded `Dialog(child:)` path so `SimpleDialog`'s
    // scroll padding and full-screen pages stay untouched.
    let custom_content_padding = (has_custom_content && padding_overrides.content.is_some())
        .then_some(paddings.content.unwrap_or_default());
    // Inset animation clock: kind defaults (100 ms basic / zero
    // full-screen, `Curves.decelerate`; `dialog.dart:77-78,95-96`) unless
    // the builder overrode duration and/or curve. The viewport sync
    // preserves both when it retargets the inset.
    let mut inset_state =
        Md3DialogInsetPadding::for_kind(inset_padding, state.kind.is_full_screen());
    if let Some(duration_secs) = inset_animation_duration_secs {
        inset_state = inset_state.with_duration_secs(duration_secs);
    }
    if let Some(curve) = inset_animation_curve {
        inset_state = inset_state.with_curve(curve);
    }

    let mut entity = parent.spawn((
        ThemeContext::Dialog,
        state,
        md3_surface_visibility(state.open),
        // The surface fade shares the 150 ms `Curves.easeOut` clock with its
        // barrier: an initially presented dialog plays the entry fade from
        // progress 0 (see above), and the dismissal observer retargets the
        // timed curve so the exit fade plays before the primitives collapse
        // the node. Reduced Motion snaps via zero durations plus
        // `UiMotionConfig`.
        AnimatedVisibilityState {
            visible: state.open,
            progress: entry_spring,
            visible_display: Display::Flex,
        },
        AnimatedVisibilityTimed {
            curve: Some(entry_timed),
            tracked_visible: Some(state.open),
            reverse_duration_secs: Some(DIALOG_FADE_SECS),
            // Exit shape: Flutter's `CurvedAnimation(reverseCurve:
            // Curves.easeOut)` replays `easeOut(1 - p)` over the
            // falling controller, which a `1 -> 0` run on the flipped
            // cubic reproduces exactly.
            switch_out_curve: Some(EasingCurve::Cubic(DIALOG_FADE_REVERSED_POINTS)),
            ..AnimatedVisibilityTimed::default()
        },
        UiOpacity(entry_timed.value()),
        inset_state,
        ThemeShape(shape),
        BackgroundColor(background),
        Md3LayoutSpec {
            width: layout_width,
            height: if state.kind.is_full_screen() {
                Md3SizeMode::Percent(100.0)
            } else {
                Md3SizeMode::Fit
            },
            max_width: if state.kind.is_full_screen() {
                None
            } else {
                explicit_max_width
            },
            min_width: if state.kind.is_full_screen() {
                None
            } else {
                Some(basic_min_width)
            },
            min_height: if state.kind.is_full_screen() {
                None
            } else {
                explicit_min_height
            },
            max_height: if state.kind.is_full_screen() {
                None
            } else {
                explicit_max_height
            },
            overflow: clip_behavior.layout_overflow(),
            direction: Md3Direction::Column,
            // Every section spans the dialog width like Flutter's
            // `Column(crossAxisAlignment: stretch)` (`dialog.dart:960-983`):
            // the actions `OverflowBar` then aligns inside the full width and
            // the icon wrapper centres across it.
            align: Md3Align::Stretch,
            // WP-3/M03: the surface itself is unpadded and gapless; every
            // section wrapper carries its Flutter padding instead.
            gap_dp: 0.0,
            padding: Md3EdgeInsets::ZERO,
            ..Md3LayoutSpec::default()
        },
        Node {
            width,
            height,
            min_width: if state.kind.is_full_screen() {
                Val::Auto
            } else {
                Val::Px(basic_min_width)
            },
            max_width: if state.kind.is_full_screen() {
                Val::Auto
            } else {
                explicit_max_width.map_or(Val::Auto, Val::Px)
            },
            // WP-21-1/D3: a basic dialog is always capped at the scrim
            // content box in height (Flutter's `AnimatedPadding` + `Align`
            // bounds, `dialog.dart:267-269,285-300`, with the content as
            // the `Flexible` child, `dialog.dart:920-931`), scrollable or
            // not, so the actions row can never be pushed off-screen on a
            // small window. Full-screen dialogs keep their tight 100 %
            // height instead. `min_height: 0` lets the surface actually
            // shrink to that cap in the scrim's flex column.
            // WP-27-1/F06: an explicit `max_height_dp`/`min_height_dp`
            // replaces the corresponding internal bound (`Node` carries
            // one `Val`, so the percent cap yields to the host's pixel
            // cap, mirroring Flutter's intersected `BoxConstraints`
            // whenever the host cap is below the screen extent).
            max_height: if state.kind.is_full_screen() {
                Val::Auto
            } else {
                explicit_max_height.map_or(Val::Percent(100.0), Val::Px)
            },
            min_height: if state.kind.is_full_screen() {
                Val::Auto
            } else {
                explicit_min_height.map_or(Val::Px(0.0), Val::Px)
            },
            overflow: clip_behavior.overflow(),
            flex_direction: FlexDirection::Column,
            padding: UiRect::ZERO,
            row_gap: Val::Px(0.0),
            border_radius: shape_to_border_radius(shape),
            display: if state.open {
                Display::Flex
            } else {
                Display::None
            },
            ..Node::default()
        },
    ));
    // Flutter M3 dialog default elevation is 6 dp (`dialog.dart`
    // `_DialogDefaultsM3.elevation`), i.e. `ElevationLevel::Level3`, but
    // its shadow colour defaults to transparent (`dialog.dart:1981`), so
    // the elevation paints no drop shadow; full-screen dialogs pin
    // elevation 0 outright (`dialog.dart:99`). The transparent override
    // is carried as `ThemeShadowColor` so the elevation sync suppresses
    // the shadow write while `ThemeElevation` keeps the 6 dp semantic
    // (inserted separately: the spawn tuple is at Bevy's bundle arity cap).
    let elevation_binding = elevation_override.unwrap_or_else(|| {
        ThemeElevation::new(if state.kind.is_full_screen() {
            ElevationLevel::Level0
        } else {
            ElevationLevel::Level3
        })
    });
    entity.insert((
        a11y,
        elevation_binding,
        ThemeShadowColor::new(shadow_color.unwrap_or(Color::NONE)),
    ));
    // `Dialog` (and, while open, its modal trap) lands in one insert
    // right after the spawn: Bevy's floating-dialog tracker reads
    // `Without<ModalDialog>` while the spawn commands flush, so an
    // open surface must never appear with `Dialog` alone, and a
    // closed one must not carry the trap at all. The opened/dismissed
    // observers in `dialog.rs` maintain the pair from here.
    if state.open {
        entity.insert((
            Dialog,
            ModalDialog,
            TabGroup {
                order: 0,
                modal: true,
            },
        ));
    } else {
        entity.insert(Dialog);
    }
    // The exact-token binding would repaint the untinted fill over a
    // composited `surfaceTintColor` on the next theme sync, so it is
    // only stamped when no (non-transparent) tint applies.
    if surface_tint_color.is_none_or(|tint| tint == Color::NONE) {
        entity.insert(ThemeBackgroundColor::new(background_token).exact());
    }
    // Viewport policy (WP-2): the resolved authored inset is the sync's
    // immutable base; `use_safe_area` gates only the safe-area term. The
    // route's DisplayFeatureSubScreen wrapper publishes the reduced
    // child media query the sync reads (ADAPT-29); the anchor lives on
    // the wrapper, not in the inset arithmetic.
    entity.insert(Md3DialogViewportPolicy::new(inset_padding, use_safe_area));
    // WP-27-3/F36 + WP-28-2/F36 + WP-29-1/F36: the route traversal edge
    // behaviour rides the surface next to its modal `TabGroup` while the
    // dialog route is open; a stash keeps the authored (or Flutter
    // `closedLoop` default, `dialog.dart:1551-1553,1665`) policy so
    // dismiss/reopen ends and restores the carrier with the modal
    // lifecycle.
    let traversal_edge_behavior =
        traversal_edge_behavior.unwrap_or(bevy_ui_foundation::TraversalEdgeBehavior::ClosedLoop);
    entity.insert(
        crate::components::containment::Md3TraversalEdgeBehaviorStash(traversal_edge_behavior),
    );
    if state.open {
        entity.insert(crate::components::containment::Md3TraversalEdgeBehavior(
            traversal_edge_behavior,
        ));
    }

    // The scrim is the ancestor of this surface, so pointer events bubble from
    // every dialog child up to the scrim. Consuming the press and the click
    // here keeps interactions with the dialog content from reaching the scrim
    // and counting as an outside click, while a direct click on the scrim still
    // dismisses the dialog.
    entity.observe(super::scrim::contain_modal_pointer_press);
    entity.observe(super::scrim::contain_modal_pointer_click);
    // A dismissal is a surface-level state transition, no matter whether it
    // came from the scrim observer, the stock barrier, or the public
    // `dismiss` helper. Centralising it here also lets `dismiss` close the
    // scrim instead of leaving the blocking overlay behind.
    entity.observe(on_md3_dialog_dismissed);
    entity.observe(on_md3_dialog_opened);
    entity.observe(on_md3_dialog_transition_completed);

    let dialog_entity = entity.id();
    let has_sections =
        icon.is_some() || title.is_some() || supporting.is_some() || has_custom_content;
    if has_sections {
        if scrollable {
            // Flutter `scrollable`: icon/title/content wrap in a
            // `SingleChildScrollView` while actions stay pinned below
            // (`dialog.dart:902-920`). The surface caps its height at the
            // scrim extent so the viewport can actually scroll. The
            // viewport is gapless like the surface: the section wrappers
            // carry their own paddings (WP-3/M03).
            entity.with_children(move |child| {
                // WP-2/A-01 + WP-13/SCROLL-17: foundation scroll bundle
                // (state + Material config + drag observers) instead of
                // the stock `ScrollArea` wheel path (single writer).
                let scroll_config = crate::md3_scroll_config(false);
                let mut scroll_view = ScrollViewState::default();
                scroll_view.axis = ScrollAxis::Vertical;
                scroll_view.auto_measure = false;
                scroll_view.apply_effective_physics(&scroll_config.effective_physics());
                let mut viewport = child.spawn((
                    Md3ScrollViewport::default(),
                    ScrollPosition(Vec2::ZERO),
                    scroll_view,
                    scroll_config,
                    RelativeCursorPosition::default(),
                    Node {
                        overflow: Overflow::scroll_y(),
                        flex_direction: FlexDirection::Column,
                        min_height: Val::Px(0.0),
                        flex_shrink: 1.0,
                        align_self: AlignSelf::Stretch,
                        ..Node::default()
                    },
                ));
                let viewport_root = viewport.id();
                bevy_ui_foundation::register_scroll_drag_observers(
                    viewport.commands_mut(),
                    viewport_root,
                );
                viewport.with_children(move |inner| {
                    spawn_dialog_text_sections(inner, theme, icon, title, supporting, paddings);
                    spawn_dialog_custom_content_section(
                        inner,
                        custom_content_padding,
                        false,
                        move |section| content(section, dialog_entity),
                    );
                });
                // WP-24-9/SCROLL-02: material overscroll glow on the
                // viewport, spawned last like other overlays.
                bevy_ui_foundation::scroll::spawn_overscroll_indicator(
                    viewport.commands_mut(),
                    viewport_root,
                    ScrollAxis::Vertical,
                    crate::material_overscroll_indicator(theme),
                );
            });
        } else {
            // WP-21-1/D3 (non-scrollable, Flutter `dialog.dart:920-931`):
            // icon/title stay intrinsic and the content is the flexible
            // child — the supporting wrapper itself when there is no
            // custom content, otherwise a shrinkable wrapper around the
            // supporting section and the host subtree. Full-screen
            // dialogs keep the host subtree direct on the surface (their
            // height is already tight at 100 % and a host page may size
            // itself against the surface).
            entity.with_children(move |child| {
                spawn_dialog_header_sections(child, theme, icon, title, paddings);
                if has_custom_content && !state.kind.is_full_screen() {
                    let mut wrapper = child.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        flex_shrink: 1.0,
                        min_height: Val::Px(0.0),
                        ..Node::default()
                    });
                    wrapper.with_children(move |inner| {
                        spawn_dialog_supporting_section(inner, theme, supporting, paddings, true);
                        spawn_dialog_custom_content_section(
                            inner,
                            custom_content_padding,
                            true,
                            move |section| content(section, dialog_entity),
                        );
                    });
                } else {
                    spawn_dialog_supporting_section(child, theme, supporting, paddings, true);
                    let padding = if state.kind.is_full_screen() {
                        custom_content_padding
                    } else {
                        None
                    };
                    // WP-29-1/F39: the full-screen padded wrapper stays the
                    // flexible content child, mirroring Flutter's
                    // `Flexible(child: contentWidget)` (`dialog.dart:917-920`),
                    // so tall custom content shrinks instead of overflowing.
                    spawn_dialog_custom_content_section(child, padding, true, move |section| {
                        content(section, dialog_entity);
                    });
                }
            });
        }
    } else {
        // No sections at all: still run the closure so a content-only
        // spawn (`spawn_with_content` without title/supporting) mounts
        // its subtree — `has_custom_content` already guarantees this
        // branch is only reached by the plain string spawn, whose empty
        // closure is a no-op. Kept explicit so the two paths cannot drift.
        let _ = content;
    }

    if !actions.is_empty() {
        spawn_dialog_actions(
            &mut parent.commands(),
            dialog_entity,
            dialog_entity,
            theme,
            paddings.actions.unwrap_or_default(),
            actions_config,
            &actions,
        );
    }

    // WP-27-1/F07: a clipping behaviour keeps the rectangular
    // `Overflow::clip()` bound on the surface node and paints the
    // foundation corner-cutout occluders along the shape arc, with the
    // modal scrim colour as the backdrop the corners are cut against
    // (the surface rests directly on the scrim, so the backdrop is
    // known exactly here, unlike on a card).
    if clip_behavior.clips() {
        bevy_ui_foundation::spawn_shape_clip_occluders(
            &mut parent.commands(),
            dialog_entity,
            shape.radii(),
            scrim_color,
        );
    }

    dialog_entity
}
