//! Form rows and sections modelled on Flutter's `CupertinoFormRow` and
//! `CupertinoFormSection`.
use super::list_section::{
    CupertinoListSectionTextRole, CupertinoListSectionVariant, LIST_SECTION_BASE_DIVIDER_MARGIN_DP,
    LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_WITHOUT_LEADING_DP,
    LIST_SECTION_INSET_DIVIDER_MARGIN_DP, LIST_SECTION_INSET_GROUPED_MARGIN_DP,
    LIST_SECTION_TOP_MARGIN_DP,
};
use super::shared::{
    scaled, section_label_padding, solved_against_group_backdrop, solved_on_backdrop,
    spawn_grouped_section_rows, spawn_section_label_shell, spawn_section_root,
    spawn_vertical_spacer,
};
use crate::components::content::CupertinoWidgetContent;
use crate::components::shared::{
    mirror_ui_rect, rtl_row_direction, spawn_text_styled_with_size_and_color,
};
use crate::components::text_inputs::{CupertinoTextFormFieldRow, CupertinoValidatorId};
use crate::foundations::colors::CupertinoColors;
use crate::foundations::theme::CupertinoThemeData;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::ChildOf;
use bevy::ecs::system::Commands;
use bevy::text::{Justify, LetterSpacing, TextLayout};
use bevy::ui::{AlignItems, FlexDirection, JustifyContent, Node, UiRect, Val};
use std::fmt;
use std::sync::Arc;

// ---------------------------------------------------------------------------
// Form sections and rows
// ---------------------------------------------------------------------------

/// Leading inset of a form row's content padding.
pub const FORM_ROW_PADDING_START_DP: f32 = 20.0;

/// Trailing inset of a form row's content padding.
pub const FORM_ROW_PADDING_END_DP: f32 = 6.0;

/// Vertical inset of a form row's content padding.
pub const FORM_ROW_PADDING_VERTICAL_DP: f32 = 6.0;

/// Font weight of the inline error text.
pub const FORM_ROW_ERROR_FONT_WEIGHT: u16 = 500;

/// Role of a form-row text node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CupertinoFormRowTextRole {
    /// Label at the start of the row.
    Prefix,
    /// The row's main content.
    Child,
    /// Helper text below the row.
    Helper,
    /// Inline error text below the row.
    Error,
}

/// Marker on a form-row text node.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoFormRowText {
    /// Which part of the row this text renders.
    pub role: CupertinoFormRowTextRole,
}

/// Marker on the root of a spawned [`CupertinoFormRow`].
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoFormRowRoot;

/// Form validator (WP-11, C59).
///
/// Wraps Flutter's `String? Function(String?)` validator closure
/// (`cupertino/text_form_field_row.dart:143`) as a cloneable `Arc<dyn Fn>`, the
/// same shape as the foundation `VirtualItemBuildFn` for builder-held closures.
/// It returns `Some(message)` to show that error, or `None` when valid.
///
/// The static [`CupertinoValidatorId`] presets remain available through
/// [`Self::from_id`].
#[derive(Clone)]
pub struct CupertinoFormValidator {
    inner: Arc<dyn Fn(&str) -> Option<String> + Send + Sync>,
}

impl CupertinoFormValidator {
    /// Creates a validator from a closure (capturing closures are
    /// accepted, matching Flutter's validator shape).
    #[must_use]
    pub fn new(validate: impl Fn(&str) -> Option<String> + Send + Sync + 'static) -> Self {
        Self {
            inner: Arc::new(validate),
        }
    }

    /// Creates a validator from a static preset id.
    #[must_use]
    pub fn from_id(id: CupertinoValidatorId) -> Self {
        Self {
            inner: Arc::new(move |value: &str| id.validate(value)),
        }
    }

    /// Runs the validator against `value`.
    #[must_use]
    pub fn validate(&self, value: &str) -> Option<String> {
        (self.inner)(value)
    }
}

impl fmt::Debug for CupertinoFormValidator {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("CupertinoFormValidator(..)")
    }
}

impl PartialEq for CupertinoFormValidator {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }
}

/// An `iOS`-style form row: a prefix, a flexible end-aligned child, and optional
/// helper and error lines underneath.
#[derive(Debug, Clone)]
pub struct CupertinoFormRow {
    prefix: Option<String>,
    prefix_content: Option<CupertinoWidgetContent>,
    child: String,
    child_content: Option<CupertinoWidgetContent>,
    helper: Option<String>,
    error: Option<String>,
    padding: Option<UiRect>,
    child_min_height: f32,
    validator: Option<CupertinoFormValidator>,
}

