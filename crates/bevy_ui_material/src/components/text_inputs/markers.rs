//! Marker components of the text field and search widgets.

use bevy::color::{Alpha, Color};
use bevy::ecs::bundle::Bundle;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::system::Commands;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::prelude::Visibility;
use bevy::text::{
    FontSize, Justify, LetterSpacing, LineBreak, LineHeight, TextColor, TextFont, TextLayout,
};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, BackgroundColor, BorderRadius, Display, JustifyContent, Node, PositionType,
    ScrollPosition, UiRect, Val,
};
use bevy_ui_foundation::{
    IntoUiElement, ScrollAxis, ScrollPhysics, ScrollView, ScrollViewState, Styled,
};

use crate::components::actions::buttons::md3_icon_glyph;
use crate::core::assets::{Md3ButtonIcon, Md3IconId};
use crate::foundations::color::{Md3ColorScheme, SemanticToken};
use crate::foundations::theme::{ThemeBackgroundColor, ThemeColorAlpha, ThemeTextColor};

/// Visual container style of a Material Design 3 text field.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3TextFieldVariant {
    /// Filled container with a tonal surface and a bottom-only indicator.
    #[default]
    Filled,
    /// Transparent container with a complete outline.
    Outlined,
}

impl Md3TextFieldVariant {
    /// Returns `true` for [`Self::Outlined`].
    #[must_use]
    pub const fn is_outlined(self) -> bool {
        matches!(self, Self::Outlined)
    }

    /// Returns `true` for [`Self::Filled`].
    #[must_use]
    pub const fn is_filled(self) -> bool {
        matches!(self, Self::Filled)
    }
}

/// Marks the value `Text` child of an `Md3TextField`.
///
/// The node also carries the native `TextInput` mirror. It only contains the
/// real value: Bevy's `TextInputPlugin` rewrites this `Text` from the editor
/// buffer every frame, so the placeholder must live on a separate
/// [`Md3TextFieldPlaceholderText`] node or it would be erased as soon as an
/// empty field renders.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TextFieldValueText;

/// Marks the hint `Text` child of an `Md3TextField`.
///
/// Flutter paints the hint as its own render object (`_RenderDecoration.hint`)
/// that only shows while the label is floated. Mirroring that split keeps the
/// hint alive next to the native editor mirror instead of being overwritten by
/// Bevy's `TextInputPlugin`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TextFieldPlaceholderText;

/// Marks the supporting or validation-error `Text` child of an
/// `Md3TextField`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TextFieldSupportingText;

/// Marks the character-counter `Text` child of an `Md3TextField`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TextFieldCounterText;

/// Marks the floating-label `Text` child of an `Md3TextField`.
///
/// `sync_text_field_visuals_system` rewrites the label colour when the field
/// gains or loses focus or enters its error state.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TextFieldLabelText;

/// Marks the prefix affix child of an `Md3TextField` (WP-4/T5).
///
/// Spawned whenever a prefix string or icon is configured (even for an
/// empty value) and shown/hidden by the visual sync from
/// `super::decoration::affix_visible`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TextFieldPrefixText;

/// Links a pre-spawned prefix entity slot to its owning text field
/// (md-inputs WP-30-1/MAT-24): the caret paint pass measures the slot's
/// laid-out `ComputedNode` width and folds it into the prefix caret metric,
/// so entity slots offset the caret/selection/handles like the string
/// affix does.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TextFieldPrefixSlot {
    /// Owning `Md3TextField` entity.
    pub(super) owner: Entity,
}

/// Marks the suffix affix child of an `Md3TextField` (WP-4/T5).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TextFieldSuffixText;

/// Marks one segment of the outlined-field label notch (WP-4/T1).
/// The outer segments are clip wrappers; see
/// `Md3TextFieldNotchCorner` for the node painting each corner.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TextFieldNotchSegment;

/// Inner corner node of an outer outlined notch segment (issue #20).
///
/// Bevy clamps every resolved corner radius to half of the node's
/// shorter side, so a corner painted on a node sized to the arc
/// alone resolves a smaller radius than the container's. The corner
/// node is therefore sized at least twice the container's resolved
/// radius in both directions and clipped by its
/// [`Md3TextFieldNotchSegment`] wrapper to the visible extent up to
/// the label gap; only its top border colour paints.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Md3TextFieldNotchCorner;

/// Marks the query `Text` child of an `Md3Search`.
///
/// Like [`Md3TextFieldValueText`], the node owns the native `TextInput`
/// mirror and only ever holds the real query; the hint is painted by the
/// separate [`Md3SearchPlaceholderText`] node.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SearchQueryText;

/// Marks the hint `Text` child of an `Md3Search`.
///
/// Bevy's `TextInputPlugin` rewrites every `Text` that shares an entity with
/// `TextInput`, so the placeholder cannot live on the query node.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SearchPlaceholderText;

