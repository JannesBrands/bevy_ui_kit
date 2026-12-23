//! `SimpleDialog`: a title plus a list of selectable options.
//!
//! Flutter's `SimpleDialog` (`dialog.dart:1161-1385`) is a `Dialog` whose
//! child is a title section over a scrollable column of
//! `SimpleDialogOption` rows (`dialog.dart:1055-1087`).
//!
//! Each option is a tappable row padded by 8 dp vertically and 24 dp
//! horizontally, and the column itself carries `contentPadding` (default
//! `EdgeInsets.fromLTRB(0, 12, 0, 16)`, `dialog.dart:1171`) so the first
//! option sits 20 dp below the title and the last ends 24 dp above the
//! bottom edge.
//!
//! There is no built-in selected checkmark in Flutter — hosts compose it
//! into the option child themselves.
//!
//! [`Md3SimpleDialog`] is the simplified composition planned for this
//! crate (WP-3): it reuses [`Md3Dialog::spawn_with_content`] so the
//! scrim/surface/title machinery exists exactly once.
//!
//! It spawns each option as a row holding a reserve slot for the selected
//! check glyph plus an `Md3CommonButton` (a `bevy_ui_widgets::Button`, the
//! same widget the dialog action row uses).
//!
//! The options column lives in a foundation scroll viewport (WP-21-1/D2,
//! Flutter's `Flexible(child: SingleChildScrollView(...))`,
//! `dialog.dart:1336-1351`): the title section stays pinned outside the
//! viewport while long option lists scroll instead of overflowing the
//! scrim.
//!
//! Activation stays ECS-native: every option button carries
//! [`Md3SimpleDialogOptionButton`] (id, index, selected), the stock
//! `Activate` fires on the button, and the spawn additionally emits
//! [`Md3SimpleDialogSelected`] on the dialog surface.
//!
//! Like a Flutter `SimpleDialogOption.onPressed`, activation then
//! dismisses the dialog by default; `Md3SimpleDialogOption::closes_dialog(false)`
//! keeps it open for hosts that decide themselves (`dialog.dart:616`).
//!
//! `AlertDialog.adaptive` is deliberately not reproduced here — the
//! Cupertino variant belongs to `bevy_ui_cupertino`.

use super::dialog::{Md3Dialog, Md3DialogClipBehavior};
use super::dialog_sections::dialog_padding_scale_factor;
use super::dialog_viewport::Md3DialogAlignment;
use crate::components::actions::buttons::{
    Md3ButtonIcon, Md3ButtonVariant, Md3CommonButton, md3_icon_glyph,
};
use crate::components::containment::insets_to_rect;
use crate::core::assets::Md3IconId;
use crate::core::events::{Activate, DismissReason, Md3Dismissed};
use crate::core::layout::{Md3EdgeInsets, Md3ScrollViewport};
use crate::foundations::color::SemanticToken;
use crate::foundations::component_themes::Md3DialogThemeData;
use crate::foundations::elevation::ElevationLevel;
use crate::foundations::shape::ShapeSpec;
use crate::foundations::theme::Md3Theme;
use bevy::color::Color;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::observer::On;
use bevy::ecs::system::Commands;
use bevy::picking::Pickable;
use bevy::prelude::EntityEvent;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::widget::Text;
use bevy::ui::{
    AlignItems, AlignSelf, FlexDirection, Node, Overflow, RelativeCursorPosition, ScrollPosition,
    UiRect, Val,
};
use bevy_ui_foundation::{ScrollAxis, ScrollViewState};

/// Default `SimpleDialog.titlePadding`:
/// `EdgeInsets.fromLTRB(24, 24, 24, 0)` (`dialog.dart:1168`), stored as
/// top/right/bottom/left insets.
pub const SIMPLE_DIALOG_TITLE_PADDING: Md3EdgeInsets = Md3EdgeInsets::new(24.0, 24.0, 0.0, 24.0);

/// Default `SimpleDialog.contentPadding`:
/// `EdgeInsets.fromLTRB(0, 12, 0, 16)` (`dialog.dart:1171`), stored as
/// top/right/bottom/left insets.
pub const SIMPLE_DIALOG_CONTENT_PADDING: Md3EdgeInsets = Md3EdgeInsets::new(12.0, 0.0, 16.0, 0.0);

