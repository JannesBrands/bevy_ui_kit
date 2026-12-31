//! List item builder and spawn.

use bevy::color::Color;
use bevy::ecs::bundle::{Bundle, NoBundleEffect};
use bevy::ecs::change_detection::DetectChanges as _;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::system::Query;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::text::{FontSize, Justify, TextColor, TextFont, TextLayout};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, AlignSelf, BackgroundColor, BorderRadius, FlexDirection, InteractionDisabled,
    JustifyContent, Node, UiRect, Val,
};
use bevy::ui_widgets::Button;
use bevy_ui_foundation::{TapSlopGuard, TapSlopTracker};

use super::super::{directional_padding, spawn_text, spawn_text_tinted};
use super::baseline_metrics::Md3ListItemBaselineRefinement;
use super::observers::on_md3_list_item_activated;
use super::spec::{
    LIST_ITEM_END_PADDING_DP, LIST_ITEM_MIN_LEADING_WIDTH_DP, LIST_ITEM_MIN_TRAILING_RESERVE_DP,
    LIST_ITEM_MIN_VERTICAL_PADDING_DP, LIST_ITEM_START_PADDING_DP, Md3ListItemIndex,
    Md3ListItemKind, Md3ListItemLines, Md3ListItemSpec, Md3ListItemStyle, Md3ListItemTextOffsets,
    Md3ListTitleAlignment, Md3VisualDensity, SEGMENTED_ITEM_RADIUS_DP, list_item_baseline_dp,
};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::assets::{Md3ButtonIcon, Md3IconId, material_symbol_glyph};
use crate::core::interaction::Md3InteractionState;
use crate::core::layout::{Md3Align, Md3Direction, Md3EdgeInsets, Md3LayoutSpec, Md3SizeMode};
use crate::core::states::{Md3Disabled, Md3Selected};
use crate::effects::Md3RippleState;
use crate::effects::state_layer::{INK_WELL_FOCUS_ALPHA, INK_WELL_HOVER_ALPHA, Md3StateLayerFade};
use crate::effects::{Md3MaxSplashes, Md3StackedHighlights};
use crate::foundations::color::SemanticToken;
use crate::foundations::state_layer::{DISABLED_CONTENT_OPACITY, disabled_color};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeTextColor};
use crate::foundations::typography::TypeScaleToken;

/// Marks the headline text of a list item so runtime selection can repaint it
/// with the correct role.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the module is private to the lists module; pub(crate) documents crate-internal reachability while the parent re-exports the system"
)]
pub(crate) struct Md3ListItemHeadlineText;

/// Marks the supporting text of a list item so runtime selection can repaint it
/// with the correct role.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the module is private to the lists module; pub(crate) documents crate-internal reachability while the parent re-exports the system"
)]
pub(crate) struct Md3ListItemSupportingText;

/// Marks the leading/trailing slot text (or icon glyph) of a list item.
///
/// Flutter's M3 defaults paint both slots with
/// `leadingAndTrailingTextStyle`, which resolves to `labelSmall` (11 sp) in
/// `onSurfaceVariant` (`list_tile.dart:1840`). Selection repaints the
/// headline and supporting text but never the slots, so the runtime keeps
/// this marker to hold the slot role constant.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(
    clippy::redundant_pub_crate,
    reason = "the module is private to the lists module; pub(crate) documents crate-internal reachability while the parent re-exports the system"
)]
pub(crate) struct Md3ListItemSlotText;

/// Resolved content of one leading/trailing slot.
///
/// A Flutter slot holds a single widget; the builder mirrors that with one
/// source per slot, resolved entity first, then icon glyph, then text.
enum Md3ListItemSlot {
    /// Pre-spawned host subtree, reparented into the slot at spawn.
    Entity(Entity),
    /// Material Symbols icon glyph.
    Icon(Md3IconId),
    /// Plain slot text in `labelSmall`.
    Text(String),
}

/// Builder for a Material Design 3 list item.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "public Flutter-parity builder; flags mirror independent Flutter options"
)]
pub struct Md3ListItem<A: Bundle<Effect: NoBundleEffect> = ()> {
    spec: Md3ListItemSpec,
    headline: Option<String>,
    supporting: Option<String>,
    leading: Option<String>,
    trailing: Option<String>,
    leading_icon: Option<Md3IconId>,
    trailing_icon: Option<Md3IconId>,
    leading_entity: Option<Entity>,
    trailing_entity: Option<Entity>,
    tile_color: Option<Color>,
    selected_tile_color: Option<Color>,
    theme_data: Option<crate::foundations::component_themes_more::Md3ListTileThemeData>,
    selected: bool,
    disabled: bool,
    dense: bool,
    interactive: bool,
    index: Option<usize>,
    action: Option<A>,
}

