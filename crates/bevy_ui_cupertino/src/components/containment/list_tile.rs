//! List tiles modelled on Flutter's `CupertinoListTile`.
use super::shared::{
    TRANSPARENT_FILL, scaled, solved_against_group_backdrop, spawn_horizontal_spacer,
    spawn_vertical_spacer, theme_color,
};
use crate::components::actions::button_semantics;
use crate::components::shared::{
    TextScaleInputs, effective_letter_spacing, effective_line_height, effective_text_style,
    mirror_ui_rect, project_text_font, rtl_row_direction, scaled_size_for_factor, spawn_icon_text,
    spawn_icon_text_themed, spawn_named_icon_text, spawn_text_styled_with_size_and_color,
    sync_text_style_decorations, write_font_size_if_changed, write_letter_spacing,
};
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::icons::{CupertinoIcon, CupertinoIconSpec};
use crate::foundations::theme::{CupertinoBgColor, CupertinoThemeData};
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::events::{PointerCancel, PointerDrag, PointerPress, PointerRelease};
use bevy::picking::pointer::PointerButton;
use bevy::text::{FontWeight, Justify, LetterSpacing, TextLayout};
use bevy::ui::{
    AlignItems, BackgroundColor, FlexDirection, InteractionDisabled, JustifyContent, Node, UiRect,
    Val,
};
use bevy::ui_widgets::Button;
use bevy_ui_foundation::{TapSlopGuard, TapSlopTracker, UiTextLimits, UiTextOverflow};

// ---------------------------------------------------------------------------
// List tiles
// ---------------------------------------------------------------------------

/// Edge length of a base list-tile leading slot.
pub const LIST_TILE_LEADING_SIZE_DP: f32 = 28.0;

/// Edge length of a notched list-tile leading slot.
pub const LIST_TILE_NOTCHED_LEADING_SIZE_DP: f32 = 30.0;

/// Minimum height of a base tile without a subtitle.
pub const LIST_TILE_MIN_HEIGHT_DP: f32 = 44.0;

/// Minimum height of a base tile with a subtitle.
pub const LIST_TILE_MIN_HEIGHT_WITH_SUBTITLE_DP: f32 = 48.0;

/// Minimum height of a notched tile with a leading widget.
pub const LIST_TILE_NOTCHED_MIN_HEIGHT_DP: f32 = 54.0;

/// Minimum height of a notched tile without a leading widget.
pub const LIST_TILE_NOTCHED_MIN_HEIGHT_WITHOUT_LEADING_DP: f32 = 50.0;

/// Horizontal gap between the leading widget and the title in a base tile.
pub const LIST_TILE_LEADING_TO_TITLE_DP: f32 = 16.0;

/// Horizontal gap between the leading widget and the title in a notched tile.
pub const LIST_TILE_NOTCHED_LEADING_TO_TITLE_DP: f32 = 12.0;

/// Gap between a title and its subtitle.
pub const LIST_TILE_TITLE_TO_SUBTITLE_DP: f32 = 3.0;

/// Gap between the additional info and the trailing widget.
pub const LIST_TILE_ADDITIONAL_INFO_TO_TRAILING_DP: f32 = 6.0;

/// Subtitle text size of a base tile.
pub const LIST_TILE_SUBTITLE_FONT_SIZE: f32 = 12.0;

/// Subtitle text size of a notched tile.
pub const LIST_TILE_NOTCHED_SUBTITLE_FONT_SIZE: f32 = 14.0;

/// Title text size of a notched tile with a subtitle and no leading widget.
pub const LIST_TILE_NOTCHED_TITLE_WITH_SUBTITLE_FONT_SIZE: f32 = 16.0;

/// Style of a [`CupertinoListTile`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoListTileVariant {
    /// Edge-to-edge tile, like `iOS` Settings.
    #[default]
    Base,
    /// Inset tile, like `iOS` Notes or Reminders.
    Notched,
}

impl CupertinoListTileVariant {
    /// Every variant in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Base, Self::Notched];

    /// Returns `true` for [`Self::Notched`].
    #[must_use]
    pub const fn is_notched(self) -> bool {
        matches!(self, Self::Notched)
    }
}

/// Role of a list-tile text node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoListTileTextRole {
    /// Primary title.
    Title,
    /// Secondary line below the title.
    Subtitle,
    /// Right-aligned information before the trailing widget.
    AdditionalInfo,
    /// Plain-text leading content (a lone icon glyph spawns as an
    /// icon instead and carries no text role).
    Leading,
}

/// Marker on a list-tile text node.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoListTileText {
    /// Which part of the tile this text renders.
    pub role: CupertinoListTileTextRole,
}

/// Marker on the leading slot of a list tile.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoListTileLeading;

/// Marker on the trailing chevron of a list tile.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoListTileChevron;

/// Marker on a host entity placed in a list tile's trailing slot via
/// [`CupertinoListTile::trailing_entity`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoListTileTrailing;

/// Minimum held-press duration before a tap-hold tile activates.
///
/// Flutter's `kLongPressTimeout` is 500 ms (`gestures/long_press.dart`):
/// this models the awaited-`onTap` hold of
/// Flutter's `CupertinoListTile` (`cupertino/list_tile.dart:378-388`),
/// where the pressed state stays until the tap future completes.
///
/// Deprecated since WP-11: activation is no longer duration-gated.
/// Flutter activates on tap-down and holds the pressed state until
/// the awaited `onTap` future completes
/// (`cupertino/list_tile.dart:375-388`); hosts now signal completion
/// with [`CupertinoListTileTapCompleted`] instead. The constant is
/// kept one minor version for hosts that referenced it.
#[deprecated(
    note = "tap-hold gating removed (WP-11); trigger CupertinoListTileTapCompleted when the tap work finishes"
)]
pub const LIST_TILE_TAP_HOLD_MIN_SECS: f32 = 0.5;

