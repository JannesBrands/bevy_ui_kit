//! Expansion tiles.
//!
//! This module defines `CupertinoExpansionTile`, a collapsible
//! list row with a tappable header, a rotating chevron and an
//! animated body. It also defines the tile's runtime state and
//! its header, body, content, chevron and text marker
//! components.
//!
//! Its step system advances every tile and mirrors the tile
//! state into the node tree.

use super::shared::{logical_node_size, scaled, step_timing};
use crate::components::actions::button_semantics;
use crate::components::content::CupertinoWidgetContent;
use crate::components::shared::{
    mirror_ui_rect, rtl_row_direction, spawn_icon_text, spawn_text_styled_with_size,
    spawn_text_styled_with_size_and_color,
};
use crate::foundations::colors::CupertinoColors;
use crate::foundations::icons::CupertinoIcon;
use crate::foundations::localization_scope::CupertinoLocalizationInputs;
use crate::foundations::theme::CupertinoThemeData;
use crate::u32_to_f32;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::query::With;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Rot2;
use bevy::text::{FontSize, FontWeight, Justify, LetterSpacing, TextFont, TextLayout};
use bevy::time::Time;
use bevy::ui::{
    AlignItems, BackgroundColor, ComputedNode, Display, FlexDirection, JustifyContent, Node,
    Overflow, UiRect, UiTransform, Val,
};
use bevy::ui_widgets::Button;
use bevy_ui_foundation::motion::ReducedMotionStyle;
use bevy_ui_foundation::{EasingCurve, SemanticsProperties, TickerGate, TimedCurve, UiOpacity};

// ---------------------------------------------------------------------------
// Expansion tiles
// ---------------------------------------------------------------------------

/// Expand/collapse duration of a Cupertino expansion tile.
pub const EXPANSION_TILE_DURATION_MS: u32 = 250;

/// Height of the expansion-tile header.
pub const EXPANSION_TILE_HEADER_HEIGHT_DP: f32 = 44.0;

/// Font size of the rotating chevron.
pub const EXPANSION_TILE_ICON_FONT_SIZE: f32 = 15.0;

/// Fraction of a full turn the chevron rotates while expanding.
pub const EXPANSION_TILE_CHEVRON_TURNS: f32 = 0.25;

/// How an expansion tile transitions its body (Flutter's
/// `ExpansionTileTransitionMode`, `cupertino/expansion_tile.dart`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoExpansionTileTransitionMode {
    /// The body stays fully extended and fades in/out (Flutter default).
    #[default]
    Fade,
    /// The body is height-clipped and scrolls under the header (Flutter's
    /// `scroll` mode, kept under the clip name this crate used before).
    Clip,
}

impl CupertinoExpansionTileTransitionMode {
    /// Every mode in stable order.
    pub const ALL: [Self; 2] = [Self::Fade, Self::Clip];

    /// Returns `true` for [`Self::Fade`].
    #[must_use]
    pub const fn is_fade(self) -> bool {
        matches!(self, Self::Fade)
    }

    /// Stable semantic name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Fade => "fade",
            Self::Clip => "clip",
        }
    }
}

/// Marker on the tappable header of an expansion tile.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoExpansionTileHeader {
    /// The expansion-tile root that owns the state.
    pub tile: Entity,
}

/// Marker on the clipped body wrapper of an expansion tile.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoExpansionTileBody;

/// Marker on the full-height inner content node of an expansion tile body.
///
/// WP-11/C51: the wrapper clips/animates height while this node
/// always lays out at the body's full measured height, mirroring
/// Flutter's `ClipRect` + `Align(heightFactor)` pair
/// (`widgets/expansible.dart:512-515`).
///
/// Its laid-out height is the pre-measurement the height
/// animation runs against.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoExpansionTileContent;

/// Marker on the rotating chevron of an expansion tile.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoExpansionTileChevron;

