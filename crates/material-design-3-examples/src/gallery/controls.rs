//! Control bar (header, option groups, keyboard shortcuts, preview sync).

use super::*;

// ---------------------------------------------------------------------------
// Control bar (primitives layout + MD3 buttons)
// ---------------------------------------------------------------------------

/// Spawns the sticky control bar: title block, status line and option groups.
pub(super) fn spawn_header(commands: &mut Commands, root: Entity, theme: &Md3Theme) {
    let scheme = theme.color_scheme();

    // Mirrors the Flutter header: a start-aligned Column (titles on top,
    // the controls Wrap full-width below) — not a space-between Row, whose
    // wrapping depends on the remaining width beside the titles.
    let mut header = Container::new()
        .w_full()
        .padding_xy(20.0, 14.0)
        .rounded(20.0)
        .bg(scheme.surface_container)
        .border(1.0, scheme.outline_variant)
        .align_items(AlignItems::FlexStart);
    let style = header.style_mut();
    style.flex_direction = FlexDirection::Column;
    style.max_width = Val::Percent(100.0);
    style.row_gap = Val::Px(14.0);
    // Bevy snaps each fractional text line up to whole pixels (the 26 sp
    // title and the two 13 sp lines under the 20/14 ambient ratio), which
    // makes the header 1 dp taller than Flutter's fractional layout and
    // pushes the page scroller 1 dp low (300 vs 299). Absorb that pixel in
    // the bottom padding so every internal row keeps its position and only
    // the header's bottom edge (and the scroller below it) aligns.
    style.padding.bottom = Val::Px(13.0);
    let header = header.spawn_into(commands, Some(root));
    // The header is spawned empty and filled with children afterwards, so
    // the foundation `Container` childless-decorated fill (WP-2) reads it as
    // a childless box and raises its height to `100%` of the root. That
    // makes the header a definite-height ancestor, which trips the flex
    // runtime's `MainAxisSize.max` fill on the titles column and grows the
    // root past the viewport (the page scroller collapses to zero height).
    // Flutter's `_ControlBar` container has children at build time and
    // shrink-wraps them, so restore the auto height here.
    commands
        .entity(header)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.height = Val::Auto;
        });
    commands.entity(header).insert((
        GalleryTopBand,
        ThemeBackgroundColor::new(SemanticToken::SurfaceContainer),
        ThemeBorderColor::new(SemanticToken::OutlineVariant),
        // Sticky chrome outside the page scroll viewport (Flutter keeps
        // `_ControlBar` as a fixed `Column` sibling above the
        // `SingleChildScrollView`). The local `ZIndex` lifts the whole
        // header subtree above the page scroller sibling in `setup`
        // (`ui_stack_system` sorts siblings by local `ZIndex` per level),
        // so the page scrollbar — painted inside the scroller's subtree —
        // can never paint over this app bar. Local, not `GlobalZIndex`:
        // it only reorders the root's own children.
        ZIndex(1),
    ));

    let titles = Column::new()
        .gap(2.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(commands, Some(header));

    commands.spawn((
        Text::new("Material Design 3 + Base Widgets"),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(26.0)),
            ..default()
        },
        // Flutter renders the header title at `FontWeight.w600`.
        GalleryTextWeight(600),
        TextColor(scheme.on_surface),
        ThemeTextColor::new(SemanticToken::OnSurface),
        ChildOf(titles),
    ));
    commands.spawn((
        Text::new("Primitives catalog · live theme controls · six MD3 categories"),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(13.0)),
            ..default()
        },
        TextColor(scheme.on_surface_variant),
        ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
        ChildOf(titles),
    ));
    commands.spawn((
        StatusLabel,
        Text::new(status_text(
            theme,
            &GalleryLayout::default(),
            &UiMotionConfig::default(),
        )),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(13.0)),
            ..default()
        },
        TextColor(scheme.primary),
        ThemeTextColor::new(SemanticToken::Primary),
        ChildOf(titles),
    ));

    let mut controls = Row::new().gap(18.0);
    controls.style_mut().flex_wrap = FlexWrap::Wrap;
    controls.style_mut().row_gap = Val::Px(14.0);
    controls.style_mut().column_gap = Val::Px(18.0);
    let controls = controls.spawn_into(commands, Some(header));

    spawn_family_controls(commands, controls, theme);
    spawn_polarity_controls(commands, controls, theme);
    spawn_contrast_controls(commands, controls, theme);
    spawn_motion_controls(commands, controls, theme);
    spawn_breakpoint_controls(commands, controls, theme);
    spawn_utility_controls(commands, controls, theme);
}