/// Runtime data of a spawned list tile.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct CupertinoListTileRoot {
    /// Tile style.
    pub variant: CupertinoListTileVariant,
    /// Whether the tile reacts to input.
    pub enabled: bool,
    /// Idle background.
    pub background: CupertinoDynamicColor,
    /// Background while the tile is pressed.
    pub background_activated: CupertinoDynamicColor,
    /// Whether the tile carries a tap handler (Flutter's nullable
    /// `onTap`, `cupertino/list_tile.dart:246`): only then does the
    /// tile spawn as a focusable `Button` (WP-11, C47).
    pub on_tap: bool,
    /// `true` from tap-down until the host triggers
    /// [`CupertinoListTileTapCompleted`] (or the gesture is
    /// cancelled) — Flutter's `_tapped` flag
    /// (`cupertino/list_tile.dart:272,378-388`).
    pub tap_pending: bool,
    /// Title line limit (Flutter lays the title out `maxLines: 1`
    /// with ellipsis, `cupertino/list_tile.dart:292-293`); `None`
    /// means unlimited. Enforced at spawn through the foundation
    /// `UiTextLimits` truncation (WP-11, C48).
    pub title_max_lines: Option<usize>,
    /// Stored subtitle line limit (Flutter: `maxLines: 1`).
    pub subtitle_max_lines: Option<usize>,
    /// Stored additional-info line limit (Flutter: `maxLines: 1`).
    pub additional_info_max_lines: Option<usize>,
    /// Resolved leading-slot edge length in logical pixels
    /// (the builder's `leading_size` override, else the variant
    /// default; Flutter `leadingSize`, `list_tile.dart:151,260-262`).
    pub leading_size: f32,
    /// Resolved horizontal gap between the leading widget and the
    /// title in logical pixels (Flutter `leadingToTitle`,
    /// `list_tile.dart:152,264-265`).
    pub leading_to_title: f32,
    /// Resolved content padding (the builder's `padding` override,
    /// else the variant default; Flutter `padding`,
    /// `list_tile.dart:150,257-258`).
    pub padding: UiRect,
}

/// Emitted when a list tile is activated.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoListTileActivated {
    /// The activated tile.
    pub entity: Entity,
}

/// Signals that the host's tap work for a list tile finished.
///
/// WP-11/C47: trigger it on the tile entity when the awaited
/// `onTap` future completes, and the tile leaves its pressed state
/// (`_tapped = false`, `cupertino/list_tile.dart:381-388`). Until
/// then the activated background stays painted across the release,
/// exactly like Flutter's `await widget.onTap!()`.
#[derive(EntityEvent, Debug, Clone, Copy, PartialEq, Eq)]
pub struct CupertinoListTileTapCompleted {
    /// The tile whose tap work completed.
    pub entity: Entity,
}

/// An `iOS`-style list tile.
#[derive(Debug, Clone, PartialEq)]
pub struct CupertinoListTile {
    variant: CupertinoListTileVariant,
    leading: Option<String>,
    leading_entity: Option<Entity>,
    title: String,
    subtitle: Option<String>,
    additional_info: Option<String>,
    trailing_chevron: bool,
    trailing_icon: Option<CupertinoIcon>,
    trailing_icon_spec: Option<CupertinoIconSpec>,
    leading_size_override: Option<f32>,
    leading_to_title_override: Option<f32>,
    padding_override: Option<UiRect>,
    trailing_entity: Option<Entity>,
    enabled: bool,
    background: Option<CupertinoDynamicColor>,
    background_activated: Option<CupertinoDynamicColor>,
    on_tap: bool,
    title_max_lines: Option<usize>,
    subtitle_max_lines: Option<usize>,
    additional_info_max_lines: Option<usize>,
}