/// Marks the blinking text caret of an `Md3TextField` or `Md3Search`.
///
/// The caret is an absolutely positioned two-pixel rule. It is visible while
/// the owning input owns focus and blinks on a one-second period; Reduced
/// Motion keeps it steadily visible instead of blinking. The blink phase is
/// per caret: gaining focus resets it to visible (`_startCursorBlink` in
/// `editable_text.dart` sets the blink controller to `1.0`), instead of
/// sampling a shared wall-clock phase.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3TextFieldCaret {
    /// Owning `Md3TextField` or `Md3Search` entity.
    pub owner: Entity,
    /// Seconds since the last blink reset (focus gain, value change,
    /// or selection move — found-text WP-7/T16).
    pub(super) blink_elapsed_secs: f32,
    /// Whether the owning input held focus on the previous blink frame.
    pub(super) was_focused: bool,
    /// Hash of the value/caret/selection signature at the last blink
    /// frame; a change restarts the blink phase (Flutter restarts
    /// `_startCursorBlink` on every value/selection change,
    /// `editable_text.dart:3780-3782,4962-4965`).
    pub(super) blink_signature: u64,
    /// Whether `blink_signature` holds a recorded frame yet.
    pub(super) blink_signature_seen: bool,
}

/// Marks the selection highlight block of an `Md3TextField` (WP-5/T7).
///
/// Absolutely positioned over the selected span by the caret system
/// (`primary` at 40 %, Flutter's selection highlight
/// `text_field.dart:1727-1732`); hidden without a selection. Blocks
/// form a small pool (found-text WP-7/T15): index `0` paints the
/// first (for single-line selections, the only) line rect, further
/// indices paint subsequent lines' rects of a multi-line selection.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TextFieldSelectionBlock {
    /// Owning `Md3TextField` entity.
    pub owner: Entity,
    /// Pool slot: which per-line selection rect this block paints.
    pub index: usize,
}

/// Internal value scroll view of an `Md3TextField` or `Md3Search`
/// (found-text WP-7/T29, WP-28-1/TXT-04 rest).
///
/// Single-line fields and search bars carry a horizontal viewport
/// (`NoWrap`), multiline fields a vertical viewport capped to the
/// field's `max_lines` visible lines. The foundation
/// `ScrollViewState`/`ScrollPosition` pair is maintained by the
/// caret-paint pass, which keeps the caret rect (inflated by
/// Flutter's 20px `scrollPadding`) inside the viewport while the
/// field is focused and publishes the shaped extents, mirroring
/// Flutter's internal `EditableText` scrollable
/// (`editable_text.dart:1751-1763,5651-5687`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Md3TextFieldValueScrollView {
    /// Owning `Md3TextField` or `Md3Search` entity.
    pub owner: Entity,
}

/// Explicit macOS scroll intent latched on the field's scroll view
/// (WP-27-1/TXT-04 rest): the keyboard dispatch jumps the viewport
/// (Home/End/Page) without moving the caret, and the caret-paint
/// reveal pass must not immediately pull the viewport back to the
/// caret. The hold carries the blink signature of the
/// value/selection state at jump time: while the signature is
/// unchanged the reveal stands down; the first caret/value change
/// (a new signature) retires the hold and the reveal resumes,
/// exactly like Flutter firing `showCaretOnScreen` on selection
/// changes only.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct Md3TextFieldScrollHold {
    /// Blink/value signature captured at jump time.
    pub(super) signature: u64,
}

/// Opacity of the selection highlight over the primary colour.
const SELECTION_ALPHA: f32 = 0.4;

/// Number of per-line selection highlight blocks spawned per field
/// (found-text WP-7/T15): selections spanning more lines than the
/// pool fold their remaining rects into the last block.
pub(super) const MD3_TEXT_SELECTION_POOL_SIZE: usize = 8;

/// Marks one clickable suggestion or result row of [`Md3SearchViewPanel`].
///
/// Activating the row commits [`Self::value`] into the owning
/// `Md3SearchState`, closes the view, and emits `Md3TextChanged` and
/// `Md3TextSubmitted`, mirroring Flutter's `SearchAnchor` item selection.
#[derive(Component, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Md3SearchSuggestionButton {
    /// Owning `Md3Search` entity.
    pub owner: Entity,
    /// Query value committed when the row is activated.
    pub value: String,
}

/// Marks the transient suggestion/result panel child of an `Md3Search`.
///
/// `sync_search_view_system` spawns this panel when
/// `Md3SearchState::expanded` becomes `true`, plays its close transition when
/// the view closes (see `Md3SearchViewMotion`), and rebuilds it when the
/// query, the suggestion/result lists, or the selected entry change. The panel
/// mirrors Flutter's `SearchView` route (`search_anchor.dart`), which is built
/// from state rather than once at spawn time.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SearchViewPanel {
    /// Owning `Md3Search` entity (the panel may live under the
    /// viewport host in full-screen mode, so lookups key on this).
    pub owner: Entity,
}