impl<A: Bundle<Effect: NoBundleEffect>> Md3ListItem<A> {
    /// Creates a baseline, standard, one-line list item.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            spec: Md3ListItemSpec::baseline(Md3ListItemLines::OneLine),
            headline: None,
            supporting: None,
            leading: None,
            trailing: None,
            leading_icon: None,
            trailing_icon: None,
            leading_entity: None,
            trailing_entity: None,
            tile_color: None,
            selected_tile_color: None,
            theme_data: None,
            selected: false,
            disabled: false,
            dense: false,
            interactive: true,
            index: None,
            action: None,
        }
    }

    /// Replaces the item specification.
    #[must_use]
    pub const fn spec(mut self, spec: Md3ListItemSpec) -> Self {
        self.spec = spec;
        self
    }

    /// Selects the baseline or expressive generation.
    #[must_use]
    pub const fn style(mut self, style: Md3ListItemStyle) -> Self {
        self.spec.style = style;
        self
    }

    /// Selects the standard or segmented grouping.
    #[must_use]
    pub const fn kind(mut self, kind: Md3ListItemKind) -> Self {
        self.spec.kind = kind;
        self
    }

    /// Selects the text-line count and resulting height tier.
    #[must_use]
    pub const fn lines(mut self, lines: Md3ListItemLines) -> Self {
        self.spec.lines = lines;
        self
    }

    /// Selects the visual density preset (Flutter `visualDensity`,
    /// `list_tile.dart:513`): compact/comfortable tiles are shorter and
    /// pack their slots tighter than the standard tier.
    #[must_use]
    pub const fn visual_density(mut self, visual_density: Md3VisualDensity) -> Self {
        self.spec.visual_density = visual_density;
        self
    }

    /// Sets the vertical placement of the leading/trailing slots
    /// (Flutter `titleAlignment`, `list_tile.dart:764`).
    #[must_use]
    pub const fn title_alignment(mut self, title_alignment: Md3ListTitleAlignment) -> Self {
        self.spec.title_alignment = title_alignment;
        self
    }

    /// Sets an explicit minimum tile height in dp (Flutter `minTileHeight`,
    /// `list_tile.dart:750`): it replaces the density-adjusted height
    /// tier as the tile's lower bound, and taller content still grows the
    /// tile past it.
    #[must_use]
    pub const fn min_tile_height(mut self, min_tile_height: f32) -> Self {
        self.spec.min_tile_height = Some(min_tile_height);
        self
    }

    /// Sets the headline text.
    #[must_use]
    pub fn headline(mut self, headline: impl Into<String>) -> Self {
        self.headline = Some(headline.into());
        self
    }

    /// Sets the supporting text below the headline.
    ///
    /// Present supporting text raises a one-line spec to the two-line
    /// height tier (72 dp, dense 64 dp), mirroring Flutter's
    /// `(isThreeLine, subtitle != null)` tier switch
    /// (`list_tile.dart:1499-1507`).
    #[must_use]
    pub fn supporting_text(mut self, supporting: impl Into<String>) -> Self {
        self.supporting = Some(supporting.into());
        self
    }

    /// Sets the leading slot content.
    #[must_use]
    pub fn leading(mut self, leading: impl Into<String>) -> Self {
        self.leading = Some(leading.into());
        self
    }

    /// Sets the trailing slot content.
    #[must_use]
    pub fn trailing(mut self, trailing: impl Into<String>) -> Self {
        self.trailing = Some(trailing.into());
        self
    }

    /// Sets the leading slot to a Material Symbols icon glyph.
    ///
    /// Accepts an [`Md3IconId`] or an icon name (`"home"`, `"person"`, …)
    /// resolved through [`Md3IconId::from`]. An icon wins over
    /// [`Self::leading`] text but loses to [`Self::leading_entity`]: a
    /// Flutter slot holds one widget.
    #[must_use]
    pub fn leading_icon(mut self, icon: impl Into<Md3IconId>) -> Self {
        self.leading_icon = Some(icon.into());
        self
    }

    /// Sets the trailing slot to a Material Symbols icon glyph.
    ///
    /// Accepts an [`Md3IconId`] or an icon name. An icon wins over
    /// [`Self::trailing`] text but loses to [`Self::trailing_entity`].
    #[must_use]
    pub fn trailing_icon(mut self, icon: impl Into<Md3IconId>) -> Self {
        self.trailing_icon = Some(icon.into());
        self
    }

    /// Places a pre-spawned entity subtree into the leading slot.
    ///
    /// The entity is reparented under the slot container at spawn (its
    /// previous parent, if any, loses it), mirroring Flutter's arbitrary
    /// `leading` widget. It wins over [`Self::leading_icon`] and
    /// [`Self::leading`].
    ///
    /// Hosts spawn the subtree first (for example with
    /// `commands.spawn(...)`) and hand its [`Entity`] here; observers or
    /// callbacks the host needs on the subtree are attached host-side,
    /// before or after the reparent.
    #[must_use]
    pub const fn leading_entity(mut self, entity: Entity) -> Self {
        self.leading_entity = Some(entity);
        self
    }

    /// Places a pre-spawned entity subtree into the trailing slot.
    ///
    /// See [`Self::leading_entity`] for the reparenting contract.
    #[must_use]
    pub const fn trailing_entity(mut self, entity: Entity) -> Self {
        self.trailing_entity = Some(entity);
        self
    }

    /// Overrides the tile background colour (Flutter `tileColor`,
    /// `list_tile.dart:696`).
    ///
    /// Applies to unselected, enabled tiles; a selected tile resolves
    /// [`Self::selected_tile_color`] instead (Flutter's resolution,
    /// `list_tile.dart:824-830`), and disabled tiles keep their
    /// transparent background. The colour is painted directly, without a
    /// theme mirror, so later theme changes do not repaint it.
    #[must_use]
    pub const fn tile_color(mut self, tile_color: Color) -> Self {
        self.tile_color = Some(tile_color);
        self
    }

    /// Sets the component-theme overrides (`ListTileThemeData`,
    /// WP-24-5) resolved under the widget tile colours and over
    /// `Md3Theme::list_tile_theme`.
    #[must_use]
    pub const fn theme_data(
        mut self,
        theme_data: crate::foundations::component_themes_more::Md3ListTileThemeData,
    ) -> Self {
        self.theme_data = Some(theme_data);
        self
    }

    /// Overrides the tile background colour of a selected tile (Flutter
    /// `selectedTileColor`, `list_tile.dart:696` ff.).
    ///
    /// See [`Self::tile_color`] for the resolution rules.
    #[must_use]
    pub const fn selected_tile_color(mut self, selected_tile_color: Color) -> Self {
        self.selected_tile_color = Some(selected_tile_color);
        self
    }

    /// Sets the selected state.
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Marks the item as disabled.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Uses Flutter's dense height tier (`48/64/76 dp` instead of
    /// `56/72/88 dp`).
    #[must_use]
    pub const fn dense(mut self, dense: bool) -> Self {
        self.dense = dense;
        self
    }

    /// Enables or disables activation and interaction feedback.
    #[must_use]
    pub const fn interactive(mut self, interactive: bool) -> Self {
        self.interactive = interactive;
        self
    }

    /// Sets the stable logical index reported to selection handlers.
    #[must_use]
    pub const fn index(mut self, index: usize) -> Self {
        self.index = Some(index);
        self
    }

    /// Attaches a caller-defined action component.
    #[must_use]
    pub fn action(mut self, action: A) -> Self {
        self.action = Some(action);
        self
    }

    /// Returns the configured item specification.
    #[must_use]
    pub fn item_spec(self) -> Md3ListItemSpec {
        self.spec
    }

    /// Spawns the item as a child of `parent`.
    ///
    /// Interactive items install the list activation observer here (the same
    /// one generated items use): activating the item moves the selection of
    /// the owning [`Md3ListState`](super::spec::Md3ListState) when the direct
    /// parent is a list.
    ///
    /// A standalone item whose parent owns no `Md3ListState` keeps the stock
    /// `Activate` event for host observers and selection is a no-op —
    /// selection state is only ever owned by a list parent.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            mut spec,
            headline,
            supporting,
            leading,
            trailing,
            leading_icon,
            trailing_icon,
            leading_entity,
            trailing_entity,
            tile_color,
            selected_tile_color,
            theme_data,
            selected,
            disabled,
            dense,
            interactive,
            index,
            action,
        } = self;

        // Flutter derives the height tier from the subtitle's presence, not
        // from an explicit line count: `_defaultTileHeight` switches on
        // `(isThreeLine, subtitle != null)` to 72 dp (dense 64 dp) for a
        // two-line tile (`list_tile.dart:1499-1507`), and the baseline
        // targets/compact check (`:1635-1662`) run against that target.
        // A one-line spec carrying supporting text therefore resolves as
        // two-line here; an explicit three-line spec or `minTileHeight`
        // still wins (the tier switch keeps three-line first, and
        // `target_height_dp` prefers the explicit minimum).
        if supporting.is_some() && matches!(spec.lines, Md3ListItemLines::OneLine) {
            spec.lines = Md3ListItemLines::TwoLine;
        }

        let scheme = theme.color_scheme();
        // Selection never repaints the tile background: Flutter's M3
        // `ListTile` defaults resolve both `tileColor` and
        // `selectedTileColor` to transparent (`list_tile.dart:826-829`
        // falls back to `defaults.tileColor`, `:1831`), and the gallery
        // demo paints `scheme.surface` on the surrounding `Material`
        // (`containment.dart:1392,1417-1421`), so a selected row shows the
        // same surface as an unselected one and only the text colours
        // change. `Surface` is this crate's equivalent of that backing
        // material for a standalone item. The one exception is the
        // expressive segmented generation: its documented separated
        // segments paint `surfaceContainerLow` over the host surface
        // (see `Md3ListItemSpec::paints_separated_surface`), while
        // baseline (including baseline segmented) tiles keep the
        // Flutter `Surface` paint above.
        // WP-24-5: effective theme = builder clone filled from
        // `Md3Theme.list_tile_theme`; explicit widget tile colours
        // still win, selected falls back to the tile colour.
        let theme_data = theme_data
            .unwrap_or_default()
            .filled_from_opt(theme.list_tile_theme.as_ref());
        let background_token = if disabled {
            SemanticToken::Surface
        } else if selected {
            theme_data
                .selected_tile_color
                .or(theme_data.tile_color)
                .unwrap_or_else(|| spec.default_background_token())
        } else {
            theme_data
                .tile_color
                .unwrap_or_else(|| spec.default_background_token())
        };
        // M3 disabled list items keep a transparent tile background and dim
        // only the content: `ThemeData.disabledColor` resolves to
        // `onSurface` at 38 % (`list_tile.dart` › `_ListTile` disabled
        // defaults). Painting a 12 % container would make a flat list tile
        // look like a filled card.
        let disabled_content = disabled_color(&scheme, DISABLED_CONTENT_OPACITY);
        let text_token = if selected && !disabled {
            SemanticToken::Primary
        } else if disabled {
            SemanticToken::OnSurface
        } else {
            theme_data.text_color.unwrap_or(SemanticToken::OnSurface)
        };
        let supporting_token = if selected && !disabled {
            SemanticToken::Primary
        } else {
            SemanticToken::OnSurfaceVariant
        };
        // The slots paint `onSurfaceVariant` in both states (the M3
        // `leadingAndTrailingTextStyle`/`iconColor` defaults,
        // `list_tile.dart:1840,1846`); selection repaints only the
        // headline and supporting text.
        let slot_token = if disabled {
            SemanticToken::OnSurfaceVariant
        } else {
            theme_data
                .icon_color
                .unwrap_or(SemanticToken::OnSurfaceVariant)
        };
        // Explicit tile colours resolve like Flutter: a selected tile
        // reads `selectedTileColor`, an unselected one `tileColor`
        // (`list_tile.dart:824-830`); this crate's `Surface` default
        // stands in for Flutter's transparent default (see the note
        // above). Disabled tiles keep the transparent background.
        let background_override = if disabled {
            None
        } else if selected {
            selected_tile_color
        } else {
            tile_color
        };
        let background = if disabled {
            Color::NONE
        } else {
            background_override.unwrap_or_else(|| scheme.color(background_token))
        };
        let interactive = interactive || action.is_some();
        // The tier is a minimum, not a tight height: Flutter lays the tile
        // out at `max(targetHeight, contentHeight + 2 * minVerticalPadding)`
        // (`list_tile.dart:1620`), so long or scaled content grows the row
        // instead of overflowing a fixed height.
        let height_dp = spec.target_height_dp(dense);
        let gap_dp = spec.effective_gap_dp();
        // RTL mirrors the slot order: the row reverses so the leading slot
        // packs against the right (start) edge, and the 16/24 paddings swap
        // physical sides (`list_tile.dart:1819,1668-1685`).
        let rtl = theme.direction.is_rtl();
        let (direction, flex_direction) = if rtl {
            (Md3Direction::RowReverse, FlexDirection::RowReverse)
        } else {
            (Md3Direction::Row, FlexDirection::Row)
        };
        let (physical_left, physical_right) = if rtl {
            (LIST_ITEM_END_PADDING_DP, LIST_ITEM_START_PADDING_DP)
        } else {
            (LIST_ITEM_START_PADDING_DP, LIST_ITEM_END_PADDING_DP)
        };

        let mut a11y = Md3A11yMeta::new(Md3A11yRole::ListItem);
        if let Some(headline) = &headline {
            a11y = a11y.with_label(headline.clone());
        }
        if selected {
            a11y = a11y.with_selected();
        }
        if disabled {
            a11y = a11y.with_disabled();
        }

        let (border_radius, corner_radii) = if spec.kind.is_segmented() {
            (
                BorderRadius::all(Val::Px(SEGMENTED_ITEM_RADIUS_DP)),
                [SEGMENTED_ITEM_RADIUS_DP; 4],
            )
        } else {
            (BorderRadius::ZERO, [0.0; 4])
        };

        let mut entity = parent.spawn((
            BackgroundColor(background),
            Md3LayoutSpec {
                width: Md3SizeMode::Percent(100.0),
                height: Md3SizeMode::Fit,
                min_height: Some(height_dp),
                direction,
                gap_dp,
                padding: Md3EdgeInsets::new(0.0, physical_right, 0.0, physical_left),
                align: Md3Align::Center,
                ..Md3LayoutSpec::default()
            },
            Node {
                width: Val::Percent(100.0),
                height: Val::Auto,
                min_height: Val::Px(height_dp),
                flex_direction,
                align_items: AlignItems::Center,
                column_gap: Val::Px(gap_dp),
                padding: directional_padding(
                    theme.direction,
                    LIST_ITEM_START_PADDING_DP,
                    0.0,
                    LIST_ITEM_END_PADDING_DP,
                    0.0,
                ),
                border_radius,
                flex_shrink: 0.0,
                ..Node::default()
            },
            Md3InteractionState {
                disabled,
                selected,
                ..Md3InteractionState::default()
            },
            a11y,
        ));

        // The theme mirror only drives the token default; an explicit
        // colour override must not be repainted by theme syncs.
        if !disabled && background_override.is_none() {
            entity.insert(ThemeBackgroundColor::new(background_token));
        }

        if let Some(index) = index {
            entity.insert(Md3ListItemIndex(index));
        }
        if selected {
            entity.insert(Md3Selected);
        }
        if interactive {
            entity.insert((
                TapSlopGuard,
                TapSlopTracker::default(),
                Button,
                PickingInteraction::default(),
                Md3RippleState {
                    base_token: if disabled {
                        SemanticToken::OnSurface
                    } else {
                        background_token
                    },
                    // A disabled list item keeps a transparent tile; the base
                    // material must not paint a container either. An explicit
                    // tile colour likewise shows through the ripple base.
                    base_alpha: if disabled || background_override.is_some() {
                        0.0
                    } else {
                        1.0
                    },
                    ..Md3RippleState::new(background_token)
                }
                .with_corner_radii_array(corner_radii),
                // Hover, focus, and press state layers fade through the
                // shared 50 ms / 200 ms runtime instead of snapping in one
                // frame. Hover and focus are Flutter's `InkWell`
                // fallbacks: `ListTile` passes no
                // `hoverColor`/`overlayColor`/`focusColor`, so hover is
                // `ThemeData.hoverColor` — `onSurface` at 4 %
                // (`ink_well.dart`, `theme_data.dart:468`) — and focus is
                // `ThemeData.focusColor` at 12 % (`theme_data.dart:467`),
                // not the 8 %/10 % button state layers. The stacked
                // highlights additionally paint Flutter's separate pressed
                // highlight grey (`ThemeData.highlightColor`,
                // `theme_data.dart:501`) on its own 200 ms controller, so
                // hover/focus/press crossfade as independent highlights
                // (`ink_well.dart:842-850`) instead of one scalar layer.
                Md3StateLayerFade::default()
                    .with_hover_alpha(INK_WELL_HOVER_ALPHA)
                    .with_focus_alpha(INK_WELL_FOCUS_ALPHA)
                    .with_plain_ink_well(true),
                Md3StackedHighlights::plain(),
                Md3MaxSplashes::DEFAULT,
            ));
            // M3 lists: an interactive list item participates in focus traversal.
            // Flutter's `ListTile` wraps its `InkWell` in a `Focus` node, and
            // `bevy_input_focus::tab_navigation` only considers entities that
            // carry a `TabIndex` (`bevy_input_focus-0.20.1/src/tab_navigation.rs:184`).
            // Disabled items stay out of the traversal ring, matching Flutter's
            // disabled `InkWell` (`ink_well.dart:1002-1005`).
            if !disabled {
                entity.insert((TabIndex(0), Md3FocusRing::new()));
            }
        }
        if disabled {
            entity.insert((Md3Disabled, InteractionDisabled));
        }
        if let Some(action) = action {
            entity.insert(action);
        }

        // One widget per slot (Flutter's `leading`/`trailing` are single
        // widgets): entity subtree wins over icon glyph over text.
        let leading_slot = resolve_slot(leading_entity, leading_icon, leading);
        let trailing_slot = resolve_slot(trailing_entity, trailing_icon, trailing);

        // Flutter positions title/subtitle by baseline only when a subtitle
        // exists (`list_tile.dart:1622-1656`); without supporting text the
        // title stays centred (`:1619-1621`). Spawn seeds the rows from the
        // token line heights at the theme's text scale; the post-layout
        // baseline pass refines them once text has shaped (SURF-04).
        let text_offsets = if headline.is_some() && supporting.is_some() {
            let text_scale = theme.effective_text_scale();
            let title_height_dp = TypeScaleToken::BodyLarge.style().line_height_sp * text_scale;
            let subtitle_height_dp = TypeScaleToken::BodyMedium.style().line_height_sp * text_scale;
            Some(spec.text_offsets_dp(
                dense,
                title_height_dp,
                subtitle_height_dp,
                list_item_baseline_dp(title_height_dp),
                list_item_baseline_dp(subtitle_height_dp),
            ))
        } else {
            None
        };

        // The activation observer lives on the item itself (see the
        // `spawn` docs): generated and hand-spawned items share it.
        entity.observe(on_md3_list_item_activated);
        entity.with_children(|child| {
            spawn_list_item_children(
                child,
                theme,
                leading_slot,
                headline,
                supporting,
                trailing_slot,
                spec,
                dense,
                height_dp,
                gap_dp,
                rtl,
                disabled,
                disabled_content,
                text_token,
                supporting_token,
                slot_token,
                text_offsets,
            );
        });

        entity.id()
    }
}