impl CupertinoListTile {
    /// Creates an edge-to-edge tile with the given title.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            variant: CupertinoListTileVariant::Base,
            leading: None,
            leading_entity: None,
            title: title.into(),
            subtitle: None,
            additional_info: None,
            trailing_chevron: false,
            trailing_icon: None,
            trailing_icon_spec: None,
            leading_size_override: None,
            leading_to_title_override: None,
            padding_override: None,
            trailing_entity: None,
            enabled: true,
            background: None,
            background_activated: None,
            on_tap: false,
            // Flutter lays title, subtitle, and additional info out
            // with `maxLines: 1` (`cupertino/list_tile.dart:292,351,360`).
            title_max_lines: Some(1),
            subtitle_max_lines: Some(1),
            additional_info_max_lines: Some(1),
        }
    }

    /// Creates a notched (inset-grouped) tile with the given title.
    #[must_use]
    pub fn notched(title: impl Into<String>) -> Self {
        Self {
            variant: CupertinoListTileVariant::Notched,
            ..Self::new(title)
        }
    }

    /// Selects the tile style.
    #[must_use]
    pub const fn variant(mut self, variant: CupertinoListTileVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the leading widget content.
    #[must_use]
    pub fn leading(mut self, leading: impl Into<String>) -> Self {
        self.leading = Some(leading.into());
        self
    }

    /// Places a pre-spawned entity in the leading slot (Flutter's
    /// arbitrary `leading` widget), centred in the leading-size box.
    /// Takes precedence over [`Self::leading`].
    #[must_use]
    pub const fn leading_entity(mut self, entity: Entity) -> Self {
        self.leading_entity = Some(entity);
        self
    }

    /// Sets the leading-slot edge length in logical pixels
    /// (Flutter `leadingSize`, `cupertino/list_tile.dart:151,260-262`;
    /// default 28 dp base / 30 dp notched). Negative or non-finite
    /// values are ignored, keeping the variant default.
    #[must_use]
    pub const fn leading_size(mut self, leading_size_dp: f32) -> Self {
        if leading_size_dp >= 0.0 && leading_size_dp != f32::INFINITY {
            self.leading_size_override = Some(leading_size_dp);
        }
        self
    }

    /// Sets the horizontal gap between the leading widget and the
    /// title in logical pixels (Flutter `leadingToTitle`,
    /// `cupertino/list_tile.dart:152,264-265`; default 16 dp base /
    /// 12 dp notched). Negative or non-finite values are ignored,
    /// keeping the variant default.
    #[must_use]
    pub const fn leading_to_title(mut self, leading_to_title_dp: f32) -> Self {
        if leading_to_title_dp >= 0.0 && leading_to_title_dp != f32::INFINITY {
            self.leading_to_title_override = Some(leading_to_title_dp);
        }
        self
    }

    /// Overrides the content padding (Flutter `padding`,
    /// `cupertino/list_tile.dart:150,257-258`); unset keeps the
    /// variant default resolved by [`Self::resolved_padding`].
    #[must_use]
    pub const fn padding(mut self, padding: UiRect) -> Self {
        self.padding_override = Some(padding);
        self
    }

    /// Places a pre-spawned entity in the trailing slot (Flutter's
    /// arbitrary `trailing` widget). Takes precedence over
    /// [`Self::trailing_icon`] and [`Self::trailing_chevron`].
    #[must_use]
    pub const fn trailing_entity(mut self, entity: Entity) -> Self {
        self.trailing_entity = Some(entity);
        self
    }

    /// Marks the tile tappable (Flutter's non-null `onTap`,
    /// `cupertino/list_tile.dart:246,370-391`, WP-11/C47).
    ///
    /// ECS hosts observe [`CupertinoListTileActivated`] instead of storing a
    /// callback, so this flag is the spawn-time presence bit. With it, the tile
    /// spawns as a focusable `Button` that activates on tap-down and stays
    /// pressed until the host triggers [`CupertinoListTileTapCompleted`].
    /// Without it, the tile is a plain, unfocusable child (Flutter returns the
    /// bare child when `onTap == null`). Default `false`.
    #[must_use]
    pub const fn on_tap(mut self, on_tap: bool) -> Self {
        self.on_tap = on_tap;
        self
    }

    /// Returns `true` when the tile carries a tap handler.
    #[must_use]
    pub const fn has_on_tap(&self) -> bool {
        self.on_tap
    }

    /// Deprecated tap-hold alias: the 500 ms activation gate is
    /// removed (WP-11/C47); `true` now merely marks the tile
    /// tappable through [`Self::on_tap`], and `false` untaps it.
    /// Completion is signalled with
    /// [`CupertinoListTileTapCompleted`] instead of a duration.
    #[deprecated(
        note = "tap-hold gating removed (WP-11); use on_tap(true) and trigger CupertinoListTileTapCompleted when the tap work finishes"
    )]
    #[must_use]
    pub const fn tap_hold(mut self, tap_hold: bool) -> Self {
        self.on_tap = tap_hold;
        self
    }

    /// Sets the title line limit (Flutter default `1` with ellipsis;
    /// `0` means unlimited), enforced via foundation `UiTextLimits`
    /// at spawn (WP-11/C48).
    #[must_use]
    pub const fn title_max_lines(mut self, max_lines: usize) -> Self {
        self.title_max_lines = if max_lines > 0 { Some(max_lines) } else { None };
        self
    }

    /// Sets the subtitle line limit (Flutter default `1` with
    /// ellipsis; `0` means unlimited).
    #[must_use]
    pub const fn subtitle_max_lines(mut self, max_lines: usize) -> Self {
        self.subtitle_max_lines = if max_lines > 0 { Some(max_lines) } else { None };
        self
    }

    /// Sets the additional-info line limit (Flutter default `1`;
    /// `0` means unlimited).
    #[must_use]
    pub const fn additional_info_max_lines(mut self, max_lines: usize) -> Self {
        self.additional_info_max_lines = if max_lines > 0 { Some(max_lines) } else { None };
        self
    }

    /// Returns the stored title line limit.
    #[must_use]
    pub const fn stored_title_max_lines(&self) -> Option<usize> {
        self.title_max_lines
    }

    /// Returns the stored subtitle line limit.
    #[must_use]
    pub const fn stored_subtitle_max_lines(&self) -> Option<usize> {
        self.subtitle_max_lines
    }

    /// Returns the stored additional-info line limit.
    #[must_use]
    pub const fn stored_additional_info_max_lines(&self) -> Option<usize> {
        self.additional_info_max_lines
    }

    /// Returns `true` when the tile carries leading content (string
    /// or entity slot).
    #[must_use]
    pub const fn has_leading_slot(&self) -> bool {
        self.leading.is_some() || self.leading_entity.is_some()
    }

    /// Sets the subtitle below the title.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Sets the right-aligned additional information.
    #[must_use]
    pub fn additional_info(mut self, additional_info: impl Into<String>) -> Self {
        self.additional_info = Some(additional_info.into());
        self
    }

    /// Shows or hides the trailing disclosure chevron.
    #[must_use]
    pub const fn trailing_chevron(mut self, trailing_chevron: bool) -> Self {
        self.trailing_chevron = trailing_chevron;
        self
    }

    /// Shows `icon` in the trailing slot instead of the disclosure chevron.
    ///
    /// The icon takes precedence over [`Self::trailing_chevron`] and is painted
    /// in the label colour, like Flutter's plain `Icon` trailing widgets.
    /// Clears any [`Self::trailing_icon_spec`] (last setter wins).
    #[must_use]
    pub const fn trailing_icon(mut self, icon: CupertinoIcon) -> Self {
        self.trailing_icon = Some(icon);
        self.trailing_icon_spec = None;
        self
    }

    /// Shows the catalog icon `spec` in the trailing slot (CUPF-01).
    ///
    /// A [`CupertinoIconSpec::Typed`] paints like [`Self::trailing_icon`]; a
    /// [`CupertinoIconSpec::Named`] paints through the named-icon spawn path, so
    /// any of the 1,322 Flutter `CupertinoIcons` names (e.g. `"umbrella_fill"`)
    /// can be a trailing widget.
    ///
    /// The spec takes precedence over [`Self::trailing_chevron`] and is cleared
    /// by [`Self::trailing_icon`] (last setter wins).
    #[must_use]
    pub const fn trailing_icon_spec(mut self, spec: CupertinoIconSpec) -> Self {
        self.trailing_icon_spec = Some(spec);
        self
    }

    /// Shows the catalog icon named `name` in the trailing slot
    /// (CUPF-01 shorthand for
    /// `trailing_icon_spec(CupertinoIconSpec::from_name(name)?)`);
    /// unknown names keep the previous trailing configuration.
    #[must_use]
    pub fn trailing_icon_name(mut self, name: &'static str) -> Self {
        if let Some(spec) = CupertinoIconSpec::from_catalog_name(name) {
            self.trailing_icon_spec = Some(spec);
        }
        self
    }

    /// Enables or disables the tile.
    #[must_use]
    pub const fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Overrides the idle background.
    #[must_use]
    pub const fn background(mut self, background: CupertinoDynamicColor) -> Self {
        self.background = Some(background);
        self
    }

    /// Overrides the pressed background.
    #[must_use]
    pub const fn background_activated(
        mut self,
        background_activated: CupertinoDynamicColor,
    ) -> Self {
        self.background_activated = Some(background_activated);
        self
    }

    /// Returns the tile style.
    #[must_use]
    pub const fn tile_variant(&self) -> CupertinoListTileVariant {
        self.variant
    }

    /// Resolved minimum height in logical pixels.
    #[must_use]
    pub const fn min_height(&self) -> f32 {
        match self.variant {
            CupertinoListTileVariant::Base => {
                if self.subtitle.is_some() {
                    LIST_TILE_MIN_HEIGHT_WITH_SUBTITLE_DP
                } else {
                    LIST_TILE_MIN_HEIGHT_DP
                }
            }
            CupertinoListTileVariant::Notched => {
                if self.has_leading_slot() {
                    LIST_TILE_NOTCHED_MIN_HEIGHT_DP
                } else {
                    LIST_TILE_NOTCHED_MIN_HEIGHT_WITHOUT_LEADING_DP
                }
            }
        }
    }

    /// Resolved edge length of the leading slot: the
    /// [`Self::leading_size`] override when set, else the variant
    /// default.
    #[must_use]
    pub const fn resolved_leading_size(&self) -> f32 {
        match self.leading_size_override {
            Some(size) => size,
            None => match self.variant {
                CupertinoListTileVariant::Base => LIST_TILE_LEADING_SIZE_DP,
                CupertinoListTileVariant::Notched => LIST_TILE_NOTCHED_LEADING_SIZE_DP,
            },
        }
    }

    /// Resolved gap between the leading widget and the title: the
    /// [`Self::leading_to_title`] override when set, else the
    /// variant default.
    #[must_use]
    pub const fn resolved_leading_to_title(&self) -> f32 {
        match self.leading_to_title_override {
            Some(gap) => gap,
            None => match self.variant {
                CupertinoListTileVariant::Base => LIST_TILE_LEADING_TO_TITLE_DP,
                CupertinoListTileVariant::Notched => LIST_TILE_NOTCHED_LEADING_TO_TITLE_DP,
            },
        }
    }

    /// Resolves the content padding: the [`Self::padding`] override
    /// when set, else the variant default.
    #[must_use]
    pub const fn resolved_padding(&self) -> UiRect {
        if let Some(padding) = self.padding_override {
            return padding;
        }
        match self.variant {
            CupertinoListTileVariant::Base => {
                UiRect::new(Val::Px(20.0), Val::Px(14.0), Val::ZERO, Val::ZERO)
            }
            CupertinoListTileVariant::Notched if self.has_leading_slot() => {
                UiRect::axes(Val::Px(14.0), Val::ZERO)
            }
            CupertinoListTileVariant::Notched => {
                UiRect::new(Val::Px(28.0), Val::Px(14.0), Val::Px(10.0), Val::Px(10.0))
            }
        }
    }

    /// Title font size before text scaling.
    #[must_use]
    pub const fn title_font_size(&self, theme: &CupertinoThemeData) -> f32 {
        if self.variant.is_notched() && self.subtitle.is_some() && !self.has_leading_slot() {
            LIST_TILE_NOTCHED_TITLE_WITH_SUBTITLE_FONT_SIZE
        } else {
            theme.text_theme.text.font_size
        }
    }

    /// Title font weight.
    #[must_use]
    pub const fn title_font_weight(&self) -> FontWeight {
        if self.variant.is_notched() && self.subtitle.is_some() {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        }
    }

    /// Subtitle font size before text scaling.
    #[must_use]
    pub const fn subtitle_font_size(&self) -> f32 {
        match self.variant {
            CupertinoListTileVariant::Base => LIST_TILE_SUBTITLE_FONT_SIZE,
            CupertinoListTileVariant::Notched => LIST_TILE_NOTCHED_SUBTITLE_FONT_SIZE,
        }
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
        let background = self.background.unwrap_or(TRANSPARENT_FILL);
        let background_activated = self
            .background_activated
            .unwrap_or(CupertinoColors::SYSTEM_GREY4);
        // Tile texts sit on the grouped-rows surface (the tile
        // background is transparent at rest): the theme-default text
        // colours are exact-solved against it so their blends land on
        // Flutter's sRGB blends there (the translucent
        // `secondaryLabel` otherwise paints far too light in linear
        // blending). Opaque colours pass through unchanged.
        let title_color = solved_against_group_backdrop(
            &theme
                .text_theme
                .text
                .color
                .unwrap_or(CupertinoColors::LABEL),
            true,
        );
        let secondary_color =
            solved_against_group_backdrop(&CupertinoColors::SECONDARY_LABEL, true);

        let mut tile = commands.spawn((
            CupertinoListTileRoot {
                variant: self.variant,
                enabled: self.enabled,
                background,
                background_activated,
                on_tap: self.on_tap,
                tap_pending: false,
                title_max_lines: self.title_max_lines,
                subtitle_max_lines: self.subtitle_max_lines,
                additional_info_max_lines: self.additional_info_max_lines,
                leading_size: self.resolved_leading_size(),
                leading_to_title: self.resolved_leading_to_title(),
                padding: self.resolved_padding(),
            },
            Node {
                width: Val::Percent(100.0),
                min_height: Val::Px(self.min_height()),
                // RTL spawn: leading/title/trailing order mirrors and
                // the asymmetric start/end paddings swap physical sides.
                flex_direction: rtl_row_direction(theme.direction),
                align_items: AlignItems::Center,
                padding: mirror_ui_rect(self.resolved_padding(), theme.direction),
                ..Node::default()
            },
            CupertinoBgColor(background),
            BackgroundColor(theme.resolved_color(&background)),
            TapSlopGuard,
            TapSlopTracker::default(),
            ChildOf(parent),
        ));
        // WP-11/C47: only a tile with a tap handler is a focusable
        // button (Flutter returns the bare child when `onTap` is
        // null, `cupertino/list_tile.dart:370-373`); a disabled tile
        // keeps its disabled button semantics.
        let interactive = self.enabled && self.on_tap;
        if interactive {
            tile.insert((
                Button,
                TabIndex(0),
                button_semantics(Some(&self.title), false),
            ));
        } else if !self.enabled {
            tile.insert((
                InteractionDisabled,
                button_semantics(Some(&self.title), true),
            ));
        }
        let tile_entity = tile.id();

        if interactive {
            commands.entity(tile_entity).observe(on_list_tile_activated);
            commands
                .entity(tile_entity)
                .observe(on_list_tile_pointer_press);
            commands
                .entity(tile_entity)
                .observe(on_list_tile_pointer_release);
            commands
                .entity(tile_entity)
                .observe(on_list_tile_pointer_cancel);
            commands
                .entity(tile_entity)
                .observe(on_list_tile_pointer_drag);
            commands
                .entity(tile_entity)
                .observe(on_list_tile_tap_completed);
        }

        if self.leading.is_some() || self.leading_entity.is_some() {
            let leading_size = self.resolved_leading_size();
            let leading_box = commands
                .spawn((
                    CupertinoListTileLeading,
                    Node {
                        width: Val::Px(leading_size),
                        height: Val::Px(leading_size),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        flex_shrink: 0.0,
                        ..Node::default()
                    },
                    ChildOf(tile_entity),
                ))
                .id();
            if let Some(entity) = self.leading_entity {
                // Entity slot (Flutter's arbitrary leading widget):
                // host entity centred in the leading-size box.
                commands.entity(entity).insert(ChildOf(leading_box));
            } else if let Some(leading) = &self.leading {
                // A lone CupertinoIcons glyph passed as the leading
                // string is an icon, not text: Flutter's `Icon` widget
                // resolves its size from the ambient `IconTheme` with
                // a 24 dp fallback (`widgets/icon.dart:267-274`) and
                // its colour from the theme (`cupertino/theme.dart`
                // installs `IconThemeData(color: primaryColor)`), so
                // the themed icon spawn paints it at that size and
                // colour instead of the title text metrics.
                if let Some(icon) = CupertinoIcon::from_glyph(leading) {
                    let _ = spawn_icon_text_themed(commands, leading_box, icon, 24.0, theme);
                } else {
                    let leading_text = spawn_text_styled_with_size_and_color(
                        commands,
                        leading_box,
                        leading,
                        &theme.text_theme.text,
                        theme,
                        scaled(theme, theme.text_theme.text.font_size),
                        title_color,
                    );
                    // The leading string binds the theme `text` style
                    // (size above); its tracking (-0.41,
                    // `cupertino/text_theme.dart:23`) rides along.
                    commands.entity(leading_text).insert((
                        CupertinoListTileText {
                            role: CupertinoListTileTextRole::Leading,
                        },
                        LetterSpacing::Px(theme.text_theme.text.letter_spacing),
                    ));
                }
            }
            let _ =
                spawn_horizontal_spacer(commands, tile_entity, self.resolved_leading_to_title());
        }

        let title_column = commands
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.0,
                    // WP-11/C48: the column may shrink below its
                    // content width so the truncated texts can ellipsize
                    // instead of overflowing the tile.
                    min_width: Val::Px(0.0),
                    // Flutter lays the title column out `spaceBetween`
                    // (`cupertino/list_tile.dart:341`): title and
                    // subtitle spread to the tile's full height.
                    justify_content: JustifyContent::SpaceBetween,
                    ..Node::default()
                },
                ChildOf(tile_entity),
            ))
            .id();

        // WP-26-5/CUP-F01: the title binds the theme `text` style
        // with this tile's weight merge (`title_font_weight`).
        let mut title_style = theme.text_theme.text.clone();
        title_style.font_weight = self.title_font_weight().0;
        let title_text_entity = spawn_text_styled_with_size_and_color(
            commands,
            title_column,
            &self.title,
            &title_style,
            theme,
            scaled(theme, self.title_font_size(theme)),
            title_color,
        );
        commands.entity(title_text_entity).insert((
            CupertinoListTileText {
                role: CupertinoListTileTextRole::Title,
            },
            // Title resolves from `textTheme.textStyle` (weight/size
            // merges aside, `cupertino/list_tile.dart:276-292`); its
            // tracking is -0.41 (`cupertino/text_theme.dart:23`).
            LetterSpacing::Px(theme.text_theme.text.letter_spacing),
        ));
        apply_list_tile_truncation(commands, title_text_entity, self.title_max_lines);

        if let Some(subtitle) = &self.subtitle {
            let _ = spawn_vertical_spacer(commands, title_column, LIST_TILE_TITLE_TO_SUBTITLE_DP);
            let subtitle = spawn_text_styled_with_size_and_color(
                commands,
                title_column,
                subtitle,
                &theme.text_theme.text,
                theme,
                scaled(theme, self.subtitle_font_size()),
                secondary_color,
            );
            commands.entity(subtitle).insert((
                CupertinoListTileText {
                    role: CupertinoListTileTextRole::Subtitle,
                },
                // Subtitle is `coloredStyle` (the theme `textStyle`
                // recoloured, size merged) — same -0.41 tracking
                // (`cupertino/list_tile.dart:277-279,347-353`).
                LetterSpacing::Px(theme.text_theme.text.letter_spacing),
            ));
            apply_list_tile_truncation(commands, subtitle, self.subtitle_max_lines);
        }

        if let Some(additional_info) = &self.additional_info {
            let text = spawn_text_styled_with_size_and_color(
                commands,
                tile_entity,
                additional_info,
                &theme.text_theme.text,
                theme,
                scaled(theme, theme.text_theme.text.font_size),
                secondary_color,
            );
            commands.entity(text).insert((
                CupertinoListTileText {
                    role: CupertinoListTileTextRole::AdditionalInfo,
                },
                // Additional info uses `coloredStyle` wholesale
                // (`cupertino/list_tile.dart:360`) — same -0.41 tracking.
                LetterSpacing::Px(theme.text_theme.text.letter_spacing),
            ));
            apply_list_tile_truncation(commands, text, self.additional_info_max_lines);
            if self.trailing_chevron
                || self.trailing_icon.is_some()
                || self.trailing_icon_spec.is_some()
                || self.trailing_entity.is_some()
            {
                let _ = spawn_horizontal_spacer(
                    commands,
                    tile_entity,
                    LIST_TILE_ADDITIONAL_INFO_TO_TRAILING_DP,
                );
            }
        }

        if let Some(entity) = self.trailing_entity {
            // Entity slot takes precedence over icon/chevron slots.
            commands
                .entity(entity)
                .insert((CupertinoListTileTrailing, ChildOf(tile_entity)));
        } else if let Some(spec) = self.trailing_icon_spec {
            // CUPF-01: a typed spec paints on the typed icon path
            // (with RTL mirroring and the semantic glyph binding); a
            // catalog-named spec paints on the named path
            // (`UiIconMarker`, registry-resolved glyph, no mirroring).
            match spec.typed_icon() {
                Some(icon) => {
                    let _ = spawn_icon_text(
                        commands,
                        tile_entity,
                        icon,
                        scaled(theme, theme.text_theme.text.font_size),
                        CupertinoColors::LABEL,
                        theme,
                    );
                }
                None => {
                    let _ = spawn_named_icon_text(
                        commands,
                        tile_entity,
                        spec.name().unwrap_or_default(),
                        scaled(theme, theme.text_theme.text.font_size),
                        CupertinoColors::LABEL,
                        theme,
                    );
                }
            }
        } else {
            match (self.trailing_icon, self.trailing_chevron) {
                (Some(icon), _) => {
                    let _ = spawn_icon_text(
                        commands,
                        tile_entity,
                        icon,
                        scaled(theme, theme.text_theme.text.font_size),
                        CupertinoColors::LABEL,
                        theme,
                    );
                }
                (None, true) => {
                    // Flutter's disclosure glyph is the thin
                    // `right_chevron` (`list_tile.dart:407-411`), whose
                    // `matchTextDirection` flip the icon sync applies
                    // at runtime in RTL — no spawn-time mirror transform
                    // (WP-4/C-05, CUP-06).
                    let chevron = spawn_icon_text(
                        commands,
                        tile_entity,
                        CupertinoIcon::RightChevron,
                        scaled(theme, theme.text_theme.text.font_size),
                        solved_against_group_backdrop(&CupertinoColors::SYSTEM_GREY2, true),
                        theme,
                    );
                    // Flutter's chevron is an `Icon` (size = the text
                    // style's font size, `cupertino/list_tile.dart:407-411`):
                    // a square box of that size with the glyph centred
                    // in it, not a tight text box ending at the tile's
                    // padding edge.
                    commands.entity(chevron).insert((
                        CupertinoListTileChevron,
                        TextLayout::justify(Justify::Center),
                        Node {
                            width: Val::Px(scaled(theme, theme.text_theme.text.font_size)),
                            flex_shrink: 0.0,
                            ..Node::default()
                        },
                    ));
                }
                (None, false) => {}
            }
        }

        tile_entity
    }
}

