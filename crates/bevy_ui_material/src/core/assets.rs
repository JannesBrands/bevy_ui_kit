//! Pluggable font and icon registries.
//!
//! Host applications provide fonts and icon glyphs at runtime. When the
//! `default-assets` feature is enabled the registries can additionally load a
//! bundled Roboto/Noto font set and the Material Symbols glyph map.
//!
//! Essential UI marks always have geometric primitive fallbacks, so widgets
//! remain legible without any font or texture assets.

use std::collections::HashMap;

use bevy::ecs::change_detection::DetectChanges as _;
use bevy::prelude::{Font, Handle, Image, Resource};
use bevy_ui_foundation::UiPinnedTextFont;

/// Typographic role a font is used for.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FontRole {
    /// Brand/display family used for prominent headings.
    Brand,
    /// Plain family used for body copy, labels, and controls.
    #[default]
    Plain,
}

/// Identifier of an icon in the Material Symbols set.
///
/// Named variants cover the icons the built-in widgets need. Applications
/// register additional icons through [`Self::Custom`] and
/// [`Md3IconRegistry::insert_glyph`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3IconId {
    /// Hamburger menu.
    Menu,
    /// Close/dismiss cross.
    Close,
    /// Checkmark.
    Check,
    /// Minus/dash.
    Remove,
    /// Plus/add.
    Add,
    /// Trash can.
    Delete,
    /// Pencil.
    Edit,
    /// Magnifying glass.
    Search,
    /// Leftward arrow.
    ArrowBack,
    /// Rightward arrow.
    ArrowForward,
    /// Downward arrow.
    ArrowDropDown,
    /// Left chevron.
    ChevronLeft,
    /// Right chevron.
    ChevronRight,
    /// Down chevron.
    ExpandMore,
    /// Up chevron.
    ExpandLess,
    /// Vertical ellipsis.
    MoreVert,
    /// Horizontal ellipsis.
    MoreHoriz,
    /// House.
    Home,
    /// Gear.
    Settings,
    /// User silhouette.
    Person,
    /// Heart.
    Favorite,
    /// Star.
    Star,
    /// Information circle.
    Info,
    /// Warning triangle.
    Warning,
    /// Error circle.
    Error,
    /// Visible eye.
    Visibility,
    /// Crossed-out eye.
    VisibilityOff,
    /// Filled radio button.
    RadioButtonChecked,
    /// Empty radio button.
    RadioButtonUnchecked,
    /// Checked checkbox.
    CheckBox,
    /// Empty checkbox.
    CheckBoxOutlineBlank,
    /// Checkbox with a dash.
    IndeterminateCheckBox,
    /// Calendar page.
    CalendarToday,
    /// Clock face.
    Schedule,
    /// Computer keyboard.
    Keyboard,
    /// Play triangle.
    PlayArrow,
    /// Pause bars.
    Pause,
    /// Circular refresh arrows.
    Refresh,
    /// Download arrow.
    Download,
    /// Upload arrow.
    Upload,
    /// Share nodes.
    Share,
    /// Filter funnel.
    FilterList,
    /// Sort arrows.
    Sort,
    /// Clear/erase cross.
    Clear,
    /// Done checkmark.
    Done,
    /// Previous navigation arrow.
    NavigateBefore,
    /// Next navigation arrow.
    NavigateNext,
    /// Application-defined icon name.
    Custom(String),
}

impl Md3IconId {
    /// Canonical Material Symbols names of the named variants, shared by
    /// [`Self::name`] and [`From<&str>`] so the two conversions round-trip:
    /// `Md3IconId::from(icon.name()) == icon` for every named variant.
    const NAMED_ICONS: &[(&str, Self)] = &[
        ("menu", Self::Menu),
        ("close", Self::Close),
        ("check", Self::Check),
        ("remove", Self::Remove),
        ("add", Self::Add),
        ("delete", Self::Delete),
        ("edit", Self::Edit),
        ("search", Self::Search),
        ("arrow_back", Self::ArrowBack),
        ("arrow_forward", Self::ArrowForward),
        ("arrow_drop_down", Self::ArrowDropDown),
        ("chevron_left", Self::ChevronLeft),
        ("chevron_right", Self::ChevronRight),
        ("expand_more", Self::ExpandMore),
        ("expand_less", Self::ExpandLess),
        ("more_vert", Self::MoreVert),
        ("more_horiz", Self::MoreHoriz),
        ("home", Self::Home),
        ("settings", Self::Settings),
        ("person", Self::Person),
        ("favorite", Self::Favorite),
        ("star", Self::Star),
        ("info", Self::Info),
        ("warning", Self::Warning),
        ("error", Self::Error),
        ("visibility", Self::Visibility),
        ("visibility_off", Self::VisibilityOff),
        ("radio_button_checked", Self::RadioButtonChecked),
        ("radio_button_unchecked", Self::RadioButtonUnchecked),
        ("check_box", Self::CheckBox),
        ("check_box_outline_blank", Self::CheckBoxOutlineBlank),
        ("indeterminate_check_box", Self::IndeterminateCheckBox),
        ("calendar_today", Self::CalendarToday),
        ("schedule", Self::Schedule),
        ("keyboard", Self::Keyboard),
        ("play_arrow", Self::PlayArrow),
        ("pause", Self::Pause),
        ("refresh", Self::Refresh),
        ("download", Self::Download),
        ("upload", Self::Upload),
        ("share", Self::Share),
        ("filter_list", Self::FilterList),
        ("sort", Self::Sort),
        ("clear", Self::Clear),
        ("done", Self::Done),
        ("navigate_before", Self::NavigateBefore),
        ("navigate_next", Self::NavigateNext),
    ];