impl<A: Bundle<Effect: NoBundleEffect>> Default for Md3ListItem<A> {
    fn default() -> Self {
        Self::new()
    }
}

/// Resolves one slot's single content source: entity over icon over text.
fn resolve_slot(
    entity: Option<Entity>,
    icon: Option<Md3IconId>,
    text: Option<String>,
) -> Option<Md3ListItemSlot> {
    entity
        .map(Md3ListItemSlot::Entity)
        .or_else(|| icon.map(Md3ListItemSlot::Icon))
        .or_else(|| text.map(Md3ListItemSlot::Text))
}

/// Resolves a slot's cross-axis placement from the title alignment.
///
/// Mirrors Flutter's `_yOffsetFor` (`list_tile.dart:139-165`) in the flex
/// terms available here: `top`/`bottom` anchor at the 8 dp minimum
/// vertical padding, and `titleHeight` anchors tall tiles 16 dp from the
/// top and centres the rest.
///
/// `threeLine` delegates to `top` on three-line tiles and `center`
/// otherwise (the Material 3 default, `list_tile.dart:975-980`).
fn slot_align_self(
    alignment: Md3ListTitleAlignment,
    lines: Md3ListItemLines,
    target_height_dp: f32,
) -> (AlignSelf, UiRect) {
    let top = UiRect {
        top: Val::Px(LIST_ITEM_MIN_VERTICAL_PADDING_DP),
        ..UiRect::ZERO
    };
    match alignment {
        Md3ListTitleAlignment::ThreeLine => {
            if matches!(lines, Md3ListItemLines::ThreeLine) {
                (AlignSelf::FlexStart, top)
            } else {
                (AlignSelf::Center, UiRect::ZERO)
            }
        }
        Md3ListTitleAlignment::TitleHeight => {
            if target_height_dp > 72.0 {
                (
                    AlignSelf::FlexStart,
                    UiRect {
                        top: Val::Px(16.0),
                        ..UiRect::ZERO
                    },
                )
            } else {
                (AlignSelf::Center, UiRect::ZERO)
            }
        }
        Md3ListTitleAlignment::Top => (AlignSelf::FlexStart, top),
        Md3ListTitleAlignment::Center => (AlignSelf::Center, UiRect::ZERO),
        Md3ListTitleAlignment::Bottom => (
            AlignSelf::FlexEnd,
            UiRect {
                bottom: Val::Px(LIST_ITEM_MIN_VERTICAL_PADDING_DP),
                ..UiRect::ZERO
            },
        ),
    }
}