/// The tile root governing `entity` (itself, its column, or its leading
/// box all walk up to the tile) and its variant, read-only.
fn list_tile_root_of(
    entity: Entity,
    parents: &Query<&ChildOf>,
    roots: &Query<&CupertinoListTileRoot>,
) -> Option<(Entity, CupertinoListTileVariant)> {
    let mut current = entity;
    loop {
        if let Ok(root) = roots.get(current) {
            return Some((current, root.variant));
        }
        current = parents.get(current).ok().map(ChildOf::parent)?;
    }
}

/// Whether the tile at `tile` carries a leading slot, read from its
/// children (the laid-out subtree is the spawn record).
fn list_tile_has_leading(
    tile: Entity,
    children: &Query<&bevy::ecs::hierarchy::Children>,
    leading: &Query<&CupertinoListTileLeading>,
) -> bool {
    children
        .get(tile)
        .is_ok_and(|children| children.iter().any(|child| leading.get(*child).is_ok()))
}

/// Whether the title column holding `title` also carries a subtitle
/// text, read from the column's children.
fn list_tile_title_has_subtitle(
    title: Entity,
    parents: &Query<&ChildOf>,
    children: &Query<&bevy::ecs::hierarchy::Children>,
    texts: &Query<&CupertinoListTileText>,
) -> bool {
    let Ok(column) = parents.get(title).map(ChildOf::parent) else {
        return false;
    };
    children.get(column).is_ok_and(|children| {
        children.iter().any(|child| {
            texts
                .get(*child)
                .is_ok_and(|text| text.role == CupertinoListTileTextRole::Subtitle)
        })
    })
}

