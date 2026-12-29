//! List sections modelled on Flutter's `CupertinoListSection`.
use super::form::CupertinoFormSectionRoot;
use super::list_tile::CupertinoListTile;
use super::shared::{
    scaled, section_label_padding, solved_against_group_backdrop, solved_on_backdrop,
    spawn_grouped_section_rows, spawn_section_label_shell, spawn_section_root,
    spawn_vertical_spacer,
};
use crate::components::shared::{
    TextScaleInputs, effective_letter_spacing, effective_line_height, effective_text_style,
    project_text_font, scaled_size_for_factor, sync_text_style_decorations,
    write_font_size_if_changed, write_letter_spacing,
};
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::font_registry::CupertinoFontRegistry;
use crate::foundations::theme::{CupertinoBgColor, CupertinoTextColor, CupertinoThemeData};
use bevy::color::Color;
use bevy::ecs::change_detection::DetectChanges;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::query::With;
use bevy::ecs::system::Commands;
use bevy::text::{FontWeight, LetterSpacing, TextColor, TextFont};
use bevy::ui::{BackgroundColor, Overflow, UiRect, Val};

// ---------------------------------------------------------------------------
// List sections
// ---------------------------------------------------------------------------

/// Top margin above a base (edge-to-edge) list section.
pub const LIST_SECTION_TOP_MARGIN_DP: f32 = 22.0;

/// Corner radius of an inset-grouped list or form section.
pub const LIST_SECTION_INSET_GROUPED_RADIUS_DP: f32 = 10.0;

/// Horizontal margin around an inset-grouped section.
pub const LIST_SECTION_INSET_GROUPED_MARGIN_DP: f32 = 20.0;

/// Leading inset of a base list-section divider.
pub const LIST_SECTION_BASE_DIVIDER_MARGIN_DP: f32 = 20.0;

/// Extra leading inset when base rows carry a leading widget.
pub const LIST_SECTION_BASE_ADDITIONAL_DIVIDER_MARGIN_DP: f32 = 44.0;

/// Leading inset of an inset-grouped divider.
pub const LIST_SECTION_INSET_DIVIDER_MARGIN_DP: f32 = 14.0;

/// Extra leading inset when inset-grouped rows carry a leading widget.
pub const LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_DP: f32 = 42.0;

/// Extra leading inset when inset-grouped rows have no leading widget.
pub const LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_WITHOUT_LEADING_DP: f32 = 14.0;

/// Header/footer text size of a base list section.
pub const LIST_SECTION_HEADER_FONT_SIZE: f32 = 13.0;

/// Header text size of an inset-grouped list section.
pub const LIST_SECTION_INSET_HEADER_FONT_SIZE: f32 = 20.0;

/// Header and footer colour of a base list section (Flutter's
/// `_kHeaderFooterColor`).
pub const LIST_SECTION_HEADER_FOOTER_COLOR: CupertinoDynamicColor =
    CupertinoDynamicColor::with_brightness_and_contrast(
        Color::srgb_u8(108, 108, 108),
        Color::srgb_u8(142, 142, 146),
        Color::srgb_u8(74, 74, 77),
        Color::srgb_u8(176, 176, 183),
    );

/// Visual style shared by list and form sections.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoListSectionVariant {
    /// Edge-to-edge section with top and bottom borders, like `iOS` Settings.
    #[default]
    Base,
    /// Rounded, horizontally inset section, like `iOS` Notes or Reminders.
    InsetGrouped,
}

impl CupertinoListSectionVariant {
    /// Every variant in stable declaration order.
    pub const ALL: [Self; 2] = [Self::Base, Self::InsetGrouped];

    /// Returns `true` for [`Self::InsetGrouped`].
    #[must_use]
    pub const fn is_inset_grouped(self) -> bool {
        matches!(self, Self::InsetGrouped)
    }

    /// Corner radius of the grouped rows surface.
    #[must_use]
    pub const fn group_radius_dp(self) -> f32 {
        match self {
            Self::Base => 0.0,
            Self::InsetGrouped => LIST_SECTION_INSET_GROUPED_RADIUS_DP,
        }
    }
}

