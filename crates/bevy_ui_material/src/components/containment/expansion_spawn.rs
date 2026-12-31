//! Spawn helpers for expansion tiles: header row and collapsible body.
//!
//! Split out of `expansion.rs` by the kitchen-sink spawn split; these
//! helpers own the subtree construction the [`Md3ExpansionTile::spawn`]
//! method (`super::expansion`) delegates to.

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildSpawnerCommands, Children};
use bevy::ecs::system::{Commands, Query};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, AlignSelf, BorderRadius, Display, FlexDirection, InteractionDisabled, Node,
    Overflow, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::Button;

use super::expansion::{
    EXPANSION_TILE_ICON_INSET_DP, EXPANSION_TILE_ICON_SIZE_DP, EXPANSION_TILE_TITLE_GAP_DP,
    Md3ExpansionChanged, Md3ExpansionContentBuilder, Md3ExpansionHeaderBuilder, Md3ExpansionTile,
    Md3ExpansionTileBody, Md3ExpansionTileConfig, Md3ExpansionTileContent, Md3ExpansionTileHeader,
    Md3ExpansionTileIcon, Md3ExpansionTileParts, Md3ExpansionTileState, Md3ExpansionTileText,
    on_md3_expansion_icon_activated, on_md3_expansion_tile_activated,
};
use super::{insets_to_rect, sanitize_radii, spawn_text};
use crate::components::actions::buttons::md3_icon_glyph;
use crate::core::a11y::{Md3A11yMeta, Md3FocusRing};
use crate::core::assets::Md3ButtonIcon;
use crate::core::assets::Md3IconId;
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::{Md3Align, Md3EdgeInsets};
use crate::core::states::Md3Disabled;
use crate::effects::state_layer::{INK_WELL_FOCUS_ALPHA, INK_WELL_HOVER_ALPHA, Md3StateLayerFade};
use crate::effects::{Md3MaxSplashes, Md3RippleState, Md3StackedHighlights};
use crate::foundations::color::SemanticToken;
use crate::foundations::shape::ShapeSpec;
use crate::foundations::theme::Md3Theme;
use crate::foundations::typography::TypeScaleToken;