/// Live text scaling for list-tile texts: projects the effective
/// (scoped) theme `text` style — registry font, weight, tracking,
/// slant/features/variations, decorations — onto every tile text,
/// with the role merges Flutter applies (`cupertino/list_tile.dart`:
/// the notched semibold title when a subtitle is present, the 16 pt
/// notched title size only without a leading widget, the 12/14 pt
/// subtitles). Spawn uses the ambient font because a spawn-time
/// builder has no registry access; this gated pass is what binds the
/// registered family. Idle frames return unless a scale input
/// (theme, media query, subtree scaler, scope, or the registry
/// itself) changed or was removed.
pub(super) fn sync_cupertino_list_tile_fonts_system(
    theme: Res<CupertinoThemeData>,
    registry: Option<Res<CupertinoFontRegistry>>,
    mut scale_inputs: TextScaleInputs<'_, '_>,
    added_texts: Query<(), bevy::ecs::query::Added<CupertinoListTileText>>,
    mut texts: Query<
        (
            Entity,
            &CupertinoListTileText,
            &mut bevy::text::TextFont,
            Option<&mut LetterSpacing>,
            Option<&mut crate::foundations::theme::CupertinoTextColor>,
            Option<&mut bevy::text::TextColor>,
        ),
        bevy::ecs::query::With<CupertinoListTileText>,
    >,
    roots: Query<&CupertinoListTileRoot>,
    parents: Query<&ChildOf>,
    children: Query<&bevy::ecs::hierarchy::Children>,
    leading_slots: Query<&CupertinoListTileLeading>,
    text_roles: Query<&CupertinoListTileText>,
    mut commands: Commands,
) {
    let dirty = scale_inputs.dirty(theme.is_changed(), Some(theme.effective_text_scale()));
    let registry_changed = registry.as_ref().is_some_and(DetectChanges::is_changed);
    // A freshly spawned tile text dues the pass even when no scale
    // input changed since startup (the spawn itself carries no
    // registry access, so the first pass is what binds the font).
    let text_added = added_texts.iter().next().is_some();
    if !dirty && !registry_changed && !text_added {
        return;
    }
    let registry = registry.as_deref();
    let bold_text = scale_inputs.bold_text();
    let letter_override = scale_inputs.letter_spacing_override();
    let line_override = scale_inputs.line_height_override();
    for (entity, marker, mut font, mut spacing, mut binding, mut color) in &mut texts {
        let Some((tile, variant)) = list_tile_root_of(entity, &parents, &roots) else {
            continue;
        };
        let resolved = scale_inputs.factor(entity, &theme);
        let scoped_theme = scale_inputs.theme_for(entity, &theme);
        let mut style = scoped_theme.text_theme.text.clone();
        let authored_size = match marker.role {
            CupertinoListTileTextRole::Title => {
                let has_subtitle =
                    list_tile_title_has_subtitle(entity, &parents, &children, &text_roles);
                let notched_with_subtitle = variant.is_notched() && has_subtitle;
                if notched_with_subtitle {
                    style.font_weight = FontWeight::SEMIBOLD.0;
                }
                let has_leading = list_tile_has_leading(tile, &children, &leading_slots);
                if notched_with_subtitle && !has_leading {
                    LIST_TILE_NOTCHED_TITLE_WITH_SUBTITLE_FONT_SIZE
                } else {
                    style.font_size
                }
            }
            CupertinoListTileTextRole::Subtitle => match variant {
                CupertinoListTileVariant::Base => LIST_TILE_SUBTITLE_FONT_SIZE,
                CupertinoListTileVariant::Notched => LIST_TILE_NOTCHED_SUBTITLE_FONT_SIZE,
            },
            CupertinoListTileTextRole::AdditionalInfo | CupertinoListTileTextRole::Leading => {
                style.font_size
            }
        };
        let style = effective_text_style(&style, &scoped_theme);
        let size = scaled_size_for_factor(authored_size, resolved);
        write_font_size_if_changed(&mut font, size);
        project_text_font(font.reborrow(), &style, bold_text, registry, None);
        let tracking = LetterSpacing::Px(effective_letter_spacing(&style, letter_override));
        write_letter_spacing(&mut commands, entity, spacing.as_mut(), tracking);
        if let (Some(binding), Some(color)) = (binding.as_deref_mut(), color.as_deref_mut()) {
            let resolved_color = scoped_theme.resolved_color(&binding.0);
            if color.0 != resolved_color {
                color.0 = resolved_color;
            }
        }
        let line_height = effective_line_height(&style, line_override);
        sync_text_style_decorations(&mut commands, entity, &style, &scoped_theme, line_height);
    }
}