/// Spawn-resolved panel shadow elevation, restored when the open/
/// close transition completes (the animation drops the live
/// [`ThemeElevation`](crate::foundations::elevation::ThemeElevation)
/// to level 0 while the surface is translucent, like Flutter's
/// route `FadeTransition` grouping the shadow with the surface).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct Md3SearchViewPanelElevation(
    pub(crate) crate::foundations::elevation::ThemeElevation,
);

/// Header row of the search view panel: the first panel child, ahead
/// of the divider slot (Flutter's `_ViewContent` header `SearchBar`,
/// `search_anchor.dart:1258-1296`).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SearchViewHeader;

/// Marks the transparent route-level barrier that owns the search view's
/// outside-tap dismissal (WP-28-1/F-19-Rest, WP-29-1/F-47/F-48).
///
/// Flutter's `_SearchViewRoute` is a `PopupRoute` with
/// `barrierDismissible: true` and a transparent `barrierColor`
/// (`search_anchor.dart:587,662,665`); clicking outside the search panel
/// hits this barrier and dismisses the view by collapsing the owning
/// [`Md3SearchState`](super::search_state::Md3SearchState). The barrier is
/// a foundation `OverlayPortal` scrim mounted at the viewport/route root
/// (outside the search root's clip chain) and spans the route viewport.
/// It is spawned with `dismiss_on_scrim: false`: the marker's click
/// observer drives the state machine so the 600 ms close transition stays
/// visible until the animation system despawns the barrier.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SearchViewBarrier {
    /// Owning `Md3Search` entity.
    pub owner: Entity,
}

/// Marks a group heading inside an [`Md3SearchViewPanel`].
///
/// Flutter fades the divider of the search view ahead of the option list
/// (`_kViewDividerFadeOnInterval`, `search_anchor.dart:43`); the marker lets
/// [`animate_search_view_system`] drive the heading with that earlier interval.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Md3SearchViewHeading;

/// Marks the 1 dp divider between the view header and the list
/// (`Divider(height: 1)`, `search_anchor.dart:1110-1113`).
///
/// Flutter fades it on `_kViewDividerFadeOnInterval` (the first sixth,
/// `search_anchor.dart:43`), the same interval as the group headings;
/// the marker binds the divider node to
/// `Md3SearchViewMotion::divider_opacity` in the animation system. It
/// is always the panel's first slot, so the recycling reconcile in
/// `animation.rs` reuses it by kind like headings and rows.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SearchViewDivider;

/// Marks the search view bar's trailing clear icon.
///
/// Flutter fades the view bar's icons (leading back button, trailing clear
/// while the query is non-empty) on `_kViewIconsFadeOnInterval`
/// (`search_anchor.dart:42`); the marker binds the built-in clear glyph to
/// `Md3SearchViewMotion::icons_opacity`. The suggestion panel itself
/// carries no icon row — in Flutter it starts directly with the heading /
/// suggestion list below the bar.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SearchViewIcon;

/// Marks the plain copy of the query text shown in the bar while
/// the real editor lives in the open search view's header.
///
/// Flutter renders the bar's and the view's text fields
/// simultaneously during the transition (both bound to the shared
/// controller); the kit's single editor travels with the header, so
/// this copy stands in for the bar field, fading with the anchor.
/// It carries no a11y metadata or native editor marker, so the
/// query is never exposed twice; it despawns when the editor
/// returns home.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SearchBarTextCopy {
    /// Owning `Md3Search` entity.
    pub owner: Entity,
}

/// Marks the collapsed search-bar container of an `Md3Search`.
///
/// The anchor bar fades over 150 ms when the view opens or closes
/// (`search_anchor.dart`); `animate_search_anchor_system` drives its
/// `ThemeColorAlpha` from `Md3SearchAnchorMotion`.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
pub struct Md3SearchBarContainer {
    /// Spawn-resolved shadow elevation, restored when the anchor
    /// fade completes (the fade drops it to level 0 mid-transition,
    /// like Flutter's `Opacity` group fading the shadow too).
    pub elevation: crate::foundations::elevation::ThemeElevation,
}

/// State overlay colour carried on the search-bar container
/// (`SearchBar.overlayColor`, `search_anchor.dart:1426`; md-nav
/// WP-26-6/NAV-13).
///
/// Flutter resolves the overlay per widget state (pressed/hovered/
/// focused) through an `InkWell` state layer; the visual sync paints
/// the hovered state from this colour (default `onSurface`) on the
/// bar's hover layer. Unset stays absent, like the theme-owned
/// shadow role on a plain
/// [`ThemeElevation`](crate::foundations::elevation::ThemeElevation).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Md3SearchBarOverlayColor(pub Color);