/// Spawns the header row of an expansion tile.
///
/// Returns `(header, icon, title_text, subtitle_text, header_label)`.
/// When `header_builder` is present it replaces the title/subtitle text
/// pair in the label column (`title_text`/`subtitle_text` stay `None`);
/// the builder runs with the tile's initial `expanded` state and the
/// frame system re-runs it on every toggle (WP-21-4/E2).
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::fn_params_excessive_bools,
    reason = "cohesive header-row spawn mirroring the tile builder fields"
)]
pub(super) fn spawn_expansion_header(
    child: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    a11y: Md3A11yMeta,
    disabled: bool,
    disabled_ink: Color,
    header_height: f32,
    tile_padding: Md3EdgeInsets,
    icon_leading: bool,
    leading: Option<&str>,
    title: &str,
    subtitle: Option<&str>,
    show_trailing_icon: bool,
    text_color: SemanticToken,
    can_tap_on_header: bool,
    trailing_glyph: Option<&str>,
    header_builder: Option<&Md3ExpansionHeaderBuilder>,
    expanded: bool,
    splash_color: Option<Color>,
) -> (
    Entity,
    Option<Entity>,
    Option<Entity>,
    Option<Entity>,
    Entity,
) {
    // With `can_tap_on_header: false` the chevron becomes the only toggle
    // button (Flutter ExpansionPanelList semantics, F55).
    let icon_interactive = !can_tap_on_header && !disabled;
    let mut icon = None;
    let mut title_text = None;
    let mut subtitle_text = None;
    let mut header_label = Entity::PLACEHOLDER;
    // WP-27-2/F27 + WP-28-2/F27-Rest: an explicit `splashColor` becomes
    // the header InkWell's pressed tint on both ink channels (the
    // button/FAB precedent: single-layer fade *and* stacked highlights,
    // `buttons/systems.rs:819-834`), so the ripple disc and the pressed
    // state layer both paint it. Unset keeps the plain-InkWell
    // theme-ink resolution.
    let mut header_fade = Md3StateLayerFade::default()
        .with_hover_alpha(INK_WELL_HOVER_ALPHA)
        .with_focus_alpha(INK_WELL_FOCUS_ALPHA)
        .with_plain_ink_well(true);
    let mut header_stacked = Md3StackedHighlights::plain();
    if let Some(tint) = splash_color {
        header_fade = header_fade.with_pressed_tint(tint);
        header_stacked = header_stacked.with_pressed_tint(tint);
    }
    let mut header_commands = child.spawn((
        Md3ExpansionTileHeader,
        a11y,
        Button,
        PickingInteraction::default(),
        Md3InteractionState {
            disabled,
            ..Md3InteractionState::default()
        },
        // The header is a `ListTile` whose `InkWell` gets no
        // `hoverColor`/`overlayColor`/`focusColor`, so Flutter hover
        // falls back to `ThemeData.hoverColor` at 4 %
        // (`ink_well.dart`, `theme_data.dart:468`) and focus to
        // `ThemeData.focusColor` at 12 % (`theme_data.dart:467`) — not
        // the 8 %/10 % button state layers.
        header_fade,
        // Separate stacked highlights (pressed grey is
        // ThemeData.highlightColor, theme_data.dart:501; an explicit
        // splashColor overrides the pressed layer RGB).
        header_stacked,
        Md3MaxSplashes::DEFAULT,
        // Flutter's `ExpansionTile` header sits on a transparent
        // `Material` (`expansion_tile.dart:705-749`: the default
        // background is `Colors.transparent`), so only the ink state
        // layer and ripple may paint. The default ripple base would
        // fill the header with an opaque 12 dp-rounded `surface` slab
        // that Flutter never shows.
        Md3RippleState {
            base_alpha: 0.0,
            ..Md3RippleState::new(SemanticToken::Surface)
        }
        .with_corner_radii_array([0.0; 4]),
        Node {
            width: Val::Percent(100.0),
            min_height: Val::Px(header_height),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            column_gap: Val::Px(EXPANSION_TILE_TITLE_GAP_DP),
            flex_shrink: 0.0,
            padding: insets_to_rect(tile_padding),
            ..Node::default()
        },
    ));

    if disabled {
        header_commands.insert((Md3Disabled, InteractionDisabled));
    } else {
        header_commands.insert((TabIndex(0), Md3FocusRing::new()));
    }

    header_commands.observe(on_md3_expansion_tile_activated);

    header_commands.with_children(|row| {
        if icon_leading {
            icon = Some(spawn_expansion_icon(
                row,
                theme,
                icon_leading,
                trailing_glyph,
                icon_interactive,
            ));
        } else if let Some(leading) = leading {
            let _ = spawn_expansion_text(
                row,
                theme,
                leading.to_owned(),
                SemanticToken::OnSurface,
                TypeScaleToken::LabelLarge,
            );
        }

        // The label column must not block the header's picking: a
        // blocking layout node over the tap target keeps the header
        // out of the hover map, so its `PickingInteraction` (and the
        // mirrored hover/press state) never fires and only the
        // bubbled pointer events reach the header button.
        let mut label = row.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                row_gap: Val::Px(2.0),
                ..Node::default()
            },
            Pickable::IGNORE,
        ));
        header_label = label.id();
        label.with_children(|column| {
            // WP-21-4/E2: a header builder replaces the text pair and is
            // re-run by the frame system whenever `expanded` flips
            // (Flutter `headerBuilder(context, isExpanded)`,
            // `expansion_panel.dart:395`).
            if let Some(builder) = header_builder {
                builder.spawn_into(expanded, column, theme);
            } else {
                title_text = Some(spawn_expansion_text(
                    column,
                    theme,
                    title.to_owned(),
                    text_color,
                    TypeScaleToken::BodyLarge,
                ));
                if let Some(subtitle) = subtitle {
                    subtitle_text = Some(spawn_expansion_text(
                        column,
                        theme,
                        subtitle.to_owned(),
                        SemanticToken::OnSurfaceVariant,
                        TypeScaleToken::BodyMedium,
                    ));
                }
            }
            if disabled && header_builder.is_none() {
                // Flutter's disabled `ListTile` dims the title block to
                // `onSurface` 38 % (`_containmentDisabledInk`); the
                // frame system leaves these colours untouched for
                // disabled tiles.
                if let Some(title_text) = title_text {
                    column
                        .commands()
                        .entity(title_text)
                        .insert(TextColor(disabled_ink));
                }
                if let Some(subtitle_text) = subtitle_text {
                    column
                        .commands()
                        .entity(subtitle_text)
                        .insert(TextColor(disabled_ink));
                }
            }
        });

        if show_trailing_icon && !icon_leading {
            icon = Some(spawn_expansion_icon(
                row,
                theme,
                icon_leading,
                trailing_glyph,
                icon_interactive,
            ));
        }
    });

    let header_entity = header_commands.id();
    if disabled && let Some(icon) = icon {
        // Disabled tiles dim the chevron with the rest of the
        // `ListTile` content.
        child
            .commands()
            .entity(icon)
            .insert(TextColor(disabled_ink));
    }
    (header_entity, icon, title_text, subtitle_text, header_label)
}