    /// Creates a custom icon identifier from an application-defined name.
    #[must_use]
    pub fn custom(name: impl Into<String>) -> Self {
        Self::Custom(name.into())
    }

    /// Returns the canonical Material Symbols name for this icon.
    ///
    /// Custom identifiers return their application-defined name unchanged.
    /// Named variants match directly (no table scan); the exhaustive match
    /// must stay in sync with `NAMED_ICONS`, which the
    /// round-trip test pins.
    #[must_use]
    #[allow(
        clippy::missing_const_for_fn,
        reason = "the Custom arm returns a borrowed String payload, which cannot be produced in const context; the named arms are literal matches"
    )]
    pub fn name(&self) -> &str {
        match self {
            Self::Menu => "menu",
            Self::Close => "close",
            Self::Check => "check",
            Self::Remove => "remove",
            Self::Add => "add",
            Self::Delete => "delete",
            Self::Edit => "edit",
            Self::Search => "search",
            Self::ArrowBack => "arrow_back",
            Self::ArrowForward => "arrow_forward",
            Self::ArrowDropDown => "arrow_drop_down",
            Self::ChevronLeft => "chevron_left",
            Self::ChevronRight => "chevron_right",
            Self::ExpandMore => "expand_more",
            Self::ExpandLess => "expand_less",
            Self::MoreVert => "more_vert",
            Self::MoreHoriz => "more_horiz",
            Self::Home => "home",
            Self::Settings => "settings",
            Self::Person => "person",
            Self::Favorite => "favorite",
            Self::Star => "star",
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Visibility => "visibility",
            Self::VisibilityOff => "visibility_off",
            Self::RadioButtonChecked => "radio_button_checked",
            Self::RadioButtonUnchecked => "radio_button_unchecked",
            Self::CheckBox => "check_box",
            Self::CheckBoxOutlineBlank => "check_box_outline_blank",
            Self::IndeterminateCheckBox => "indeterminate_check_box",
            Self::CalendarToday => "calendar_today",
            Self::Schedule => "schedule",
            Self::Keyboard => "keyboard",
            Self::PlayArrow => "play_arrow",
            Self::Pause => "pause",
            Self::Refresh => "refresh",
            Self::Download => "download",
            Self::Upload => "upload",
            Self::Share => "share",
            Self::FilterList => "filter_list",
            Self::Sort => "sort",
            Self::Clear => "clear",
            Self::Done => "done",
            Self::NavigateBefore => "navigate_before",
            Self::NavigateNext => "navigate_next",
            Self::Custom(name) => name.as_str(),
        }
    }

    /// Returns `true` for the named Material Symbols variants.
    #[must_use]
    pub const fn is_builtin(&self) -> bool {
        !matches!(self, Self::Custom(_))
    }
}

impl From<&str> for Md3IconId {
    /// Resolves a canonical Material Symbols name to its named variant;
    /// unknown names become [`Self::Custom`].
    fn from(name: &str) -> Self {
        Self::NAMED_ICONS
            .iter()
            .find_map(|(candidate, icon)| (*candidate == name).then_some(icon.clone()))
            .unwrap_or_else(|| Self::Custom(name.to_owned()))
    }
}

impl From<String> for Md3IconId {
    fn from(name: String) -> Self {
        Self::from(name.as_str())
    }
}

/// How a registered icon is rendered.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Md3IconGlyph {
    /// A font codepoint in an icon font such as Material Symbols.
    Font(char),
    /// A texture asset containing the icon.
    Texture(Handle<Image>),
}

/// Built-in geometric mark used when no icon glyph is registered.
///
/// These primitives are drawn from the widget's foreground color and keep
/// checkmarks, radio dots, chevrons, and close marks legible in asset-free
/// builds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3GeometricFallback {
    /// Two-stroke checkmark.
    Checkmark,
    /// Horizontal minus.
    Dash,
    /// Filled circle.
    Dot,
    /// Outlined circle.
    Ring,
    /// Chevron pointing left.
    ChevronLeft,
    /// Chevron pointing right.
    ChevronRight,
    /// Chevron pointing up.
    ChevronUp,
    /// Chevron pointing down.
    ChevronDown,
    /// Cross/close mark.
    Close,
}

/// Result of resolving an icon identifier against a registry.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Md3IconResolution<'a> {
    /// The registry holds a glyph or texture for this icon.
    Glyph(&'a Md3IconGlyph),
    /// No glyph is registered, but a geometric primitive can be drawn.
    Geometric(Md3GeometricFallback),
    /// No glyph and no fallback exist; render nothing or the icon name.
    Missing,
}

/// Resource mapping [`Md3IconId`]s to glyph codepoints or textures.
///
/// The registry starts empty, keeping the crate asset-agnostic. Use
/// [`Self::geometric_fallback`] to render essential marks without assets.
///
/// Explicit font glyphs registered here drive rendered icon text nodes for
/// [`Md3IconId::Custom`] entries at runtime
/// (`sync_md3_icon_glyphs_system`). An icon text entity marked with
/// [`Md3ButtonIcon`] repaints with the registered codepoint, so a custom icon
/// registered after spawn replaces the static table's fallback without
/// respawning the widget.
///
/// * Without a registered entry the widget keeps the glyph resolved from the
///   canonical [`MATERIAL_SYMBOL_GLYPHS`] table at spawn.
/// * Named variants keep their canonical glyph; their text nodes are shared
///   with host-supplied glyph strings.
/// * Registered textures are not painted by the text-based icon slots (a
///   `Text` node cannot draw an image). Hosts that need image icons mount
///   their own image nodes.
#[derive(Resource, Debug, Clone, Default)]
#[non_exhaustive]
pub struct Md3IconRegistry {
    glyphs: HashMap<Md3IconId, Md3IconGlyph>,
}

