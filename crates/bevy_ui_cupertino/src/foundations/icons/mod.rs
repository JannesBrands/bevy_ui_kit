//! Cupertino icon glyphs and the runtime glyph override registry.
//!
//! Codepoints mirror Flutter's `CupertinoIcons` from
//! `packages/flutter/lib/src/cupertino/icons.dart` (the `CupertinoIcons` icon
//! font). Several Flutter names are aliases of one font glyph - `clear` and
//! `xmark` are both `U+F404` - so [`CupertinoIcon::glyph`] is not injective.
//! [`CupertinoIcon::name`] is the stable identity to key on.
//!
//! The curated catalog ([`CupertinoIcon::ALL`]) covers the core glyphs
//! plus filled, tab, toolbar, and transport variants. Beyond that typed
//! subset, the full Flutter catalog (1,322 names; see the generated
//! `catalog` submodule) is reachable by name in three ways:
//!
//! - through [`CupertinoIcon::glyph_for_name`];
//! - through the builder-ready [`CupertinoIconSpec`] (`Typed` for the
//!   curated 81, `Named` for every other catalog name);
//! - through the foundation [`UiIconRegistry`] (keyed on `&'static str`),
//!   which [`CupertinoIcon::register_catalog`] fills and
//!   `CupertinoFoundationsPlugin` pre-fills with the catalog (host entries
//!   registered before the plugin win; host entries written afterwards win
//!   over the catalog).
//!
//! Hosts that ship a different icon font can override individual glyphs
//! through [`CupertinoIconRegistry`]. [`sync_cupertino_icons_system`]:
//!
//! - copies the resolved glyph into the [`Text`] of every
//!   [`CupertinoIconGlyph`] entity;
//! - mirrors the four `matchTextDirection` icons ([`CupertinoIcon::Back`],
//!   [`CupertinoIcon::Forward`], [`CupertinoIcon::LeftChevron`], and
//!   [`CupertinoIcon::RightChevron`]) under an RTL effective direction,
//!   unless overridden;
//! - writes [`CupertinoIconSemanticLabel`]s onto the entity's
//!   accessibility node;
//! - warns once when glyphs render without any icon font registered.
//!
//! The effective direction is the nearest [`CupertinoThemeScope`]'s when
//! one governs the icon, else the global theme's (WP-24-7, CUP-F02).
//!
//! Named (string-keyed) icons are not flipped at runtime: the host picks
//! the direction-specific name explicitly.

use std::collections::HashMap;

use bevy::asset::Handle;
use bevy::ecs::change_detection::{DetectChanges, Mut, Ref};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::lifecycle::RemovedComponents;
use bevy::ecs::query::{Added, Changed, Has, Or};
use bevy::ecs::resource::Resource;
use bevy::ecs::system::{Commands, Local, ParamSet, Query, Res, ResMut};
use bevy::text::{Font, FontSource, TextFont};
use bevy::ui::widget::Text;
use bevy_ui_foundation::{SemanticsProperties, UiIconRegistry, UiPinnedTextFont};

use super::colors::CupertinoThemeScope;
use super::icon_theme::CupertinoIconThemeData;
use super::scope::{scoped_direction_or, scoped_icon_theme};
use super::theme::{CupertinoTextDirection, CupertinoThemeData};

mod catalog;
mod catalog_b;
mod catalog_c;
mod catalog_d;
mod theme_sync;

pub use theme_sync::{CupertinoIconThemeBinding, sync_cupertino_icon_theme_system};

/// Fallback glyph used when an icon has no dedicated Cupertino codepoint.
///
/// Legacy public API, test-only in practice: [`CupertinoIcon::glyph`] is an
/// exhaustive match mapping every variant to a real `CupertinoIcons`
/// codepoint, so no variant ever returns this fallback in-crate.
///
/// It is kept for host code that extends the registry (and for tests
/// asserting that no icon collapses to the fallback).
pub const FALLBACK_GLYPH: &str = "\u{25a1}";

/// Cupertino icons used by the Cupertino component family.
///
/// Each variant documents the Flutter `CupertinoIcons` name it mirrors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum CupertinoIcon {
    /// `chevronBack` - back navigation chevron.
    #[default]
    ChevronBack,
    /// `chevronForward` - forward navigation chevron.
    ChevronForward,
    /// `left_chevron` - thin left chevron (`U+F3D2`, `icons.dart:77-82`);
    /// flips in RTL (see [`Self::matches_text_direction`]).
    LeftChevron,
    /// `right_chevron` - thin right chevron (`U+F3D3`, `icons.dart:86-91`);
    /// flips in RTL. The disclosure glyph of `CupertinoListTile` and
    /// `CupertinoExpansionTile` (Flutter `list_tile.dart:408`,
    /// `expansion_tile.dart:151`).
    RightChevron,
    /// `chevronDown` - disclosure chevron.
    Chevron,
    /// `search` - magnifying glass.
    Search,
    /// `clear` - clear a text field (same glyph as [`Self::Close`]).
    Clear,
    /// `info` - information badge.
    Info,
    /// `checkmark` - confirmation tick.
    Checkmark,
    /// `delete` - trash can.
    Delete,
    /// `share` - share sheet arrow.
    Share,
    /// `plus` - add.
    Plus,
    /// `minus` - remove.
    Minus,
    /// `arrowUp` - upward arrow.
    ArrowUp,
    /// `arrowDown` - downward arrow.
    ArrowDown,
    /// `refresh` - circular reload arrow.
    Refresh,
    /// `bars` - hamburger menu.
    Menu,
    /// `ellipsis` - more actions.
    More,
    /// `xmark` - close or dismiss (same glyph as [`Self::Clear`]).
    Close,
    /// `clear_thick_circled` - circled bold x used by the text-field clear
    /// button (same glyph as [`Self::XmarkCircleFill`], `U+F36E`,
    /// `icons.dart:787-791`).
    ClearThickCircled,
    /// `xmark_circle_fill` - filled circled x used by the search-field
    /// suffix icon (same glyph as [`Self::ClearThickCircled`], `U+F36E`,
    /// `icons.dart:9712-9716`).
    XmarkCircleFill,
    /// `pencil` - edit.
    Edit,
    /// `docOnDoc` - copy.
    Copy,
    /// `docOnClipboard` - paste.
    Paste,
    /// `scissors` - cut.
    Cut,
    /// `checkmarkCircle` - select.
    Select,
    /// `arrowUturnLeft` - undo.
    Undo,
    /// `arrowUturnRight` - redo.
    Redo,
    /// `star` - favourite rating.
    Star,
    /// `heart` - like.
    Heart,
    /// `home` - home destination.
    Home,
    /// `settings` - settings destination.
    Settings,
    /// `person` - account destination.
    Person,
    /// `play` - play transport control.
    Play,
    /// `pause` - pause transport control.
    Pause,
    /// `stop` - stop transport control.
    Stop,
    /// `map` - map destination.
    Map,
    /// `wifi` - wireless network status.
    Wifi,
    /// `bluetooth` - Bluetooth status.
    Bluetooth,
    /// `moon` - focus / night mode.
    Moon,
    /// `back` - navigation back chevron; flips in RTL (see
    /// [`Self::matches_text_direction`]).
    Back,
    /// `forward` - navigation forward chevron; flips in RTL.
    Forward,
    /// `bell` - notifications tab icon.
    Bell,
    /// `bell_fill` - filled notifications tab icon.
    BellFill,
    /// `calendar` - calendar tab icon.
    Calendar,
    /// `camera` - camera toolbar icon.
    Camera,
    /// `camera_fill` - filled camera toolbar icon.
    CameraFill,
    /// `photo` - photo library icon.
    Photo,
    /// `photo_fill` - filled photo library icon.
    PhotoFill,
    /// `doc` - document icon.
    Doc,
    /// `doc_fill` - filled document icon.
    DocFill,
    /// `folder` - folder icon.
    Folder,
    /// `folder_fill` - filled folder icon.
    FolderFill,
    /// `heart_fill` - filled favourite heart.
    HeartFill,
    /// `star_fill` - filled favourite star.
    StarFill,
    /// `house_fill` - filled home tab icon.
    HouseFill,
    /// `person_fill` - filled account tab icon.
    PersonFill,
    /// `location` - location pin.
    Location,
    /// `location_fill` - filled location pin.
    LocationFill,
    /// `lock` - locked/private indicator.
    Lock,
    /// `lock_fill` - filled lock.
    LockFill,
    /// `eye` - visibility toggle.
    Eye,
    /// `eye_fill` - filled visibility toggle.
    EyeFill,
    /// `sun_max` - light appearance indicator.
    SunMax,
    /// `sun_max_fill` - filled sun.
    SunMaxFill,
    /// `moon_fill` - filled moon.
    MoonFill,
    /// `map_fill` - filled map tab icon.
    MapFill,
    /// `trash_fill` - filled delete action.
    TrashFill,
    /// `plus_circle` - add in a circle.
    PlusCircle,
    /// `plus_circle_fill` - filled add in a circle.
    PlusCircleFill,
    /// `minus_circle` - remove in a circle.
    MinusCircle,
    /// `minus_circle_fill` - filled remove in a circle.
    MinusCircleFill,
    /// `checkmark_circle_fill` - filled confirmation tick in a circle.
    CheckmarkCircleFill,
    /// `xmark_circle` - dismiss cross in an (outline) circle.
    XmarkCircle,
    /// `play_circle` - play transport control in a circle.
    PlayCircle,
    /// `play_circle_fill` - filled play transport control.
    PlayCircleFill,
    /// `pause_circle` - pause transport control in a circle.
    PauseCircle,
    /// `pause_circle_fill` - filled pause transport control.
    PauseCircleFill,
    /// `shopping_cart` - shopping tab icon.
    ShoppingCart,
    /// `music_note` - music tab icon.
    MusicNote,
    /// `gear_solid` - filled settings gear.
    SettingsFill,
}