/// Rebuilds the header label column for a new `expanded` state: the old
/// builder output is despawned wholesale and the builder re-runs, exactly
/// like Flutter re-invoking `headerBuilder(context, isExpanded)` on the
/// next build (`expansion_panel.dart:395`, WP-21-4/E2).
pub(super) fn rebuild_expansion_header(
    commands: &mut Commands,
    label: Entity,
    builder: &Md3ExpansionHeaderBuilder,
    expanded: bool,
    theme: &Md3Theme,
    old_children: &[Entity],
) {
    for child in old_children {
        commands.entity(*child).despawn();
    }
    let builder = builder.clone();
    commands
        .entity(label)
        .with_children(|column| builder.spawn_into(expanded, column, theme));
}

/// Spawns the collapsible body of an expansion tile.
///
/// Returns `(body, content)`. F51: Flutter wraps the body in
/// `Align(center)` with `CrossAxisAlignment.center`
/// (`expansion_tile.dart:680-692`).
///
/// The wrapper shrink-wraps and centres (`align_self` from
/// `expanded_alignment` when set, else the cross-axis alignment), and the
/// content column aligns children on the cross axis instead of
/// stretching full width.
pub(super) fn spawn_expansion_body(
    child: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    initially_expanded: bool,
    children_gap_dp: f32,
    children_padding: Md3EdgeInsets,
    children: &[String],
    spawn_rows: bool,
    cross_axis_alignment: Md3Align,
    expanded_alignment: Option<(f32, f32)>,
    content_builder: Option<&Md3ExpansionContentBuilder>,
) -> (Entity, Entity) {
    let (wrapper_align, content_align) =
        expanded_body_alignment(cross_axis_alignment, expanded_alignment);
    let mut content = Entity::PLACEHOLDER;
    let mut body_commands = child.spawn((
        Md3ExpansionTileBody,
        Node {
            width: Val::Auto,
            height: if initially_expanded {
                Val::Auto
            } else {
                Val::Px(0.0)
            },
            display: if initially_expanded {
                Display::Flex
            } else {
                Display::None
            },
            flex_direction: FlexDirection::Column,
            align_self: wrapper_align,
            align_items: AlignItems::FlexStart,
            overflow: Overflow::clip(),
            ..Node::default()
        },
    ));
    body_commands.with_children(|body_child| {
        let mut content_commands = body_child.spawn((
            Md3ExpansionTileContent,
            Node {
                width: Val::Auto,
                flex_direction: FlexDirection::Column,
                align_items: content_align,
                row_gap: Val::Px(children_gap_dp.max(0.0)),
                padding: insets_to_rect(children_padding),
                flex_shrink: 0.0,
                ..Node::default()
            },
        ));
        if spawn_rows {
            content_commands.with_children(|column| {
                spawn_expansion_content(column, theme, children, content_builder);
            });
        }
        content = content_commands.id();
    });
    (body_commands.id(), content)
}