/// Default `SimpleDialogOption` padding:
/// `EdgeInsets.symmetric(vertical: 8, horizontal: 24)` (`dialog.dart:1078`).
pub const SIMPLE_DIALOG_OPTION_PADDING: Md3EdgeInsets = Md3EdgeInsets::new(8.0, 24.0, 8.0, 24.0);

/// One selectable option of an [`Md3SimpleDialog`].
///
/// Mirrors a Flutter `SimpleDialogOption`: an identifier the host reports
/// back, a visible label, and the tappable behaviour. `selected` paints
/// the check glyph in the option's leading slot (Flutter hosts compose
/// this mark themselves; here it is the one deliberate simplification of
/// the option child).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Md3SimpleDialogOption {
    /// Stable identity reported by [`Md3SimpleDialogSelected`] and carried
    /// on the option button's [`Md3SimpleDialogOptionButton`] marker.
    pub id: String,
    /// Visible option label.
    pub label: String,
    /// Whether this option is the current selection (check glyph shown).
    pub selected: bool,
    /// Whether the option cannot be activated.
    pub disabled: bool,
    /// Whether activating the option dismisses the dialog after the
    /// [`Md3SimpleDialogSelected`] event. Defaults to `true`, mirroring
    /// the typical `SimpleDialogOption.onPressed: () => Navigator.pop(...)`.
    pub closes_dialog: bool,
}

impl Md3SimpleDialogOption {
    /// Creates an enabled, unselected option with `id` and `label` that
    /// closes the dialog when activated.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            selected: false,
            disabled: false,
            closes_dialog: true,
        }
    }

    /// Marks the option as the current selection (check glyph shown).
    #[must_use]
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Sets whether the option is disabled.
    #[must_use]
    pub const fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets whether activating the option dismisses the dialog; `false`
    /// keeps it open so the host's `Md3SimpleDialogSelected` observer
    /// decides, like a Flutter `onPressed` that does not pop.
    #[must_use]
    pub const fn closes_dialog(mut self, closes: bool) -> Self {
        self.closes_dialog = closes;
        self
    }
}

/// Marker carried by every spawned simple-dialog option button.
///
/// This is the `Activate` contract for options: a host observing the
/// stock `Activate` on a button entity queries this marker to learn
/// which option fired, without matching on label text.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct Md3SimpleDialogOptionButton {
    /// The [`Md3SimpleDialogOption::id`] of this option.
    pub option_id: String,
    /// Position of the option in the dialog's option list.
    pub index: usize,
    /// Whether the option was spawned as the current selection.
    pub selected: bool,
}

/// Emitted on a simple-dialog surface when an option is activated.
///
/// Fired before the (optional) dismissal; the activated option is also
/// identifiable from the stock `Activate` on its button entity through
/// [`Md3SimpleDialogOptionButton`].
#[derive(EntityEvent, Debug, Clone, PartialEq, Eq)]
pub struct Md3SimpleDialogSelected {
    /// The dialog surface entity that owns the option.
    pub entity: Entity,
    /// The [`Md3SimpleDialogOption::id`] of the activated option.
    pub option_id: String,
    /// Position of the activated option in the option list.
    pub index: usize,
}

/// Effective simple-dialog content padding for `base` at `text_scale`.
///
/// Mirrors Flutter's scaled `contentPadding` application
/// (`dialog.dart:1335-1343`): left/right and bottom scale with
/// `_scalePadding`, the top edge scales only when there is no title
/// above (with a title, the fixed 12 dp keeps the documented 20 dp
/// distance to the first option).
#[must_use]
fn effective_simple_content_padding(
    base: Md3EdgeInsets,
    has_title: bool,
    text_scale: f32,
) -> Md3EdgeInsets {
    let scale = dialog_padding_scale_factor(text_scale);
    Md3EdgeInsets::new(
        if has_title {
            base.top
        } else {
            base.top * scale
        },
        base.right * scale,
        base.bottom * scale,
        base.left * scale,
    )
}