/// Hover overlay layer of an `Md3Search` bar.
///
/// Flutter's bar `InkWell` paints its overlay colour at 8 % while
/// hovered (`search_anchor.dart` defaults `overlayColor`:
/// `onSurface.withOpacity(0.08)`); the layer sits behind the bar
/// content and its alpha is solved in sRGB against the bar fill by
/// the visual sync.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SearchBarHoverLayer {
    /// Owning `Md3Search` entity.
    pub owner: Entity,
}

/// Hover tint layer of a filled `Md3TextField`.
///
/// Flutter blends `ThemeData.hoverColor` — `black` at 4 % in the light theme and
/// `white` at 4 % in the dark theme — over the filled container while the
/// pointer hovers it (`input_decorator.dart:2137-2142`,
/// `theme_data.dart:468`). The layer sits behind the label and value and fades
/// in over `_kHoverDuration` = 15 ms (`input_decorator.dart:204-226`), driven by
/// `animate_text_field_visuals_system`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TextFieldHoverLayer {
    /// Owning `Md3TextField` entity.
    pub owner: Entity,
}

/// Decorated container child of an `Md3TextField` (B25-01): the
/// field entity is the plain column wrapper (state, constraints,
/// footer sibling row); border, fill, padding, and radius paint on
/// this container so the supporting/error/counter footer sits
/// *below* the decorated box (Flutter `InputDecorator`), not inside
/// it. The visual/animation syncs retarget their shell writes here.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Md3TextFieldContainer {
    /// Owning `Md3TextField` entity.
    pub(super) owner: Entity,
}

/// Resolved spawn-time decoration shell metrics of an `Md3TextField`
/// (md-inputs WP-29-1/MAT-24): lets the runtime `decoration_enabled`
/// toggle restore padding, corner radius, and min/max height exactly as
/// spawned (Flutter unmounts the whole `InputDecorator` for
/// `decoration: null`, `text_field.dart:1763-1777`).
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(super) struct Md3TextFieldShellStyle {
    /// Whether the shell spawned the outlined notch pieces (an
    /// outlined, labelled, decorated field): the container keeps its
    /// full border widths but leaves the top colour transparent, and
    /// the corner pieces paint the top edge around the label gap.
    pub(super) has_notch: bool,
    /// Resolved content padding.
    pub(super) padding: UiRect,
    /// Content padding before a prefix/suffix icon replaced its side
    /// with the icon box width: the floated outlined label returns to
    /// this start edge (`input_decorator.dart:1673-1680`).
    pub(super) base_padding: UiRect,
    /// Resolved shell corner radius.
    pub(super) border_radius: BorderRadius,
    /// Resolved shell minimum width constraint.
    pub(super) min_width: Val,
    /// Resolved shell maximum width constraint.
    pub(super) max_width: Val,
    /// Resolved shell minimum height.
    pub(super) min_height: Val,
    /// Resolved shell maximum height.
    pub(super) max_height: Val,
}

/// Marks the clear (trailing action) button of an `Md3TextField`.
///
/// The button is only spawned by `Md3TextField::clear_button` and stays
/// visible while the field is focused, enabled, writable, and holds text — the
/// usual Material `suffixIcon` clear affordance. Activating it clears the value,
/// keeps focus, and emits `Md3TextChanged`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TextFieldClearButton {
    /// Owning `Md3TextField` entity.
    pub owner: Entity,
}

/// Marks the clear (trailing action) button of an `Md3Search`.
///
/// The button is only spawned by `Md3Search::clear_button` and stays visible
/// while the bar is focused, enabled, writable, and holds a query. Activating it
/// clears the query, keeps focus and the open suggestion list, and emits
/// `Md3TextChanged`, mirroring `SearchController.clear()` in
/// `search_anchor.dart`.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3SearchClearButton {
    /// Owning `Md3Search` entity.
    pub owner: Entity,
}