/// Maps the expanded-body alignment options to `(wrapper align_self,
/// content align_items)`.
fn expanded_body_alignment(
    cross_axis: Md3Align,
    expanded_alignment: Option<(f32, f32)>,
) -> (AlignSelf, AlignItems) {
    let content_align = match cross_axis {
        Md3Align::Start => AlignItems::FlexStart,
        Md3Align::Center | Md3Align::SpaceBetween => AlignItems::Center,
        Md3Align::End => AlignItems::FlexEnd,
        Md3Align::Stretch => AlignItems::Stretch,
    };
    let wrapper_align = match expanded_alignment {
        Some((x, _)) if x.is_finite() && x < -0.33 => AlignSelf::FlexStart,
        Some((x, _)) if x.is_finite() && x > 0.33 => AlignSelf::FlexEnd,
        Some(_) => AlignSelf::Center,
        None => match cross_axis {
            Md3Align::Stretch | Md3Align::SpaceBetween => AlignSelf::Stretch,
            Md3Align::Start => AlignSelf::FlexStart,
            Md3Align::End => AlignSelf::FlexEnd,
            Md3Align::Center => AlignSelf::Center,
        },
    };
    (wrapper_align, content_align)
}

/// Spawns the tile body into the content column: the host content
/// builder when one is configured (WP-21-4/E1/E2), otherwise the
/// tile-owned text rows. Used for the initial spawn and for every
/// `maintain_state: false` rebuild, so both paths build identically.
pub(super) fn spawn_expansion_content(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    rows: &[String],
    content_builder: Option<&Md3ExpansionContentBuilder>,
) {
    if let Some(builder) = content_builder {
        builder.spawn_into(parent, theme);
    } else {
        spawn_expansion_body_rows(parent, theme, rows);
    }
}

/// Spawns (or respawns, for `maintain_state: false` rebuilds) the
/// tile-owned body text rows into the content column.
pub(super) fn spawn_expansion_body_rows(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    rows: &[String],
) {
    for text in rows {
        let _ = spawn_expansion_text(
            parent,
            theme,
            text.clone(),
            SemanticToken::OnSurface,
            TypeScaleToken::BodyMedium,
        );
    }
}

/// Spawns the rotating chevron (or a host trailing glyph) of an expansion
/// tile. When `interactive`, the glyph itself is the toggle button used
/// under `can_tap_on_header: false` (F55): a `48 dp` icon button with
/// `12 dp` padding and a circular state layer, like Flutter's
/// `ExpandIcon` (`expand_icon.dart:150-210`).
fn spawn_expansion_icon(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    leading: bool,
    custom_glyph: Option<&str>,
    interactive: bool,
) -> Entity {
    let icon = Md3IconId::ExpandMore;
    let glyph = custom_glyph.map_or_else(|| md3_icon_glyph(&icon).to_owned(), ToOwned::to_owned);
    let mut commands = parent.spawn((
        Md3ExpansionTileIcon,
        Md3ButtonIcon { icon },
        Text::new(glyph),
        TextFont {
            font_size: FontSize::Px(theme.scaled_sp(EXPANSION_TILE_ICON_SIZE_DP)),
            ..TextFont::default()
        },
        TextColor(theme.color_scheme().color(SemanticToken::OnSurfaceVariant)),
        UiTransform::default(),
        Node {
            width: Val::Px(if interactive {
                48.0
            } else {
                EXPANSION_TILE_ICON_SIZE_DP
            }),
            height: Val::Px(if interactive {
                48.0
            } else {
                EXPANSION_TILE_ICON_SIZE_DP
            }),
            padding: if interactive {
                UiRect::all(Val::Px(12.0))
            } else {
                UiRect::ZERO
            },
            border_radius: BorderRadius::all(Val::Px(if interactive { 24.0 } else { 0.0 })),
            flex_shrink: 0.0,
            align_self: AlignSelf::Center,
            margin: if leading {
                UiRect::ZERO
            } else {
                UiRect::new(
                    Val::ZERO,
                    Val::Px(EXPANSION_TILE_ICON_INSET_DP),
                    Val::ZERO,
                    Val::ZERO,
                )
            },
            ..Node::default()
        },
    ));
    if interactive {
        commands.insert((
            Button,
            PickingInteraction::default(),
            TabIndex(0),
            Md3FocusRing::new(),
            Md3InteractionState::default(),
            Md3StateLayerFade::default(),
            Md3StackedHighlights::default(),
            Md3MaxSplashes::DEFAULT,
            Md3RippleState {
                base_alpha: 0.0,
                ..Md3RippleState::new(SemanticToken::Surface)
            }
            .with_corner_radii_array([24.0; 4]),
        ));
        commands.observe(on_md3_expansion_icon_activated);
    } else {
        commands.insert(Pickable::IGNORE);
    }
    commands.id()
}