/// Builder for a Material Design 3 simple dialog: an optional title over
/// a list of selectable options, presented through the shared dialog
/// scrim/surface machinery.
///
/// Compose it exactly like the string-section dialog:
///
/// ```ignore
/// Md3SimpleDialog::new()
///     .title("Select assignment")
///     .options([
///         Md3SimpleDialogOption::new("treasury", "Treasury department"),
///         Md3SimpleDialogOption::new("state", "State department").selected(true),
///     ])
///     .spawn(parent, &theme);
/// ```
///
/// Activating an option emits the stock `Activate` on its button entity
/// (read the id from [`Md3SimpleDialogOptionButton`]), emits
/// [`Md3SimpleDialogSelected`] on the returned surface entity, and —
/// unless the option set `closes_dialog(false)` — dismisses the dialog.
#[derive(Debug, Clone, PartialEq)]
pub struct Md3SimpleDialog {
    dialog: Md3Dialog,
    title: Option<String>,
    options: Vec<Md3SimpleDialogOption>,
    content_padding: Md3EdgeInsets,
}

impl Md3SimpleDialog {
    /// Creates a simple dialog with no title, no options, and Flutter's
    /// default content padding ([`SIMPLE_DIALOG_CONTENT_PADDING`]).
    #[must_use]
    pub const fn new() -> Self {
        Self {
            dialog: Md3Dialog::new(),
            title: None,
            options: Vec::new(),
            content_padding: SIMPLE_DIALOG_CONTENT_PADDING,
        }
    }