/// Native `TextInput` mirror of an `Md3TextField` or `Md3Search` value.
///
/// The component sits on the [`Md3TextFieldValueText`] / [`Md3SearchQueryText`]
/// child next to the native `TextInput` and `EditableText` components and
/// links that child to the entity owning the `Md3TextFieldState` or
/// `Md3SearchState`.
///
/// In Bevy 0.20 `TextInput` is a marker component: the initial text,
/// single-line mode (`EditableText::allow_newlines`), and the native character
/// limit (`EditableText::max_characters`) live on `EditableText`. Bevy has
/// no placeholder support for `TextInput`, so the Material placeholder stays
/// the `Text` child of the owning widget.
///
/// For an obscured field `synced_value` is the *masked* comparison
/// stand (md-inputs WP-1/T01): it is the text the native buffer is
/// known to hold, never the raw value, while `synced_cursor` /
/// `synced_selection` stay raw byte offsets into the owner's value and
/// are translated through grapheme indices whenever they cross into
/// buffer geometry. The pull direction derives real inserted/deleted
/// graphemes from the diff between this stand and the buffer instead of
/// adopting the buffer text.
///
/// The native buffer and the Material controller state are kept in sync by
/// ordered phases (WP-10/A-04): `sync_native_text_input_system` pushes
/// programmatic state writes into the buffer in `Update`, and
/// `project_native_text_edits_system` pulls applied native edits back into
/// the state in `PostUpdate` (headless hosts run the single-pass bridge in
/// `sync_native_text_input_system` instead). Pointer clicks focus this
/// native entity so `bevy::ui_widgets::TextInputPlugin` owns caret
/// placement, selection, and clipboard handling;
/// `sync_text_field_visuals_system` maps that focus back to the owning
/// shell so the Material focus ring and `Md3InteractionState` keep working.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3NativeTextInput {
    /// Owning `Md3TextField` or `Md3Search` entity.
    pub owner: Entity,
    /// Text the native `EditableText` buffer is known to hold (the
    /// masked representation for an obscured field, WP-1/T01).
    pub synced_value: String,
    /// Caret raw byte offset last mirrored into the native buffer (its
    /// end at spawn); kept in step with `synced_selection` by
    /// `sync_native_text_input_system`.
    pub synced_cursor: usize,
    /// Selection last mirrored into the native buffer (`None` = collapsed
    /// at `synced_cursor`).
    pub synced_selection: Option<(usize, usize)>,
    /// Whether a caret/selection baseline has been established yet.
    ///
    /// A fresh native editor starts collapsed at `0` until the plugin
    /// applies its queued `TextEnd`, so the first sync records the Material
    /// caret as the baseline instead of pulling that transient native
    /// selection back into the state.
    pub has_synced_selection: bool,
}

impl Md3NativeTextInput {
    /// Links a native text input buffer to its Material owner.
    #[must_use]
    pub fn new(owner: Entity, value: impl Into<String>) -> Self {
        let synced_value = value.into();
        let synced_cursor = synced_value.len();
        Self {
            owner,
            synced_value,
            synced_cursor,
            synced_selection: None,
            has_synced_selection: false,
        }
    }
}

/// Press/click latch of an `Md3TextField` or `Md3Search` owner
/// (md-inputs WP-6/T18).
///
/// The headless press observer records every placed press here so the
/// trailing [`bevy::picking::events::PointerClick`] of the same
/// gesture — which Bevy also emits after a drag-select ends on the
/// field — can step aside instead of collapsing the caret/selection
/// the press/drag just placed. Clicks that arrive without a recorded
/// press (headless hosts driving `PointerClick` directly) consult the
/// click half of the latch: a second click within Flutter's
/// double-tap timeout/slop (`kDoubleTapTimeout` 300 ms,
/// `kDoubleTapSlop` 100 dp, `gestures/constants.dart:35,49`)
/// escalates to a word selection, a third to the paragraph, mirroring
/// the multi-click `count` Bevy's picking backend reports for real
/// pointer streams.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "press/click/tap-outside latch flags mirror independent gesture state"
)]
pub(super) struct Md3TextClickLatch {
    /// Position in dp of the last recorded press.
    pub(super) press_position: Vec2,
    /// `Time::elapsed_secs_f64` of the last recorded press.
    pub(super) press_time_secs: f64,
    /// Whether a press was recorded and not yet consumed by its
    /// trailing click.
    pub(super) press_seen: bool,
    /// Whether the recorded press was followed by a selection drag.
    pub(super) press_dragged: bool,
    /// Position in dp of the last click-only placement.
    pub(super) click_position: Vec2,
    /// `Time::elapsed_secs_f64` of the last click-only placement.
    pub(super) click_time_secs: f64,
    /// Effective click count of the last click-only placement
    /// (1 = caret, 2 = word, 3 = paragraph).
    pub(super) click_count: u8,
    /// Whether a click-only placement was recorded.
    pub(super) click_seen: bool,
    /// Whether the last outside tap-down landed while this field
    /// held focus (md-inputs WP-28-1/MAT-25; Flutter's
    /// `_hadFocusOnTapDown`, `editable_text.dart:5723-5745`): the
    /// tap-down may unfocus the field by default, so the tap-up
    /// notification keys off this latch instead of the live focus
    /// flag and consumes it.
    pub(super) tap_outside_armed: bool,
}

/// Node layout of a clear action that is visible only while `visible`.
pub(super) fn clear_button_node(visible: bool) -> Node {
    Node {
        width: Val::Px(24.0),
        height: Val::Px(24.0),
        // Higher than the value row, which must not grow with the button.
        margin: UiRect::vertical(Val::Px(-2.0)),
        display: if visible {
            Display::Flex
        } else {
            Display::None
        },
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        border_radius: BorderRadius::all(Val::Px(12.0)),
        ..Node::default()
    }
}