/// Spawns an animatable text node of an expansion tile.
///
/// Thin wrapper over the canonical containment text spawner: expansion
/// labels additionally carry [`Md3ExpansionTileText`] so the frame system
/// can find (and dim) them.
fn spawn_expansion_text(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    text: impl Into<String>,
    color_token: SemanticToken,
    type_token: TypeScaleToken,
) -> Entity {
    let entity = spawn_text(parent, theme, text, color_token, type_token);
    parent
        .commands()
        .entity(entity)
        .insert((Md3ExpansionTileText, Pickable::IGNORE));
    entity
}

// ---------------------------------------------------------------------------
// WP-27-2/F27: separate expanded/collapsed shapes, splash colour, and
// direct background setters. The builder impl lives here (not in
// `expansion.rs`) to keep that module under the LOC limit; the fields
// it touches are `pub(super)` on the builder.
// ---------------------------------------------------------------------------

/// Uniform corner radii `[tl, tr, br, bl]` for `radius_dp` (raw,
/// sanitised at resolution).
pub(super) const fn shape_radii_uniform(radius_dp: f32) -> [f32; 4] {
    [radius_dp; 4]
}

/// Resolves the expanded/collapsed corner radii for one tile
/// (WP-27-2/F27): widget `shape`/`collapsedShape` radii win, then
/// the filled theme shapes, then the legacy unified
/// `corner_radius_dp`, then the square tile `[0; 4]` (Flutter's
/// default transparent-border shape, `expansion_tile.dart:816-830`).
pub(super) fn resolve_expansion_shape_radii(
    shape_radii: Option<[f32; 4]>,
    collapsed_shape_radii: Option<[f32; 4]>,
    corner_radius_dp: Option<f32>,
    theme_shape: Option<ShapeSpec>,
    theme_collapsed_shape: Option<ShapeSpec>,
) -> ([f32; 4], [f32; 4]) {
    let legacy = corner_radius_dp.map(|radius| [radius; 4]);
    let expanded = shape_radii
        .or_else(|| theme_shape.map(ShapeSpec::radii))
        .or(legacy)
        .unwrap_or([0.0; 4]);
    let collapsed = collapsed_shape_radii
        .or_else(|| theme_collapsed_shape.map(ShapeSpec::radii))
        .or(legacy)
        .unwrap_or([0.0; 4]);
    (sanitize_radii(expanded), sanitize_radii(collapsed))
}

/// Per-corner linear interpolation between collapsed and expanded
/// radii (Flutter tweens the border shape with the same `easeOut`
/// leg as the background, `expansion_tile.dart:703-717`).
pub(super) const fn lerp_expansion_radii(from: [f32; 4], to: [f32; 4], t: f32) -> [f32; 4] {
    let mut radii = [0.0_f32; 4];
    let mut index = 0_usize;
    while index < 4 {
        radii[index] = (to[index] - from[index]).mul_add(t, from[index]);
        index += 1;
    }
    radii
}

/// Builds the root [`BorderRadius`] for corner radii `[tl, tr, br,
/// bl]`.
pub(super) const fn expansion_border_radius(radii: [f32; 4]) -> BorderRadius {
    BorderRadius::px(radii[0], radii[1], radii[2], radii[3])
}

impl Md3ExpansionTile {
    /// Sets the expanded-state corner radius in dp, applied to all
    /// four corners of the root surface while expanded (WP-27-2/F27,
    /// Flutter `shape`, `expansion_tile.dart:373`).
    #[must_use]
    pub const fn shape_dp(mut self, radius_dp: f32) -> Self {
        self.shape_radii = Some(shape_radii_uniform(radius_dp));
        self
    }