impl CupertinoIcon {
    /// Every icon in the curated catalog, in stable declaration order.
    ///
    /// The catalog is a whitelist: the core glyphs the components use,
    /// their filled variants, and common tab/toolbar/transport icons,
    /// codepoint-checked against Flutter's `cupertino/icons.dart`.
    /// A slice (rather than a fixed-size array) so the catalog can grow
    /// without breaking hosts that copy it.
    pub const ALL: &[Self] = &[
        Self::ChevronBack,
        Self::ChevronForward,
        Self::LeftChevron,
        Self::RightChevron,
        Self::Chevron,
        Self::Search,
        Self::Clear,
        Self::Info,
        Self::Checkmark,
        Self::Delete,
        Self::Share,
        Self::Plus,
        Self::Minus,
        Self::ArrowUp,
        Self::ArrowDown,
        Self::Refresh,
        Self::Menu,
        Self::More,
        Self::Close,
        Self::ClearThickCircled,
        Self::XmarkCircleFill,
        Self::Edit,
        Self::Copy,
        Self::Paste,
        Self::Cut,
        Self::Select,
        Self::Undo,
        Self::Redo,
        Self::Star,
        Self::Heart,
        Self::Home,
        Self::Settings,
        Self::Person,
        Self::Play,
        Self::Pause,
        Self::Stop,
        Self::Map,
        Self::Wifi,
        Self::Bluetooth,
        Self::Moon,
        Self::Back,
        Self::Forward,
        Self::Bell,
        Self::BellFill,
        Self::Calendar,
        Self::Camera,
        Self::CameraFill,
        Self::Photo,
        Self::PhotoFill,
        Self::Doc,
        Self::DocFill,
        Self::Folder,
        Self::FolderFill,
        Self::HeartFill,
        Self::StarFill,
        Self::HouseFill,
        Self::PersonFill,
        Self::Location,
        Self::LocationFill,
        Self::Lock,
        Self::LockFill,
        Self::Eye,
        Self::EyeFill,
        Self::SunMax,
        Self::SunMaxFill,
        Self::MoonFill,
        Self::MapFill,
        Self::TrashFill,
        Self::PlusCircle,
        Self::PlusCircleFill,
        Self::MinusCircle,
        Self::MinusCircleFill,
        Self::CheckmarkCircleFill,
        Self::XmarkCircle,
        Self::PlayCircle,
        Self::PlayCircleFill,
        Self::PauseCircle,
        Self::PauseCircleFill,
        Self::ShoppingCart,
        Self::MusicNote,
        Self::SettingsFill,
    ];

    /// Number of names in the generated full catalog (1,322 Flutter
    /// `CupertinoIcons` entries; see the `catalog` submodule).
    pub const CATALOG_LEN: usize = catalog::CATALOG_LEN;