/// Resolves the content column's placement from the baseline offsets.
///
/// With supporting text the column hangs from Flutter's ideal title top
/// (`list_tile.dart:1638,1656`): `align_self` stops inheriting the row's
/// `Center`, the top margin carries the offset, and `row_gap` realizes the
/// ideal subtitle top.
///
/// Compact mode also reserves the bottom minimum padding so the tile can
/// grow to the compact height (`:1653-1655`). Without offsets the column
/// centres in the row with the historical 2 dp gap.
fn content_placement(text_offsets: Option<Md3ListItemTextOffsets>) -> (AlignSelf, UiRect, Val) {
    text_offsets.map_or((AlignSelf::Auto, UiRect::ZERO, Val::Px(2.0)), |offsets| {
        (
            AlignSelf::FlexStart,
            UiRect {
                top: Val::Px(offsets.title_top_dp),
                bottom: if offsets.compact {
                    Val::Px(LIST_ITEM_MIN_VERTICAL_PADDING_DP)
                } else {
                    Val::ZERO
                },
                ..UiRect::ZERO
            },
            Val::Px(offsets.subtitle_gap_dp),
        )
    })
}

/// Spawns the leading/content/trailing slots of one list item.
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    reason = "cohesive slot spawn; the resolved values travel together from Md3ListItem::spawn"
)]
fn spawn_list_item_children(
    child: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    leading: Option<Md3ListItemSlot>,
    headline: Option<String>,
    supporting: Option<String>,
    trailing: Option<Md3ListItemSlot>,
    spec: Md3ListItemSpec,
    dense: bool,
    target_height_dp: f32,
    gap_dp: f32,
    rtl: bool,
    disabled: bool,
    disabled_content: Color,
    text_token: SemanticToken,
    supporting_token: SemanticToken,
    slot_token: SemanticToken,
    text_offsets: Option<Md3ListItemTextOffsets>,
) {
    if let Some(slot) = leading {
        spawn_list_item_slot(
            child,
            theme,
            slot,
            LIST_ITEM_MIN_LEADING_WIDTH_DP,
            slot_align_self(spec.title_alignment, spec.lines, target_height_dp),
            disabled,
            disabled_content,
            slot_token,
        );
    }

    if headline.is_some() || supporting.is_some() {
        // With supporting text the content column hangs from Flutter's
        // ideal title top (`list_tile.dart:1638,1656`) instead of centring
        // in the row: `align_self` stops inheriting the row's `Center`, the
        // top margin carries the offset, and `row_gap` realizes the ideal
        // subtitle top. Compact mode also reserves the bottom minimum
        // padding so the tile grows to the compact height
        // (`2 * minVerticalPadding + titleHeight + subtitleHeight`,
        // `:1653-1655`) when that exceeds the tier minimum.
        let (align_self, margin, row_gap) = content_placement(text_offsets);
        // `Pickable::IGNORE`: a node without `Pickable` blocks lower
        // entities in Bevy's picking backend, so the column must not
        // take hover/press from the tile row (its texts already carry
        // `Pickable::IGNORE` through `spawn_text`).
        let mut content = child.spawn((
            Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                align_self,
                margin,
                row_gap,
                ..Node::default()
            },
            Pickable::IGNORE,
        ));
        let content_entity = content.id();
        let mut headline_entity: Option<Entity> = None;
        let mut supporting_entity: Option<Entity> = None;
        content.with_children(|column| {
            if let Some(headline) = headline {
                let text = if disabled {
                    spawn_text_tinted(
                        column,
                        theme,
                        headline,
                        disabled_content,
                        spec.headline_type_token(),
                    )
                } else {
                    spawn_text(
                        column,
                        theme,
                        headline,
                        text_token,
                        spec.headline_type_token(),
                    )
                };
                headline_entity = Some(text);
                column
                    .commands()
                    .entity(text)
                    .insert(Md3ListItemHeadlineText);
                if rtl {
                    // The title block hugs the start edge; in RTL that is
                    // the physical right (`list_tile.dart:1668-1685`).
                    column
                        .commands()
                        .entity(text)
                        .insert(TextLayout::justify(Justify::Right));
                }
            }
            if let Some(supporting) = supporting {
                let text = if disabled {
                    spawn_text_tinted(
                        column,
                        theme,
                        supporting,
                        disabled_content,
                        spec.supporting_type_token(),
                    )
                } else {
                    spawn_text(
                        column,
                        theme,
                        supporting,
                        supporting_token,
                        spec.supporting_type_token(),
                    )
                };
                supporting_entity = Some(text);
                column
                    .commands()
                    .entity(text)
                    .insert(Md3ListItemSupportingText);
                if rtl {
                    column
                        .commands()
                        .entity(text)
                        .insert(TextLayout::justify(Justify::Right));
                }
            }
        });
        if let (Some(headline_entity), Some(supporting_entity), Some(_)) =
            (headline_entity, supporting_entity, text_offsets)
        {
            content
                .commands()
                .entity(content_entity)
                .insert(Md3ListItemBaselineRefinement {
                    spec,
                    dense,
                    headline: headline_entity,
                    supporting: supporting_entity,
                    applied: None,
                });
        }
    }

    if let Some(slot) = trailing {
        // Flutter reserves `max(trailing.width + gap, 32)` from the title
        // to the end edge (`list_tile.dart:1601-1603`); with the flex gap
        // already counted, the slot's own floor is the reserve minus it.
        let trailing_min_width = (LIST_ITEM_MIN_TRAILING_RESERVE_DP - gap_dp).max(0.0);
        spawn_list_item_slot(
            child,
            theme,
            slot,
            trailing_min_width,
            slot_align_self(spec.title_alignment, spec.lines, target_height_dp),
            disabled,
            disabled_content,
            slot_token,
        );
    }
}