/// The Close icon of a clear action with `size` in dp. As in Flutter, it does
/// not follow the text scale, because its button does not either.
pub(super) fn clear_button_icon(size: f32, color: Color) -> impl Bundle {
    let icon = Md3IconId::Close;
    (
        Text::new(md3_icon_glyph(&icon)),
        Md3ButtonIcon { icon },
        TextFont {
            font_size: FontSize::Px(size),
            ..TextFont::default()
        },
        LineHeight::Px(size),
        TextColor(color),
        ThemeColorAlpha::new(1.0),
        // Pure decoration inside the clear button: the glyph must not
        // take the hit from the button root (hover mirror).
        Pickable::IGNORE,
    )
}

/// Visibility of a clear action that is visible only while `visible`.
pub(super) const fn clear_button_visibility(visible: bool) -> Visibility {
    if visible {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    }
}

/// Spawns the clear-action button (extracted from the field spawn for
/// the line limit): a focusable button whose click/activate observers
/// clear the value, with the Close glyph sized by density.
#[allow(
    clippy::too_many_arguments,
    reason = "the inputs are independent spawn facts; grouping them would invent a throwaway config type used once"
)]
pub(super) fn spawn_text_field_clear_button(
    content: &mut ChildSpawnerCommands<'_>,
    owner: Entity,
    visible: bool,
    color: Color,
    disabled: bool,
    dense: bool,
    label: &'static str,
) {
    let mut clear = content.spawn((
        Md3TextFieldClearButton { owner },
        bevy_ui_foundation::TapSlopGuard,
        bevy::ui_widgets::Button,
        Pickable::default(),
        bevy::input_focus::tab_navigation::TabIndex(0),
        crate::core::a11y::Md3A11yMeta::new(crate::core::a11y::Md3A11yRole::Button)
            .with_label(label),
        clear_button_node(visible),
        BackgroundColor(Color::NONE),
        clear_button_visibility(visible),
    ));
    clear.observe(super::interaction::on_clear_action_click);
    clear.observe(super::interaction::on_clear_action_activate);
    clear.with_children(|glyph| {
        let size = if dense { 18.0 } else { 24.0 };
        let mut icon = glyph.spawn(clear_button_icon(size, color));
        if !disabled {
            icon.insert(ThemeTextColor::new(SemanticToken::OnSurfaceVariant));
        }
    });
}

/// Spawns the internal value scroll view of a text field or search
/// bar (found-text WP-7/T29 + WP-28-1/TXT-04 rest; extracted from
/// `text_field.rs` for the line limit). `multiline` selects a vertical
/// viewport (with an optional `max_height` cap from `max_lines`),
/// otherwise a horizontal single-line viewport. Basis 0 + grow: the
/// viewport takes exactly the row space the siblings leave (a
/// percentage width would instead grow to the content width in
/// indefinite rows, defeating the scroll). Extents stay pinned until
/// the caret-paint pass publishes measured ones from the shaped
/// layout, so the foundation auto-measure never overwrites them.
pub(super) fn spawn_value_scroll_view(
    commands: &mut Commands,
    parent: Entity,
    owner: Entity,
    multiline: bool,
    max_height: Option<f32>,
    margin_left: Val,
) -> Entity {
    let mut view = if multiline {
        ScrollView::vertical()
    } else {
        ScrollView::horizontal()
    };
    view = view
        .physics(ScrollPhysics::NeverScrollable)
        .show_scrollbar(false)
        .extents(Vec2::ZERO, Vec2::ZERO);
    view.style_mut().flex_basis = Val::Px(0.0);
    view.style_mut().flex_grow = 1.0;
    view.style_mut().flex_shrink = 1.0;
    view.style_mut().min_width = Val::Px(0.0);
    view.style_mut().margin.left = margin_left;
    view.style_mut().pickable_ignore = true;
    if multiline {
        view.style_mut().min_height = Val::Px(0.0);
    }
    if let Some(height) = max_height.filter(|height| height.is_finite() && *height > 0.0) {
        view.style_mut().max_height = Val::Px(height);
    }
    let scroll = view.spawn_into(commands, Some(parent));
    commands
        .entity(scroll)
        .insert((Md3TextFieldValueScrollView { owner }, Pickable::IGNORE));
    let mut scroll_state = ScrollViewState::default();
    scroll_state.axis = if multiline {
        ScrollAxis::Vertical
    } else {
        ScrollAxis::Horizontal
    };
    scroll_state.auto_measure = false;
    scroll_state.physics = ScrollPhysics::NeverScrollable;
    commands
        .entity(scroll)
        .insert((scroll_state, ScrollPosition(Vec2::ZERO)));
    scroll
}