/// How the rows group clips its content (Flutter's `clipBehavior`,
/// `cupertino/list_section.dart:239-244,305`).
///
/// Defaults differ per constructor: base sections do not clip
/// (`Clip.none`), inset-grouped sections clip hard-edge
/// (`Clip.hardEdge`). Bevy `Overflow` only distinguishes clipped vs.
/// visible, so `HardEdge` and `AntiAlias` both map to
/// [`Overflow::clip`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoListSectionClipBehavior {
    /// No clipping (the base-section default).
    #[default]
    None,
    /// Hard-edge clipping (the inset-grouped default).
    HardEdge,
    /// Anti-aliased clipping (mapped to Bevy's clip).
    AntiAlias,
}

impl CupertinoListSectionClipBehavior {
    /// Every behavior in stable declaration order.
    pub const ALL: [Self; 3] = [Self::None, Self::HardEdge, Self::AntiAlias];

    /// Bevy overflow mapping for this behavior.
    #[must_use]
    pub const fn overflow(self) -> Overflow {
        match self {
            Self::None => Overflow::DEFAULT,
            Self::HardEdge | Self::AntiAlias => Overflow::clip(),
        }
    }

    /// Stable semantic name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::HardEdge => "hardEdge",
            Self::AntiAlias => "antiAlias",
        }
    }
}

/// Role of a section header or footer label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoListSectionTextRole {
    /// Label above the rows.
    Header,
    /// Explanatory label below the rows.
    Footer,
}

/// Marker on a list-section header or footer text node.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoListSectionText {
    /// Whether this is the header or the footer.
    pub role: CupertinoListSectionTextRole,
}

/// Marker on the root of a spawned [`CupertinoListSection`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoListSectionRoot {
    /// Section style.
    pub variant: CupertinoListSectionVariant,
}

/// Marker on the rounded group that holds the rows and their dividers.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoListSectionRows {
    /// Section style.
    pub variant: CupertinoListSectionVariant,
}

/// An `iOS`-style list section.
///
/// The base form is edge-to-edge with a 22 dp top margin, full-width borders
/// above and below the rows, and a 20 dp divider inset. The
/// [`Self::inset_grouped`] form has a 10 dp corner radius, 20 dp horizontal
/// margins, and no outer borders.
#[derive(Debug, Clone, PartialEq)]
pub struct CupertinoListSection {
    variant: CupertinoListSectionVariant,
    header: Option<String>,
    footer: Option<String>,
    rows: Vec<CupertinoListTile>,
    has_leading: bool,
    margin: Option<UiRect>,
    divider_margin: Option<f32>,
    additional_divider_margin: Option<f32>,
    background_color: Option<CupertinoDynamicColor>,
    separator_color: Option<CupertinoDynamicColor>,
    top_margin: Option<f32>,
    clip_behavior: Option<CupertinoListSectionClipBehavior>,
}

