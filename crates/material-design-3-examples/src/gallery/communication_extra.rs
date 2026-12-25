//! Gallery section: communication (loading, snackbar, tooltip).

use bevy::ecs::observer::On;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::hover::PickingInteraction;
use bevy::ui_widgets::Button as UiWidgetButton;

use bevy_ui_foundation::{EasingCurve, UiOpacity};

use bevy_ui_material::components::communication::refresh::Md3RefreshRingNode;
use bevy_ui_material::components::communication::{
    Md3Banner, Md3BannerActionPressed, Md3RefreshIndicator, Md3RefreshIndicatorState, Md3Snackbar,
    Md3SnackbarTransition, Md3TooltipState, SNACKBAR_TRANSITION_DURATION_SECS,
};
use bevy_ui_material::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::material_symbol_glyph;

use super::shared::{spawn_caption, spawn_heading};
use super::*;

// ---------------------------------------------------------------------------
// Loading indicator
// ---------------------------------------------------------------------------

/// Spawns the loading indicator section: contained/uncontained indicators and
/// the three refresh states.
pub(super) fn spawn_loading_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Loading Indicator", theme);
    let body = spawn_column(commands, section);
    let row = spawn_row(commands, body);

    spawn_loading_item(commands, row, theme, "Contained", true);
    spawn_loading_item(commands, row, theme, "Uncontained", false);

    let refresh_heading = spawn_heading(
        commands,
        body,
        theme,
        "Refresh indicators",
        14.0,
        Some(500),
        SemanticToken::OnSurfaceVariant,
        16.0,
    );
    // The body column's 10 dp row gap already separates the heading from the
    // loading row, so the standard 16 dp heading margin double-counts against
    // Flutter's `_Subheading` (16 dp top padding in a gapless column, with the
    // first block lifted 5 dp for the taller Inter title box). An 8 dp margin
    // puts the heading glyphs and the refresh stage back on the Flutter rows
    // (measured glyph offset was +7 px, captions +9 px).
    commands
        .entity(refresh_heading)
        .entry::<Node>()
        .and_modify(|mut node| node.margin.top = Val::Px(8.0));
    let refresh_row = spawn_row(commands, body);
    spawn_refresh_item(commands, refresh_row, theme, "Rest", RefreshPreview::Rest);
    spawn_refresh_item(
        commands,
        refresh_row,
        theme,
        "Pulled 0.6",
        RefreshPreview::Pulled,
    );
    spawn_refresh_item(
        commands,
        refresh_row,
        theme,
        "Refreshing",
        RefreshPreview::Refreshing,
    );
}

/// The three RefreshIndicator states shown by the gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RefreshPreview {
    /// Nothing is pulled; the surface stays hidden.
    Rest,
    /// A pull is held at 60 %; the surface is lifted 16 dp from its rest position.
    Pulled,
    /// The refresh future is pending and the ring spins.
    Refreshing,
}