impl Md3IconRegistry {
    /// Creates an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a font glyph for `icon`, replacing any previous mapping.
    pub fn insert_glyph(&mut self, icon: Md3IconId, codepoint: char) {
        let _ = self.glyphs.insert(icon, Md3IconGlyph::Font(codepoint));
    }

    /// Registers a texture for `icon`, replacing any previous mapping.
    pub fn insert_texture(&mut self, icon: Md3IconId, texture: Handle<Image>) {
        let _ = self.glyphs.insert(icon, Md3IconGlyph::Texture(texture));
    }

    /// Returns the registered glyph for `icon`.
    #[must_use]
    pub fn get(&self, icon: &Md3IconId) -> Option<&Md3IconGlyph> {
        self.glyphs.get(icon)
    }

    /// Returns `true` if `icon` has a registered glyph or texture.
    #[must_use]
    pub fn contains(&self, icon: &Md3IconId) -> bool {
        self.glyphs.contains_key(icon)
    }

    /// Returns the number of registered icons.
    #[must_use]
    pub fn len(&self) -> usize {
        self.glyphs.len()
    }

    /// Returns `true` when no icons are registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.glyphs.is_empty()
    }

    /// Resolves `icon` to a glyph, a geometric fallback, or [`Md3IconResolution::Missing`].
    #[must_use]
    pub fn resolve(&self, icon: &Md3IconId) -> Md3IconResolution<'_> {
        self.glyphs.get(icon).map_or_else(
            || {
                Self::geometric_fallback(icon)
                    .map_or(Md3IconResolution::Missing, Md3IconResolution::Geometric)
            },
            Md3IconResolution::Glyph,
        )
    }

    /// Returns the built-in geometric primitive for an essential UI mark.
    #[must_use]
    pub const fn geometric_fallback(icon: &Md3IconId) -> Option<Md3GeometricFallback> {
        match icon {
            Md3IconId::Check | Md3IconId::Done => Some(Md3GeometricFallback::Checkmark),
            Md3IconId::Remove => Some(Md3GeometricFallback::Dash),
            Md3IconId::RadioButtonChecked => Some(Md3GeometricFallback::Dot),
            Md3IconId::RadioButtonUnchecked => Some(Md3GeometricFallback::Ring),
            Md3IconId::ChevronLeft | Md3IconId::NavigateBefore => {
                Some(Md3GeometricFallback::ChevronLeft)
            }
            Md3IconId::ChevronRight | Md3IconId::NavigateNext => {
                Some(Md3GeometricFallback::ChevronRight)
            }
            Md3IconId::ExpandLess => Some(Md3GeometricFallback::ChevronUp),
            Md3IconId::ExpandMore | Md3IconId::ArrowDropDown => {
                Some(Md3GeometricFallback::ChevronDown)
            }
            Md3IconId::Close | Md3IconId::Clear => Some(Md3GeometricFallback::Close),
            _ => None,
        }
    }

    /// Builds a registry pre-populated with the bundled Material Symbols map.
    #[cfg(feature = "default-assets")]
    #[must_use]
    pub fn with_default_assets() -> Self {
        let mut registry = Self::new();
        registry.register_material_symbols();
        registry
    }

    /// Registers every glyph of the canonical Material Symbols table.
    #[cfg(feature = "default-assets")]
    fn register_material_symbols(&mut self) {
        // Single source of truth: derive the registry from
        // `MATERIAL_SYMBOL_GLYPHS` (the canonical Rounded table) instead of
        // restating a second, divergent codepoint list — the previous
        // hand-written list disagreed on `edit` (`U+E254`, the filled
        // Material Icons codepoint) while every other table in the crate
        // uses the Rounded `U+E3C9`.
        for (name, glyph) in MATERIAL_SYMBOL_GLYPHS {
            let codepoint = glyph.chars().next().unwrap_or('\u{2022}');
            self.insert_glyph(Md3IconId::from(*name), codepoint);
        }
    }
}

/// Marker for a rendered MD3 icon slot (canonical core definition).
///
/// Carrying the resolved [`Md3IconId`] lets the font-override, typography,
/// and cursor systems identify icon text nodes without importing the
/// components layer. This core type is canonical; the components layer's
/// historical `components::actions::Md3ButtonIcon` path is a re-export
/// shim of this type kept for compatibility.
#[derive(bevy::prelude::Component, Debug, Clone, PartialEq, Eq)]
#[component(on_insert = bevy_ui_foundation::center_icon_glyph)]
pub struct Md3ButtonIcon {
    /// The resolved icon identifier.
    pub icon: Md3IconId,
}

/// Fonts for one [`FontRole`], split by weight.
///
/// Each weight bucket also carries an ordered fallback list
/// (`regular_fallbacks` etc., WP-7/F09). When the bucket's primary handle is
/// missing, the first available list entry wins; fallbacks are also
/// substitutes consulted before the next weight bucket. This mirrors
/// Flutter's `fontFamilyFallback` chain (`theme_data.dart:510-517`,
/// `text_style.dart` `fontFamilyFallback`).
///
/// Bevy shapes a text run with exactly one font handle, so this is a
/// *resolution* chain, not per-glyph multi-font shaping (a documented Bevy
/// limit).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct Md3FontFamily {
    /// Family name used by 3D text backends that cannot consume handles.
    pub family_name: Option<String>,
    /// Weight 400 regular font.
    pub regular: Option<Handle<Font>>,
    /// Weight 500 medium font.
    pub medium: Option<Handle<Font>>,
    /// Weight 700 bold font.
    pub bold: Option<Handle<Font>>,
    /// Ordered weight-400 fallbacks, consulted after [`Self::regular`]
    /// and before the medium bucket.
    pub regular_fallbacks: Vec<Handle<Font>>,
    /// Ordered weight-500 fallbacks, consulted after [`Self::medium`]
    /// and before the neighbouring buckets.
    pub medium_fallbacks: Vec<Handle<Font>>,
    /// Ordered weight-700 fallbacks, consulted after [`Self::bold`].
    pub bold_fallbacks: Vec<Handle<Font>>,
}