impl CupertinoFormRow {
    /// Creates a form row whose main content is `child`.
    #[must_use]
    pub fn new(child: impl Into<String>) -> Self {
        Self {
            prefix: None,
            prefix_content: None,
            child: child.into(),
            child_content: None,
            helper: None,
            error: None,
            padding: None,
            // No invented minimum height: Flutter's `CupertinoFormRow`
            // has none (`cupertino/form_row.dart:82-146`); hosts opt
            // into a floor via [`Self::child_min_height`].
            child_min_height: 0.0,
            validator: None,
        }
    }

    /// Sets the prefix label at the start of the row.
    #[must_use]
    pub fn prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefix = Some(prefix.into());
        self
    }

    /// Sets arbitrary prefix content (Flutter's `prefix: Widget`,
    /// `cupertino/form_row.dart:82`), taking precedence over
    /// [`Self::prefix`] at spawn (WP-11, C59).
    #[must_use]
    pub fn prefix_content(mut self, content: CupertinoWidgetContent) -> Self {
        self.prefix_content = Some(content);
        self
    }

    /// Places a pre-spawned entity in the prefix slot.
    #[must_use]
    pub fn prefix_entity(mut self, entity: Entity) -> Self {
        self.prefix_content = Some(CupertinoWidgetContent::Entity(entity));
        self
    }

    /// Sets arbitrary child content (Flutter's `child: Widget`,
    /// `cupertino/form_row.dart:112`), taking precedence over the
    /// child string at spawn (WP-11, C59).
    #[must_use]
    pub fn child_content(mut self, content: CupertinoWidgetContent) -> Self {
        self.child_content = Some(content);
        self
    }

    /// Places a pre-spawned entity in the end-aligned child slot.
    #[must_use]
    pub fn child_entity(mut self, entity: Entity) -> Self {
        self.child_content = Some(CupertinoWidgetContent::Entity(entity));
        self
    }

    /// Sets the helper text below the row.
    #[must_use]
    pub fn helper(mut self, helper: impl Into<String>) -> Self {
        self.helper = Some(helper.into());
        self
    }

    /// Sets the inline error text below the row.
    #[must_use]
    pub fn error(mut self, error: impl Into<String>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// Overrides the content padding.
    #[must_use]
    pub const fn padding(mut self, padding: UiRect) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Sets a minimum height for the child slot.
    ///
    /// Use this when the child content is taller than a plain text line - for
    /// example to reserve the height of a borderless text field, which Flutter
    /// uses as the child of a [`CupertinoFormRow`].
    #[must_use]
    pub const fn child_min_height(mut self, child_min_height: f32) -> Self {
        self.child_min_height = child_min_height.max(0.0);
        self
    }

    /// Returns the configured child-slot minimum height.
    #[must_use]
    pub const fn child_slot_min_height(&self) -> f32 {
        self.child_min_height
    }

    /// Returns `true` when an error text is configured.
    #[must_use]
    pub const fn has_error(&self) -> bool {
        self.error.is_some()
    }

    /// Attaches a validator that runs against the child text at spawn.
    ///
    /// This matches Flutter's `TextFormField.validator` shape, where
    /// `Some(message)` shows that error. WP-11/C59 upgraded the former `fn`
    /// pointer to a cloneable `Arc<dyn Fn>` so capturing closures work.
    ///
    /// An explicit [`Self::error`] wins over the validator result; with neither,
    /// the row shows no error.
    #[must_use]
    pub fn validator(
        mut self,
        validator: impl Fn(&str) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.validator = Some(CupertinoFormValidator::new(validator));
        self
    }

    /// Attaches a validator preset ([`CupertinoValidatorId`]).
    #[must_use]
    pub fn validator_id(mut self, id: CupertinoValidatorId) -> Self {
        self.validator = Some(CupertinoFormValidator::from_id(id));
        self
    }

    /// The text the validator runs against: the `Text` child content
    /// when set, else the child string (entity/element content has
    /// no readable text and validates as empty).
    #[must_use]
    pub fn effective_child_text(&self) -> &str {
        match self
            .child_content
            .as_ref()
            .and_then(|content| content.semantic_label())
        {
            Some(text) => text,
            None if self.child_content.is_some() => "",
            None => &self.child,
        }
    }

    /// Resolves the effective error text: the explicit error if set,
    /// else the validator's verdict on the child text, else `None`.
    #[must_use]
    pub fn resolved_error(&self) -> Option<String> {
        match (&self.error, &self.validator) {
            (Some(error), _) => Some(error.clone()),
            (None, Some(validate)) => validate.validate(self.effective_child_text()),
            (None, None) => None,
        }
    }

    /// Returns `true` when the validator (if any) flags the child
    /// text — i.e. the row spawns in its error state.
    #[must_use]
    pub fn is_invalid(&self) -> bool {
        self.resolved_error().is_some()
    }

    /// Resolves the content padding.
    #[must_use]
    pub fn resolved_padding(&self) -> UiRect {
        let standard = UiRect::new(
            Val::Px(FORM_ROW_PADDING_START_DP),
            Val::Px(FORM_ROW_PADDING_END_DP),
            Val::Px(FORM_ROW_PADDING_VERTICAL_DP),
            Val::Px(FORM_ROW_PADDING_VERTICAL_DP),
        );
        self.padding.unwrap_or(standard)
    }

    /// Spawns the row under `parent`.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        self.spawn_inner(
            commands,
            parent,
            theme,
            None::<fn(&mut Commands, Entity) -> Entity>,
        )
    }

    /// Spawns the row and builds the child slot's content with `spawn_child`.
    ///
    /// `spawn_child` is called once with the freshly spawned, end-aligned
    /// child-slot entity; its return value is ignored. This is the composition
    /// hook Flutter's `CupertinoTextFormFieldRow` uses to place a borderless
    /// text field as the `CupertinoFormRow` child
    /// (`cupertino/text_form_field_row.dart:190-247`, WP-11/C46).
    ///
    /// A `spawn_child` supplied here wins over [`Self::child_content`] and the
    /// child string.
    #[must_use]
    pub fn spawn_with_child_slot<F>(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
        spawn_child: F,
    ) -> Entity
    where
        F: FnOnce(&mut Commands, Entity) -> Entity,
    {
        self.spawn_inner(commands, parent, theme, Some(spawn_child))
    }

    /// Shared spawn body of [`Self::spawn`] and [`Self::spawn_with_child_slot`].
    ///
    /// When `spawn_child` is given, it builds the child slot's content instead
    /// of [`Self::child_content`] or the child string.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the row texts (prefix, child, helper, error)"
    )]
    fn spawn_inner<F>(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
        spawn_child: Option<F>,
    ) -> Entity
    where
        F: FnOnce(&mut Commands, Entity) -> Entity,
    {
        let label_color = theme
            .text_theme
            .text
            .color
            .unwrap_or(CupertinoColors::LABEL);
        let root = commands
            .spawn((
                CupertinoFormRowRoot,
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    // Start/end insets (20 start / 6 end) resolve
                    // physically against the spawn direction.
                    padding: mirror_ui_rect(self.resolved_padding(), theme.direction),
                    ..Node::default()
                },
                ChildOf(parent),
            ))
            .id();

        let row = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: rtl_row_direction(theme.direction),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..Node::default()
                },
                ChildOf(root),
            ))
            .id();

        // WP-11/C59: arbitrary prefix content wins over the prefix
        // string; both resolve from `textTheme.textStyle`
        // (`cupertino/form_row.dart:117-119,128,137`): -0.41 tracking.
        if let Some(content) = &self.prefix_content {
            let _ = content.spawn_into_styled(
                commands,
                row,
                theme,
                &theme.text_theme.text,
                scaled(theme, theme.text_theme.text.font_size),
                label_color,
            );
        } else if let Some(prefix) = &self.prefix {
            // WP-26-5/CUP-F01: the prefix binds the theme `text` style.
            let text = spawn_text_styled_with_size_and_color(
                commands,
                row,
                prefix,
                &theme.text_theme.text,
                theme,
                scaled(theme, theme.text_theme.text.font_size),
                label_color,
            );
            commands.entity(text).insert((
                CupertinoFormRowText {
                    role: CupertinoFormRowTextRole::Prefix,
                },
                LetterSpacing::Px(theme.text_theme.text.letter_spacing),
            ));
        }

        let child_slot = commands
            .spawn((
                Node {
                    flex_grow: 1.0,
                    min_height: Val::Px(self.child_min_height),
                    // WP-11/C49: the slot follows the writing
                    // direction, so `FlexEnd` is the *logical* end in
                    // RTL too (Flutter `AlignmentDirectional.centerEnd`,
                    // `cupertino/form_row.dart:130`) instead of the
                    // physical right edge.
                    flex_direction: rtl_row_direction(theme.direction),
                    justify_content: JustifyContent::FlexEnd,
                    align_items: AlignItems::Center,
                    ..Node::default()
                },
                ChildOf(row),
            ))
            .id();
        if let Some(spawn_child) = spawn_child {
            let _ = spawn_child(commands, child_slot);
        } else if let Some(content) = &self.child_content {
            let _ = content.spawn_into_styled(
                commands,
                child_slot,
                theme,
                &theme.text_theme.text,
                scaled(theme, theme.text_theme.text.font_size),
                label_color,
            );
        } else {
            let child = spawn_text_styled_with_size_and_color(
                commands,
                child_slot,
                &self.child,
                &theme.text_theme.text,
                theme,
                scaled(theme, theme.text_theme.text.font_size),
                label_color,
            );
            commands.entity(child).insert((
                CupertinoFormRowText {
                    role: CupertinoFormRowTextRole::Child,
                },
                // Child binds the theme `text` style; Flutter defaults it
                // ambiently to the same style (`cupertino/app.dart:597`).
                LetterSpacing::Px(theme.text_theme.text.letter_spacing),
            ));
        }

        if let Some(helper) = &self.helper {
            let text = spawn_text_styled_with_size_and_color(
                commands,
                root,
                helper,
                &theme.text_theme.text,
                theme,
                scaled(theme, theme.text_theme.text.font_size),
                label_color,
            );
            commands.entity(text).insert((
                CupertinoFormRowText {
                    role: CupertinoFormRowTextRole::Helper,
                },
                // Same `textStyle` resolution as the prefix (-0.41).
                LetterSpacing::Px(theme.text_theme.text.letter_spacing),
            ));
            // WP-11/C49: helper/error lines start at the logical
            // start edge (right in RTL), like the prefix.
            if theme.direction.is_rtl() {
                commands
                    .entity(text)
                    .insert(TextLayout::justify(Justify::Right));
            }
        }

        if let Some(error) = self.resolved_error().as_deref() {
            // Error styling follows Flutter: the ambient (theme) text
            // size at w500 in destructive red
            // (`cupertino/form_row.dart:137-144`) — no fixed 13 pt.
            let mut error_style = theme.text_theme.text.clone();
            error_style.font_weight = FORM_ROW_ERROR_FONT_WEIGHT;
            error_style.letter_spacing = 0.0;
            let text = spawn_text_styled_with_size_and_color(
                commands,
                root,
                error,
                &error_style,
                theme,
                scaled(theme, theme.text_theme.text.font_size),
                CupertinoColors::DESTRUCTIVE_RED,
            );
            // No `LetterSpacing`: the const error style sets no tracking
            // (`cupertino/form_row.dart:142-148`); zero is faithful here
            // (the styled spawn's tracking is pinned back to zero).
            commands.entity(text).insert((
                CupertinoFormRowText {
                    role: CupertinoFormRowTextRole::Error,
                },
                LetterSpacing::Px(0.0),
            ));
            if theme.direction.is_rtl() {
                commands
                    .entity(text)
                    .insert(TextLayout::justify(Justify::Right));
            }
        }

        root
    }
}