/// Marker on one body text row of an expansion tile.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoExpansionTileText {
    /// Zero-based row index.
    pub index: usize,
}

/// Entity references of one spawned expansion tile.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoExpansionTileParts {
    /// Tappable header row.
    pub header: Entity,
    /// Clipped body wrapper whose height is animated.
    pub body: Entity,
    /// Full-height inner content node inside the wrapper.
    pub content: Entity,
    /// Rotating chevron.
    pub chevron: Entity,
}

/// Runtime state of a spawned [`CupertinoExpansionTile`].
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoExpansionTileState {
    /// Whether the tile is expanded or expanding.
    pub expanded: bool,
    /// Eased `0.0..=1.0` height factor of the body.
    pub factor: TimedCurve,
    /// Duration of one expand or collapse transition in seconds.
    pub duration_secs: f32,
    /// Measured or configured body height in logical pixels.
    pub content_height_dp: f32,
    /// Body transition mode (fade by default, matching Flutter).
    pub transition_mode: CupertinoExpansionTileTransitionMode,
}

impl CupertinoExpansionTileState {
    /// Creates a settled state for a tile that starts expanded or collapsed.
    #[must_use]
    pub fn new(expanded: bool) -> Self {
        Self::with_duration(expanded, EXPANSION_TILE_DURATION_MS)
    }

    /// Creates a settled state with an explicit transition duration.
    #[must_use]
    pub fn with_duration(expanded: bool, duration_ms: u32) -> Self {
        let value = if expanded { 1.0 } else { 0.0 };
        let duration_secs = u32_to_f32(duration_ms) / 1000.0;
        Self {
            expanded,
            factor: TimedCurve::new(value, value, duration_secs, EasingCurve::EaseInOut),
            duration_secs,
            content_height_dp: 0.0,
            transition_mode: CupertinoExpansionTileTransitionMode::Fade,
        }
    }

    /// Creates a settled state with an explicit transition mode.
    #[must_use]
    pub fn with_transition_mode(
        expanded: bool,
        duration_ms: u32,
        transition_mode: CupertinoExpansionTileTransitionMode,
    ) -> Self {
        Self {
            transition_mode,
            ..Self::with_duration(expanded, duration_ms)
        }
    }

    /// Sets the body transition mode.
    #[must_use]
    pub const fn transition_mode(
        mut self,
        transition_mode: CupertinoExpansionTileTransitionMode,
    ) -> Self {
        self.transition_mode = transition_mode;
        self
    }

    /// Returns `true` while the tile is expanded or expanding.
    #[must_use]
    pub const fn is_expanded(self) -> bool {
        self.expanded
    }

    /// Current eased height factor in `0.0..=1.0`.
    #[must_use]
    pub fn height_factor(self) -> f32 {
        self.factor.value().clamp(0.0, 1.0)
    }

    /// Raw linear controller value of the current leg in
    /// `0.0..=1.0`.
    ///
    /// This is Flutter's `_animationController` value before the
    /// curve is applied (`widgets/expansible.dart:433-452`): the
    /// interpolation between the leg's endpoints at linear
    /// progress, without easing.
    #[must_use]
    pub fn raw_factor(self) -> f32 {
        let progress = self.factor.progress();
        (self.factor.to - self.factor.from)
            .mul_add(progress, self.factor.from)
            .clamp(0.0, 1.0)
    }

    /// Body opacity for the current transition mode.
    ///
    /// In fade mode this is the *raw* linear controller value
    /// (Flutter's `FadeTransition` reads the uncurved animation,
    /// `cupertino/expansion_tile.dart:211-245` — re-audit C-14);
    /// in clip mode the body is fully opaque. The height itself
    /// always follows the eased [`Self::height_factor`].
    #[must_use]
    pub fn body_opacity(self) -> f32 {
        if self.transition_mode.is_fade() {
            self.raw_factor()
        } else {
            1.0
        }
    }