/// One 96 dp refresh cell with a 56 dp stage above the caption.
fn spawn_refresh_item(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    caption: &str,
    preview: RefreshPreview,
) {
    let item = commands
        .spawn((
            Node {
                width: Val::Px(96.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();

    let holder = commands
        .spawn((
            Node {
                width: Val::Px(96.0),
                height: Val::Px(56.0),
                ..default()
            },
            ChildOf(item),
        ))
        .id();

    match preview {
        RefreshPreview::Rest => {
            // The real builder starts with `settle == 0`, i.e. `Visibility::Hidden`
            // until a pull reveals it — exactly the M3 rest state.
            let entity = Md3RefreshIndicator::new()
                .with_container_extent(200.0)
                .spawn(commands, holder, theme);
            centre_refresh_surface(commands, entity);
        }
        RefreshPreview::Pulled => {
            // A held 60 % pull paints a static 41 dp surface snapshot. It
            // sits centred in the 56 dp holder (top 7.5 dp) lifted 16 dp,
            // net -8.5 dp — the Flutter gallery's centred
            // `RefreshProgressIndicator` under its -16 dp translate.
            spawn_static_refresh_surface(commands, holder, theme, -8.5);
        }
        RefreshPreview::Refreshing => {
            let entity = Md3RefreshIndicator::new()
                .with_container_extent(200.0)
                .spawn(commands, holder, theme);
            centre_refresh_surface(commands, entity);
            let mut state = Md3RefreshIndicatorState::default();
            state.set_container_extent(200.0);
            state.refreshing = true;
            state.settle = 1.0;
            commands.entity(entity).insert(state);
        }
    }

    spawn_caption(commands, item, theme, caption, 11.0);
}

/// Centres a crate refresh surface in the 56 dp gallery holder.
///
/// The surface hangs at the bottom of its 89 dp resting clip box: circle
/// top = clip_top + 44. A centred circle top is 7.5, so clip_top = -36.5.
fn centre_refresh_surface(commands: &mut Commands, entity: Entity) {
    commands.queue(move |world: &mut World| {
        let clip = world.get::<ChildOf>(entity).map(ChildOf::parent);
        if let Some(clip) = clip
            && let Some(mut node) = world.get_mut::<Node>(clip)
        {
            node.top = Val::Px(-36.5);
        }
    });
}

/// Paints a held 60 % pull snapshot at `top_dp`.
///
/// Uses the shared arc paint for position 0.6 on a centred 41 dp surface;
/// with no state ancestor the refresh sync leaves the authored paint alone.
#[allow(
    clippy::too_many_arguments,
    reason = "gallery spawn helper mirroring the other preview spawns"
)]
fn spawn_static_refresh_surface(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    top_dp: f32,
) {
    let scheme = theme.color_scheme();
    let mut paint_state = Md3RefreshIndicatorState::default();
    paint_state.set_container_extent(400.0);
    paint_state.set_pull_distance(60.0);
    let paint = paint_state.arc_paint();
    let surface = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: Val::Percent(50.0),
                top: Val::Px(top_dp),
                width: Val::Px(41.0),
                height: Val::Px(41.0),
                margin: UiRect::left(Val::Px(-20.5)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(Val::Px(20.5)),
                ..default()
            },
            BackgroundColor(scheme.surface),
            ThemeBackgroundColor::new(SemanticToken::Surface),
            ThemeElevation::at_dp(2.0),
            ChildOf(parent),
        ))
        .id();
    commands.spawn((
        Md3RefreshRingNode,
        paint,
        Node {
            width: Val::Px(28.0),
            height: Val::Px(28.0),
            ..default()
        },
        BackgroundColor(Color::NONE),
        Pickable::IGNORE,
        ChildOf(surface),
    ));
}