    /// Sets the title section (headline-small, like `AlertDialog`).
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        let title = title.into();
        self.title = Some(title.clone());
        self.dialog = std::mem::take(&mut self.dialog).title(title);
        self
    }

    /// Replaces the option list.
    #[must_use]
    pub fn options(mut self, options: impl IntoIterator<Item = Md3SimpleDialogOption>) -> Self {
        self.options = options.into_iter().collect();
        self
    }

    /// Appends one option to the list.
    #[must_use]
    pub fn option(mut self, option: Md3SimpleDialogOption) -> Self {
        self.options.push(option);
        self
    }

    /// Overrides the padding around the options column, mirroring
    /// Flutter's `SimpleDialog.contentPadding`
    /// (`EdgeInsets.fromLTRB(left, top, right, bottom)` becomes
    /// `Md3EdgeInsets::new(top, right, bottom, left)`).
    #[must_use]
    pub const fn content_padding(mut self, padding: Md3EdgeInsets) -> Self {
        self.content_padding = padding;
        self
    }

    /// Overrides the padding around the title section, mirroring
    /// Flutter's `SimpleDialog.titlePadding` (default
    /// [`SIMPLE_DIALOG_TITLE_PADDING`], `dialog.dart:1168`): the value
    /// routes through the inner dialog's title-padding override, so
    /// the `_scalePadding` rule applies (L/R/T scale, bottom against
    /// the options column unscaled).
    #[must_use]
    pub fn title_padding(self, padding: Md3EdgeInsets) -> Self {
        self.map_dialog(|dialog| dialog.title_padding(padding))
    }

    /// Overrides the surface tint colour (dialog passthrough; default
    /// transparent, see `Md3Dialog::surface_tint_color`).
    #[must_use]
    pub fn surface_tint_color(self, color: Color) -> Self {
        self.map_dialog(|dialog| dialog.surface_tint_color(color))
    }

    /// Sets how content overflowing the shape is clipped (dialog
    /// passthrough; default `Clip.none`, see `Md3Dialog::clip_behavior`).
    #[must_use]
    pub fn clip_behavior(self, clip_behavior: Md3DialogClipBehavior) -> Self {
        self.map_dialog(|dialog| dialog.clip_behavior(clip_behavior))
    }

    /// Sets the minimum width in dp (dialog passthrough; default
    /// 280 dp, see `Md3Dialog::min_width_dp`).
    #[must_use]
    pub fn min_width_dp(self, min_width_dp: f32) -> Self {
        self.map_dialog(|dialog| dialog.min_width_dp(min_width_dp))
    }

    /// Sets the minimum height in dp (dialog passthrough, see
    /// `Md3Dialog::min_height_dp`).
    #[must_use]
    pub fn min_height_dp(self, min_height_dp: f32) -> Self {
        self.map_dialog(|dialog| dialog.min_height_dp(min_height_dp))
    }

    /// Sets the maximum height in dp (dialog passthrough, see
    /// `Md3Dialog::max_height_dp`).
    #[must_use]
    pub fn max_height_dp(self, max_height_dp: f32) -> Self {
        self.map_dialog(|dialog| dialog.max_height_dp(max_height_dp))
    }

    /// Sets whether the dialog is initially open (dialog passthrough).
    #[must_use]
    pub fn open(self, open: bool) -> Self {
        self.map_dialog(|dialog| dialog.open(open))
    }

    /// Sets whether tapping the scrim dismisses the dialog (both gates).
    #[must_use]
    pub fn dismissible(self, dismissible: bool) -> Self {
        self.map_dialog(|dialog| dialog.dismissible(dismissible))
    }

    /// Sets only the barrier gate (dialog passthrough).
    #[must_use]
    pub fn barrier_dismissible(self, dismissible: bool) -> Self {
        self.map_dialog(|dialog| dialog.barrier_dismissible(dismissible))
    }

    /// Sets only the Escape gate (dialog passthrough).
    #[must_use]
    pub fn escape_dismissible(self, dismissible: bool) -> Self {
        self.map_dialog(|dialog| dialog.escape_dismissible(dismissible))
    }

    /// Overrides the barrier colour (dialog passthrough; default is
    /// Flutter's `Colors.black54`, see `Md3Dialog::barrier_color`).
    #[must_use]
    pub fn barrier_color(self, color: Color) -> Self {
        self.map_dialog(|dialog| dialog.barrier_color(color))
    }

    /// Sets an explicit tight width in dp (dialog passthrough).
    #[must_use]
    pub fn width(self, width_dp: f32) -> Self {
        self.map_dialog(|dialog| dialog.width(width_dp))
    }

    /// Sets an explicit maximum width in dp (dialog passthrough).
    #[must_use]
    pub fn max_width(self, max_width_dp: f32) -> Self {
        self.map_dialog(|dialog| dialog.max_width(max_width_dp))
    }

    /// Overrides the scrim inset padding (dialog passthrough).
    #[must_use]
    pub fn inset_padding(self, inset_padding: Md3EdgeInsets) -> Self {
        self.map_dialog(|dialog| dialog.inset_padding(inset_padding))
    }

    /// Sets where the surface aligns inside the scrim (dialog passthrough).
    #[must_use]
    pub fn alignment(self, alignment: Md3DialogAlignment) -> Self {
        self.map_dialog(|dialog| dialog.alignment(alignment))
    }

    /// Sets whether the dialog keeps clear of the safe area (dialog passthrough).
    #[must_use]
    pub fn use_safe_area(self, use_safe_area: bool) -> Self {
        self.map_dialog(|dialog| dialog.use_safe_area(use_safe_area))
    }

    /// Sets the shadow colour (dialog passthrough).
    #[must_use]
    pub fn shadow_color(self, color: Color) -> Self {
        self.map_dialog(|dialog| dialog.shadow_color(color))
    }

    /// Overrides the surface fill with a semantic colour token
    /// (`Dialog.backgroundColor`, `dialog.dart:185`; SURF-02).
    ///
    /// Direct wrapper for [`Md3Dialog::background_token`]: unset, the
    /// basic simple dialog keeps `surfaceContainerHigh`.
    #[must_use]
    pub fn background_color(self, token: SemanticToken) -> Self {
        self.map_dialog(|dialog| dialog.background_token(token))
    }

    /// Overrides the surface elevation level (`Dialog.elevation`,
    /// SURF-02). Direct wrapper for [`Md3Dialog::elevation`]; unset,
    /// the basic dialog keeps level 3 (6 dp).
    #[must_use]
    pub fn elevation(self, elevation: ElevationLevel) -> Self {
        self.map_dialog(|dialog| dialog.elevation(elevation))
    }

    /// Overrides the surface elevation with continuous dp (SURF-02;
    /// Flutter's `Dialog.elevation` is a free double). Direct wrapper
    /// for [`Md3Dialog::elevation_dp`], winning over [`Self::elevation`]
    /// when called last.
    #[must_use]
    pub fn elevation_dp(self, elevation_dp: f32) -> Self {
        self.map_dialog(|dialog| dialog.elevation_dp(elevation_dp))
    }

    /// Overrides the surface corner geometry (`Dialog.shape`,
    /// `dialog.dart:214`; SURF-02). Direct wrapper for
    /// [`Md3Dialog::shape`]; unset, the basic dialog keeps its 28 dp
    /// radius.
    #[must_use]
    pub fn shape(self, shape: ShapeSpec) -> Self {
        self.map_dialog(|dialog| dialog.shape(shape))
    }

    /// Sets the explicit semantic label (`SimpleDialog.semanticLabel`,
    /// `dialog.dart:1258`; SURF-02), overriding the title-derived
    /// dialog label. Direct wrapper for [`Md3Dialog::semantic_label`].
    #[must_use]
    pub fn semantic_label(self, label: impl Into<String>) -> Self {
        let label = label.into();
        self.map_dialog(|dialog| dialog.semantic_label(label))
    }

    /// Sets the barrier on-tap hint (SURF-02). Direct wrapper for
    /// [`Md3Dialog::barrier_on_tap_hint`].
    #[must_use]
    pub fn barrier_on_tap_hint(self, hint: impl Into<String>) -> Self {
        let hint = hint.into();
        self.map_dialog(|dialog| dialog.barrier_on_tap_hint(hint))
    }

    /// Sets the component-theme overrides (`DialogThemeData`,
    /// `dialog_theme.dart:355-398`; WP-21-1/D4 rest) resolved under every
    /// explicit builder parameter of the inner dialog, exactly like
    /// [`Md3Dialog::theme_data`] — Flutter's `SimpleDialog` resolves its
    /// surface through the same `DialogThemeData`
    /// (`dialog.dart:1272-1274`).
    #[must_use]
    pub fn theme_data(self, theme_data: Md3DialogThemeData) -> Self {
        self.map_dialog(|dialog| dialog.theme_data(theme_data))
    }

    /// Runs `f` over the inner dialog builder (the passthrough setters
    /// all delegate here so the scrim/surface options stay single-sourced
    /// in `Md3Dialog`).
    fn map_dialog<F>(mut self, f: F) -> Self
    where
        F: FnOnce(Md3Dialog) -> Md3Dialog,
    {
        self.dialog = f(std::mem::take(&mut self.dialog));
        self
    }

    /// Spawns the simple dialog and returns the dialog surface entity.
    ///
    /// The surface is a plain [`Md3Dialog`] (basic kind): the title
    /// section comes from the dialog builder and the options column is
    /// spawned through [`Md3Dialog::spawn_with_content`] with the
    /// effective Flutter content padding.
    #[must_use]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            dialog,
            title,
            options,
            content_padding,
        } = self;
        let effective_padding = effective_simple_content_padding(
            content_padding,
            title.is_some(),
            theme.effective_text_scale(),
        );
        dialog.spawn_with_content(parent, theme, move |content, dialog_entity| {
            spawn_simple_dialog_options(content, theme, dialog_entity, options, effective_padding);
        })
    }
}