/// Spawns the "More" group with the seed-colour and direction buttons.
fn spawn_utility_controls(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let group = spawn_control_group(commands, parent, theme, "More");
    // The Dart "More" buttons carry `_outlinedPillStyle` (same
    // `minimumSize: Size(0, 48)` as the option pills, `main.dart:572,596`),
    // so they paint at 48 dp like every other header pill instead of the
    // Small tier's painted 40 dp.
    let seed = Md3CommonButton::new("Seed colour")
        .size(Md3ButtonSize::Small)
        .variant(Md3ButtonVariant::Outlined)
        .minimum_height_dp(48.0)
        .spawn(commands, group, theme);
    let direction = Md3CommonButton::new("RTL")
        .size(Md3ButtonSize::Small)
        .variant(Md3ButtonVariant::Outlined)
        .minimum_height_dp(48.0)
        .spawn(commands, group, theme);

    // Same `_pillLabelStyle` override as the option pills above: the Dart
    // "More" buttons carry the 12 sp label style, not `LabelLarge`.
    commands
        .entity(seed)
        .insert(ThemeTypography::new(TypeScaleToken::LabelMedium))
        .observe(|_: On<Activate>, mut theme: ResMut<Md3Theme>| {
            cycle_seed(&mut theme);
        });
    commands
        .entity(direction)
        .insert(ThemeTypography::new(TypeScaleToken::LabelMedium))
        .observe(|_: On<Activate>, mut theme: ResMut<Md3Theme>| {
            toggle_direction(&mut theme);
        });
}

/// Spawns the design-system option group for each gallery family.
fn spawn_family_controls(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let group = spawn_control_group(commands, parent, theme, "Design system");
    for (index, family) in GalleryFamily::ALL.into_iter().enumerate() {
        spawn_option(
            commands,
            group,
            theme,
            ControlGroup::Family,
            index,
            family.label(),
        );
    }
}

/// Spawns the light/dark polarity options.
fn spawn_polarity_controls(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let group = spawn_control_group(commands, parent, theme, "Polarity");
    for (index, label) in ["Light", "Dark"].into_iter().enumerate() {
        spawn_option(commands, group, theme, ControlGroup::Polarity, index, label);
    }
}

/// Spawns the standard/medium/high contrast options.
fn spawn_contrast_controls(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let group = spawn_control_group(commands, parent, theme, "Contrast");
    for (index, label) in ["Standard", "Medium", "High"].into_iter().enumerate() {
        spawn_option(commands, group, theme, ControlGroup::Contrast, index, label);
    }
}

/// Spawns the reduced-motion on/off options.
fn spawn_motion_controls(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let group = spawn_control_group(commands, parent, theme, "Reduced Motion");
    for (index, label) in ["On", "Off"].into_iter().enumerate() {
        spawn_option(commands, group, theme, ControlGroup::Motion, index, label);
    }
}

/// Spawns one viewport option per breakpoint preset.
fn spawn_breakpoint_controls(commands: &mut Commands, parent: Entity, theme: &Md3Theme) {
    let group = spawn_control_group(commands, parent, theme, "Viewport");
    for (index, preset) in Breakpoint::ALL.into_iter().enumerate() {
        spawn_option(
            commands,
            group,
            theme,
            ControlGroup::Breakpoint,
            index,
            preset.label(),
        );
    }
}

/// Spawns a captioned group and returns the row that holds its option pills.
fn spawn_control_group(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    title: &str,
) -> Entity {
    let scheme = theme.color_scheme();
    // Flutter's `_ControlGroup` is `CrossAxisAlignment.start`: the caption
    // sits at the group's left edge above the option pills. The primitives
    // `Column` defaults to centered cross-axis alignment (Flutter's Flex
    // default), which would centre the caption over the pills row.
    let group = Column::new()
        .gap(6.0)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .spawn_into(commands, Some(parent));
    commands.spawn((
        Text::new(title),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(11.0)),
            ..default()
        },
        TextColor(scheme.on_surface_variant),
        ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
        ChildOf(group),
    ));
    Row::new().gap(6.0).spawn_into(commands, Some(group))
}