/// Spawns one 96 dp loading indicator cell, contained or uncontained, with a
/// caption below it.
fn spawn_loading_item(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    caption: &str,
    contained: bool,
) {
    let item = commands
        .spawn((
            Node {
                width: Val::Px(96.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(6.0),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();

    // Use the crate spawn so the gallery inherits the same Contained colour
    // role (`OnPrimaryContainer`) and the shape-morph transform.
    let indicator = if contained {
        Md3LoadingIndicator::contained()
    } else {
        Md3LoadingIndicator::uncontained()
    };
    let _ = indicator.spawn(commands, item, theme);

    spawn_caption(commands, item, theme, caption, 11.0);
}

// ---------------------------------------------------------------------------
// Snackbar
// ---------------------------------------------------------------------------

/// Marker for a snackbar preview bar looped by
/// [`animate_snackbar_preview_loop`].
///
/// `dismissed_cycle` records the loop cycle in which the user activated the
/// bar's action or close button: the bar stays hidden for the rest of that
/// cycle (Flutter's `hideCurrentSnackBar` on action use) and reappears on
/// the next cycle. `cycle` is the loop's current cycle index, kept in sync
/// by the loop system for the observers to read.
#[derive(Component)]
pub(crate) struct SnackbarPreviewBar {
    dismissed_cycle: Option<u64>,
    cycle: u64,
}

/// Visible dwell of one looping snackbar preview, in seconds.
///
/// Mirrors the Flutter gallery preview's `4000 ms` display timer.
const SNACKBAR_PREVIEW_DWELL_SECS: f32 = 4.0;

/// Hidden rest between two appearances of one looping snackbar preview, in
/// seconds. Mirrors the Flutter gallery preview's `1000 ms` rest.
const SNACKBAR_PREVIEW_REST_SECS: f32 = 1.0;

/// Full loop of one snackbar preview: 250 ms in, 4 s dwell, 250 ms out,
/// 1 s rest (5.5 s total).
const SNACKBAR_PREVIEW_CYCLE_SECS: f32 = SNACKBAR_TRANSITION_DURATION_SECS * 2.0
    + SNACKBAR_PREVIEW_DWELL_SECS
    + SNACKBAR_PREVIEW_REST_SECS;

/// Loops every snackbar preview through the Flutter gallery lifecycle:
/// 250 ms entrance (`fastOutSlowIn`), 4 s dwell, 250 ms exit, 1 s rest.
///
/// The previews are staggered by index so they do not all vanish together.
/// Each frame writes the phase's `enter`/`exit` values onto the public
/// [`Md3SnackbarTransition`] fields; the communication plugin's own
/// transition systems advance the same component between writes (at most one
/// frame step) and paint it through `UiOpacity`.
///
/// Reduced Motion pins every preview visible with no transitions, like
/// Flutter's `MediaQuery.disableAnimations`.
pub(crate) fn animate_snackbar_preview_loop(
    time: Res<Time>,
    theme: Res<Md3Theme>,
    mut previews: Query<(&mut Md3SnackbarTransition, &mut SnackbarPreviewBar)>,
) {
    let reduced_motion = theme.reduced_motion;
    let elapsed = time.elapsed_secs().max(0.0);
    let transition_secs = SNACKBAR_TRANSITION_DURATION_SECS;
    for (index, (mut transition, mut marker)) in previews.iter_mut().enumerate() {
        let offset = index as f32 * 0.9;
        let cycle = ((elapsed + offset) / SNACKBAR_PREVIEW_CYCLE_SECS).floor() as u64;
        marker.cycle = cycle;
        if marker.dismissed_cycle == Some(cycle) {
            // Activated this cycle (Undo / close): stay hidden until the
            // loop wraps, like `hideCurrentSnackBar` on action use. This
            // also applies under Reduced Motion (the bar vanishes at once).
            transition.enter = 0.0;
            transition.exit = 1.0;
            transition.exiting = true;
            transition.announced = false;
            continue;
        }
        if reduced_motion {
            transition.enter = 1.0;
            transition.exit = 0.0;
            transition.exiting = false;
            transition.announced = true;
            continue;
        }
        let local = (elapsed + offset) % SNACKBAR_PREVIEW_CYCLE_SECS;
        let (enter, exit, exiting) = if local < transition_secs {
            (
                EasingCurve::FastOutSlowIn.ease(local / transition_secs),
                0.0,
                false,
            )
        } else if local < transition_secs + SNACKBAR_PREVIEW_DWELL_SECS {
            (1.0, 0.0, false)
        } else if local < transition_secs * 2.0 + SNACKBAR_PREVIEW_DWELL_SECS {
            let progress =
                (local - transition_secs - SNACKBAR_PREVIEW_DWELL_SECS) / transition_secs;
            (1.0, EasingCurve::FastOutSlowIn.ease(progress), true)
        } else {
            (1.0, 1.0, true)
        };
        transition.enter = enter;
        transition.exit = exit;
        transition.exiting = exiting;
        transition.announced = enter >= 1.0;
    }
}

/// Spawns the snackbar section: looping previews plus banner variants that
/// acknowledge through a snackbar.
pub(super) fn spawn_snackbar_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Snackbar", theme);
    let body = spawn_column(commands, section);

    spawn_snackbar_preview(
        commands,
        body,
        theme,
        SnackbarSpec {
            caption: "Fixed · no action",
            message: "Draft saved",
            action: None,
            close: false,
            floating: false,
        },
    );
    spawn_snackbar_preview(
        commands,
        body,
        theme,
        SnackbarSpec {
            caption: "Fixed · action",
            message: "Draft saved",
            action: Some("Undo"),
            close: false,
            floating: false,
        },
    );
    spawn_snackbar_preview(
        commands,
        body,
        theme,
        SnackbarSpec {
            caption: "Fixed · close icon",
            message: "Draft saved",
            action: None,
            close: true,
            floating: false,
        },
    );
    spawn_snackbar_preview(
        commands,
        body,
        theme,
        SnackbarSpec {
            caption: "Fixed · two-line",
            message: "Your draft was saved to the cloud and will sync on the next connection.",
            action: None,
            close: false,
            floating: false,
        },
    );
    spawn_snackbar_preview(
        commands,
        body,
        theme,
        SnackbarSpec {
            caption: "Floating · action",
            message: "Draft saved",
            action: Some("Undo"),
            close: false,
            floating: true,
        },
    );
    spawn_snackbar_preview(
        commands,
        body,
        theme,
        SnackbarSpec {
            caption: "Floating · action + close",
            message: "Draft saved",
            action: Some("Undo"),
            close: true,
            floating: true,
        },
    );

    let banners_heading = spawn_heading(
        commands,
        body,
        theme,
        "Banners",
        14.0,
        Some(500),
        SemanticToken::OnSurfaceVariant,
        16.0,
    );
    // Redistribute the heading block's 16 dp margin top-to-bottom (6 dp above,
    // 10 dp below) without changing its total height: the body column's 10 dp
    // row gap plus the 16 dp top margin put the glyphs 10 px below Flutter's
    // `_Subheading` row (16 dp top padding in a gapless column), while the
    // caption after the heading already sits on its Flutter row.
    commands
        .entity(banners_heading)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.margin = UiRect::new(Val::Px(0.0), Val::Px(0.0), Val::Px(6.0), Val::Px(10.0));
        });
    let mut banners = Vec::new();
    banners.push(spawn_banner_preview(
        commands,
        body,
        theme,
        "One line · 1 action",
        Md3Banner::new("You are offline").with_action("Retry"),
    ));
    banners.push(spawn_banner_preview(
        commands,
        body,
        theme,
        "Two lines · leading icon",
        Md3Banner::new("Your draft is stored locally and will sync once you reconnect.")
            .with_leading(material_symbol_glyph(&Md3IconId::Info))
            .with_action("Dismiss"),
    ));
    banners.push(spawn_banner_preview(
        commands,
        body,
        theme,
        "Two actions",
        Md3Banner::new("A new version is available.").with_actions(["Later", "Update"]),
    ));
    banners.push(spawn_banner_preview(
        commands,
        body,
        theme,
        "One action · forced below",
        Md3Banner::new("Your session expires in five minutes.")
            .with_action("Stay signed in")
            .force_actions_below(true),
    ));

    // Banner actions acknowledge through a snackbar (`communication.dart:1171`
    // shows the action label), so the section ends in one holder that hosts
    // the crate snackbar spawned per press; a new press dismisses the
    // previous one. The holder starts `Display::None`: an empty in-flow
    // child would still attract the body column's 10 dp row gap after the
    // last banner (a -10 dp top margin does not cancel it in taffy), which
    // the Flutter section (ending at the last banner plus its 16 dp
    // padding) does not have. The press observer reveals the holder before
    // spawning into it.
    let banner_snackbar_holder = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                margin: UiRect::top(Val::Px(-10.0)),
                ..default()
            },
            ChildOf(body),
        ))
        .id();
    for banner in banners {
        commands.entity(banner).observe(
            move |pressed: On<Md3BannerActionPressed>,
                  theme: Res<Md3Theme>,
                  mut commands: Commands,
                  holders: Query<&Children>| {
                if let Ok(existing) = holders.get(banner_snackbar_holder) {
                    for child in existing.iter().collect::<Vec<_>>() {
                        commands.entity(child).despawn();
                    }
                }
                commands
                    .entity(banner_snackbar_holder)
                    .entry::<Node>()
                    .and_modify(|mut node| node.display = Display::Flex);
                let _ = Md3Snackbar::new(pressed.label.clone()).spawn(
                    &mut commands,
                    banner_snackbar_holder,
                    &theme,
                );
            },
        );
    }
}