impl CupertinoListSection {
    /// Creates an edge-to-edge list section.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            variant: CupertinoListSectionVariant::Base,
            header: None,
            footer: None,
            rows: Vec::new(),
            has_leading: true,
            margin: None,
            divider_margin: None,
            additional_divider_margin: None,
            background_color: None,
            separator_color: None,
            top_margin: None,
            clip_behavior: None,
        }
    }

    /// Creates a rounded, inset-grouped list section.
    #[must_use]
    pub const fn inset_grouped() -> Self {
        // Constructed field by field instead of `..Self::new()`: a struct
        // update in a `const fn` drops the unused `rows: Vec<...>` of the base
        // temporary, and `Vec`'s destructor cannot run at compile time
        // (E0493).
        Self {
            variant: CupertinoListSectionVariant::InsetGrouped,
            header: None,
            footer: None,
            rows: Vec::new(),
            has_leading: true,
            margin: None,
            divider_margin: None,
            additional_divider_margin: None,
            background_color: None,
            separator_color: None,
            top_margin: None,
            clip_behavior: None,
        }
    }

    /// Selects the section style.
    #[must_use]
    pub const fn variant(mut self, variant: CupertinoListSectionVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the header label above the rows.
    #[must_use]
    pub fn header(mut self, header: impl Into<String>) -> Self {
        self.header = Some(header.into());
        self
    }

    /// Sets the footer label below the rows.
    #[must_use]
    pub fn footer(mut self, footer: impl Into<String>) -> Self {
        self.footer = Some(footer.into());
        self
    }

    /// Appends one list tile.
    #[must_use]
    pub fn row(mut self, row: CupertinoListTile) -> Self {
        self.rows.push(row);
        self
    }

    /// Appends several list tiles.
    #[must_use]
    pub fn rows<I>(mut self, rows: I) -> Self
    where
        I: IntoIterator<Item = CupertinoListTile>,
    {
        self.rows.extend(rows);
        self
    }

    /// Declares whether the rows carry a leading widget; this widens the
    /// divider inset so it starts at the title instead of the leading icon.
    #[must_use]
    pub const fn has_leading(mut self, has_leading: bool) -> Self {
        self.has_leading = has_leading;
        self
    }

    /// Overrides the margin around the grouped rows.
    #[must_use]
    pub const fn margin(mut self, margin: UiRect) -> Self {
        self.margin = Some(margin);
        self
    }

    /// Overrides the base divider inset in logical pixels.
    #[must_use]
    pub const fn divider_margin(mut self, divider_margin: f32) -> Self {
        self.divider_margin = Some(divider_margin);
        self
    }

    /// Overrides the additional divider inset in logical pixels.
    #[must_use]
    pub const fn additional_divider_margin(mut self, additional_divider_margin: f32) -> Self {
        self.additional_divider_margin = Some(additional_divider_margin);
        self
    }

    /// Overrides the section background behind the rows group
    /// (Flutter's `backgroundColor`, default
    /// `systemGroupedBackground`).
    #[must_use]
    pub const fn background_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Overrides the divider/border colour between rows (Flutter's
    /// `separatorColor`, default `separator`).
    #[must_use]
    pub const fn separator_color(mut self, color: CupertinoDynamicColor) -> Self {
        self.separator_color = Some(color);
        self
    }

    /// Overrides the margin above the section in logical pixels
    /// (Flutter's `topMargin`: 22 dp for base sections, none for
    /// inset-grouped). Negative/non-finite values resolve to 0.
    #[must_use]
    pub const fn top_margin(mut self, top_margin_dp: f32) -> Self {
        self.top_margin = Some(top_margin_dp);
        self
    }

    /// Overrides how the rows group clips its content (Flutter's
    /// `clipBehavior`: base defaults to none, inset-grouped to
    /// hard-edge).
    #[must_use]
    pub const fn clip_behavior(mut self, clip_behavior: CupertinoListSectionClipBehavior) -> Self {
        self.clip_behavior = Some(clip_behavior);
        self
    }

    /// Resolves the section background colour.
    #[must_use]
    pub const fn resolved_background_color(&self) -> CupertinoDynamicColor {
        match self.background_color {
            Some(color) => color,
            None => CupertinoColors::SYSTEM_GROUPED_BACKGROUND,
        }
    }

    /// Resolves the divider colour.
    #[must_use]
    pub const fn resolved_separator_color(&self) -> CupertinoDynamicColor {
        match self.separator_color {
            Some(color) => color,
            None => CupertinoColors::SEPARATOR,
        }
    }

    /// Resolves the top margin in logical pixels.
    #[must_use]
    pub const fn resolved_top_margin_dp(&self) -> f32 {
        match self.top_margin {
            Some(margin) if margin.is_finite() => margin.max(0.0),
            Some(_) => 0.0,
            None => match self.variant {
                CupertinoListSectionVariant::Base => LIST_SECTION_TOP_MARGIN_DP,
                CupertinoListSectionVariant::InsetGrouped => 0.0,
            },
        }
    }

    /// Resolves the rows-group clip behavior.
    #[must_use]
    pub const fn resolved_clip_behavior(&self) -> CupertinoListSectionClipBehavior {
        match self.clip_behavior {
            Some(behavior) => behavior,
            None => match self.variant {
                CupertinoListSectionVariant::Base => CupertinoListSectionClipBehavior::None,
                CupertinoListSectionVariant::InsetGrouped => {
                    CupertinoListSectionClipBehavior::HardEdge
                }
            },
        }
    }

    /// Returns the section style.
    #[must_use]
    pub const fn section_variant(&self) -> CupertinoListSectionVariant {
        self.variant
    }

    /// Resolves the margin around the grouped rows.
    #[must_use]
    pub const fn resolved_margin(&self) -> UiRect {
        if let Some(margin) = self.margin {
            return margin;
        }
        match self.variant {
            CupertinoListSectionVariant::Base => {
                UiRect::new(Val::ZERO, Val::ZERO, Val::ZERO, Val::Px(8.0))
            }
            CupertinoListSectionVariant::InsetGrouped => {
                let top = if self.header.is_some() { 0.0 } else { 20.0 };
                UiRect::new(
                    Val::Px(LIST_SECTION_INSET_GROUPED_MARGIN_DP),
                    Val::Px(LIST_SECTION_INSET_GROUPED_MARGIN_DP),
                    Val::Px(top),
                    Val::Px(10.0),
                )
            }
        }
    }

    /// Resolves the leading inset of the short divider between rows.
    #[must_use]
    pub fn resolved_divider_start(&self) -> f32 {
        let (base, additional_with_leading, additional_without_leading) = match self.variant {
            CupertinoListSectionVariant::Base => (
                LIST_SECTION_BASE_DIVIDER_MARGIN_DP,
                LIST_SECTION_BASE_ADDITIONAL_DIVIDER_MARGIN_DP,
                0.0,
            ),
            CupertinoListSectionVariant::InsetGrouped => (
                LIST_SECTION_INSET_DIVIDER_MARGIN_DP,
                LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_DP,
                LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_WITHOUT_LEADING_DP,
            ),
        };
        let divider = self.divider_margin.unwrap_or(base);
        let additional = self
            .additional_divider_margin
            .unwrap_or(if self.has_leading {
                additional_with_leading
            } else {
                additional_without_leading
            });
        divider + additional
    }

    /// Spawns the section under `parent`.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        self.spawn_with_content_inner(commands, parent, theme, false, |_, _, _| {})
    }

    /// Spawns the section and then runs `content` inside the rows group.
    ///
    /// Flutter's `CupertinoListSection` accepts arbitrary `children`; this hook
    /// covers widgets that are not [`CupertinoListTile`]s, such as a
    /// `CupertinoExpansionTile` nested in an inset-grouped section.
    /// `content` runs after the typed rows (a divider separates the two when
    /// both are present) and receives the rows group entity.
    #[must_use]
    pub fn spawn_with_content<F>(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
        content: F,
    ) -> Entity
    where
        F: FnOnce(&mut Commands, Entity, &CupertinoThemeData),
    {
        self.spawn_with_content_inner(commands, parent, theme, true, content)
    }

    /// Shared body of [`Self::spawn`] and [`Self::spawn_with_content`].
    ///
    /// `has_content` keeps the rows group alive for content-only sections
    /// while leaving the header-only section unchanged.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn shared by section and content variants"
    )]
    fn spawn_with_content_inner<F>(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
        has_content: bool,
        content: F,
    ) -> Entity
    where
        F: FnOnce(&mut Commands, Entity, &CupertinoThemeData),
    {
        let root = spawn_section_root(
            commands,
            parent,
            theme,
            CupertinoListSectionRoot {
                variant: self.variant,
            },
        );
        if self.background_color.is_some() {
            let background = self.resolved_background_color();
            commands.entity(root).insert((
                CupertinoBgColor(background),
                BackgroundColor(theme.resolved_color(&background)),
            ));
        }

        let top_margin = self.resolved_top_margin_dp();
        if top_margin > 0.0 {
            let _ = spawn_vertical_spacer(commands, root, top_margin);
        }

        if let Some(header) = &self.header {
            let _ = spawn_list_section_label(
                commands,
                root,
                header,
                self.variant,
                CupertinoListSectionTextRole::Header,
                theme,
            );
        }

        // The default separator is a theme colour painted on the
        // known grouped surface, so it takes the exact solve; an
        // explicit host colour keeps its RGB (alpha-only solve).
        let separator_color = solved_against_group_backdrop(
            &self.resolved_separator_color(),
            self.separator_color.is_none(),
        );
        spawn_grouped_section_rows(
            commands,
            root,
            theme,
            self.variant,
            self.resolved_margin(),
            self.resolved_divider_start(),
            separator_color,
            self.resolved_clip_behavior().overflow(),
            CupertinoListSectionRows {
                variant: self.variant,
            },
            true,
            self.rows.len(),
            has_content,
            |commands, group, index| {
                let _ = self.rows[index].spawn(commands, group, theme);
            },
            move |commands, group| content(commands, group, theme),
        );

        if let Some(footer) = &self.footer {
            let _ = spawn_list_section_label(
                commands,
                root,
                footer,
                self.variant,
                CupertinoListSectionTextRole::Footer,
                theme,
            );
        }

        root
    }
}