    /// Resolves a single-character glyph string back to its icon.
    ///
    /// Used by widget builders that accept glyph text (for example a list
    /// tile's `leading` string) so the node can be marked for the icon-font
    /// override instead of rendering in the ambient text font.
    #[must_use]
    pub fn from_glyph(glyph: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|icon| icon.glyph() == glyph)
    }

    /// Returns the `CupertinoIcons` font glyph as a string literal.
    ///
    /// The match is exhaustive, so [`FALLBACK_GLYPH`] is never returned for
    /// any variant (it exists only as legacy API for host registries and
    /// the no-fallback test).
    #[must_use]
    pub const fn glyph(self) -> &'static str {
        match self {
            Self::ChevronBack | Self::Back => "\u{f3cf}",
            Self::ChevronForward | Self::Forward => "\u{f3d1}",
            // `icons.dart:77-91`: the thin chevrons flanking the thick
            // `back`/`forward` pair above.
            Self::LeftChevron => "\u{f3d2}",
            Self::RightChevron => "\u{f3d3}",
            Self::Chevron => "\u{f5d5}",
            Self::Search => "\u{f4a5}",
            Self::Info => "\u{f44c}",
            Self::Checkmark => "\u{f3fd}",
            Self::Delete => "\u{f4c4}",
            Self::Share => "\u{f4ca}",
            Self::Plus => "\u{f489}",
            Self::Minus => "\u{f70f}",
            Self::ArrowUp => "\u{f366}",
            Self::ArrowDown => "\u{f35d}",
            Self::Refresh => "\u{f49a}",
            Self::Menu => "\u{f8b1}",
            Self::More => "\u{f46a}",
            Self::Edit => "\u{f37e}",
            Self::Copy => "\u{f634}",
            Self::Paste => "\u{f632}",
            Self::Cut => "\u{f7c9}",
            Self::Select => "\u{f3fe}",
            Self::Undo => "\u{f544}",
            Self::Redo => "\u{f549}",
            Self::Star => "\u{f81f}",
            Self::Heart => "\u{f442}",
            Self::Home => "\u{f447}",
            Self::Settings => "\u{f411}",
            Self::Person => "\u{f47d}",
            Self::Play => "\u{f487}",
            Self::Pause => "\u{f477}",
            Self::Stop => "\u{f828}",
            Self::Map => "\u{f703}",
            Self::Wifi => "\u{f89b}",
            Self::Bluetooth => "\u{f116}",
            Self::Moon => "\u{f716}",
            Self::Bell => "\u{f3e1}",
            Self::BellFill => "\u{f3e2}",
            Self::Calendar => "\u{f5b0}",
            Self::Camera => "\u{f3f5}",
            Self::CameraFill => "\u{f3f6}",
            Self::Photo => "\u{f767}",
            Self::PhotoFill => "\u{f768}",
            Self::Doc => "\u{f62d}",
            Self::DocFill => "\u{f631}",
            Self::Folder => "\u{f434}",
            Self::FolderFill => "\u{f435}",
            Self::HeartFill => "\u{f443}",
            Self::StarFill => "\u{f822}",
            Self::HouseFill => "\u{f6ca}",
            Self::PersonFill => "\u{f47e}",
            Self::Location => "\u{f6ee}",
            Self::LocationFill => "\u{f6f1}",
            Self::Lock => "\u{f4c8}",
            Self::LockFill => "\u{f4c9}",
            Self::Eye => "\u{f424}",
            Self::EyeFill => "\u{f425}",
            Self::SunMax => "\u{f4b6}",
            Self::SunMaxFill => "\u{f4b7}",
            Self::MoonFill => "\u{f719}",
            Self::MapFill => "\u{f704}",
            Self::TrashFill => "\u{f4c5}",
            Self::PlusCircle => "\u{f48a}",
            Self::PlusCircleFill => "\u{f48b}",
            Self::MinusCircle => "\u{f463}",
            Self::MinusCircleFill => "\u{f710}",
            Self::CheckmarkCircleFill => "\u{f3ff}",
            Self::XmarkCircle => "\u{f405}",
            Self::PlayCircle => "\u{f76f}",
            Self::PlayCircleFill => "\u{f770}",
            Self::PauseCircle => "\u{f736}",
            Self::PauseCircleFill => "\u{f737}",
            Self::ShoppingCart => "\u{f3f7}",
            Self::MusicNote => "\u{f46b}",
            Self::SettingsFill => "\u{f43d}",
            // `clear` and `xmark` are aliases of the same CupertinoIcons glyph.
            Self::Clear | Self::Close => "\u{f404}",
            // `clear_thick_circled` and `xmark_circle_fill` are aliases of
            // the same filled circled-x glyph (C58/C73 subset).
            Self::ClearThickCircled | Self::XmarkCircleFill => "\u{f36e}",
        }
    }

    /// Returns the stable semantic name (`"chevron_back"`, `"search"`, ...).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ChevronBack => "chevron_back",
            Self::ChevronForward => "chevron_forward",
            Self::LeftChevron => "left_chevron",
            Self::RightChevron => "right_chevron",
            Self::Chevron => "chevron",
            Self::Search => "search",
            Self::Clear => "clear",
            Self::Info => "info",
            Self::Checkmark => "checkmark",
            Self::Delete => "delete",
            Self::Share => "share",
            Self::Plus => "plus",
            Self::Minus => "minus",
            Self::ArrowUp => "arrow_up",
            Self::ArrowDown => "arrow_down",
            Self::Refresh => "refresh",
            Self::Menu => "menu",
            Self::More => "more",
            Self::Close => "close",
            Self::ClearThickCircled => "clear_thick_circled",
            Self::XmarkCircleFill => "xmark_circle_fill",
            Self::Edit => "edit",
            Self::Copy => "copy",
            Self::Paste => "paste",
            Self::Cut => "cut",
            Self::Select => "select",
            Self::Undo => "undo",
            Self::Redo => "redo",
            Self::Star => "star",
            Self::Heart => "heart",
            Self::Home => "home",
            Self::Settings => "settings",
            Self::Person => "person",
            Self::Play => "play",
            Self::Pause => "pause",
            Self::Stop => "stop",
            Self::Map => "map",
            Self::Wifi => "wifi",
            Self::Bluetooth => "bluetooth",
            Self::Moon => "moon",
            Self::Back => "back",
            Self::Forward => "forward",
            Self::Bell => "bell",
            Self::BellFill => "bell_fill",
            Self::Calendar => "calendar",
            Self::Camera => "camera",
            Self::CameraFill => "camera_fill",
            Self::Photo => "photo",
            Self::PhotoFill => "photo_fill",
            Self::Doc => "doc",
            Self::DocFill => "doc_fill",
            Self::Folder => "folder",
            Self::FolderFill => "folder_fill",
            Self::HeartFill => "heart_fill",
            Self::StarFill => "star_fill",
            Self::HouseFill => "house_fill",
            Self::PersonFill => "person_fill",
            Self::Location => "location",
            Self::LocationFill => "location_fill",
            Self::Lock => "lock",
            Self::LockFill => "lock_fill",
            Self::Eye => "eye",
            Self::EyeFill => "eye_fill",
            Self::SunMax => "sun_max",
            Self::SunMaxFill => "sun_max_fill",
            Self::MoonFill => "moon_fill",
            Self::MapFill => "map_fill",
            Self::TrashFill => "trash_fill",
            Self::PlusCircle => "plus_circle",
            Self::PlusCircleFill => "plus_circle_fill",
            Self::MinusCircle => "minus_circle",
            Self::MinusCircleFill => "minus_circle_fill",
            Self::CheckmarkCircleFill => "checkmark_circle_fill",
            Self::XmarkCircle => "xmark_circle",
            Self::PlayCircle => "play_circle",
            Self::PlayCircleFill => "play_circle_fill",
            Self::PauseCircle => "pause_circle",
            Self::PauseCircleFill => "pause_circle_fill",
            Self::ShoppingCart => "shopping_cart",
            Self::MusicNote => "music_note",
            Self::SettingsFill => "settings_fill",
        }
    }

    /// Returns the Flutter `CupertinoIcons` field name for this icon.
    ///
    /// For most variants this equals [`Self::name`]; the twelve whose
    /// historical Rust name differs from the Flutter field name return
    /// the canonical catalog key instead (`Edit` → `"pencil"`, `Menu` →
    /// `"bars"`, `SettingsFill` → `"gear_solid"`, ...).
    ///
    /// The name is a key of the generated catalog, so `glyph_for_name`
    /// applied to `flutter_name()` returns `Some(icon.glyph())` for every
    /// variant.
    #[must_use]
    pub const fn flutter_name(self) -> &'static str {
        match self {
            Self::Chevron => "chevron_down",
            Self::Menu => "bars",
            Self::More => "ellipsis",
            Self::Close => "xmark",
            Self::Edit => "pencil",
            Self::Copy => "doc_on_doc",
            Self::Paste => "doc_on_clipboard",
            Self::Cut => "scissors",
            Self::Select => "checkmark_circle",
            Self::Undo => "arrow_uturn_left",
            Self::Redo => "arrow_uturn_right",
            Self::SettingsFill => "gear_solid",
            other => other.name(),
        }
    }

    /// Resolves a name back to its curated icon, accepting both the
    /// stable Rust name ([`Self::name`]) and the Flutter field name
    /// ([`Self::flutter_name`]).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|icon| icon.name() == name || icon.flutter_name() == name)
    }

    /// Resolves any catalog name to its glyph.
    ///
    /// Flutter field names (the generated catalog's 1,322 keys, e.g.
    /// `"pencil"`, `"umbrella_fill"`) resolve directly; the curated
    /// legacy Rust names ([`Self::name`], e.g. `"edit"`) resolve through
    /// the typed subset as a fallback. Unknown names return `None`.
    #[must_use]
    pub fn glyph_for_name(name: &str) -> Option<&'static str> {
        catalog::glyph_for_name(name).or_else(|| Self::from_name(name).map(Self::glyph))
    }

    /// Resolves any catalog name to a builder-ready
    /// [`CupertinoIconSpec`] (CUPF-01): curated names (either
    /// vocabulary) become [`CupertinoIconSpec::Typed`], every other
    /// catalog name becomes [`CupertinoIconSpec::Named`], and
    /// unknown names return `None`.
    #[must_use]
    pub fn from_catalog_name(name: &'static str) -> Option<CupertinoIconSpec> {
        CupertinoIconSpec::from_catalog_name(name)
    }

    /// Resolves a generated-catalog index (`0..CATALOG_LEN`, in
    /// catalog part order) to a builder-ready [`CupertinoIconSpec`]
    /// (CUPF-01); out-of-range indices return `None`.
    #[must_use]
    pub fn from_catalog_index(index: usize) -> Option<CupertinoIconSpec> {
        CupertinoIconSpec::from_catalog_index(index)
    }

    /// Returns the `(name, glyph)` pair at generated-catalog
    /// `index` (0-based, in catalog part order), or `None` past
    /// [`Self::CATALOG_LEN`].
    #[must_use]
    pub fn glyph_for_index(index: usize) -> Option<(&'static str, &'static str)> {
        let mut remaining = index;
        for part in catalog::PARTS {
            if remaining < part.len() {
                return part.get(remaining).copied();
            }
            remaining -= part.len();
        }
        None
    }

    /// Registers the full generated catalog in `registry`.
    ///
    /// Every Flutter catalog name is inserted (replacing any existing
    /// glyph under the same name), followed by each curated
    /// [`Self::name`] alias that the catalog does not already define —
    /// so both `"pencil"` and `"edit"` resolve to the same glyph.
    pub fn register_catalog(registry: &mut UiIconRegistry) {
        catalog::register_catalog(registry);
        register_legacy_name_aliases(registry);
    }

    /// Returns `true` when Flutter would mirror this glyph in RTL.
    ///
    /// Mirrors `IconData.matchTextDirection`, which exactly four
    /// `CupertinoIcons` set (`icons.dart:77-91,278-293`): `left_chevron`,
    /// `right_chevron`, `back`, and `forward` — here [`Self::LeftChevron`],
    /// [`Self::RightChevron`], [`Self::Back`], and [`Self::Forward`].
    ///
    /// [`Self::ChevronBack`] and [`Self::ChevronForward`] carry the same
    /// codepoints as `back`/`forward` but do **not** flip in Flutter, so
    /// they stay unmirrored here too.
    #[must_use]
    pub const fn matches_text_direction(self) -> bool {
        matches!(
            self,
            Self::Back | Self::Forward | Self::LeftChevron | Self::RightChevron
        )
    }
}