/// One snackbar gallery variant.
struct SnackbarSpec {
    caption: &'static str,
    message: &'static str,
    action: Option<&'static str>,
    close: bool,
    floating: bool,
}

/// Spawns one looping snackbar preview with the crate's fixed or floating
/// metrics.
///
/// Fixed bars use 24 dp content padding; floating bars use 16 dp plus the
/// 15/5/15/10 inset, a 48 dp row, 4 dp corners and level-3 elevation.
///
/// The bar carries a [`Md3SnackbarTransition`] and [`UiOpacity`] so
/// [`animate_snackbar_preview_loop`] can drive it through the Flutter
/// gallery's 250 ms in / 4 s dwell / 250 ms out / 1 s rest loop.
fn spawn_snackbar_preview(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    spec: SnackbarSpec,
) {
    let scheme = theme.color_scheme();
    let horizontal = if spec.floating { 16.0 } else { 24.0 };
    let has_trailing = spec.action.is_some() || spec.close;
    let (start, end) = if has_trailing {
        (horizontal, 0.0)
    } else {
        (horizontal, horizontal)
    };
    let vertical = if has_trailing { 4.0 } else { 14.0 };
    let margin = if spec.floating {
        UiRect::new(Val::Px(15.0), Val::Px(15.0), Val::Px(5.0), Val::Px(10.0))
    } else {
        UiRect::all(Val::Px(0.0))
    };

    spawn_caption(commands, parent, theme, spec.caption, 11.0);

    let bar = commands
        .spawn((
            Node {
                min_height: Val::Px(48.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                padding: UiRect::new(
                    Val::Px(start),
                    Val::Px(end),
                    Val::Px(vertical),
                    Val::Px(vertical),
                ),
                margin,
                align_self: AlignSelf::Stretch,
                border_radius: BorderRadius::all(Val::Px(4.0)),
                ..default()
            },
            BackgroundColor(scheme.inverse_surface),
            ThemeBackgroundColor::new(SemanticToken::InverseSurface),
            // M3 snackbars sit at elevation level 3 (`Md3Snackbar::spawn`).
            ThemeElevation::new(ElevationLevel::Level3),
            SnackbarPreviewBar {
                dismissed_cycle: None,
                cycle: 0,
            },
            Md3SnackbarTransition {
                enter: 1.0,
                exit: 0.0,
                exiting: false,
                announced: true,
            },
            UiOpacity(1.0),
            ChildOf(parent),
        ))
        .id();

    commands.spawn((
        Node {
            flex_grow: 1.0,
            flex_shrink: 1.0,
            min_width: Val::Px(0.0),
            ..default()
        },
        Text::new(spec.message),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(14.0)),
            ..default()
        },
        TextColor(scheme.inverse_on_surface),
        ThemeTextColor::new(SemanticToken::InverseOnSurface),
        ChildOf(bar),
    ));

    if let Some(action) = spec.action {
        let button = commands
            .spawn((
                UiWidgetButton,
                PickingInteraction::default(),
                TabIndex(0),
                Md3FocusRing::new(),
                Md3A11yMeta::new(Md3A11yRole::Button).with_label(action),
                Node {
                    min_height: Val::Px(40.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(Val::Px(horizontal / 2.0)),
                    ..default()
                },
                ChildOf(bar),
            ))
            .id();
        // Activating the action hides this preview for the rest of its loop
        // cycle (Flutter wires actions to `hideCurrentSnackBar`).
        commands.entity(button).observe(
            move |_: On<Activate>, mut bars: Query<&mut SnackbarPreviewBar>| {
                if let Ok(mut marker) = bars.get_mut(bar) {
                    marker.dismissed_cycle = Some(marker.cycle);
                }
            },
        );
        commands.spawn((
            Text::new(action),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(14.0)),
                ..default()
            },
            TextColor(scheme.inverse_primary),
            ThemeTextColor::new(SemanticToken::InversePrimary),
            ChildOf(button),
        ));
    }

    if spec.close {
        let close = commands
            .spawn((
                UiWidgetButton,
                PickingInteraction::default(),
                TabIndex(0),
                Md3FocusRing::new(),
                Md3A11yMeta::new(Md3A11yRole::Button).with_label("Close"),
                Node {
                    width: Val::Px(40.0),
                    height: Val::Px(40.0),
                    margin: UiRect::horizontal(Val::Px(horizontal / 12.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(20.0)),
                    ..default()
                },
                ChildOf(bar),
            ))
            .id();
        commands.entity(close).observe(
            move |_: On<Activate>, mut bars: Query<&mut SnackbarPreviewBar>| {
                if let Ok(mut marker) = bars.get_mut(bar) {
                    marker.dismissed_cycle = Some(marker.cycle);
                }
            },
        );
        commands.spawn((
            Md3ButtonIcon {
                icon: Md3IconId::Close,
            },
            Text::new(material_symbol_glyph(&Md3IconId::Close)),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(24.0)),
                ..default()
            },
            TextColor(scheme.inverse_on_surface),
            ThemeTextColor::new(SemanticToken::InverseOnSurface),
            ChildOf(close),
        ));
    }
}