impl Md3FontFamily {
    /// Creates an empty family.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the 3D-capable family name.
    #[must_use]
    pub fn with_family_name(mut self, name: impl Into<String>) -> Self {
        self.family_name = Some(name.into());
        self
    }

    /// Sets the regular (400) font.
    #[must_use]
    pub fn with_regular(mut self, font: Handle<Font>) -> Self {
        self.regular = Some(font);
        self
    }

    /// Sets the medium (500) font.
    #[must_use]
    pub fn with_medium(mut self, font: Handle<Font>) -> Self {
        self.medium = Some(font);
        self
    }

    /// Sets the bold (700) font.
    #[must_use]
    pub fn with_bold(mut self, font: Handle<Font>) -> Self {
        self.bold = Some(font);
        self
    }

    /// Replaces the ordered weight-400 fallback list (WP-7/F09).
    #[must_use]
    pub fn with_regular_fallbacks(mut self, fallbacks: Vec<Handle<Font>>) -> Self {
        self.regular_fallbacks = fallbacks;
        self
    }

    /// Replaces the ordered weight-500 fallback list (WP-7/F09).
    #[must_use]
    pub fn with_medium_fallbacks(mut self, fallbacks: Vec<Handle<Font>>) -> Self {
        self.medium_fallbacks = fallbacks;
        self
    }

    /// Replaces the ordered weight-700 fallback list (WP-7/F09).
    #[must_use]
    pub fn with_bold_fallbacks(mut self, fallbacks: Vec<Handle<Font>>) -> Self {
        self.bold_fallbacks = fallbacks;
        self
    }

    /// Appends one weight-400 fallback handle (WP-7/F09).
    #[must_use]
    pub fn with_regular_fallback(mut self, font: Handle<Font>) -> Self {
        self.regular_fallbacks.push(font);
        self
    }

    /// Returns the best handle for `weight` inside this family.
    ///
    /// The requested bucket (400/500/700 ranges, as in
    /// [`Md3FontRegistry::set_font`]) is consulted as *primary then its
    /// ordered fallbacks*, then the neighbouring buckets in the same order.
    ///
    /// So a missing regular falls back to the first regular fallback before
    /// any medium handle: exactly the `fontFamilyFallback`
    /// first-available-wins rule per bucket.
    #[must_use]
    pub fn font_for_weight(&self, weight: u16) -> Option<&Handle<Font>> {
        /// Returns the bucket's primary handle, else its first fallback.
        fn bucket<'a>(
            primary: Option<&'a Handle<Font>>,
            fallbacks: &'a [Handle<Font>],
        ) -> Option<&'a Handle<Font>> {
            primary.or_else(|| fallbacks.first())
        }
        let (regular, medium, bold) = (
            bucket(self.regular.as_ref(), &self.regular_fallbacks),
            bucket(self.medium.as_ref(), &self.medium_fallbacks),
            bucket(self.bold.as_ref(), &self.bold_fallbacks),
        );
        match weight {
            0..=449 => regular.or(medium).or(bold),
            450..=599 => medium.or(regular).or(bold),
            _ => bold.or(medium).or(regular),
        }
    }
}

/// Resource mapping [`FontRole`]s to concrete font handles and family names.
#[derive(Resource, Debug, Clone, Default)]
#[non_exhaustive]
pub struct Md3FontRegistry {
    brand: Md3FontFamily,
    plain: Md3FontFamily,
    /// Extra named families for by-name resolution (WP-7/F09), in
    /// registration order; re-registering a name replaces its entry.
    /// The role families themselves are also searchable by their
    /// `family_name`, so hosts that only set brand/plain still resolve.
    named_families: Vec<Md3FontFamily>,
}

/// Resource that forces every non-icon text node onto one typeface.
///
/// Hosts insert this to guarantee that the whole scene shares a single font.
/// The gallery uses it for Inter, the same face the Flutter gallery inherits
/// from `ThemeData.fontFamily`.
///
/// [`apply_md3_font_overrides_system`] replaces *every*
/// [`TextFont`](bevy::text::TextFont), including nodes that already carry an
/// explicit handle, so no text node keeps a leftover default or registry
/// face.
///
/// Icon text nodes ([`Md3ButtonIcon`]) are handled by [`Md3IconFontOverride`]
/// instead. Texts with a [`UiPinnedTextFont`] keep their font.
#[derive(Resource, Debug, Clone)]
#[non_exhaustive]
pub struct Md3TextFontOverride(pub Handle<Font>);

impl Md3TextFontOverride {
    /// Creates the override forcing every non-icon text node onto `handle`.
    #[must_use]
    pub const fn new(handle: Handle<Font>) -> Self {
        Self(handle)
    }
}

/// Resource that forces every icon text node onto the icon typeface.
///
/// Icon nodes carry [`Md3ButtonIcon`] because their glyphs come from
/// Material Symbols rather than the text face. The override mirrors
/// [`Md3TextFontOverride`] for that set.
#[derive(Resource, Debug, Clone)]
#[non_exhaustive]
pub struct Md3IconFontOverride(pub Handle<Font>);