/// Applies the foundation truncation contract to one tile text (WP-11, C48).
///
/// Sets `flex_shrink: 1` so the text can yield inside its flex slot, plus
/// `UiTextLimits { max_lines, Ellipsis }` when the slot is limited (Flutter
/// `maxLines: 1, overflow: ellipsis`, `cupertino/list_tile.dart:292-293,351-353`).
/// The foundation limits system rewrites the text once layout shapes it.
fn apply_list_tile_truncation(commands: &mut Commands, entity: Entity, max_lines: Option<usize>) {
    let mut entity_cmd = commands.entity(entity);
    entity_cmd.insert(Node {
        flex_shrink: 1.0,
        ..Node::default()
    });
    if let Some(max_lines) = max_lines {
        entity_cmd.insert(UiTextLimits {
            max_lines: Some(max_lines),
            overflow: UiTextOverflow::Ellipsis,
        });
    }
}

/// Observer: a list tile reports its semantic activation. Every
/// activation path (pointer release through Bevy `Button`, keyboard,
/// semantics) reaches this observer ungated (WP-11, C47): Flutter
/// has no duration gate — the pressed *state* is what persists,
/// from tap-down until the host's tap work completes.
fn on_list_tile_activated(activate: On<bevy::ui_widgets::Activate>, mut commands: Commands) {
    commands.trigger(CupertinoListTileActivated {
        entity: activate.entity,
    });
}