/// A builder-ready icon reference covering the full Cupertino catalog
/// (CUPF-01).
///
/// [`CupertinoIconSpec::Typed`] wraps one of the 81 curated
/// [`CupertinoIcon`] variants (the common case, with RTL mirroring
/// for the four `matchTextDirection` glyphs).
///
/// [`Self::Named`] carries any of the other 1,322−81 Flutter
/// `CupertinoIcons` field names and resolves through
/// [`CupertinoIcon::glyph_for_name`] at spawn. Named icons are never
/// mirrored under RTL (the host picks the direction-specific name
/// explicitly), matching the foundation named-icon spawn path.
///
/// Unknown names resolve to `None` from [`Self::glyph`] and spawn with
/// the foundation fallback glyph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoIconSpec {
    /// One of the curated typed [`CupertinoIcon`] variants.
    Typed(CupertinoIcon),
    /// A Flutter catalog field name (e.g. `"umbrella_fill"`), listed
    /// in `cupertino/icons.dart`.
    Named(&'static str),
}

impl Default for CupertinoIconSpec {
    fn default() -> Self {
        Self::Typed(CupertinoIcon::default())
    }
}

impl From<CupertinoIcon> for CupertinoIconSpec {
    fn from(icon: CupertinoIcon) -> Self {
        Self::Typed(icon)
    }
}

impl CupertinoIconSpec {
    /// Wraps a curated typed icon.
    #[must_use]
    pub const fn typed(icon: CupertinoIcon) -> Self {
        Self::Typed(icon)
    }

    /// References a catalog icon by its Flutter field name without
    /// validating it (validation happens in [`Self::glyph`]); prefer
    /// [`Self::from_name`] when the name comes from configuration.
    #[must_use]
    pub const fn named(name: &'static str) -> Self {
        Self::Named(name)
    }

    /// Resolves a catalog name (Flutter field name or curated legacy
    /// Rust name) to a spec: curated icons become
    /// [`Self::Typed`], catalog-only names become [`Self::Named`],
    /// and unknown names return `None`.
    #[must_use]
    pub fn from_name(name: &'static str) -> Option<Self> {
        Self::from_catalog_name(name)
    }

    /// Alias of [`Self::from_name`] naming the generated catalog
    /// explicitly.
    #[must_use]
    pub fn from_catalog_name(name: &'static str) -> Option<Self> {
        CupertinoIcon::glyph_for_name(name)?;
        Some(CupertinoIcon::from_name(name).map_or(Self::Named(name), Self::Typed))
    }

    /// Resolves a generated-catalog index (`0..CupertinoIcon::CATALOG_LEN`)
    /// to a spec; out-of-range indices return `None`.
    #[must_use]
    pub fn from_catalog_index(index: usize) -> Option<Self> {
        let (name, _glyph) = CupertinoIcon::glyph_for_index(index)?;
        Self::from_catalog_name(name)
    }

    /// The glyph this spec paints, or `None` for an unregistered
    /// [`Self::Named`] name.
    #[must_use]
    pub fn glyph(self) -> Option<&'static str> {
        match self {
            Self::Typed(icon) => Some(icon.glyph()),
            Self::Named(name) => CupertinoIcon::glyph_for_name(name),
        }
    }

    /// The catalog identity of this spec: the Flutter field name
    /// for typed icons, the carried name for named ones.
    #[must_use]
    pub const fn name(self) -> Option<&'static str> {
        match self {
            Self::Typed(icon) => Some(icon.flutter_name()),
            Self::Named(name) => Some(name),
        }
    }

    /// The wrapped typed icon, when this spec is [`Self::Typed`].
    #[must_use]
    pub const fn typed_icon(self) -> Option<CupertinoIcon> {
        match self {
            Self::Typed(icon) => Some(icon),
            Self::Named(_) => None,
        }
    }

    /// Returns `true` for [`Self::Typed`] specs.
    #[must_use]
    pub const fn is_typed(self) -> bool {
        matches!(self, Self::Typed(_))
    }

    /// Returns `true` when Flutter would mirror this glyph in RTL
    /// (only the four typed `matchTextDirection` icons; named
    /// catalog icons are never mirrored — see the type docs).
    #[must_use]
    pub const fn matches_text_direction(self) -> bool {
        match self {
            Self::Typed(icon) => icon.matches_text_direction(),
            Self::Named(_) => false,
        }
    }
}

/// Registers each curated [`CupertinoIcon::name`] that is not a Flutter
/// catalog key (the twelve legacy aliases) without replacing any glyph
/// the registry already holds under that name.
fn register_legacy_name_aliases(registry: &mut UiIconRegistry) {
    for icon in CupertinoIcon::ALL.iter().copied() {
        registry
            .glyphs
            .entry(icon.name())
            .or_insert_with(|| icon.glyph());
    }
}

/// Registers the full generated catalog in `registry`; free-function
/// form of [`CupertinoIcon::register_catalog`].
pub fn register_catalog(registry: &mut UiIconRegistry) {
    CupertinoIcon::register_catalog(registry);
}

/// Fills every catalog glyph `registry` does not already define,
/// preserving host-registered glyphs under the same names. Used by
/// `CupertinoFoundationsPlugin`, which pre-fills the shared
/// [`UiIconRegistry`] (host entries registered before the plugin win,
/// entries written afterwards win over the catalog).
#[allow(
    clippy::redundant_pub_crate,
    reason = "shared with the foundations plugin that pre-fills the registry"
)]
pub(crate) fn ensure_cupertino_catalog_registered(registry: &mut UiIconRegistry) {
    catalog::register_catalog_missing(registry);
    register_legacy_name_aliases(registry);
}

/// Maps [`CupertinoIcon`]s to optional glyph overrides.
///
/// The registry stores only overrides; icons without an entry keep their
/// built-in `CupertinoIcons` glyph. This mirrors
/// `bevy_ui_foundation::UiIconRegistry`, but keys on the typed
/// [`CupertinoIcon`] instead of a string name.
#[derive(Resource, Debug, Clone, Default)]
pub struct CupertinoIconRegistry {
    overrides: HashMap<CupertinoIcon, &'static str>,
}

impl CupertinoIconRegistry {
    /// Creates an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers (or replaces) the glyph override for `icon`.
    pub fn set_override(&mut self, icon: CupertinoIcon, glyph: &'static str) {
        self.overrides.insert(icon, glyph);
    }

    /// Removes the override for `icon`, returning the previous glyph.
    #[must_use]
    pub fn clear_override(&mut self, icon: CupertinoIcon) -> Option<&'static str> {
        self.overrides.remove(&icon)
    }

    /// Returns the override for `icon`, if one is registered.
    #[must_use]
    pub fn override_for(&self, icon: CupertinoIcon) -> Option<&'static str> {
        self.overrides.get(&icon).copied()
    }

    /// Resolves `icon` to its override or its built-in glyph.
    #[must_use]
    pub fn resolve(&self, icon: CupertinoIcon) -> &'static str {
        self.override_for(icon).unwrap_or_else(|| icon.glyph())
    }

    /// Returns `true` while no override is registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.overrides.is_empty()
    }

    /// Number of registered overrides.
    #[must_use]
    pub fn len(&self) -> usize {
        self.overrides.len()
    }
}