impl Md3IconFontOverride {
    /// Creates the override forcing every icon text node onto `handle`.
    #[must_use]
    pub const fn new(handle: Handle<Font>) -> Self {
        Self(handle)
    }
}

/// Applies [`Md3TextFontOverride`] and [`Md3IconFontOverride`] to every text node.
///
/// The system is opt-in (it is a no-op while the resources are absent) and
/// idempotent: a font source is assigned only when it differs, so steady-state
/// frames do not dirty the text components.
///
/// Font hinting is part of the override: it is only enabled on text nodes
/// while a [`Md3TextFontOverride`] is installed, matching the opt-in contract
/// above (previously hinting flipped on unconditionally, contradicting the
/// docs).
pub fn apply_md3_font_overrides_system(
    text_font: Option<bevy::prelude::Res<Md3TextFontOverride>>,
    icon_font: Option<bevy::prelude::Res<Md3IconFontOverride>>,
    mut texts: bevy::ecs::system::Query<(
        &mut bevy::text::TextFont,
        bevy::ecs::query::Has<Md3ButtonIcon>,
        &mut bevy::text::FontHinting,
        bevy::ecs::query::Has<UiPinnedTextFont>,
    )>,
) {
    // No override installed: steady-state frames stay a no-op without
    // iterating every text node (the `Option` resources are the opt-in).
    if text_font.is_none() && icon_font.is_none() {
        return;
    }
    // Hoist both sources out of the loop: the handle clone happens once per
    // override instead of once per text node before the difference check.
    let text_source = text_font
        .as_deref()
        .map(|override_font| bevy::text::FontSource::Handle(override_font.0.clone()));
    let icon_source = icon_font
        .as_deref()
        .map(|override_font| bevy::text::FontSource::Handle(override_font.0.clone()));
    for (mut font, is_icon, mut hinting, is_pinned) in &mut texts {
        // Skia (Flutter) hints glyph outlines, Bevy defaults to unhinted
        // rasterization, which renders small text noticeably lighter. Enabling
        // hinting for text (not icon glyphs) matches the Flutter rendering,
        // but only as part of an installed text-font override.
        if !is_icon && text_source.is_some() && *hinting != bevy::text::FontHinting::Enabled {
            *hinting = bevy::text::FontHinting::Enabled;
        }
        let Some(source) = (if is_icon { &icon_source } else { &text_source }) else {
            continue;
        };
        if !is_pinned && font.font != *source {
            font.font = source.clone();
        }
    }
}

/// Applies host-registered glyph overrides from [`Md3IconRegistry`] to rendered
/// icon text nodes of custom icons.
///
/// Widgets resolve their glyph synchronously at spawn from the canonical
/// [`MATERIAL_SYMBOL_GLYPHS`] table (theme snapshot contract); this system is
/// the runtime override on top.
///
/// When the registry carries an explicit [`Md3IconGlyph::Font`] for an
/// entity's [`Md3ButtonIcon`] whose id is a [`Md3IconId::Custom`] entry, the
/// painted text is rewritten to that codepoint. Late registrations (after
/// spawn) and runtime icon swaps are therefore honoured without respawning.
///
/// Named variants keep the canonical table glyph: their text nodes are also
/// used for host-supplied leading glyphs (banner, expansion tile) that merely
/// borrow the icon font, and a named-id override would clobber those strings.
///
/// Empty text (an unchecked checkbox or a hidden chip checkmark) is left
/// empty: an absent glyph is a state, not a missing codepoint. Registered
/// textures are skipped (a text node cannot paint an image).
pub fn sync_md3_icon_glyphs_system(
    registry: Option<bevy::prelude::Res<Md3IconRegistry>>,
    mut icons: bevy::ecs::system::Query<(&Md3ButtonIcon, &mut bevy::ui::widget::Text)>,
) {
    let Some(registry) = registry else {
        return;
    };
    let registry_changed = registry.is_changed();
    for (icon, mut text) in &mut icons {
        if !matches!(icon.icon, Md3IconId::Custom(_)) {
            continue;
        }
        if !registry_changed && !text.is_changed() {
            continue;
        }
        if text.0.is_empty() {
            continue;
        }
        let Some(Md3IconGlyph::Font(glyph)) = registry.get(&icon.icon) else {
            continue;
        };
        if text.0.len() != glyph.len_utf8() || !text.0.starts_with(*glyph) {
            text.0.clear();
            text.0.push(*glyph);
        }
    }
}

impl Md3FontRegistry {
    /// Creates an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the brand family, registering it by name when it carries one.
    #[must_use]
    pub fn with_brand(mut self, family: Md3FontFamily) -> Self {
        self.brand = family;
        let named = self.brand.clone();
        self.register_named_family(named);
        self
    }

    /// Replaces the plain family, registering it by name when it carries one.
    #[must_use]
    pub fn with_plain(mut self, family: Md3FontFamily) -> Self {
        self.plain = family;
        let named = self.plain.clone();
        self.register_named_family(named);
        self
    }

    /// Registers (or replaces) a family addressable by its
    /// `family_name` for `fontFamilyFallback` resolution (WP-7/F09).
    /// Families without a name are ignored — there is no key to find
    /// them by.
    pub fn register_named_family(&mut self, family: Md3FontFamily) {
        let Some(name) = family.family_name.clone() else {
            return;
        };
        if let Some(existing) = self
            .named_families
            .iter_mut()
            .find(|candidate| candidate.family_name.as_deref() == Some(name.as_str()))
        {
            *existing = family;
        } else {
            self.named_families.push(family);
        }
    }

    /// Returns this registry with `family` registered by name.
    #[must_use]
    pub fn with_named_family(mut self, family: Md3FontFamily) -> Self {
        self.register_named_family(family);
        self
    }