/// Paints the idle background/binding of `entity` (shared by the
/// cancel and tap-completed observers).
fn restore_list_tile_idle(
    entity: Entity,
    idle: CupertinoDynamicColor,
    theme: Option<&CupertinoThemeData>,
    backgrounds: &mut Query<&mut BackgroundColor>,
    bindings: &mut Query<&mut CupertinoBgColor>,
) {
    let color = theme_color(theme, &idle);
    if let Ok(mut background) = backgrounds.get_mut(entity) {
        background.0 = color;
    }
    if let Ok(mut binding) = bindings.get_mut(entity) {
        *binding = CupertinoBgColor(idle);
    }
}

/// Observer: pressing a list tile shows the activated background
/// immediately (Flutter `onTapDown`, `cupertino/list_tile.dart:375`)
/// and enters the pending state until tap completion or cancel.
fn on_list_tile_pointer_press(
    mut press: On<PointerPress>,
    mut tiles: Query<&mut CupertinoListTileRoot>,
    theme: Option<Res<CupertinoThemeData>>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut bindings: Query<&mut CupertinoBgColor>,
) {
    let Ok(mut tile_state) = tiles.get_mut(press.entity) else {
        return;
    };
    if !tile_state.enabled || !tile_state.on_tap {
        return;
    }
    tile_state.tap_pending = true;
    let activated = tile_state.background_activated;
    press.propagate(false);
    let color = theme_color(theme.as_deref(), &activated);
    if let Ok(mut background) = backgrounds.get_mut(press.entity) {
        background.0 = color;
    }
    if let Ok(mut binding) = bindings.get_mut(press.entity) {
        *binding = CupertinoBgColor(activated);
    }
}