/// Spawns one leading/trailing slot container and its content.
///
/// The container carries the slot's minimum width (Flutter reserves
/// `max(minLeadingWidth, leading.width)` on the leading side,
/// `list_tile.dart:1597-1599`, and the trailing reserve on the other) and
/// the title-alignment placement; text slots paint in `labelSmall`
/// (`list_tile.dart:1840`) and icon slots as 24 dp glyphs.
#[allow(
    clippy::too_many_arguments,
    reason = "cohesive slot spawn; the resolved values travel together from Md3ListItem::spawn"
)]
fn spawn_list_item_slot(
    child: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    slot: Md3ListItemSlot,
    min_width_dp: f32,
    (align_self, margin): (AlignSelf, UiRect),
    disabled: bool,
    disabled_content: Color,
    slot_token: SemanticToken,
) {
    let mut container = child.spawn((
        Pickable::IGNORE,
        Node {
            min_width: Val::Px(min_width_dp),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            align_self,
            margin,
            ..Node::default()
        },
    ));
    let container_entity = container.id();
    container.with_children(|slot_child| match slot {
        Md3ListItemSlot::Text(text) => {
            let entity = if disabled {
                spawn_text_tinted(
                    slot_child,
                    theme,
                    text,
                    disabled_content,
                    TypeScaleToken::LabelSmall,
                )
            } else {
                spawn_text(
                    slot_child,
                    theme,
                    text,
                    // Slot colour: `onSurfaceVariant` in both states
                    // (see the `slot_token` note in `spawn`).
                    slot_token,
                    TypeScaleToken::LabelSmall,
                )
            };
            slot_child
                .commands()
                .entity(entity)
                .insert(Md3ListItemSlotText);
        }
        Md3ListItemSlot::Icon(icon) => {
            let color = if disabled {
                disabled_content
            } else {
                theme.color_scheme().color(slot_token)
            };
            let mut glyph = slot_child.spawn((
                Md3ButtonIcon { icon: icon.clone() },
                Text::new(material_symbol_glyph(&icon)),
                TextFont {
                    font_size: FontSize::Px(theme.scaled_sp(24.0)),
                    ..TextFont::default()
                },
                TextLayout::justify(Justify::Center),
                TextColor(color),
                Md3ListItemSlotText,
                Pickable::IGNORE,
            ));
            if !disabled {
                glyph.insert(ThemeTextColor::new(slot_token));
            }
        }
        Md3ListItemSlot::Entity(entity) => {
            // Reparent the host's pre-spawned subtree into the slot, the
            // same pattern toolbar FAB slots use for caller entities.
            slot_child
                .commands()
                .entity(entity)
                .insert(ChildOf(container_entity));
        }
    });
}