    /// Returns the family registered under `name`: exact match over the
    /// named register and both role families first, then an ASCII
    /// case-insensitive match (Flutter family lookup is exact; the
    /// insensitive pass only rescues host casing typos).
    #[must_use]
    pub fn family_by_name(&self, name: &str) -> Option<&Md3FontFamily> {
        let role_or_named = |exact: bool| {
            [&self.brand, &self.plain]
                .into_iter()
                .chain(self.named_families.iter())
                .find(|family| {
                    family.family_name.as_deref().is_some_and(|candidate| {
                        if exact {
                            candidate == name
                        } else {
                            candidate.eq_ignore_ascii_case(name)
                        }
                    })
                })
        };
        role_or_named(true).or_else(|| role_or_named(false))
    }

    /// Resolves a family *name* to its best handle for `weight`, or
    /// `None` when no registered family carries the name (the caller
    /// then continues down its fallback chain — WP-7/F09).
    #[must_use]
    pub fn font_by_name(&self, name: &str, weight: u16) -> Option<&Handle<Font>> {
        self.family_by_name(name)
            .and_then(|family| family.font_for_weight(weight))
    }

    /// Walks a `fontFamily` + `fontFamilyFallback` name chain in
    /// order (Flutter `theme_data.dart:510-517`): the first name with
    /// a registered family wins and missing names are skipped
    /// (WP-7/F09 acceptance: the fallback list skips a missing
    /// family). When no name resolves, the `role` family supplies the
    /// handle, so a font-less registry still yields `None` overall.
    #[must_use]
    pub fn font_for_family_chain<'a>(
        &'a self,
        primary: Option<&'a str>,
        fallbacks: &'a [String],
        role: FontRole,
        weight: u16,
    ) -> Option<&'a Handle<Font>> {
        self.font_for_names(
            primary
                .into_iter()
                .chain(fallbacks.iter().map(String::as_str)),
            role,
            weight,
        )
    }

    /// Returns the font of the first registered name in `names`, else the
    /// font of `role`.
    pub(crate) fn font_for_names<'n>(
        &self,
        mut names: impl Iterator<Item = &'n str>,
        role: FontRole,
        weight: u16,
    ) -> Option<&Handle<Font>> {
        names
            .find_map(|name| self.font_by_name(name, weight))
            .or_else(|| self.font(role, weight))
    }

    /// Returns the family for `role`.
    #[must_use]
    pub const fn family(&self, role: FontRole) -> &Md3FontFamily {
        match role {
            FontRole::Brand => &self.brand,
            FontRole::Plain => &self.plain,
        }
    }

    /// Returns the mutable family for `role`.
    #[must_use]
    pub const fn family_mut(&mut self, role: FontRole) -> &mut Md3FontFamily {
        match role {
            FontRole::Brand => &mut self.brand,
            FontRole::Plain => &mut self.plain,
        }
    }

    /// Sets one weight of `role` to `font`.
    pub fn set_font(&mut self, role: FontRole, weight: u16, font: Handle<Font>) {
        let family = self.family_mut(role);
        match weight {
            0..=449 => family.regular = Some(font),
            450..=599 => family.medium = Some(font),
            _ => family.bold = Some(font),
        }
    }

    /// Returns the best matching font for `role` and `weight`.
    ///
    /// Falls back to the nearest available weight before returning `None`.
    #[must_use]
    pub fn font(&self, role: FontRole, weight: u16) -> Option<&Handle<Font>> {
        self.family(role).font_for_weight(weight)
    }

    /// Returns the 3D-capable family name for `role`.
    #[must_use]
    pub fn family_name(&self, role: FontRole) -> Option<&str> {
        self.family(role).family_name.as_deref()
    }

    /// Builds a registry populated with the bundled Roboto and Noto Sans fonts.
    ///
    /// Flutter's default typography uses Roboto for *every* role
    /// (`typography.dart:376-379` blackMountainView);
    /// `ThemeData.fontFamily` defaults to the platform face instead of a
    /// brand/plain split.
    ///
    /// The default registry therefore puts Roboto in both the Brand and Plain
    /// slots (hosts can still split the roles explicitly via
    /// [`Self::with_brand`] / [`Self::with_plain`]), and registers the bundled
    /// Noto Sans as a named family so a host can name it in
    /// `font_family_fallback` (WP-7/F09).
    ///
    /// The font files ship inside this crate (`assets/fonts/`) and are
    /// registered as embedded assets by `Md3CorePlugin` when the
    /// `default-assets` feature is enabled (see
    /// `register_embedded_default_fonts`), so the `embedded://fonts/…` paths
    /// below resolve without any files in the host's asset root.
    ///
    /// Hosts that use this constructor without `Md3CorePlugin` must register
    /// the embedded fonts themselves (or provide the files on disk).
    #[cfg(feature = "default-assets")]
    #[must_use]
    pub fn with_default_assets(asset_server: &bevy::asset::AssetServer) -> Self {
        let roboto = Md3FontFamily::new()
            .with_family_name("Roboto")
            .with_regular(asset_server.load("embedded://fonts/Roboto-Regular.ttf"))
            .with_medium(asset_server.load("embedded://fonts/Roboto-Medium.ttf"))
            .with_bold(asset_server.load("embedded://fonts/Roboto-Bold.ttf"));
        let noto = Md3FontFamily::new()
            .with_family_name("Noto Sans")
            .with_regular(asset_server.load("embedded://fonts/NotoSans-Regular.ttf"))
            .with_medium(asset_server.load("embedded://fonts/NotoSans-Medium.ttf"))
            .with_bold(asset_server.load("embedded://fonts/NotoSans-Bold.ttf"));
        Self::new()
            .with_brand(roboto.clone())
            .with_plain(roboto)
            .with_named_family(noto)
    }
}