/// Observer: releasing a list tile deliberately does *not* restore the idle
/// background (WP-11, C47).
///
/// Flutter's `_tapped` stays true while `await widget.onTap!()` runs, i.e.
/// across the release, until the host triggers [`CupertinoListTileTapCompleted`]
/// or the gesture is cancelled (`onTapCancel` resets immediately,
/// `cupertino/list_tile.dart:378-380`). The release is still swallowed so the
/// tap does not leak to ancestors.
fn on_list_tile_pointer_release(
    mut release: On<PointerRelease>,
    tiles: Query<&CupertinoListTileRoot>,
) {
    let Ok(tile) = tiles.get(release.entity) else {
        return;
    };
    if !tile.enabled || !tile.on_tap {
        return;
    }
    release.propagate(false);
}

/// Observer: a cancelled gesture resets the pending press and the
/// activated background (Flutter `onTapCancel`), so the tile never
/// sticks grey (WP-11, C47).
fn on_list_tile_pointer_cancel(
    mut cancel: On<PointerCancel>,
    mut tiles: Query<&mut CupertinoListTileRoot>,
    theme: Option<Res<CupertinoThemeData>>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut bindings: Query<&mut CupertinoBgColor>,
) {
    let Ok(mut tile) = tiles.get_mut(cancel.entity) else {
        return;
    };
    if !tile.enabled || !tile.on_tap {
        return;
    }
    let idle = tile.background;
    tile.tap_pending = false;
    cancel.propagate(false);
    restore_list_tile_idle(
        cancel.entity,
        idle,
        theme.as_deref(),
        &mut backgrounds,
        &mut bindings,
    );
}

/// Observer: a press that travelled past the tap slop (#386) leaves
/// the pending pressed state immediately, like Flutter's `onTapCancel`
/// (`cupertino/list_tile.dart:378-380`).
fn on_list_tile_pointer_drag(
    drag: On<PointerDrag>,
    trackers: Query<&TapSlopTracker>,
    mut tiles: Query<&mut CupertinoListTileRoot>,
    theme: Option<Res<CupertinoThemeData>>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut bindings: Query<&mut CupertinoBgColor>,
) {
    if drag.button != PointerButton::Primary {
        return;
    }
    let exceeded = trackers
        .get(drag.entity)
        .is_ok_and(|tracker| tracker.exceeded);
    if !exceeded {
        return;
    }
    let Ok(mut tile) = tiles.get_mut(drag.entity) else {
        return;
    };
    if !tile.tap_pending {
        return;
    }
    let idle = tile.background;
    tile.tap_pending = false;
    restore_list_tile_idle(
        drag.entity,
        idle,
        theme.as_deref(),
        &mut backgrounds,
        &mut bindings,
    );
}

/// Observer: the host's tap work finished — leave the pending
/// pressed state and repaint the idle background.
fn on_list_tile_tap_completed(
    completed: On<CupertinoListTileTapCompleted>,
    mut tiles: Query<&mut CupertinoListTileRoot>,
    theme: Option<Res<CupertinoThemeData>>,
    mut backgrounds: Query<&mut BackgroundColor>,
    mut bindings: Query<&mut CupertinoBgColor>,
) {
    let Ok(mut tile) = tiles.get_mut(completed.entity) else {
        return;
    };
    if !tile.tap_pending {
        return;
    }
    let idle = tile.background;
    tile.tap_pending = false;
    restore_list_tile_idle(
        completed.entity,
        idle,
        theme.as_deref(),
        &mut backgrounds,
        &mut bindings,
    );
}