    /// Current chevron rotation as a fraction of a full turn.
    #[must_use]
    pub fn chevron_turns(self) -> f32 {
        self.height_factor() * EXPANSION_TILE_CHEVRON_TURNS
    }

    /// Current chevron rotation.
    #[must_use]
    pub fn chevron_rotation(self) -> Rot2 {
        Rot2::radians(self.chevron_turns() * std::f32::consts::TAU)
    }

    /// Returns `true` while a transition is still in flight.
    #[must_use]
    pub fn is_animating(self) -> bool {
        (self.factor.value() - self.factor.to).abs() > 1e-4
    }

    /// Requests `expanded` and starts the matching transition.
    pub fn set_expanded(&mut self, expanded: bool) {
        if self.expanded == expanded {
            return;
        }
        self.expanded = expanded;
        self.factor.full_duration_secs = self.duration_secs.max(0.0);
        self.factor.curve = EasingCurve::EaseInOut;
        self.factor.set_target(if expanded { 1.0 } else { 0.0 });
    }

    /// Flips the expanded state.
    pub fn toggle(&mut self) {
        self.set_expanded(!self.expanded);
    }

    /// Expands the tile (the `ExpansibleController.expand` spelling
    /// hosts drive programmatically, WP-11/C51).
    pub fn expand(&mut self) {
        self.set_expanded(true);
    }

    /// Collapses the tile (the `ExpansibleController.collapse`
    /// spelling).
    pub fn collapse(&mut self) {
        self.set_expanded(false);
    }

    /// Advances the transition and reports whether the factor changed.
    #[must_use]
    pub fn advance(&mut self, dt_secs: f32, reduced_motion: bool) -> bool {
        self.factor.step(dt_secs, reduced_motion)
    }

    /// Accrues muted elapsed time without completing (WP-27-3/
    /// C-L16, ANIM-15): the factor's clock keeps running while the
    /// `TickerMode` gate is disabled; the step system suppresses
    /// every write for the tile until re-enabled.
    pub fn advance_muted(&mut self, dt_secs: f32, reduced_motion: bool) {
        self.factor
            .accrue_muted(dt_secs, reduced_motion, ReducedMotionStyle::Snap);
    }
}

impl Default for CupertinoExpansionTileState {
    fn default() -> Self {
        Self::new(false)
    }
}

/// Emitted when an expansion tile starts expanding or collapsing.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoExpansionChanged {
    /// The expansion-tile root entity.
    pub entity: Entity,
    /// The new expanded state.
    pub expanded: bool,
}

/// A collapsible `iOS` list row with an animated body and a rotating chevron.
///
/// Mirrors Flutter's framework `CupertinoExpansionTile`
/// (`cupertino/expansion_tile.dart:74`): a tappable `CupertinoListTile`
/// header (title + rotating chevron, `:176-191`) over the child body in
/// `fade`/`scroll` transition modes. The vendored Flutter gallery demos
/// the widget (`cupertino.dart:537`), as does the Bevy gallery
/// (`cupertino_extra.rs:236`); a kind difference against Flutter `Text`
/// leaves stems from the Flutter side not covering
/// `CupertinoExpansionTile` (it covers material `ExpansionTile` only),
/// not from this widget's structure.
#[derive(Debug, Clone, PartialEq)]
pub struct CupertinoExpansionTile {
    title: String,
    body: Vec<String>,
    body_entity: Option<Entity>,
    body_content: Option<CupertinoWidgetContent>,
    initially_expanded: bool,
    duration_ms: u32,
    content_height_dp: Option<f32>,
    transition_mode: CupertinoExpansionTileTransitionMode,
}