    /// Sets the collapsed-state corner radius in dp, applied to all
    /// four corners while collapsed (WP-27-2/F27, Flutter
    /// `collapsedShape`, `expansion_tile.dart:384`).
    #[must_use]
    pub const fn collapsed_shape_dp(mut self, radius_dp: f32) -> Self {
        self.collapsed_shape_radii = Some(shape_radii_uniform(radius_dp));
        self
    }

    /// Sets the expanded-state corner geometry (WP-27-2/F27, Flutter
    /// `shape`): every corner radius of the spec resolves onto the
    /// root surface and lerps from the collapsed shape.
    #[must_use]
    pub const fn shape(mut self, shape: ShapeSpec) -> Self {
        self.shape_radii = Some(shape.radii());
        self
    }

    /// Sets the collapsed-state corner geometry (WP-27-2/F27,
    /// Flutter `collapsedShape`).
    #[must_use]
    pub const fn collapsed_shape(mut self, shape: ShapeSpec) -> Self {
        self.collapsed_shape_radii = Some(shape.radii());
        self
    }

    /// Sets the header ink splash colour (WP-27-2/F27, Flutter
    /// `ExpansionTile.splashColor`, `expansion_tile.dart:433`):
    /// forwarded to the header `ListTile`'s `InkWell` as its pressed
    /// tint, exactly like a FAB's `splashColor`. Wins over
    /// `Md3ExpansionTileThemeData::splash_color`.
    #[must_use]
    pub const fn splash_color(mut self, color: Color) -> Self {
        self.splash_color = Some(color);
        self
    }

    /// Sets the expanded background role directly (WP-27-2/F27,
    /// Flutter `backgroundColor`, `expansion_tile.dart:198-205`):
    /// the token form of this crate's token-based tile style,
    /// mirroring `Md3ExpansionPanel::background_color`. Wins over
    /// theme data without replacing the whole
    /// [`Md3ExpansionTileStyle`](super::expansion::Md3ExpansionTileStyle);
    /// a later [`Self::style`] call replaces it again.
    #[must_use]
    pub const fn background_color(mut self, token: SemanticToken) -> Self {
        self.style.background = Some(token);
        self.background_explicit = true;
        self
    }

    /// Sets the collapsed background role directly (WP-27-2/F27,
    /// Flutter `collapsedBackgroundColor`,
    /// `expansion_tile.dart:209-216`); see
    /// [`Self::background_color`].
    #[must_use]
    pub const fn collapsed_background_color(mut self, token: SemanticToken) -> Self {
        self.style.collapsed_background = Some(token);
        self.collapsed_background_explicit = true;
        self
    }
}

/// Toggles `tile`, rebuilding a discarded body on expansion when
/// `maintain_state` is `false` (F52/WP-21-4/E1), and emits
/// [`Md3ExpansionChanged`].
///
/// The rebuild guard is "the content column is empty": the frame system
/// despawns the *entire* body subtree once a collapse settles, so a
/// mid-collapse re-expand (subtree still present) never duplicates
/// content, while a settled collapse always rebuilds from the retained
/// recipe — the content builder when configured, else the text rows.
#[allow(
    clippy::too_many_arguments,
    reason = "shared toggle path for the header and icon observers"
)]
pub(super) fn toggle_expansion_tile(
    tile: Entity,
    mut tiles: Query<&mut Md3ExpansionTileState>,
    configs: Query<&Md3ExpansionTileConfig>,
    parts: Query<&Md3ExpansionTileParts>,
    contents: Query<&Children>,
    theme: Option<&Md3Theme>,
    mut commands: Commands,
) {
    let expanded = {
        let Ok(mut state) = tiles.get_mut(tile) else {
            return;
        };
        state.toggle();
        state.expanded
    };
    if expanded
        && let Some(config) = configs.get(tile).ok()
        && !config.maintain_state
        && let Some(theme) = theme
        && let Ok(parts) = parts.get(tile)
    {
        let content_empty = contents
            .get(parts.content)
            .map_or(true, |children| children.is_empty());
        if content_empty {
            let content = parts.content;
            let rows = config.body_rows.clone();
            let builder = config.content_builder.clone();
            commands.entity(content).with_children(|child| {
                spawn_expansion_content(child, theme, &rows, builder.as_ref());
            });
        }
    }
    commands.trigger(Md3ExpansionChanged {
        entity: tile,
        expanded,
    });
}