impl Default for CupertinoListSection {
    fn default() -> Self {
        Self::new()
    }
}

/// Spawns a list-section header or footer with Flutter's margins and typography.
fn spawn_list_section_label(
    commands: &mut Commands,
    parent: Entity,
    content: &str,
    variant: CupertinoListSectionVariant,
    role: CupertinoListSectionTextRole,
    theme: &CupertinoThemeData,
) -> Entity {
    // WP-26-5/CUP-F01: every variant merges onto `textTheme.textStyle`
    // (`cupertino/list_section.dart:408-434`) — the styled shell
    // carries that style (tracking -0.41 included); only the inset
    // header merges an explicit weight.
    let (font_size, style, color) = match (variant, role) {
        (CupertinoListSectionVariant::Base, _) => (
            LIST_SECTION_HEADER_FONT_SIZE,
            theme.text_theme.text.clone(),
            LIST_SECTION_HEADER_FOOTER_COLOR,
        ),
        (CupertinoListSectionVariant::InsetGrouped, CupertinoListSectionTextRole::Header) => {
            let mut header_style = theme.text_theme.text.clone();
            header_style.font_weight = FontWeight::BOLD.0;
            (
                LIST_SECTION_INSET_HEADER_FONT_SIZE,
                header_style,
                theme
                    .text_theme
                    .text
                    .color
                    .unwrap_or(CupertinoColors::LABEL),
            )
        }
        (CupertinoListSectionVariant::InsetGrouped, CupertinoListSectionTextRole::Footer) => (
            // Flutter's inset-grouped footer inherits the theme text
            // style wholesale (`cupertino/list_section.dart:425-434`):
            // the full theme text size, not the base 13 pt merge.
            theme.text_theme.text.font_size,
            theme.text_theme.text.clone(),
            theme
                .text_theme
                .text
                .color
                .unwrap_or(CupertinoColors::LABEL),
        ),
    };
    // Header/footer texts sit on the section background
    // (`systemGroupedBackground`): a translucent theme colour there
    // is exact-solved against it, like the tile texts.
    let color = color.solved_against_backdrop(
        &CupertinoColors::SYSTEM_GROUPED_BACKGROUND,
        |fg, bg, _brightness| solved_on_backdrop(fg, bg, true),
    );
    let text = spawn_section_label_shell(
        commands,
        parent,
        content,
        section_label_padding(variant, role),
        &style,
        scaled(theme, font_size),
        color,
        theme,
    );
    commands.entity(text).insert((
        CupertinoListSectionText { role },
        // Every variant merges onto `textTheme.textStyle`
        // (`cupertino/list_section.dart:408-434`): base merges size
        // and colour, inset-grouped header merges size and weight,
        // footer takes the style wholesale — all keep its -0.41
        // tracking (`cupertino/text_theme.dart:23`).
        LetterSpacing::Px(theme.text_theme.text.letter_spacing),
    ));
    text
}