impl Default for Md3SimpleDialog {
    fn default() -> Self {
        Self::new()
    }
}

/// Spawns the options column (the simple dialog's content section)
/// inside a foundation scroll viewport.
///
/// Flutter wraps the options in `Flexible(child: SingleChildScrollView(
/// padding: effectiveContentPadding, child: ListBody(...)))`
/// (`dialog.dart:1336-1351`) below a pinned title.
///
/// The Bevy mirror is the same bundle the scrollable `Md3Dialog` viewport
/// uses (state + Material config + drag observers, single writer via
/// foundation).
///
/// The viewport carries `Overflow::scroll_y` with `min_height: 0`/
/// `flex_shrink: 1` so the height-capped dialog surface can shrink it, and
/// the inner column carries the effective `contentPadding` (Flutter's
/// scroll-view padding travels with the content).
///
/// Each option is a row with Flutter's `SimpleDialogOption` padding holding
/// the leading check slot and its text button.
fn spawn_simple_dialog_options(
    content: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    dialog: Entity,
    options: Vec<Md3SimpleDialogOption>,
    content_padding: Md3EdgeInsets,
) {
    let scheme = theme.color_scheme();
    let on_surface = scheme.color(SemanticToken::OnSurface);
    let on_surface_variant = scheme.color(SemanticToken::OnSurfaceVariant);
    // WP-21-1/D2: foundation scroll bundle instead of the stock
    // `ScrollArea` wheel path (single writer, like the dialog viewport).
    let scroll_config = crate::md3_scroll_config(false);
    let mut scroll_view = ScrollViewState::default();
    scroll_view.axis = ScrollAxis::Vertical;
    scroll_view.auto_measure = false;
    scroll_view.apply_effective_physics(&scroll_config.effective_physics());
    let mut viewport = content.spawn((
        Md3ScrollViewport::default(),
        ScrollPosition(bevy::math::Vec2::ZERO),
        scroll_view,
        scroll_config,
        RelativeCursorPosition::default(),
        Node {
            overflow: Overflow::scroll_y(),
            flex_direction: FlexDirection::Column,
            min_height: Val::Px(0.0),
            flex_shrink: 1.0,
            align_self: AlignSelf::Stretch,
            ..Node::default()
        },
    ));
    let viewport_entity = viewport.id();
    bevy_ui_foundation::register_scroll_drag_observers(viewport.commands_mut(), viewport_entity);
    viewport.with_children(move |inner| {
        let mut column = inner.spawn(Node {
            flex_direction: FlexDirection::Column,
            padding: insets_to_rect(content_padding),
            flex_shrink: 0.0,
            ..Node::default()
        });
        let column_entity = column.id();
        let commands = column.commands_mut();
        for (index, option) in options.iter().enumerate() {
            spawn_simple_dialog_option_row(
                commands,
                column_entity,
                theme,
                dialog,
                index,
                option,
                on_surface,
                on_surface_variant,
            );
        }
    });
    // WP-24-9/SCROLL-02: material overscroll glow on the viewport,
    // spawned last like other overlays.
    bevy_ui_foundation::scroll::spawn_overscroll_indicator(
        viewport.commands_mut(),
        viewport_entity,
        ScrollAxis::Vertical,
        crate::material_overscroll_indicator(theme),
    );
}