impl CupertinoExpansionTile {
    /// Creates a collapsed expansion tile with the given header title.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: Vec::new(),
            body_entity: None,
            body_content: None,
            initially_expanded: false,
            duration_ms: EXPANSION_TILE_DURATION_MS,
            content_height_dp: None,
            transition_mode: CupertinoExpansionTileTransitionMode::Fade,
        }
    }

    /// Appends one body text row.
    #[must_use]
    pub fn child(mut self, child: impl Into<String>) -> Self {
        self.body.push(child.into());
        self
    }

    /// Appends several body text rows.
    #[must_use]
    pub fn children<I, S>(mut self, children: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.body.extend(children.into_iter().map(Into::into));
        self
    }

    /// Places a pre-spawned entity as the body (Flutter's arbitrary
    /// `child` widget, `cupertino/expansion_tile.dart:104`;
    /// WP-11/C51). Takes precedence over the string rows, but not
    /// over [`Self::body_content`].
    #[must_use]
    pub const fn body_entity(mut self, entity: Entity) -> Self {
        self.body_entity = Some(entity);
        self
    }

    /// Sets arbitrary body content (WP-11/C51), taking precedence
    /// over [`Self::body_entity`] and the string rows.
    #[must_use]
    pub fn body_content(mut self, content: CupertinoWidgetContent) -> Self {
        self.body_content = Some(content);
        self
    }

    /// Sets the initial expanded state.
    #[must_use]
    pub const fn initially_expanded(mut self, initially_expanded: bool) -> Self {
        self.initially_expanded = initially_expanded;
        self
    }

    /// Overrides the expand/collapse duration in milliseconds.
    #[must_use]
    pub const fn duration_ms(mut self, duration_ms: u32) -> Self {
        self.duration_ms = duration_ms;
        self
    }

    /// Overrides the measured body height for headless hosts.
    #[must_use]
    pub const fn content_height(mut self, content_height_dp: f32) -> Self {
        self.content_height_dp = Some(content_height_dp);
        self
    }

    /// Returns the configured initial expanded state.
    #[must_use]
    pub const fn is_initially_expanded(&self) -> bool {
        self.initially_expanded
    }

    /// Sets how the body transitions (fade is Flutter's Cupertino default).
    #[must_use]
    pub const fn transition_mode(
        mut self,
        transition_mode: CupertinoExpansionTileTransitionMode,
    ) -> Self {
        self.transition_mode = transition_mode;
        self
    }

    /// Spawns the tile under `parent`.
    #[must_use]
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        let mut state = CupertinoExpansionTileState::with_transition_mode(
            self.initially_expanded,
            self.duration_ms,
            self.transition_mode,
        );
        state.content_height_dp = self.content_height_dp.unwrap_or(0.0).max(0.0);

        let root = commands
            .spawn((
                state,
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Stretch,
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();

        let header = commands
            .spawn((
                CupertinoExpansionTileHeader { tile: root },
                bevy_ui_foundation::TapSlopGuard,
                Button,
                TabIndex(0),
                button_semantics(Some(&self.title), false).expanded(self.initially_expanded),
                Node {
                    width: Val::Percent(100.0),
                    min_height: Val::Px(EXPANSION_TILE_HEADER_HEIGHT_DP),
                    // WP-11/C49: the header is a `CupertinoListTile`
                    // row (`cupertino/expansion_tile.dart:176-191`),
                    // so it follows the writing direction instead of
                    // a physical row — title and chevron swap sides
                    // in RTL, and the 20 start / 14 end padding
                    // mirrors with them.
                    flex_direction: rtl_row_direction(theme.direction),
                    align_items: AlignItems::Center,
                    padding: mirror_ui_rect(
                        UiRect::new(Val::Px(20.0), Val::Px(14.0), Val::ZERO, Val::ZERO),
                        theme.direction,
                    ),
                    ..Node::default()
                },
                BackgroundColor(Color::NONE),
                ChildOf(root),
            ))
            .id();
        commands
            .entity(header)
            .observe(on_expansion_header_activated);

        let title = spawn_text_styled_with_size(
            commands,
            header,
            &self.title,
            &theme.text_theme.text,
            theme,
            scaled(theme, theme.text_theme.text.font_size),
        );
        commands.entity(title).insert((
            Node {
                flex_grow: 1.0,
                ..Node::default()
            },
            // The header title is a `CupertinoListTile` title in
            // Flutter (`cupertino/expansion_tile.dart:172-180`), so it
            // resolves from `textTheme.textStyle` with -0.41 tracking
            // (`cupertino/list_tile.dart:276-285`).
            LetterSpacing::Px(theme.text_theme.text.letter_spacing),
        ));

        // Flutter wraps the chevron in a square box sized by the
        // ambient text font size, the 15 pt w900 icon centred inside
        // (`cupertino/expansion_tile.dart:147-155`). The rotating
        // entity is the square (parts.chevron); the icon rides inside.
        let chevron_square = theme.text_theme.text.font_size;
        // Flutter composes `RotationTransition` around an `Icon` whose
        // glyph flips in RTL (`expansion_tile.dart:147-155`): the
        // rotation stays clockwise, the thin `right_chevron` glyph
        // itself mirrors via the icon sync (WP-4/C-05, CUP-06) — no
        // negative-scale mirror transform.
        let chevron_transform = UiTransform::from_rotation(
            CupertinoExpansionTileState::new(self.initially_expanded).chevron_rotation(),
        );
        let chevron = commands
            .spawn((
                CupertinoExpansionTileChevron,
                chevron_transform,
                Node {
                    width: Val::Px(chevron_square),
                    height: Val::Px(chevron_square),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    flex_shrink: 0.0,
                    ..Node::default()
                },
                ChildOf(header),
            ))
            .id();
        // The icon size is a fixed `Icon` size in Flutter, not
        // text-scaled (`cupertino/expansion_tile.dart:147-155`,
        // re-audit C-38): 15 pt regardless of the text scaler.
        let chevron_icon = spawn_icon_text(
            commands,
            chevron,
            CupertinoIcon::RightChevron,
            EXPANSION_TILE_ICON_FONT_SIZE,
            CupertinoColors::ACTIVE_BLUE,
            theme,
        );
        commands.entity(chevron_icon).insert(TextFont {
            font_size: FontSize::Px(EXPANSION_TILE_ICON_FONT_SIZE),
            weight: FontWeight(900),
            ..TextFont::default()
        });

        let fade = self.transition_mode.is_fade();
        // WP-11/C51 + re-audit C-14: both modes run the same
        // in-flow height animation — the wrapper is height-clipped
        // to `fraction × contentHeight` while the inner content
        // node always lays out at full height (Flutter's
        // `ClipRect` + `Align(heightFactor)`,
        // `widgets/expansible.dart:512-515`). A collapsed tile
        // starts at `Px(0)` (still measuring, zero occupancy) and
        // only leaves the layout once its height is known; fade
        // mode additionally rides the raw linear opacity on the
        // wrapper. There is no first-frame jump: the measured
        // height is recorded before the first expand can run.
        let body = commands
            .spawn((
                CupertinoExpansionTileBody,
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    display: Display::Flex,
                    height: if self.initially_expanded {
                        Val::Auto
                    } else {
                        Val::Px(0.0)
                    },
                    overflow: Overflow::clip(),
                    ..Node::default()
                },
                UiOpacity(if self.initially_expanded || !fade {
                    1.0
                } else {
                    0.0
                }),
                ChildOf(root),
            ))
            .id();
        let content = commands
            .spawn((
                CupertinoExpansionTileContent,
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    ..Node::default()
                },
                ChildOf(body),
            ))
            .id();

        let body_text_color = theme
            .text_theme
            .text
            .color
            .unwrap_or(CupertinoColors::LABEL);
        if let Some(body_content) = &self.body_content {
            let _ = body_content.spawn_into_styled(
                commands,
                content,
                theme,
                &theme.text_theme.text,
                scaled(theme, theme.text_theme.text.font_size),
                body_text_color,
            );
        } else if let Some(entity) = self.body_entity {
            commands.entity(entity).insert(ChildOf(content));
        } else {
            for (index, row) in self.body.iter().enumerate() {
                let text = spawn_text_styled_with_size_and_color(
                    commands,
                    content,
                    row,
                    &theme.text_theme.text,
                    theme,
                    scaled(theme, theme.text_theme.text.font_size),
                    body_text_color,
                );
                commands.entity(text).insert((
                    CupertinoExpansionTileText { index },
                    Node {
                        padding: mirror_ui_rect(
                            UiRect::new(Val::Px(20.0), Val::Px(14.0), Val::Px(4.0), Val::Px(4.0)),
                            theme.direction,
                        ),
                        ..Node::default()
                    },
                    // Body rows bind the theme `text` style here; in
                    // Flutter they are ambient-defaulted children, and
                    // `CupertinoApp` installs `textTheme.textStyle`
                    // (-0.41, `cupertino/text_theme.dart:23`) as the
                    // ambient style (`cupertino/app.dart:597`).
                    LetterSpacing::Px(theme.text_theme.text.letter_spacing),
                ));
                if theme.direction.is_rtl() {
                    commands
                        .entity(text)
                        .insert(TextLayout::justify(Justify::Right));
                }
            }
        }

        commands.entity(root).insert(CupertinoExpansionTileParts {
            header,
            body,
            content,
            chevron,
        });

        root
    }
}