/// The section root governing `entity` and whether it is a form
/// section (form labels share the marker but their style merge
/// differs), read-only.
fn list_section_root_of(
    entity: Entity,
    parents: &bevy::ecs::system::Query<&ChildOf>,
    roots: &mut bevy::ecs::system::ParamSet<(
        bevy::ecs::system::Query<&CupertinoListSectionRoot>,
        bevy::ecs::system::Query<&CupertinoFormSectionRoot>,
    )>,
) -> Option<(CupertinoListSectionVariant, bool)> {
    let mut current = entity;
    loop {
        if let Ok(root) = roots.p0().get(current) {
            return Some((root.variant, false));
        }
        if let Ok(root) = roots.p1().get(current) {
            return Some((root.variant, true));
        }
        current = parents.get(current).ok().map(ChildOf::parent)?;
    }
}

/// Live text scaling for section header/footer labels: projects the
/// effective (scoped) theme `text` style — registry font, merges,
/// tracking, decorations — onto every section label, list or form.
/// Spawn uses the ambient font because a spawn-time builder has no
/// registry access; this gated pass is what binds the registered
/// family. Idle frames return unless a scale input (theme, media
/// query, subtree scaler, scope, or the registry itself) changed,
/// was removed, or a label was just spawned.
#[allow(
    clippy::too_many_arguments,
    reason = "one gated pass: theme/registry/scale inputs plus the label and root queries it projects between"
)]
pub(super) fn sync_cupertino_list_section_fonts_system(
    theme: bevy::ecs::system::Res<CupertinoThemeData>,
    registry: Option<bevy::ecs::system::Res<CupertinoFontRegistry>>,
    mut scale_inputs: TextScaleInputs<'_, '_>,
    added_texts: bevy::ecs::system::Query<(), bevy::ecs::query::Added<CupertinoListSectionText>>,
    mut texts: bevy::ecs::system::Query<
        (
            Entity,
            &CupertinoListSectionText,
            &mut TextFont,
            Option<&mut LetterSpacing>,
            Option<&mut CupertinoTextColor>,
            Option<&mut TextColor>,
        ),
        With<CupertinoListSectionText>,
    >,
    mut roots: bevy::ecs::system::ParamSet<(
        bevy::ecs::system::Query<&CupertinoListSectionRoot>,
        bevy::ecs::system::Query<&CupertinoFormSectionRoot>,
    )>,
    parents: bevy::ecs::system::Query<&ChildOf>,
    mut commands: Commands,
) {
    let dirty = scale_inputs.dirty(theme.is_changed(), Some(theme.effective_text_scale()));
    let registry_changed = registry.as_ref().is_some_and(DetectChanges::is_changed);
    let text_added = added_texts.iter().next().is_some();
    if !dirty && !registry_changed && !text_added {
        return;
    }
    let registry = registry.as_deref();
    let bold_text = scale_inputs.bold_text();
    let letter_override = scale_inputs.letter_spacing_override();
    let line_override = scale_inputs.line_height_override();
    for (entity, marker, mut font, mut spacing, mut binding, mut color) in &mut texts {
        let Some((variant, is_form)) = list_section_root_of(entity, &parents, &mut roots) else {
            continue;
        };
        let resolved = scale_inputs.factor(entity, &theme);
        let scoped_theme = scale_inputs.theme_for(entity, &theme);
        let mut style = scoped_theme.text_theme.text.clone();
        let authored_size = if is_form {
            // Form labels are 13pt with no tracking field
            // (`cupertino/form_section.dart:206-230`).
            style.letter_spacing = 0.0;
            LIST_SECTION_HEADER_FONT_SIZE
        } else {
            match (variant, marker.role) {
                (CupertinoListSectionVariant::Base, _) => LIST_SECTION_HEADER_FONT_SIZE,
                (
                    CupertinoListSectionVariant::InsetGrouped,
                    CupertinoListSectionTextRole::Header,
                ) => {
                    style.font_weight = FontWeight::BOLD.0;
                    LIST_SECTION_INSET_HEADER_FONT_SIZE
                }
                (
                    CupertinoListSectionVariant::InsetGrouped,
                    CupertinoListSectionTextRole::Footer,
                ) => style.font_size,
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