/// Component linking an icon text entity to its semantic [`CupertinoIcon`].
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
#[component(on_insert = bevy_ui_foundation::center_icon_glyph)]
pub struct CupertinoIconGlyph(pub CupertinoIcon);

/// Optional `VoiceOver` label for an icon entity (Flutter's
/// `Icon.semanticLabel`, `icons.dart:37-55`).
///
/// [`sync_cupertino_icons_system`] writes the label onto the entity's
/// semantics properties (creating labelled image-role properties when
/// the entity has none yet; WP-5/A-07). Decorative icons simply omit
/// this component.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoIconSemanticLabel(pub &'static str);

/// Diagnostic state for the missing-icon-font warning.
///
/// [`sync_cupertino_icons_system`] increments this exactly once (per app)
/// when icon glyphs exist without a [`CupertinoIconFontOverride`] and
/// without a per-icon [`CupertinoIconRegistry`] override, so hosts see a
/// single `bevy::log::warn!` instead of silent fallback boxes.
///
/// Registered by `CupertinoFoundationsPlugin`.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CupertinoIconFontWarningState {
    warnings: u32,
}

impl CupertinoIconFontWarningState {
    /// Number of missing-font warnings emitted so far (0 or 1 in
    /// practice; the sync warns once per app).
    #[must_use]
    pub const fn warning_count(&self) -> u32 {
        self.warnings
    }

    /// Returns `true` once the missing-font warning has fired.
    #[must_use]
    pub const fn has_warned(&self) -> bool {
        self.warnings > 0
    }
}

/// Handle of the `CupertinoIcons` font applied to every icon text node.
///
/// Hosts load `CupertinoIcons.ttf` (from Flutter's `cupertino_icons`
/// package) and insert this resource; [`apply_cupertino_icon_font_system`]
/// then assigns it to the `TextFont` of every [`CupertinoIconGlyph`] entity.
///
/// Without the resource, icons keep the ambient text font and their
/// private-use-area glyphs render as fallback boxes.
#[derive(Resource, Debug, Clone)]
pub struct CupertinoIconFontOverride(pub Handle<Font>);

/// Assigns the [`CupertinoIconFontOverride`] font to every icon text node.
///
/// Icons with a glyph override in [`CupertinoIconRegistry`] keep the ambient
/// font, so hosts that ship a custom icon font stay composable. The system is
/// a no-op while no override resource is inserted.
///
/// Registered in `PostUpdate`/`UiSystems::Prepare` before
/// `bevy_text::detect_text_needs_rerender` (see
/// `CupertinoFoundationsPlugin`), so the assignment lands before Bevy
/// marks text for re-render and before the `UiSystems::Content` measure
/// pass shapes the glyphs.
///
/// The assigned icons carry [`UiPinnedTextFont`], so an app-wide font
/// override leaves them alone. The idle pass also watches `Changed<TextFont>`
/// for hosts that write the font of an icon without looking at that marker.
pub fn apply_cupertino_icon_font_system(
    override_font: Option<Res<CupertinoIconFontOverride>>,
    registry: Option<Res<CupertinoIconRegistry>>,
    mut commands: Commands,
    mut glyphs: ParamSet<(
        Query<
            (
                Entity,
                &CupertinoIconGlyph,
                &mut TextFont,
                Has<UiPinnedTextFont>,
            ),
            Or<(
                Added<CupertinoIconGlyph>,
                Changed<CupertinoIconGlyph>,
                Changed<TextFont>,
            )>,
        >,
        Query<(
            Entity,
            &CupertinoIconGlyph,
            &mut TextFont,
            Has<UiPinnedTextFont>,
        )>,
    )>,
) {
    let Some(override_font) = override_font else {
        return;
    };
    let changed_inputs =
        override_font.is_changed() || registry.as_ref().is_some_and(DetectChanges::is_changed);
    let target = FontSource::Handle(override_font.0.clone());
    // `Mut` keeps an equal font unmarked; `&mut TextFont` would not.
    let mut apply =
        |entity: Entity, icon: &CupertinoIconGlyph, font: &mut Mut<TextFont>, pinned: bool| {
            let has_own_font = registry
                .as_deref()
                .is_none_or(|registry| registry.override_for(icon.0).is_none());
            if has_own_font != pinned {
                let mut icon = commands.entity(entity);
                if has_own_font {
                    icon.try_insert(UiPinnedTextFont);
                } else {
                    icon.try_remove::<UiPinnedTextFont>();
                }
            }
            if has_own_font && font.font != target {
                font.font = target.clone();
            }
        };
    // Idle frames only touch added/changed glyphs (plus glyphs whose
    // `TextFont` a host override rewrote — see the system docs); a
    // font-override or registry change re-applies to every icon
    // (spawn-initial state arrives via `Added`, never skipped).
    if changed_inputs {
        for (entity, icon, mut font, pinned) in &mut glyphs.p1() {
            apply(entity, icon, &mut font, pinned);
        }
    } else {
        for (entity, icon, mut font, pinned) in &mut glyphs.p0() {
            apply(entity, icon, &mut font, pinned);
        }
    }
}

/// Resolves the glyph `sync_cupertino_icons_system` writes for `icon`.
///
/// A registry override always wins. Otherwise, under an RTL theme
/// direction, a [`CupertinoIcon::matches_text_direction`] icon mirrors to
/// its opposite-direction counterpart (`Back` ↔ `Forward` and
/// `LeftChevron` ↔ `RightChevron`, the mirrors `bevy_ui` text can
/// express without a render-side flip).
///
/// Every other icon keeps its own glyph.
fn resolved_icon_glyph(
    icon: CupertinoIcon,
    registry: Option<&CupertinoIconRegistry>,
    rtl: bool,
) -> &'static str {
    if let Some(override_glyph) = registry.and_then(|registry| registry.override_for(icon)) {
        return override_glyph;
    }
    if rtl && icon.matches_text_direction() {
        return match icon {
            CupertinoIcon::Back => CupertinoIcon::Forward.glyph(),
            CupertinoIcon::Forward => CupertinoIcon::Back.glyph(),
            CupertinoIcon::LeftChevron => CupertinoIcon::RightChevron.glyph(),
            CupertinoIcon::RightChevron => CupertinoIcon::LeftChevron.glyph(),
            _ => icon.glyph(),
        };
    }
    icon.glyph()
}

/// Syncs one icon row; returns whether the icon needs the icon font
/// (no registry override), for the missing-font warning.
///
/// `rtl` is the entity's effective (scoped) direction and `icon_theme`
/// the effective icon theme on a full re-resolve pass (`None` on the
/// added/changed-rows pass, where spawn-time values stand).
///
/// A full pass rewrites `TextFont.font_variations` from it (WP-24-7,
/// CUP-F02), mirroring the spawn-time projection in
/// `components::shared::spawn_icon_text`.
#[allow(
    clippy::too_many_arguments,
    reason = "one icon row: the glyph query tuple plus registry/direction/icon-theme/commands"
)]
fn sync_one_icon(
    entity: Entity,
    icon: CupertinoIconGlyph,
    text: &mut Mut<Text>,
    font: &mut Mut<TextFont>,
    label: Option<&CupertinoIconSemanticLabel>,
    node: Option<&mut Mut<SemanticsProperties>>,
    registry: Option<&CupertinoIconRegistry>,
    rtl: bool,
    icon_theme: Option<CupertinoIconThemeData>,
    commands: &mut Commands,
) -> bool {
    let needs_font = registry.is_none_or(|registry| registry.override_for(icon.0).is_none());
    let glyph = resolved_icon_glyph(icon.0, registry, rtl);
    if text.0 != glyph {
        glyph.clone_into(&mut text.0);
    }
    if let Some(icon_theme) = icon_theme {
        let variations = icon_theme.font_variations();
        if font.font_variations != variations {
            font.font_variations = variations;
        }
    }
    if let Some(label) = label {
        if let Some(properties) = node {
            if properties.label.as_deref() != Some(label.0) {
                properties.label = Some(label.0.to_owned());
            }
        } else {
            let properties = SemanticsProperties::new(accesskit::Role::Image).label(label.0);
            commands.entity(entity).try_insert(properties);
        }
    }
    needs_font
}