/// Spawns one banner preview and returns the banner entity.
///
/// The caption comes first, then the real `Md3Banner` surface; the returned
/// entity lets the section observe the banner's actions.
fn spawn_banner_preview(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    caption: &str,
    banner: Md3Banner,
) -> Entity {
    spawn_caption(commands, parent, theme, caption, 11.0);
    banner.spawn(commands, parent, theme)
}

// ---------------------------------------------------------------------------
// Tooltips
// ---------------------------------------------------------------------------

/// Spawns the tooltip section with plain, rich and rich-with-actions previews.
pub(super) fn spawn_tooltip_section(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let section = spawn_section(commands, grid, "Tooltips", theme);
    let body = spawn_column(commands, section);

    // The Flutter demo passes waitDuration 500 ms explicitly
    // (communication.dart `_wait`); the framework default is 0.
    spawn_tooltip_preview(
        commands,
        body,
        theme,
        "Plain",
        Md3Tooltip::plain("Plain tooltip")
            .with_hover_delay(0.5)
            .build(),
    );
    spawn_tooltip_preview(
        commands,
        body,
        theme,
        "Rich",
        Md3Tooltip::rich("Rich tooltip", "Heading and supporting text.")
            .with_hover_delay(0.5)
            .build(),
    );
    spawn_tooltip_preview(
        commands,
        body,
        theme,
        "Rich without title",
        Md3Tooltip::rich_without_title("Rich tooltip without a heading.")
            .with_hover_delay(0.5)
            .build(),
    );
    spawn_tooltip_preview(
        commands,
        body,
        theme,
        "Rich with actions",
        Md3Tooltip::rich("With actions", "Up to two actions.")
            .with_hover_delay(0.5)
            .add_action("Learn more")
            .add_action("Dismiss")
            .build(),
    );
}