/// Marker on the root of a spawned [`CupertinoFormSection`].
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoFormSectionRoot {
    /// Section style.
    pub variant: CupertinoListSectionVariant,
}

/// Marker on the grouped rows surface of a form section.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CupertinoFormSectionRows {
    /// Section style.
    pub variant: CupertinoListSectionVariant,
}

/// One row of a [`CupertinoFormSection`] (WP-11, C46).
///
/// Flutter's section accepts both `CupertinoFormRow` and
/// `CupertinoTextFormFieldRow` children
/// (`cupertino/form_section.dart:40-45,150-155`); the text-field row
/// composes on the form row, so both variants spawn identical row
/// geometry. Variants are boxed: the builders are large value types
/// and the enum sits in section row lists.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum CupertinoFormSectionRow {
    /// A plain form row.
    FormRow(Box<CupertinoFormRow>),
    /// A text-form-field row (a form row whose child is a borderless
    /// text field).
    TextFieldRow(Box<CupertinoTextFormFieldRow>),
}

impl CupertinoFormSectionRow {
    /// Spawns the row under `parent`.
    #[must_use]
    pub fn spawn(
        &self,
        commands: &mut Commands,
        parent: Entity,
        theme: &CupertinoThemeData,
    ) -> Entity {
        match self {
            Self::FormRow(row) => row.spawn(commands, parent, theme),
            Self::TextFieldRow(row) => row.spawn(commands, parent, theme),
        }
    }
}