/// Re-solves a disabled list item's concrete content tint on a
/// theme change (the headline/supporting/slot inks paint the solved
/// 38 % directly, with no theme binding, and the solved alpha is
/// scheme-dependent). Gated on the theme change; writes only on
/// difference.
#[allow(
    clippy::redundant_pub_crate,
    reason = "registered by Md3ContainmentPlugin through the lists module's pub(crate) re-export"
)]
pub(crate) fn sync_list_item_disabled_system(
    theme: Option<bevy::ecs::system::Res<Md3Theme>>,
    parents: Query<&ChildOf>,
    disabled_roots: Query<(), bevy::ecs::query::With<Md3Disabled>>,
    mut texts: Query<
        (Entity, &mut TextColor, Option<&ThemeTextColor>),
        bevy::ecs::query::Or<(
            bevy::ecs::query::With<Md3ListItemHeadlineText>,
            bevy::ecs::query::With<Md3ListItemSupportingText>,
            bevy::ecs::query::With<Md3ListItemSlotText>,
        )>,
    >,
) {
    let Some(theme) = theme else {
        return;
    };
    if !theme.is_changed() {
        return;
    }
    let expected = disabled_color(&theme.color_scheme(), DISABLED_CONTENT_OPACITY);
    for (entity, mut color, binding) in &mut texts {
        if binding.is_some() || color.0 == expected {
            continue;
        }
        let mut cursor = entity;
        let mut under_disabled = false;
        for _ in 0..8 {
            if disabled_roots.contains(cursor) {
                under_disabled = true;
                break;
            }
            let Ok(parent) = parents.get(cursor) else {
                break;
            };
            cursor = parent.parent();
        }
        if under_disabled {
            color.0 = expected;
        }
    }
}