/// Spawns the per-line selection highlight pool (found-text
/// WP-7/T15; extracted from `text_field.rs`): `index` 0 paints the
/// first line rect, further blocks subsequent lines. Without a themed
/// colour, the blocks follow the scheme.
pub(super) fn spawn_selection_pool(
    content: &mut ChildSpawnerCommands<'_>,
    owner: Entity,
    font_size: f32,
    themed_color: Option<Color>,
    scheme: &Md3ColorScheme,
) {
    for index in 0..MD3_TEXT_SELECTION_POOL_SIZE {
        let mut block = content.spawn((
            Md3TextFieldSelectionBlock { owner, index },
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                width: Val::Px(0.0),
                height: Val::Px(font_size),
                ..Node::default()
            },
            BackgroundColor(themed_color.unwrap_or_else(|| {
                scheme
                    .color(SemanticToken::Primary)
                    .with_alpha(SELECTION_ALPHA)
            })),
            Visibility::Hidden,
            Pickable::IGNORE,
        ));
        if themed_color.is_none() {
            block.insert(
                ThemeBackgroundColor::new(SemanticToken::Primary).with_alpha(SELECTION_ALPHA),
            );
        }
    }
}

/// Marks the footer row (supporting/error text + counter) of an
/// `Md3TextField` (md-inputs WP-28-1/MAT-24): with
/// `decoration_enabled = false` the visual sync hides the whole row.
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Md3TextFieldFooterRow;

/// Spawns the text-field caret node (extracted from `text_field.rs`
/// so the field spawn stays within the size limit): an initially
/// hidden absolute node at the text origin that the caret paint
/// pass positions and blinks. A `Some` token binds the caret to the
/// scheme (primary normally, error while the field is in error —
/// md-inputs WP-28-1/MAT-12); an explicit colour stays unbound.
pub(super) fn spawn_text_field_caret(
    content: &mut ChildSpawnerCommands<'_>,
    owner: Entity,
    width_dp: f32,
    height_dp: f32,
    radius_dp: f32,
    color: Color,
    token: Option<SemanticToken>,
) {
    let mut caret = content.spawn((
        Md3TextFieldCaret {
            owner,
            blink_elapsed_secs: 0.0,
            was_focused: false,
            blink_signature: 0,
            blink_signature_seen: false,
        },
        caret_node(0.0, width_dp, height_dp, radius_dp),
        BackgroundColor(color),
        Visibility::Hidden,
        Pickable::IGNORE,
    ));
    if let Some(token) = token {
        caret.insert(ThemeBackgroundColor::new(token));
    }
}

/// Margin that reproduces Flutter's affix-to-input spacing inside the
/// kit's content row.
///
/// The row carries one uniform 4 dp `column_gap`, but Flutter lays a
/// prefix *text* directly against the input and the input directly
/// against a suffix *text* (`input_decorator.dart:1566-1571` prefix →
/// input and `:1582-1584` input → suffix in LTR, mirrored at
/// `:1529-1534` and `:1545-1547` in RTL), while icon affixes keep
/// `prefixToInputGap` / `inputToSuffixGap` (4 dp in Material 3,
/// `input_decorator.dart:743-744`). A text affix therefore cancels
/// the row gap with a −4 dp margin on its input-facing side; an icon
/// affix keeps the gap untouched.
const fn affix_input_gap_margin(is_prefix: bool, is_icon: bool, rtl: bool) -> UiRect {
    if is_icon {
        return UiRect::ZERO;
    }
    // Physical input-facing side: right of a prefix / left of a suffix
    // in LTR, mirrored under RTL (the row runs in reverse there).
    match (is_prefix, rtl) {
        (true, false) | (false, true) => UiRect::right(Val::Px(-4.0)),
        (true, true) | (false, false) => UiRect::left(Val::Px(-4.0)),
    }
}