/// Registers the bundled Roboto/Noto Sans fonts as embedded assets.
///
/// Called from `Md3CorePlugin` (`build` and `finish`, so hosts that add
/// the plugin before `AssetPlugin` still get the fonts) when the
/// `default-assets` feature is on. Idempotent: re-inserting the same
/// paths with the same bytes is a no-op. Quietly skipped when no
/// `AssetPlugin` has created the embedded registry (headless hosts
/// that never load fonts).
#[cfg(feature = "default-assets")]
pub(crate) fn register_embedded_default_fonts(app: &mut bevy::app::App) {
    use bevy::asset::io::embedded::EmbeddedAssetRegistry;
    use std::path::{Path, PathBuf};

    let Some(registry) = app.world_mut().get_resource_mut::<EmbeddedAssetRegistry>() else {
        return;
    };
    for file in [
        "Roboto-Regular.ttf",
        "Roboto-Medium.ttf",
        "Roboto-Bold.ttf",
        "NotoSans-Regular.ttf",
        "NotoSans-Medium.ttf",
        "NotoSans-Bold.ttf",
    ] {
        let asset_path = Path::new("fonts").join(file);
        let bytes: &[u8] = match file {
            "Roboto-Regular.ttf" => include_bytes!("../../assets/fonts/Roboto-Regular.ttf"),
            "Roboto-Medium.ttf" => include_bytes!("../../assets/fonts/Roboto-Medium.ttf"),
            "Roboto-Bold.ttf" => include_bytes!("../../assets/fonts/Roboto-Bold.ttf"),
            "NotoSans-Regular.ttf" => include_bytes!("../../assets/fonts/NotoSans-Regular.ttf"),
            "NotoSans-Medium.ttf" => include_bytes!("../../assets/fonts/NotoSans-Medium.ttf"),
            _ => include_bytes!("../../assets/fonts/NotoSans-Bold.ttf"),
        };
        registry.insert_asset(PathBuf::from(file), &asset_path, bytes);
    }
}

/// Canonical Material Symbols Rounded codepoints indexed by icon name.
pub const MATERIAL_SYMBOL_GLYPHS: &[(&str, &str)] = &[
    ("terrain", "\u{E564}"),
    ("alt_route", "\u{F184}"),
    ("play_circle", "\u{E1C4}"),
    ("agriculture", "\u{EA79}"),
    ("cloud_sync", "\u{EB5A}"),
    ("person", "\u{E7FD}"),
    ("settings", "\u{E8B8}"),
    ("warning", "\u{E002}"),
    ("explore", "\u{E87A}"),
    ("my_location", "\u{E55C}"),
    ("add", "\u{E145}"),
    ("remove", "\u{E15B}"),
    ("close", "\u{E5CD}"),
    ("menu", "\u{E5D2}"),
    ("edit", "\u{E3C9}"),
    ("delete", "\u{E872}"),
    ("undo", "\u{E166}"),
    ("redo", "\u{E15A}"),
    ("check", "\u{E5CA}"),
    ("search", "\u{E8B6}"),
    ("chevron_left", "\u{E5CB}"),
    ("chevron_right", "\u{E5CC}"),
    ("visibility", "\u{E8F4}"),
    ("visibility_off", "\u{E8F5}"),
    ("radio_button_checked", "\u{E837}"),
    ("radio_button_unchecked", "\u{E836}"),
    ("check_box", "\u{E834}"),
    ("check_box_outline_blank", "\u{E835}"),
    ("indeterminate_check_box", "\u{E909}"),
    ("filter_list", "\u{E152}"),
    ("sort", "\u{E164}"),
    ("clear", "\u{E14C}"),
    ("navigate_before", "\u{E408}"),
    ("navigate_next", "\u{E409}"),
    ("videocam", "\u{E04B}"),
    ("arrow_upward", "\u{E5D8}"),
    ("arrow_downward", "\u{E5DB}"),
    ("arrow_back", "\u{E5C4}"),
    ("arrow_forward", "\u{E5C8}"),
    ("expand_more", "\u{E5CF}"),
    ("expand_less", "\u{E5CE}"),
    ("more_vert", "\u{E5D4}"),
    ("more_horiz", "\u{E5D3}"),
    ("arrow_drop_down", "\u{E5C5}"),
    ("calendar_today", "\u{E935}"),
    ("schedule", "\u{E8B5}"),
    ("keyboard", "\u{E312}"),
    ("play_arrow", "\u{E037}"),
    ("pause", "\u{E034}"),
    ("refresh", "\u{E5D5}"),
    ("download", "\u{F090}"),
    ("upload", "\u{F09B}"),
    ("share", "\u{E80D}"),
    ("done", "\u{E876}"),
    ("home", "\u{E88A}"),
    ("info", "\u{E88E}"),
    ("error", "\u{E000}"),
    ("star", "\u{E838}"),
    ("favorite", "\u{E87D}"),
];

/// Resolves an [`Md3IconId`] to its canonical Material Symbols Rounded Unicode glyph.
///
/// Unknown custom identifiers fall back to a neutral bullet (`"•"`).
#[must_use]
pub fn material_symbol_glyph(icon: &Md3IconId) -> &'static str {
    let key = icon.name();
    MATERIAL_SYMBOL_GLYPHS
        .iter()
        .find_map(|(name, glyph)| (*name == key).then_some(*glyph))
        .unwrap_or("\u{2022}")
}

/// Seeds a [`bevy_ui_foundation::UiIconRegistry`] with all canonical Material Symbols glyphs.
pub fn populate_foundation_icon_registry(registry: &mut bevy_ui_foundation::UiIconRegistry) {
    for &(name, glyph) in MATERIAL_SYMBOL_GLYPHS {
        registry.register_glyph(name, glyph);
    }
}