/// Spawns one tonal option pill that applies its group and index on activation.
fn spawn_option(
    commands: &mut Commands,
    parent: Entity,
    theme: &Md3Theme,
    group: ControlGroup,
    index: usize,
    label: &'static str,
) {
    let button = Md3CommonButton::new(label)
        .size(Md3ButtonSize::Small)
        .variant(Md3ButtonVariant::Tonal)
        // The Dart control bar's `_pillStyle` sets `minimumSize: Size(0, 48)`
        // (`main.dart`), so the pills paint at the full 48 dp height inside
        // their 48 dp footprint instead of the Small tier's painted 40 dp.
        .minimum_height_dp(48.0)
        .spawn(commands, parent, theme);
    // The Dart control bar overrides the tonal button's text style with its
    // `_pillLabelStyle` (12 sp, 0.5 tracking, w500 — `LabelMedium` values),
    // while the expressive `Small` default token is `LabelLarge` (14 sp).
    // Rebinding the label to `LabelMedium` keeps the pills the same width
    // (and the control rows wrapping at the same place) as the Flutter
    // gallery; the crate's `Small` tier itself stays `LabelLarge`, matching
    // `material_ui` › `elevated_button_defaults_m3e.g.dart`.
    commands
        .entity(button)
        .insert(ThemeTypography::new(TypeScaleToken::LabelMedium))
        .insert(OptionButton {
            group,
            index,
            label,
        })
        .observe(on_option_activated);
}

/// Applies the activated option to the theme, layout and family state.
fn on_option_activated(
    activate: On<Activate>,
    options: Query<&OptionButton>,
    mut theme: ResMut<Md3Theme>,
    mut layout: ResMut<GalleryLayout>,
    mut family: ResMut<GalleryFamily>,
) {
    let Ok(option) = options.get(activate.entity) else {
        return;
    };
    option.apply(&mut theme, &mut layout, &mut family);
}

/// Advances the theme mode light → dark → light.
const fn cycle_mode(theme: &mut Md3Theme) {
    theme.mode = match theme.mode {
        ThemeMode::Light => ThemeMode::Dark,
        ThemeMode::Dark | ThemeMode::System | _ => ThemeMode::Light,
    };
}

/// Advances the contrast level standard → medium → high → standard.
const fn cycle_contrast(theme: &mut Md3Theme) {
    theme.contrast = Some(match theme.effective_contrast() {
        ContrastLevel::Standard => ContrastLevel::Medium,
        ContrastLevel::Medium => ContrastLevel::High,
        ContrastLevel::High | _ => ContrastLevel::Standard,
    });
}

/// Switches to the next seed colour in `SEEDS`, wrapping around.
fn cycle_seed(theme: &mut Md3Theme) {
    let index = SEEDS
        .iter()
        .position(|seed| *seed == theme.effective_seed_color())
        .map_or(0, |index| index + 1);
    theme.seed_color = Some(SEEDS[index % SEEDS.len()]);
}

/// Flips the layout direction between LTR and RTL.
const fn toggle_direction(theme: &mut Md3Theme) {
    theme.direction = if theme.direction.is_rtl() {
        LayoutDirection::Ltr
    } else {
        LayoutDirection::Rtl
    };
}

/// Maps the T/C/S/M/R/B keys to the theme and layout toggles.
pub(crate) fn apply_keyboard_shortcuts(
    keys: Res<ButtonInput<KeyCode>>,
    mut theme: ResMut<Md3Theme>,
    mut layout: ResMut<GalleryLayout>,
) {
    if keys.just_pressed(KeyCode::KeyT) {
        cycle_mode(&mut theme);
    }
    if keys.just_pressed(KeyCode::KeyC) {
        cycle_contrast(&mut theme);
    }
    if keys.just_pressed(KeyCode::KeyS) {
        cycle_seed(&mut theme);
    }
    if keys.just_pressed(KeyCode::KeyM) {
        theme.reduced_motion = !theme.reduced_motion;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        toggle_direction(&mut theme);
    }
    if keys.just_pressed(KeyCode::KeyB) {
        layout.breakpoint = layout.breakpoint.next();
    }
}