/// Spawns one text-field affix into the content row (extracted
/// from the field spawn for the line limit): a pre-spawned slot
/// entity wins over the string/icon affix (md-inputs
/// WP-28-1/MAT-24), otherwise the string text or the icon glyph
/// spawns with the affix marker, token colour binding, and icon
/// minimum width. The caller gates on the decoration flag and on
/// something being configured.
#[allow(
    clippy::too_many_arguments,
    reason = "one affix spawn over slot/text/icon/typography/token inputs (prefix and suffix share it)"
)]
#[allow(
    clippy::similar_names,
    reason = "prefix/suffix parameter names mirror the two spawn call sites"
)]
pub(super) fn spawn_text_field_affix(
    content: &mut ChildSpawnerCommands<'_>,
    content_row: Entity,
    owner: Entity,
    is_prefix: bool,
    slot: Option<Entity>,
    affix_text: &str,
    icon: Option<&Md3IconId>,
    font_size: f32,
    icon_font_size: f32,
    color: Color,
    token: Option<SemanticToken>,
    icon_min_width: f32,
    display: Display,
    disabled: bool,
    rtl: bool,
) {
    if let Some(slot) = slot {
        let mut commands = content.commands();
        if is_prefix {
            commands.entity(slot).insert((
                ChildOf(content_row),
                Md3TextFieldPrefixText,
                Md3TextFieldPrefixSlot { owner },
            ));
        } else {
            commands
                .entity(slot)
                .insert((ChildOf(content_row), Md3TextFieldSuffixText));
        }
        return;
    }
    let (text, icon) = icon.map_or_else(
        || (affix_text.to_owned(), None),
        |icon| {
            (
                crate::core::assets::material_symbol_glyph(icon).to_owned(),
                Some(icon.clone()),
            )
        },
    );
    // Icon glyphs paint at the decoration icon size (24 dp, 18 dp
    // dense), not the affix text size (`input_decorator.dart`
    // `iconSize` defaults); text affixes keep the style size.
    let glyph_font_size = if icon.is_some() {
        icon_font_size
    } else {
        font_size
    };
    let entity = content
        .spawn((
            Text::new(text),
            TextFont {
                font_size: FontSize::Px(glyph_font_size),
                ..TextFont::default()
            },
            TextColor(color),
            Node {
                // Icons always show with the decoration; the caller
                // display gate applies to affix text and slots only.
                display: if icon.is_some() {
                    Display::Flex
                } else {
                    display
                },
                // Flutter centres the icon glyph in its constrained box
                // (`Center` over `prefixIconConstraints`,
                // `input_decorator.dart:2514-2523`); text affixes hug.
                width: if icon.is_some() {
                    Val::Px(icon_min_width)
                } else {
                    Val::Auto
                },
                margin: affix_input_gap_margin(is_prefix, icon.is_some(), rtl),
                ..Node::default()
            },
        ))
        .id();
    let mut commands = content.commands();
    let mut entity_commands = commands.entity(entity);
    if is_prefix {
        entity_commands.insert(Md3TextFieldPrefixText);
    } else {
        entity_commands.insert(Md3TextFieldSuffixText);
    }
    // Text affixes carry the hint style (`input_decorator.dart:2420, 2431`
    // falls back to the inline hint style, `bodyLarge` merged at
    // `:2194-2205`); icon glyphs are not text and get no tracking.
    if icon.is_none() {
        entity_commands.insert(LetterSpacing::Px(super::motion::body_large_letter_spacing(
            font_size,
        )));
    } else {
        entity_commands.insert(TextLayout::new(Justify::Center, LineBreak::NoWrap));
    }
    if let Some(icon) = icon {
        entity_commands.insert(Md3ButtonIcon { icon });
    }
    if !disabled && let Some(token) = token {
        entity_commands.insert(ThemeTextColor::new(token));
    }
}

/// Spawns the inline hint/placeholder child of a decorated text field
/// (extracted from the field spawn for the line limit, md-inputs
/// WP-30-1/MAT-24): hidden in the bare `decoration: null` path, which
/// omits the node entirely, and re-coloured from the hint style/alpha in
/// the visual sync.
#[allow(
    clippy::too_many_arguments,
    reason = "spawn inputs are independent text/colour/style flags mirrored from the field spawn"
)]
pub(super) fn spawn_text_field_placeholder(
    commands: &mut Commands,
    parent: Entity,
    text: String,
    font_size: f32,
    color: Color,
    hint_opacity: f32,
    disabled: bool,
    bind_token: bool,
    rtl: bool,
) {
    // The hint lives inside the value scroll viewport, absolutely
    // pinned to its content origin (B25-02): as a flow sibling behind
    // the `flex_grow` viewport it was pushed to the row's end. Inside
    // the viewport its start coincides with the value text origin,
    // after any prefix slot (which sits before the viewport).
    let mut placeholder = commands.spawn((
        Md3TextFieldPlaceholderText,
        // Decorative hint text: never take the hit from the field
        // (same pattern as `spawn_text` labels).
        Pickable::IGNORE,
        ChildOf(parent),
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(font_size),
            ..TextFont::default()
        },
        // The inline hint style merges `bodyLarge` under the colour-only
        // default (`input_decorator.dart:2194-2205, 5950-5955`), keeping
        // its 0.5 sp tracking and 1.5 line height (`typography.dart:2109`).
        LetterSpacing::Px(super::motion::body_large_letter_spacing(font_size)),
        LineHeight::RelativeToFont(1.5),
        TextColor(color),
        Node {
            display: Display::Flex,
            position_type: PositionType::Absolute,
            left: if rtl { Val::Auto } else { Val::Px(0.0) },
            right: if rtl { Val::Px(0.0) } else { Val::Auto },
            top: Val::Px(0.0),
            ..Node::default()
        },
    ));
    if !disabled {
        placeholder.insert(ThemeColorAlpha::new(hint_opacity));
        if bind_token {
            placeholder.insert(ThemeTextColor::new(SemanticToken::OnSurfaceVariant));
        }
    }
    if rtl {
        placeholder.insert(TextLayout::justify(Justify::Right));
    }
}

/// Node layout of the text caret.
pub(super) fn caret_node(left_dp: f32, width_dp: f32, height_dp: f32, radius_dp: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(left_dp),
        top: Val::Px(0.0),
        width: Val::Px(width_dp),
        height: Val::Px(height_dp),
        border_radius: BorderRadius::all(Val::Px(radius_dp)),
        ..Node::default()
    }
}