/// Observer: toggles the owning expansion tile when its header is activated.
fn on_expansion_header_activated(
    activate: On<bevy::ui_widgets::Activate>,
    headers: Query<&CupertinoExpansionTileHeader>,
    mut tiles: Query<&mut CupertinoExpansionTileState>,
    mut commands: Commands,
) {
    let Ok(header) = headers.get(activate.entity) else {
        return;
    };
    let Ok(mut state) = tiles.get_mut(header.tile) else {
        return;
    };
    state.toggle();
    let expanded = state.expanded;
    commands.trigger(CupertinoExpansionChanged {
        entity: header.tile,
        expanded,
    });
}

/// Advances every expansion tile and mirrors its state into the node tree
/// (body layout/opacity, chevron rotation, and the header's accessibility
/// `Expanded` flag plus its localized semantics hint).
#[allow(
    private_interfaces,
    reason = "the localization input bundle is a crate-private system-parameter detail"
)]
pub fn step_cupertino_expansion_tiles_system(
    time: Option<Res<Time>>,
    theme: Option<Res<CupertinoThemeData>>,
    localization_inputs: CupertinoLocalizationInputs,
    motion: Option<Res<bevy_ui_foundation::UiMotionConfig>>,
    mut tiles: Query<(
        Entity,
        &mut CupertinoExpansionTileState,
        &CupertinoExpansionTileParts,
    )>,
    mut bodies: Query<&mut Node, With<CupertinoExpansionTileBody>>,
    mut opacities: Query<&mut UiOpacity, With<CupertinoExpansionTileBody>>,
    mut chevrons: Query<&mut UiTransform, With<CupertinoExpansionTileChevron>>,
    mut headers: Query<&mut SemanticsProperties, With<CupertinoExpansionTileHeader>>,
    computed_nodes: Query<&ComputedNode>,
    ticker_gate: TickerGate,
) {
    let (dt, reduced_motion) = step_timing(time.as_deref(), theme.as_deref(), motion.as_deref());
    let settle_epsilon = 1e-4;

    for (entity, mut state, parts) in &mut tiles {
        // `TickerMode` gate (WP-27-3/C-L16, ANIM-15): accrue the
        // factor, write nothing (body, chevron, header semantics)
        // until re-enabled.
        if !ticker_gate.allows(entity) {
            state.advance_muted(dt, reduced_motion);
            continue;
        }
        let _ = state.advance(dt, reduced_motion);
        let factor = state.height_factor();

        // Post-layout height measurement (WP-11/C51, re-audit
        // C-14/C-38): the inner content node always lays out at
        // full height inside the clipped wrapper, so its logical
        // height is the body's full height in *every* state —
        // including the collapsed measuring state, which is what
        // kills the first-expand pop. An explicitly configured
        // `content_height_dp` is never overwritten; reset it to 0
        // to re-measure after content changes. The wrapper itself
        // is only a fallback source while it sits at `Auto`
        // (settled expanded), where its height equals the content.
        if state.content_height_dp <= 0.0 {
            if let Ok(computed) = computed_nodes.get(parts.content)
                && let Some(size) = logical_node_size(computed)
            {
                state.content_height_dp = size.y;
            } else if bodies
                .get(parts.body)
                .is_ok_and(|body| body.height == Val::Auto)
                && let Ok(computed) = computed_nodes.get(parts.body)
                && let Some(size) = logical_node_size(computed)
            {
                state.content_height_dp = size.y;
            }
        }

        if let Ok(mut body) = bodies.get_mut(parts.body) {
            // Both modes share the in-flow height animation
            // (Flutter `Align(heightFactor)` + `ClipRect`); fade
            // mode differs only in the wrapper opacity, which the
            // raw-factor pass below paints.
            if body.overflow != Overflow::clip() {
                body.overflow = Overflow::clip();
            }
            if factor <= settle_epsilon && !state.expanded {
                // Settled collapsed: zero height. Once the height
                // is measured the wrapper leaves the layout
                // entirely; before that it stays `Flex` at
                // `Px(0)` so the inner node can be measured.
                if body.height != Val::Px(0.0) {
                    body.height = Val::Px(0.0);
                }
                let display = if state.content_height_dp > 0.0 {
                    Display::None
                } else {
                    Display::Flex
                };
                if body.display != display {
                    body.display = display;
                }
            } else {
                if body.display != Display::Flex {
                    body.display = Display::Flex;
                }
                let height = if factor < 1.0 - settle_epsilon && state.content_height_dp > 0.0 {
                    Val::Px(state.content_height_dp * factor)
                } else {
                    Val::Auto
                };
                if body.height != height {
                    body.height = height;
                }
            }
        }

        if let Ok(mut opacity) = opacities.get_mut(parts.body) {
            let expected = state.body_opacity();
            if (opacity.0 - expected).abs() > f32::EPSILON {
                opacity.0 = expected;
            }
        }

        if let Ok(mut transform) = chevrons.get_mut(parts.chevron) {
            let rotation = state.chevron_rotation();
            if transform.rotation != rotation {
                transform.rotation = rotation;
            }
            // WP-4/C-05: the RTL glyph mirror is owned by the icon
            // sync (`RightChevron` ↔ `LeftChevron`); the wrapper keeps
            // its unit scale so flip and rotation compose exactly like
            // Flutter's glyph flip inside `RotationTransition`.
        }

        if let Ok(mut header) = headers.get_mut(parts.header) {
            if header.expanded != Some(state.expanded) {
                header.expanded = Some(state.expanded);
            }
            // Flutter composes the header semantics hint from the
            // state hint plus the tap-action hint
            // (`cupertino/expansion_tile.dart:179-181`, iOS/macOS
            // only there; `bevy_ui_cupertino` is the iOS surface and Bevy
            // has no Flutter target-platform source, so the hint is
            // always composed here). CUP-F09: the effective (scope-aware)
            // localizations feed the hint; written only on divergence.
            let hint = localization_inputs
                .resolve(entity)
                .expansion_tile_semantics_hint(state.expanded);
            if header.hint.as_deref() != Some(hint.as_str()) {
                header.hint = Some(hint);
            }
        }
    }
}