/// Spawns one option row (check slot + text button) into the options
/// column, wiring the `Activate` → [`Md3SimpleDialogSelected`] contract.
#[allow(
    clippy::too_many_arguments,
    reason = "cohesive spawn of one option row (column, theme, dialog and both scheme colours)"
)]
fn spawn_simple_dialog_option_row(
    commands: &mut Commands,
    column_entity: Entity,
    theme: &Md3Theme,
    dialog: Entity,
    index: usize,
    option: &Md3SimpleDialogOption,
    on_surface: Color,
    on_surface_variant: Color,
) {
    let row = commands
        .spawn((
            ChildOf(column_entity),
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                // Rows keep their intrinsic height inside the scroll
                // content; the viewport, not the rows, absorbs the cap.
                flex_shrink: 0.0,
                column_gap: Val::Px(12.0),
                padding: UiRect::new(
                    Val::Px(SIMPLE_DIALOG_OPTION_PADDING.left),
                    Val::Px(SIMPLE_DIALOG_OPTION_PADDING.right),
                    Val::Px(SIMPLE_DIALOG_OPTION_PADDING.top),
                    Val::Px(SIMPLE_DIALOG_OPTION_PADDING.bottom),
                ),
                ..Node::default()
            },
        ))
        .id();

    // Leading slot: reserves the check width on every row so labels
    // align whether or not the option is the current selection.
    let slot = commands
        .spawn((
            ChildOf(row),
            Node {
                width: Val::Px(24.0),
                height: Val::Px(24.0),
                flex_shrink: 0.0,
                ..Node::default()
            },
            Pickable::IGNORE,
        ))
        .id();
    if option.selected {
        commands.entity(slot).with_children(|child| {
            child.spawn((
                Text::new(md3_icon_glyph(&Md3IconId::Check)),
                // Same icon-font marker as the dialog icon section: without
                // it the check glyph falls back to the default text font.
                Md3ButtonIcon {
                    icon: Md3IconId::Check,
                },
                TextFont {
                    font_size: FontSize::Px(theme.scaled_sp(24.0)),
                    ..TextFont::default()
                },
                TextColor(on_surface_variant),
                Pickable::IGNORE,
            ));
        });
    }

    let button = Md3CommonButton::new(option.label.clone())
        .variant(Md3ButtonVariant::Text)
        .content_color(on_surface)
        .disabled(option.disabled)
        .spawn(commands, row, theme);
    commands.entity(button).insert(Md3SimpleDialogOptionButton {
        option_id: option.id.clone(),
        index,
        selected: option.selected,
    });
    if !option.disabled {
        let option_id = option.id.clone();
        let closes_dialog = option.closes_dialog;
        commands
            .entity(button)
            .observe(move |_: On<Activate>, mut commands: Commands| {
                commands.trigger(Md3SimpleDialogSelected {
                    entity: dialog,
                    option_id: option_id.clone(),
                    index,
                });
                if closes_dialog {
                    commands.trigger(Md3Dismissed {
                        entity: dialog,
                        reason: DismissReason::Programmatic,
                    });
                }
            });
    }
}