/// Builds the status line summarising theme, motion and breakpoint state.
#[must_use]
fn status_text(theme: &Md3Theme, layout: &GalleryLayout, motion: &UiMotionConfig) -> String {
    let seed = SEEDS
        .iter()
        .position(|candidate| *candidate == theme.effective_seed_color())
        .map_or(0, |index| index + 1);
    let appearance = theme.resolved().as_str();
    let contrast = match theme.effective_contrast() {
        ContrastLevel::Medium => "medium",
        ContrastLevel::High => "high",
        ContrastLevel::Standard | _ => "standard",
    };
    let direction = match theme.direction {
        LayoutDirection::Rtl => "RTL",
        _ => "LTR",
    };
    let motion_label = if motion.reduced_motion {
        "reduced motion"
    } else {
        "full motion"
    };
    format!(
        "{appearance} · {contrast} contrast · seed {seed}/{} · {direction} · {motion_label} · {}",
        SEEDS.len(),
        layout.breakpoint.label()
    )
}

/// Updates the status label whenever the theme, layout or motion changes.
pub(crate) fn sync_status_label(
    theme: Res<Md3Theme>,
    layout: Res<GalleryLayout>,
    motion: Res<UiMotionConfig>,
    mut labels: Query<&mut Text, With<StatusLabel>>,
) {
    if !theme.is_changed() && !layout.is_changed() && !motion.is_changed() {
        return;
    }
    let next = status_text(&theme, &layout, &motion);
    for mut label in &mut labels {
        if label.0 != next {
            label.0.clone_from(&next);
        }
    }
}

/// Refreshes each option pill's label when the theme, layout or family changes.
pub(crate) fn sync_option_labels(
    theme: Res<Md3Theme>,
    layout: Res<GalleryLayout>,
    family: Res<GalleryFamily>,
    options: Query<(&OptionButton, &Children)>,
    mut texts: Query<&mut Text>,
) {
    if !theme.is_changed() && !layout.is_changed() && !family.is_changed() {
        return;
    }
    for (option, children) in &options {
        let label = option.display_label(option.is_active(&theme, &layout, *family));
        for &child in children {
            let Ok(mut text) = texts.get_mut(child) else {
                continue;
            };
            if text.0 != label {
                text.0.clone_from(&label);
            }
            break;
        }
    }
}

/// Propagates the theme's writing direction to every UI node.
pub(crate) fn sync_layout_direction(
    theme: Res<Md3Theme>,
    mut last_rtl: Local<Option<bool>>,
    mut node_queries: ParamSet<(Query<&mut Node>, Query<&mut Node, Added<Node>>)>,
) {
    let is_rtl = theme.direction.is_rtl();
    let target = if is_rtl {
        InlineDirection::Rtl
    } else {
        InlineDirection::Ltr
    };
    if *last_rtl != Some(is_rtl) {
        *last_rtl = Some(is_rtl);
        for mut node in &mut node_queries.p0() {
            if node.direction != target {
                node.direction = target;
            }
        }
    } else if is_rtl {
        for mut node in &mut node_queries.p1() {
            if node.direction != target {
                node.direction = target;
            }
        }
    }
}

/// Minimum card width of the Flutter catalog's `_columnsFor(width, 320)`
/// (`_PrimitivesCatalog` in the Flutter gallery).
pub(super) const PRIMITIVE_CARD_MIN_WIDTH_PX: f32 = 320.0;

/// Gap between primitive cards: Flutter's `Wrap(spacing: 16, runSpacing: 16)`.
const PRIMITIVE_CARD_GAP_PX: f32 = 16.0;

/// Column count of the Flutter catalog for a given inner container width.
///
/// Mirrors `_columnsFor` in `lib/sections/text_input.dart` exactly (without
/// its section-filter branch, which only forces the single filtered MD3
/// section to fill its row — the primitive cards are never filtered):
/// three columns from `3 * 320 + 2 * 16`, two from `2 * 320 + 16`, else one.
fn primitive_card_columns(container_width: f32) -> usize {
    if container_width >= PRIMITIVE_CARD_MIN_WIDTH_PX * 3.0 + 2.0 * PRIMITIVE_CARD_GAP_PX {
        3
    } else if container_width >= PRIMITIVE_CARD_MIN_WIDTH_PX * 2.0 + PRIMITIVE_CARD_GAP_PX {
        2
    } else {
        1
    }
}