#[cfg(test)]
mod tests {
    use bevy::asset::Assets;
    use bevy::prelude::Font;

    use super::{
        FontRole, MATERIAL_SYMBOL_GLYPHS, Md3FontFamily, Md3FontRegistry, Md3IconId,
        material_symbol_glyph,
    };

    #[test]
    fn every_named_icon_resolves_to_a_glyph_not_the_bullet() {
        // Issue #8: the shared table must cover every named `Md3IconId`, so
        // an icon renders the same glyph in a button and in a chip/menu/list.
        for (name, icon) in Md3IconId::NAMED_ICONS {
            let glyph = material_symbol_glyph(icon);
            assert_ne!(
                glyph, "\u{2022}",
                "named icon {name:?} must resolve to a Material Symbols glyph"
            );
            assert_eq!(
                glyph,
                material_symbol_glyph(&Md3IconId::from(*name)),
                "named icon {name:?} must resolve identically by name"
            );
        }
        // No duplicate names: the lookup returns the first match.
        let mut names: Vec<&str> = MATERIAL_SYMBOL_GLYPHS
            .iter()
            .map(|(name, _)| *name)
            .collect();
        let total = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(
            names.len(),
            total,
            "no duplicate entries in the glyph table"
        );
    }

    fn font_handle() -> bevy::prelude::Handle<Font> {
        Assets::<Font>::default().add(Font::from_bytes(Vec::new()))
    }

    #[test]
    fn family_fallback_bucket_wins_before_the_next_weight() {
        // WP-7/F09: `fontFamilyFallback` order — a missing regular
        // primary resolves to the first regular fallback before any
        // medium handle.
        let fallback = font_handle();
        let medium = font_handle();
        let family = Md3FontFamily::new()
            .with_regular_fallback(fallback.clone())
            .with_medium(medium);
        assert_eq!(family.font_for_weight(400), Some(&fallback));
        assert_eq!(family.font_for_weight(700), Some(&fallback));
        // Empty family resolves to nothing.
        assert_eq!(Md3FontFamily::new().font_for_weight(400), None);
    }

    #[test]
    fn family_chain_skips_missing_names_and_role_is_last() {
        // Flutter `theme_data.dart:510-517`: `fontFamily` then
        // `fontFamilyFallback` in order; missing families are skipped.
        let roboto = font_handle();
        let plain = font_handle();
        let registry = Md3FontRegistry::new()
            .with_plain(
                Md3FontFamily::new()
                    .with_family_name("Roboto")
                    .with_regular(roboto.clone()),
            )
            .with_named_family(
                Md3FontFamily::new()
                    .with_family_name("Inter")
                    .with_regular(plain.clone()),
            );
        let missing = vec!["Nope".to_owned(), "Roboto".to_owned()];
        assert_eq!(
            registry.font_for_family_chain(Some("Missing"), &missing, FontRole::Plain, 400),
            Some(&roboto)
        );
        // Primary wins over the whole fallback list.
        assert_eq!(
            registry.font_for_family_chain(Some("Inter"), &missing, FontRole::Plain, 400),
            Some(&plain)
        );
        // No name resolves: role family supplies the handle.
        assert_eq!(
            registry.font_for_family_chain(Some("Missing"), &[], FontRole::Plain, 400),
            Some(&roboto)
        );
        assert_eq!(registry.font_by_name("Nope", 400), None);
    }

    #[cfg(feature = "default-assets")]
    #[test]
    fn default_registry_puts_roboto_in_body_and_label_roles() {
        // WP-7/F09 acceptance: the default registry delivers Roboto
        // for Body/Labels (Plain role) like Flutter (`typography.dart:376-379`),
        // with Noto Sans kept as a named host option.
        use bevy::asset::AssetApp as _;
        let mut app = bevy::app::App::new();
        app.add_plugins((
            bevy::prelude::MinimalPlugins,
            bevy::asset::AssetPlugin::default(),
        ));
        app.init_asset::<Font>();
        let server = app.world().resource::<bevy::asset::AssetServer>().clone();
        let registry = Md3FontRegistry::with_default_assets(&server);
        assert_eq!(registry.family_name(FontRole::Plain), Some("Roboto"));
        assert_eq!(registry.family_name(FontRole::Brand), Some("Roboto"));
        assert!(registry.font(FontRole::Plain, 400).is_some());
        assert!(registry.font(FontRole::Plain, 500).is_some());
        assert!(registry.font_by_name("Noto Sans", 400).is_some());
        // Plain and Brand share the same Roboto handles by default.
        assert_eq!(
            registry.font(FontRole::Plain, 400),
            registry.font(FontRole::Brand, 400)
        );
    }

    #[test]
    fn named_icons_round_trip_through_name_and_from_str() {
        for (name, icon) in Md3IconId::NAMED_ICONS {
            assert_eq!(icon.name(), *name, "name of {icon:?}");
            assert_eq!(Md3IconId::from(*name), *icon, "from({name:?})");
            assert_eq!(
                Md3IconId::from((*name).to_owned()),
                *icon,
                "from(String {name:?})"
            );
            assert!(icon.is_builtin(), "{icon:?} must be builtin");
        }
    }

    #[test]
    fn unknown_icon_names_become_custom() {
        assert_eq!(
            Md3IconId::from("terrain"),
            Md3IconId::Custom("terrain".to_owned())
        );
        assert!(!Md3IconId::from("terrain").is_builtin());
        assert_eq!(Md3IconId::Custom("terrain".to_owned()).name(), "terrain");
    }
}