impl From<CupertinoFormRow> for CupertinoFormSectionRow {
    fn from(row: CupertinoFormRow) -> Self {
        Self::FormRow(Box::new(row))
    }
}

impl From<CupertinoTextFormFieldRow> for CupertinoFormSectionRow {
    fn from(row: CupertinoTextFormFieldRow) -> Self {
        Self::TextFieldRow(Box::new(row))
    }
}

/// An `iOS`-style form section grouping [`CupertinoFormRow`]s and
/// text-form-field rows.
#[derive(Debug, Clone)]
pub struct CupertinoFormSection {
    variant: CupertinoListSectionVariant,
    header: Option<String>,
    footer: Option<String>,
    rows: Vec<CupertinoFormSectionRow>,
    margin: Option<UiRect>,
}

impl CupertinoFormSection {
    /// Creates an edge-to-edge form section.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            variant: CupertinoListSectionVariant::Base,
            header: None,
            footer: None,
            rows: Vec::new(),
            margin: None,
        }
    }

    /// Creates a rounded, inset-grouped form section.
    #[must_use]
    pub const fn inset_grouped() -> Self {
        // See `CupertinoListSection::inset_grouped`: no struct update here,
        // because dropping the base temporary's `Vec` in a `const fn` is
        // rejected with E0493.
        Self {
            variant: CupertinoListSectionVariant::InsetGrouped,
            header: None,
            footer: None,
            rows: Vec::new(),
            margin: None,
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

    /// Appends one form row.
    #[must_use]
    pub fn row(mut self, row: CupertinoFormRow) -> Self {
        self.rows
            .push(CupertinoFormSectionRow::FormRow(Box::new(row)));
        self
    }

    /// Appends several form rows.
    #[must_use]
    pub fn rows<I>(mut self, rows: I) -> Self
    where
        I: IntoIterator<Item = CupertinoFormRow>,
    {
        self.rows
            .extend(rows.into_iter().map(CupertinoFormSectionRow::from));
        self
    }

    /// Appends one text-form-field row (WP-11, C46).
    #[must_use]
    pub fn text_row(mut self, row: CupertinoTextFormFieldRow) -> Self {
        self.rows
            .push(CupertinoFormSectionRow::TextFieldRow(Box::new(row)));
        self
    }

    /// Appends several text-form-field rows.
    #[must_use]
    pub fn text_rows<I>(mut self, rows: I) -> Self
    where
        I: IntoIterator<Item = CupertinoTextFormFieldRow>,
    {
        self.rows
            .extend(rows.into_iter().map(CupertinoFormSectionRow::from));
        self
    }

    /// Appends one section row of either kind.
    #[must_use]
    pub fn section_row(mut self, row: CupertinoFormSectionRow) -> Self {
        self.rows.push(row);
        self
    }

    /// Appends several section rows of either kind.
    #[must_use]
    pub fn section_rows<I>(mut self, rows: I) -> Self
    where
        I: IntoIterator<Item = CupertinoFormSectionRow>,
    {
        self.rows.extend(rows);
        self
    }

    /// Overrides the margin around the grouped rows.
    #[must_use]
    pub const fn margin(mut self, margin: UiRect) -> Self {
        self.margin = Some(margin);
        self
    }

    /// Returns the section style.
    #[must_use]
    pub const fn section_variant(&self) -> CupertinoListSectionVariant {
        self.variant
    }

    /// Resolves the margin around the grouped rows.
    ///
    /// Flutter's `CupertinoFormSection` defaults its margin to
    /// `EdgeInsets.zero` (unlike `CupertinoListSection`, whose base margin
    /// keeps an 8 dp bottom inset), and the inset-grouped constructor uses the
    /// standard `20 / 0 / 20 / 10` form margin.
    #[must_use]
    pub const fn resolved_margin(&self) -> UiRect {
        if let Some(margin) = self.margin {
            return margin;
        }
        match self.variant {
            CupertinoListSectionVariant::Base => UiRect::ZERO,
            CupertinoListSectionVariant::InsetGrouped => UiRect::new(
                Val::Px(LIST_SECTION_INSET_GROUPED_MARGIN_DP),
                Val::Px(LIST_SECTION_INSET_GROUPED_MARGIN_DP),
                Val::ZERO,
                Val::Px(10.0),
            ),
        }
    }

    /// Spawns the section under `parent`.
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
        let root = spawn_section_root(
            commands,
            parent,
            theme,
            CupertinoFormSectionRoot {
                variant: self.variant,
            },
        );

        if self.variant == CupertinoListSectionVariant::Base {
            let _ = spawn_vertical_spacer(commands, root, LIST_SECTION_TOP_MARGIN_DP);
        }

        if let Some(header) = &self.header {
            let _ = spawn_form_section_label(
                commands,
                root,
                header,
                self.variant,
                CupertinoListSectionTextRole::Header,
                theme,
            );
        }

        // Forms pass `hasLeading: false`: the base divider keeps its 20 dp
        // inset while the inset-grouped divider is 14 + 14 dp.
        let divider_start = match self.variant {
            CupertinoListSectionVariant::Base => LIST_SECTION_BASE_DIVIDER_MARGIN_DP,
            CupertinoListSectionVariant::InsetGrouped => {
                LIST_SECTION_INSET_DIVIDER_MARGIN_DP
                    + LIST_SECTION_INSET_ADDITIONAL_DIVIDER_MARGIN_WITHOUT_LEADING_DP
            }
        };
        spawn_grouped_section_rows(
            commands,
            root,
            theme,
            self.variant,
            self.resolved_margin(),
            divider_start,
            // The default separator is exact-solved against the
            // grouped surface, like the list section separator.
            solved_against_group_backdrop(&CupertinoColors::SEPARATOR, true),
            // Flutter's form section defaults to `Clip.none`
            // (`cupertino/form_section.dart:107,153`).
            bevy::ui::Overflow::DEFAULT,
            CupertinoFormSectionRows {
                variant: self.variant,
            },
            false,
            self.rows.len(),
            false,
            |commands, group, index| {
                let _ = self.rows[index].spawn(commands, group, theme);
            },
            |_, _| {},
        );

        if let Some(footer) = &self.footer {
            let _ = spawn_form_section_label(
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

impl Default for CupertinoFormSection {
    fn default() -> Self {
        Self::new()
    }
}

/// Spawns a 13 pt secondary-label form header or footer.
///
/// Flutter's `CupertinoFormSection` delegates to `CupertinoListSection`, so
/// its labels keep the list-section margins: `20 / 0 / 20 / 6` for base
/// headers, `20 / 16 / 20 / 6` for inset-grouped headers, `20 / 0 / 20 / 0`
/// for base footers, and `20 / 0 / 20 / 10` for inset-grouped footers.
fn spawn_form_section_label(
    commands: &mut Commands,
    parent: Entity,
    content: &str,
    variant: CupertinoListSectionVariant,
    role: CupertinoListSectionTextRole,
    theme: &CupertinoThemeData,
) -> Entity {
    // The form-section inner style carries no tracking field
    // (`cupertino/form_section.dart:206-230`): pin zero explicitly
    // (the styled shell would otherwise inherit the theme tracking).
    let mut label_style = theme.text_theme.text.clone();
    label_style.letter_spacing = 0.0;
    let text = spawn_section_label_shell(
        commands,
        parent,
        content,
        section_label_padding(variant, role),
        &label_style,
        scaled(theme, 13.0),
        // The translucent secondary label is exact-solved against
        // the section background it sits on, like the list labels.
        CupertinoColors::SECONDARY_LABEL.solved_against_backdrop(
            &CupertinoColors::SYSTEM_GROUPED_BACKGROUND,
            |fg, bg, _brightness| solved_on_backdrop(fg, bg, true),
        ),
        theme,
    );
    // Marked like a list-section label so the section font sync
    // binds the registry font (form sections delegate to list
    // sections in Flutter, `cupertino/form_section.dart:226-237`).
    commands
        .entity(text)
        .insert(crate::components::containment::CupertinoListSectionText { role });
    text
}