/// Spawns one tooltip preview: a caption, then a hoverable surface with its
/// title, supporting text and actions.
fn spawn_tooltip_preview(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    caption: &str,
    state: Md3TooltipState,
) {
    let scheme = theme.color_scheme();
    let (title, supporting) = match &state.content {
        Md3TooltipContent::Plain { text } | Md3TooltipContent::PlainRich { text, .. } => {
            (None, text.clone())
        }
        Md3TooltipContent::Rich {
            title,
            supporting_text,
        } => (title.clone(), supporting_text.clone()),
        _ => (None, String::new()),
    };
    let actions = state.actions().to_vec();
    let rich = state.is_rich();

    spawn_caption(commands, parent, theme, caption, 11.0);

    let row = spawn_row(commands, parent);
    // The preview surface doubles as its own hover trigger: the crate's
    // tooltip visibility driver only advances state on entities carrying
    // `PickingInteraction`, and the title/body texts below are
    // `Pickable::IGNORE` (like the bubbles `attach_action_tooltip`
    // spawns) so the pointer hits the surface. Without these tags the
    // preview can never show/dismiss its tooltip under a real hover.
    let surface = commands
        .spawn((
            state,
            PickingInteraction::default(),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                row_gap: Val::Px(4.0),
                max_width: Val::Px(280.0),
                padding: if rich {
                    UiRect::all(Val::Px(16.0))
                } else {
                    UiRect::axes(Val::Px(8.0), Val::Px(4.0))
                },
                border_radius: BorderRadius::all(Val::Px(if rich { 12.0 } else { 4.0 })),
                ..default()
            },
            BackgroundColor(if rich {
                scheme.surface_container
            } else {
                scheme.inverse_surface
            }),
            ThemeBackgroundColor::new(if rich {
                SemanticToken::SurfaceContainer
            } else {
                SemanticToken::InverseSurface
            }),
            ChildOf(row),
        ))
        .id();

    if let Some(title) = title {
        commands.spawn((
            Text::new(title),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(14.0)),
                ..default()
            },
            TextColor(scheme.on_surface_variant),
            ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
            Pickable::IGNORE,
            ChildOf(surface),
        ));
    }

    commands.spawn((
        Text::new(supporting),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(if rich { 14.0 } else { 12.0 })),
            ..default()
        },
        TextColor(if rich {
            scheme.on_surface_variant
        } else {
            scheme.inverse_on_surface
        }),
        ThemeTextColor::new(if rich {
            SemanticToken::OnSurfaceVariant
        } else {
            SemanticToken::InverseOnSurface
        }),
        Pickable::IGNORE,
        ChildOf(surface),
    ));

    for action in actions.iter().take(2) {
        // The Wave-6 rich tooltip exposes its actions as real buttons; mirror
        // that here with the same 40 dp row so the gallery is clickable.
        let button = commands
            .spawn((
                UiWidgetButton,
                PickingInteraction::default(),
                TabIndex(0),
                Md3FocusRing::new(),
                Md3A11yMeta::new(Md3A11yRole::Button).with_label(action.label.clone()),
                Node {
                    min_height: Val::Px(40.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    padding: UiRect::horizontal(Val::Px(8.0)),
                    ..default()
                },
                ChildOf(surface),
            ))
            .id();
        commands.entity(button).observe(on_gallery_tooltip_action);
        commands.spawn((
            Text::new(action.label.clone()),
            TextFont {
                font_size: FontSize::Px(theme.scaled_sp(14.0)),
                ..default()
            },
            TextColor(scheme.primary),
            ThemeTextColor::new(SemanticToken::Primary),
            Pickable::IGNORE,
            ChildOf(button),
        ));
    }
}

/// Hides the manually painted rich surface when one of its action buttons is
/// activated, matching `on_tooltip_action_activate` in the crate.
fn on_gallery_tooltip_action(
    activate: On<Activate>,
    parents: Query<&ChildOf>,
    mut commands: Commands,
) {
    let Ok(parent) = parents.get(activate.entity) else {
        return;
    };
    // The primitive `Visibility` wrapper is a builder, not a component, so the
    // surface is hidden by taking it out of layout.
    commands
        .entity(parent.parent())
        .entry::<Node>()
        .and_modify(|mut node| {
            node.display = Display::None;
        });
}