/// Copies resolved glyphs into the [`Text`] of every icon entity, mirrors
/// RTL-flippable icons, writes semantic labels, and warns once about a
/// missing icon font.
///
/// Direction and icon theme resolve through the nearest
/// [`CupertinoThemeScope`] snapshot when one governs the icon
/// (WP-24-7, CUP-F02). Flutter's `CupertinoTheme` subtree carries its
/// implied `IconTheme` and direction to every descendant
/// (`cupertino/theme.dart:69-73,122-131`).
///
/// So a scoped RTL flips the `matchTextDirection` glyphs under an LTR
/// global theme, and a scope edit re-resolves every icon's glyph and
/// variable-font axes.
///
/// The system is safe in headless apps: with no icons spawned it only
/// iterates an empty query. A registry override suppresses both the RTL
/// mirror and the missing-font warning for that icon; a registered
/// [`CupertinoIconFontOverride`] suppresses the warning entirely.
#[allow(
    clippy::too_many_arguments,
    reason = "the cohesive icon sync: theme/registry/font inputs plus the scope dirty signals and glyph queries share one gated pass"
)]
pub fn sync_cupertino_icons_system(
    theme: Option<Res<CupertinoThemeData>>,
    registry: Option<Res<CupertinoIconRegistry>>,
    font_override: Option<Res<CupertinoIconFontOverride>>,
    mut warning: Option<ResMut<CupertinoIconFontWarningState>>,
    mut warned_local: Local<bool>,
    mut glyphs: ParamSet<(
        Query<
            (
                Entity,
                &CupertinoIconGlyph,
                &mut Text,
                &mut TextFont,
                Option<&CupertinoIconSemanticLabel>,
                Option<&mut SemanticsProperties>,
            ),
            Or<(
                Added<CupertinoIconGlyph>,
                Changed<CupertinoIconGlyph>,
                Changed<Text>,
                Changed<CupertinoIconSemanticLabel>,
            )>,
        >,
        Query<(
            Entity,
            &CupertinoIconGlyph,
            &mut Text,
            &mut TextFont,
            Option<&CupertinoIconSemanticLabel>,
            Option<&mut SemanticsProperties>,
        )>,
    )>,
    theme_scopes_changed: Query<Ref<CupertinoThemeScope>>,
    theme_scopes: Query<&CupertinoThemeScope>,
    parents: Query<&ChildOf>,
    mut removed_theme_scopes: RemovedComponents<CupertinoThemeScope>,
    reparented: Query<(), Or<(Added<ChildOf>, Changed<ChildOf>)>>,
    mut commands: Commands,
) {
    let fallback_direction = theme
        .as_ref()
        .map_or(CupertinoTextDirection::Ltr, |theme| theme.direction);
    // A scope add/edit/remove or a reparenting dues the full pass just
    // like a global theme edit (CUP-F02): scoped direction/icon-theme
    // changes must reach already-spawned icons.
    let scope_dirty = removed_theme_scopes.read().count() > 0
        || theme_scopes_changed.iter().any(|scope| scope.is_changed())
        || reparented.iter().next().is_some();
    let changed_inputs = theme.as_ref().is_some_and(DetectChanges::is_changed)
        || registry.as_ref().is_some_and(DetectChanges::is_changed)
        || scope_dirty;
    let fallback_theme = CupertinoThemeData::default();
    let global_theme = theme.as_deref().unwrap_or(&fallback_theme);
    let registry = registry.as_deref();
    let mut needs_font = false;
    // Idle frames only touch added/changed glyph rows; a theme, scope,
    // or registry change re-resolves every icon (spawn-initial state
    // arrives via `Added`, never skipped). The full pass also rewrites
    // the effective icon theme's variable-font axes.
    if changed_inputs {
        for (entity, icon, mut text, mut font, label, mut node) in &mut glyphs.p1() {
            let rtl = matches!(
                scoped_direction_or(entity, fallback_direction, &theme_scopes, &parents),
                CupertinoTextDirection::Rtl
            );
            let icon_theme = scoped_icon_theme(entity, global_theme, &theme_scopes, &parents);
            needs_font |= sync_one_icon(
                entity,
                *icon,
                &mut text,
                &mut font,
                label,
                node.as_mut(),
                registry,
                rtl,
                Some(icon_theme),
                &mut commands,
            );
        }
    } else {
        for (entity, icon, mut text, mut font, label, mut node) in &mut glyphs.p0() {
            let rtl = matches!(
                scoped_direction_or(entity, fallback_direction, &theme_scopes, &parents),
                CupertinoTextDirection::Rtl
            );
            needs_font |= sync_one_icon(
                entity,
                *icon,
                &mut text,
                &mut font,
                label,
                node.as_mut(),
                registry,
                rtl,
                None,
                &mut commands,
            );
        }
    }
    if needs_font && font_override.is_none() && !*warned_local {
        *warned_local = true;
        if let Some(warning) = warning.as_deref_mut() {
            warning.warnings += 1;
        }
        bevy::log::warn!(
            "Cupertino icons are in use but no CupertinoIcons font is registered: \
             insert a CupertinoIconFontOverride (or per-icon \
             CupertinoIconRegistry overrides), otherwise glyphs render as \
             fallback boxes"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{CupertinoIcon, CupertinoIconRegistry, FALLBACK_GLYPH};

    #[test]
    fn every_icon_has_a_non_empty_glyph_and_name() {
        for icon in CupertinoIcon::ALL.iter().copied() {
            assert_ne!(icon.glyph(), "");
            assert_ne!(icon.name(), "");
        }
    }

    #[test]
    fn glyphs_follow_the_cupertino_icons_codepoints() {
        assert_eq!(CupertinoIcon::ChevronBack.glyph(), "\u{f3cf}");
        assert_eq!(CupertinoIcon::ChevronForward.glyph(), "\u{f3d1}");
        // Flutter `icons.dart:77-91`: thin `left_chevron`/`right_chevron`.
        assert_eq!(CupertinoIcon::LeftChevron.glyph(), "\u{f3d2}");
        assert_eq!(CupertinoIcon::RightChevron.glyph(), "\u{f3d3}");
        assert_eq!(CupertinoIcon::Search.glyph(), "\u{f4a5}");
        assert_eq!(CupertinoIcon::Checkmark.glyph(), "\u{f3fd}");
        assert_eq!(CupertinoIcon::Home.glyph(), "\u{f447}");
        assert_eq!(CupertinoIcon::Play.glyph(), "\u{f487}");
        assert_eq!(CupertinoIcon::Map.glyph(), "\u{f703}");
        assert_eq!(CupertinoIcon::Wifi.glyph(), "\u{f89b}");
        assert_eq!(CupertinoIcon::Bluetooth.glyph(), "\u{f116}");
        assert_eq!(CupertinoIcon::Moon.glyph(), "\u{f716}");
        // Flutter `icons.dart:787-791,9712-9716`: both circled-x aliases are
        // U+F36E, distinct from the plain `clear`/`xmark` cross at U+F404.
        assert_eq!(CupertinoIcon::ClearThickCircled.glyph(), "\u{f36e}");
        assert_eq!(CupertinoIcon::XmarkCircleFill.glyph(), "\u{f36e}");
        assert_eq!(CupertinoIcon::Clear.glyph(), "\u{f404}");
        assert_eq!(CupertinoIcon::Close.glyph(), "\u{f404}");
        assert_ne!(CupertinoIcon::Star.glyph(), FALLBACK_GLYPH);
        // Curated catalog additions, codepoints from `icons.dart`:
        // `heart_fill`/`star_fill` filled variants, `house_fill` tab icon,
        // `checkmark_circle_fill`, and the `play_circle_fill` transport.
        assert_eq!(CupertinoIcon::HeartFill.glyph(), "\u{f443}");
        assert_eq!(CupertinoIcon::StarFill.glyph(), "\u{f822}");
        assert_eq!(CupertinoIcon::HouseFill.glyph(), "\u{f6ca}");
        assert_eq!(CupertinoIcon::CheckmarkCircleFill.glyph(), "\u{f3ff}");
        assert_eq!(CupertinoIcon::PlayCircleFill.glyph(), "\u{f770}");
        assert_eq!(CupertinoIcon::Bell.glyph(), "\u{f3e1}");
        assert_eq!(CupertinoIcon::Calendar.glyph(), "\u{f5b0}");
    }

    #[test]
    fn back_and_forward_flip_in_rtl_but_chevrons_do_not() {
        // Flutter `icons.dart:77-91,278-293`: exactly `left_chevron`,
        // `right_chevron`, `back` (0xf3cf), and `forward` (0xf3d1) set
        // `matchTextDirection: true`; the `chevron_back` /
        // `chevron_forward` icons do not.
        assert!(CupertinoIcon::Back.matches_text_direction());
        assert!(CupertinoIcon::Forward.matches_text_direction());
        assert!(CupertinoIcon::LeftChevron.matches_text_direction());
        assert!(CupertinoIcon::RightChevron.matches_text_direction());
        assert!(!CupertinoIcon::ChevronBack.matches_text_direction());
        assert!(!CupertinoIcon::ChevronForward.matches_text_direction());
        assert_eq!(
            CupertinoIcon::Back.glyph(),
            CupertinoIcon::ChevronBack.glyph()
        );
        assert_eq!(
            CupertinoIcon::Forward.glyph(),
            CupertinoIcon::ChevronForward.glyph()
        );
    }

    #[test]
    fn sample_glyphs_are_distinct() {
        let sample = [
            CupertinoIcon::ChevronBack,
            CupertinoIcon::Search,
            CupertinoIcon::Checkmark,
            CupertinoIcon::Plus,
            CupertinoIcon::Star,
            CupertinoIcon::Home,
        ];
        for (index, icon) in sample.iter().enumerate() {
            for other in &sample[index + 1..] {
                assert_ne!(icon.glyph(), other.glyph());
            }
        }
    }

    #[test]
    fn names_are_unique_and_stable() {
        for (index, icon) in CupertinoIcon::ALL.iter().enumerate() {
            assert_eq!(icon.name(), CupertinoIcon::ALL[index].name());
            for other in &CupertinoIcon::ALL[index + 1..] {
                assert_ne!(icon.name(), other.name());
            }
        }
    }

    #[test]
    fn catalog_has_1322_unique_flutter_names() {
        use std::collections::HashSet;

        use super::catalog::{CATALOG_LEN, PARTS};

        // Flutter `cupertino/icons.dart` declares 1,322 `IconData`
        // constants (verified by generation at `2046a671465`).
        assert_eq!(CATALOG_LEN, 1_322);
        let mut names = HashSet::new();
        let mut count = 0_usize;
        for part in &PARTS {
            for &(name, glyph) in *part {
                count += 1;
                assert_ne!(glyph, "", "catalog entry {name} has an empty glyph");
                assert!(names.insert(name), "duplicate catalog name {name}");
            }
        }
        assert_eq!(count, 1_322);
        assert_eq!(names.len(), 1_322);
    }

    #[test]
    fn curated_icons_are_a_subset_of_the_catalog_under_both_names() {
        for icon in CupertinoIcon::ALL.iter().copied() {
            // The Flutter field name and the legacy Rust name both
            // resolve to the variant's own glyph.
            assert_eq!(
                CupertinoIcon::glyph_for_name(icon.flutter_name()),
                Some(icon.glyph())
            );
            assert_eq!(
                CupertinoIcon::glyph_for_name(icon.name()),
                Some(icon.glyph())
            );
            assert_eq!(CupertinoIcon::from_name(icon.flutter_name()), Some(icon));
            assert_eq!(CupertinoIcon::from_name(icon.name()), Some(icon));
        }
        // The canonical Flutter names whose Rust alias differs
        // (CUP-06): `pencil`/`doc_on_doc`/`bars`/`chevron_down`/
        // `gear_solid` in `icons.dart`.
        assert_eq!(
            CupertinoIcon::from_name("pencil"),
            Some(CupertinoIcon::Edit)
        );
        assert_eq!(
            CupertinoIcon::from_name("doc_on_doc"),
            Some(CupertinoIcon::Copy)
        );
        assert_eq!(CupertinoIcon::from_name("bars"), Some(CupertinoIcon::Menu));
        assert_eq!(
            CupertinoIcon::from_name("chevron_down"),
            Some(CupertinoIcon::Chevron)
        );
        assert_eq!(
            CupertinoIcon::from_name("gear_solid"),
            Some(CupertinoIcon::SettingsFill)
        );
        // Catalog-only glyph beyond the typed subset (`umbrella_fill`,
        // `U+F889` in `icons.dart`).
        assert_eq!(
            CupertinoIcon::glyph_for_name("umbrella_fill"),
            Some("\u{f889}")
        );
        assert_eq!(
            CupertinoIcon::glyph_for_name("definitely_not_a_cupertino_icon"),
            None
        );
    }

    #[test]
    fn register_catalog_fills_the_foundation_registry() {
        use bevy_ui_foundation::UiIconRegistry;

        let mut registry = UiIconRegistry::new();
        CupertinoIcon::register_catalog(&mut registry);
        assert_eq!(registry.resolve("umbrella_fill"), "\u{f889}");
        assert_eq!(registry.resolve("left_chevron"), "\u{f3d2}");
        assert_eq!(registry.resolve("right_chevron"), "\u{f3d3}");
        // Both vocabularies resolve: Flutter name and legacy Rust name.
        assert_eq!(registry.resolve("pencil"), CupertinoIcon::Edit.glyph());
        assert_eq!(registry.resolve("edit"), CupertinoIcon::Edit.glyph());
        // 1,322 catalog names plus the 12 legacy aliases the catalog
        // does not define.
        assert_eq!(registry.glyphs.len(), 1_322 + 12);

        // Re-registering replaces host edits under catalog names.
        registry.register_glyph("pencil", "X");
        CupertinoIcon::register_catalog(&mut registry);
        assert_eq!(registry.resolve("pencil"), CupertinoIcon::Edit.glyph());

        // The free-function form delegates to the same registration.
        registry.register_glyph("pencil", "X");
        super::register_catalog(&mut registry);
        assert_eq!(registry.resolve("pencil"), CupertinoIcon::Edit.glyph());
    }

    #[test]
    fn foundations_plugin_prefills_catalog_and_preserves_host_glyphs() {
        use bevy::app::App;
        use bevy_ui_foundation::UiIconRegistry;

        use crate::foundations::CupertinoFoundationsPlugin;

        // A fresh host registry arrives pre-filled with the catalog.
        let mut app = App::new();
        app.add_plugins(CupertinoFoundationsPlugin);
        {
            let registry = app.world().resource::<UiIconRegistry>();
            assert_eq!(registry.resolve("umbrella_fill"), "\u{f889}");
            assert_eq!(registry.resolve("pencil"), CupertinoIcon::Edit.glyph());
        }

        // A host glyph registered before the plugin wins over the
        // catalog entry of the same name; the rest still fills in.
        let mut app = App::new();
        let mut host = UiIconRegistry::new();
        host.register_glyph("pencil", "X");
        app.insert_resource(host);
        app.add_plugins(CupertinoFoundationsPlugin);
        {
            let registry = app.world().resource::<UiIconRegistry>();
            assert_eq!(registry.resolve("pencil"), "X");
            assert_eq!(registry.resolve("umbrella_fill"), "\u{f889}");
        }
    }

    #[test]
    fn registry_overrides_and_falls_back() {
        let mut registry = CupertinoIconRegistry::default();
        assert!(registry.is_empty());
        assert_eq!(
            registry.resolve(CupertinoIcon::Search),
            CupertinoIcon::Search.glyph()
        );

        registry.set_override(CupertinoIcon::Search, "\u{1f50d}");
        assert_eq!(registry.len(), 1);
        assert_eq!(
            registry.override_for(CupertinoIcon::Search),
            Some("\u{1f50d}")
        );
        assert_eq!(registry.resolve(CupertinoIcon::Search), "\u{1f50d}");

        assert_eq!(
            registry.clear_override(CupertinoIcon::Search),
            Some("\u{1f50d}")
        );
        assert!(registry.is_empty());
    }

    #[test]
    fn icon_font_override_applies_only_to_icon_glyphs() {
        use bevy::app::App;
        use bevy::asset::Handle;
        use bevy::text::{Font, FontSource, TextFont};
        use bevy::ui::widget::Text;

        use super::{
            CupertinoIcon, CupertinoIconFontOverride, CupertinoIconGlyph, CupertinoIconRegistry,
        };
        use crate::foundations::CupertinoFoundationsPlugin;

        let mut app = App::new();
        app.add_plugins(CupertinoFoundationsPlugin);
        let handle: Handle<Font> = Handle::default();
        app.insert_resource(CupertinoIconFontOverride(handle.clone()));
        app.world_mut()
            .resource_mut::<CupertinoIconRegistry>()
            .set_override(CupertinoIcon::Home, "H");

        let icon = app
            .world_mut()
            .spawn((
                CupertinoIconGlyph(CupertinoIcon::Search),
                Text::new(CupertinoIcon::Search.glyph()),
                TextFont::default(),
            ))
            .id();
        let custom = app
            .world_mut()
            .spawn((
                CupertinoIconGlyph(CupertinoIcon::Home),
                Text::new("H"),
                TextFont::default(),
            ))
            .id();
        let plain = app
            .world_mut()
            .spawn((Text::new("label"), TextFont::default()))
            .id();

        app.update();

        let target = FontSource::Handle(handle);
        assert!(
            app.world()
                .get::<TextFont>(icon)
                .is_some_and(|font| font.font == target)
        );
        // Registry-overridden glyphs keep the ambient font (custom icon sets).
        assert!(
            app.world()
                .get::<TextFont>(custom)
                .is_some_and(|font| { font.font == FontSource::default() })
        );
        assert!(
            app.world()
                .get::<TextFont>(plain)
                .is_some_and(|font| { font.font == FontSource::default() })
        );
    }

    #[test]
    fn rtl_flips_match_text_direction_icons_and_never_overrides() {
        use bevy::app::App;
        use bevy::ui::widget::Text;

        use super::{CupertinoIcon, CupertinoIconGlyph, CupertinoIconRegistry};
        use crate::foundations::CupertinoFoundationsPlugin;
        use crate::foundations::theme::{CupertinoTextDirection, CupertinoThemeData};

        let mut app = App::new();
        app.add_plugins(CupertinoFoundationsPlugin);
        let spawn = |app: &mut App, icon: CupertinoIcon| {
            app.world_mut()
                .spawn((CupertinoIconGlyph(icon), Text::new(icon.glyph())))
                .id()
        };
        let back = spawn(&mut app, CupertinoIcon::Back);
        let forward = spawn(&mut app, CupertinoIcon::Forward);
        let left = spawn(&mut app, CupertinoIcon::LeftChevron);
        let right = spawn(&mut app, CupertinoIcon::RightChevron);
        let chevron = spawn(&mut app, CupertinoIcon::ChevronBack);
        let text_of = |app: &App, entity: bevy::ecs::entity::Entity| {
            app.world()
                .get::<Text>(entity)
                .map_or_else(String::new, |text| text.0.clone())
        };

        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .direction = CupertinoTextDirection::Rtl;
        app.update();
        assert_eq!(text_of(&app, back), CupertinoIcon::Forward.glyph());
        assert_eq!(text_of(&app, forward), CupertinoIcon::Back.glyph());
        // The thin chevrons mirror as a pair (`left_chevron` ↔
        // `right_chevron`, `icons.dart:77-91`).
        assert_eq!(text_of(&app, left), CupertinoIcon::RightChevron.glyph());
        assert_eq!(text_of(&app, right), CupertinoIcon::LeftChevron.glyph());
        // The non-flipping chevron variant keeps its own glyph in RTL.
        assert_eq!(text_of(&app, chevron), CupertinoIcon::ChevronBack.glyph());

        // A registry override suppresses the mirror for that icon.
        app.world_mut()
            .resource_mut::<CupertinoIconRegistry>()
            .set_override(CupertinoIcon::Back, "B");
        app.update();
        assert_eq!(text_of(&app, back), "B");

        // Back in LTR restores the unmirrored glyphs.
        assert!(
            app.world_mut()
                .resource_mut::<CupertinoIconRegistry>()
                .clear_override(CupertinoIcon::Back)
                .is_some()
        );
        app.world_mut()
            .resource_mut::<CupertinoThemeData>()
            .direction = CupertinoTextDirection::Ltr;
        app.update();
        assert_eq!(text_of(&app, back), CupertinoIcon::Back.glyph());
        assert_eq!(text_of(&app, forward), CupertinoIcon::Forward.glyph());
        assert_eq!(text_of(&app, left), CupertinoIcon::LeftChevron.glyph());
        assert_eq!(text_of(&app, right), CupertinoIcon::RightChevron.glyph());
    }

    #[test]
    fn missing_icon_font_warns_once_per_app() {
        use bevy::app::App;
        use bevy::asset::Handle;
        use bevy::text::Font;
        use bevy::ui::widget::Text;

        use super::{
            CupertinoIcon, CupertinoIconFontOverride, CupertinoIconFontWarningState,
            CupertinoIconGlyph,
        };
        use crate::foundations::CupertinoFoundationsPlugin;

        let mut app = App::new();
        app.add_plugins(CupertinoFoundationsPlugin);
        app.world_mut().spawn((
            CupertinoIconGlyph(CupertinoIcon::Search),
            Text::new(CupertinoIcon::Search.glyph()),
        ));
        app.update();
        app.update();
        app.update();
        assert_eq!(
            app.world()
                .resource::<CupertinoIconFontWarningState>()
                .warning_count(),
            1
        );
        assert!(
            app.world()
                .resource::<CupertinoIconFontWarningState>()
                .has_warned()
        );

        // With a font override registered there is nothing to warn about.
        let mut app = App::new();
        app.add_plugins(CupertinoFoundationsPlugin);
        let handle: Handle<Font> = Handle::default();
        app.insert_resource(CupertinoIconFontOverride(handle));
        app.world_mut().spawn((
            CupertinoIconGlyph(CupertinoIcon::Search),
            Text::new(CupertinoIcon::Search.glyph()),
        ));
        app.update();
        assert_eq!(
            app.world()
                .resource::<CupertinoIconFontWarningState>()
                .warning_count(),
            0
        );
    }

    #[test]
    fn semantic_label_lands_on_the_accessibility_node() {
        use bevy::app::App;
        use bevy::ui::widget::Text;
        use bevy_a11y::AccessibilityNode;

        use super::{CupertinoIcon, CupertinoIconGlyph, CupertinoIconSemanticLabel};
        use crate::foundations::CupertinoFoundationsPlugin;

        let mut app = App::new();
        app.add_plugins(CupertinoFoundationsPlugin);
        // Existing node: the label is written onto it.
        let mut existing = accesskit::Node::new(accesskit::Role::Image);
        existing.set_label("placeholder");
        let labelled = app
            .world_mut()
            .spawn((
                CupertinoIconGlyph(CupertinoIcon::Search),
                Text::new(CupertinoIcon::Search.glyph()),
                CupertinoIconSemanticLabel("Search"),
                AccessibilityNode(existing),
            ))
            .id();
        // No node yet: the sync creates a labelled image node.
        let created = app
            .world_mut()
            .spawn((
                CupertinoIconGlyph(CupertinoIcon::Home),
                Text::new(CupertinoIcon::Home.glyph()),
                CupertinoIconSemanticLabel("Home"),
            ))
            .id();
        // Decorative icon: no label component, no node created.
        let decorative = app
            .world_mut()
            .spawn((
                CupertinoIconGlyph(CupertinoIcon::Star),
                Text::new(CupertinoIcon::Star.glyph()),
            ))
            .id();

        app.update();
        app.update();

        let label_of = |app: &App, entity: bevy::ecs::entity::Entity| {
            app.world()
                .get::<AccessibilityNode>(entity)
                .and_then(|node| node.label().map(str::to_owned))
        };
        assert_eq!(label_of(&app, labelled).as_deref(), Some("Search"));
        assert_eq!(label_of(&app, created).as_deref(), Some("Home"));
        assert_eq!(label_of(&app, decorative), None);
        assert!(app.world().get::<AccessibilityNode>(decorative).is_none());
    }
}