/// Fixed card width of the Flutter catalog for a given inner container width:
/// `(maxWidth - 16 * (columns - 1)) / columns` (`_PrimitivesCatalog`, main.dart).
///
/// The 0.01 px epsilon keeps an exactly-fitting row from wrapping when f32
/// rounding puts `columns * width + gaps` a hair over the container width
/// (Taffy's line collection compares with a strict `>`); it is far below
/// one physical pixel, so the rendered width is unchanged.
fn primitive_card_width_px(container_width: f32) -> f32 {
    let columns = primitive_card_columns(container_width) as f32;
    let width = (container_width - PRIMITIVE_CARD_GAP_PX * (columns - 1.0)) / columns;
    (width - 0.01).max(0.0)
}

/// Syncs primitive card widths to the measured row and the preview frame to the layout.
pub(crate) fn sync_preview_width(
    layout: Res<GalleryLayout>,
    cards_rows: Query<(Entity, &ComputedNode), With<PrimitiveCardsRow>>,
    mut nodes: ParamSet<(
        Query<&mut Node, With<PreviewFrame>>,
        Query<(&ChildOf, &mut Node), With<PrimitiveCard>>,
    )>,
) {
    // Primitive card widths follow Flutter's `LayoutBuilder` + `_columnsFor`:
    // every card is exactly one column wide, including a lone card on the
    // last `Wrap` row. The previous `flex_basis: 30%` + `flex_grow: 1.0`
    // matched that width on full rows but stretched the lone last-row card
    // ("Input & Overlays", the 7th card) across the whole row. No single
    // percentage basis/`max_width` reproduces `_columnsFor` at every
    // breakpoint (the column count itself changes), so the width is synced
    // from the measured row width instead. This lives in `sync_preview_width`
    // — an existing system registered by the shared
    // `register_gallery_systems`.
    // Writes are change-gated so the
    // sync does not fight layout every frame.
    let rows: Vec<(Entity, f32)> = cards_rows
        .iter()
        .map(|(entity, computed)| (entity, computed.size().x * computed.inverse_scale_factor))
        .filter(|(_, width)| width.is_finite() && *width > 0.0)
        .collect();
    if !rows.is_empty() {
        for (parent, mut node) in &mut nodes.p1() {
            let Some(&(_, container_width)) = rows.iter().find(|(row, _)| *row == parent.parent())
            else {
                continue;
            };
            let basis = Val::Px(primitive_card_width_px(container_width));
            if node.flex_basis != basis {
                node.flex_basis = basis;
            }
            if node.flex_grow != 0.0 {
                node.flex_grow = 0.0;
            }
            if node.flex_shrink != 0.0 {
                node.flex_shrink = 0.0;
            }
        }
    }

    if !layout.is_changed() {
        return;
    }
    let width = Val::Percent(100.0);
    let max_width = Val::Px(layout.preview_width_px());
    for mut node in &mut nodes.p0() {
        if node.width != width {
            node.width = width;
        }
        if node.max_width != max_width {
            node.max_width = max_width;
        }
    }
}

/// Keeps the outer page scroll extents in sync with the measured layout.
///
/// `ScrollView` is layout-agnostic, so the example feeds the measured viewport
/// and preview heights back into [`ScrollViewState`] every frame.
pub fn sync_page_scroll_extents(
    mut scrollers: Query<(Entity, &mut ScrollViewState, &ComputedNode), With<PageScroller>>,
    previews: Query<(&ComputedNode, &ChildOf), With<PreviewFrame>>,
) {
    let Some((scroller, mut state, viewport)) = scrollers.iter_mut().next() else {
        return;
    };
    let Some((content, _)) = previews
        .iter()
        .find(|(_, child_of)| child_of.parent() == scroller)
    else {
        return;
    };
    let viewport_size = viewport.size() * viewport.inverse_scale_factor;
    let content_size = content.size() * content.inverse_scale_factor;
    let target_content = Vec2::new(viewport_size.x, content_size.y);
    if (state.viewport_extent - viewport_size).length_squared() > 0.25
        || (state.content_extent - target_content).length_squared() > 0.25
    {
        state.set_extents(viewport_size, target_content);
    }
}
