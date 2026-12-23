//! Additional component-theme resources (WP-24-5 / MAT-01).
//!
//! These are the Flutter `ThemeData` component fields beyond the WP-20-1 set
//! in [`super::component_themes`] (AppBar/Card/Dialog/Chip/TabBar/
//! NavigationBar/FAB/Menu/Divider) and the toggle/slider set in
//! [`super::state_property`]. They cover `Badge`, `Banner`, `BottomSheet`,
//! `Carousel`, `DataTable`, `DatePicker`, `ExpansionTile`, `ListTile`,
//! `NavigationDrawer`, `NavigationRail`, `ProgressIndicator`, `SearchBar`,
//! `SearchView`, `SnackBar`, `TimePicker`, `Tooltip`, and the `Icon` themes
//! (`theme_data.dart:1005-1457` field list, ~45 `*ThemeData` fields).
//!
//! Modelling rules (same as the WP-20-1 module): only Bevy-portable fields
//! with a working builder resolution slot are modelled. Fields whose builder
//! slot is a crate-fixed default (badge sizes, table metrics, rail label
//! colours) are deliberately absent instead of stored inertly. (The picker
//! day/dial colours joined in WP-31/THEME-03 once their spawn/sync slots
//! landed.)
//!
//! Colours are semantic tokens where the builders paint through
//! `Theme*Color` bindings, so a theme-field colour repaints with the scheme at
//! runtime; plain `Color` fields stay on the scrim/barrier slots that already
//! carry concrete colours.
//!
//! Every type is carried as an `Md3Theme` field (WP-24-5) and by the matching
//! builder's `theme_data(…)` clone, resolved
//! `widget > builder theme > Md3Theme field > M3 default` through
//! [`Md3Theme`](super::theme::Md3Theme)'s spawn-time readers.
//!
//! The button family landed in WP-24-6/B02 ([`super::component_themes_buttons`],
//! plus the completed FAB theme in [`super::component_themes`]), and the
//! remaining WP-26-11 fields (`BottomAppBarThemeData`,
//! `BottomNavigationBarThemeData`, `ButtonThemeData`, `DrawerThemeData`,
//! `DropdownMenuThemeData`, `MenuBarThemeData`, `MenuButtonThemeData`,
//! `TextSelectionThemeData`, `ScrollbarThemeData`) landed in
//! [`super::component_themes_rest`] — this header previously claimed they
//! stayed unmodelled; WP-27-1 corrects that stale note. The deliberate
//! omissions documented in `component_themes_rest` (M2 layout enums,
//! cursor/density/alignment slots owned by builders, the scrollbar track
//! border) remain as documented there.

use super::color::SemanticToken;
use super::elevation::ElevationLevel;
use super::shape::ShapeSpec;
use super::state_property::Md3StateProperty;
use super::typography::TypeScaleToken;
use crate::components::navigation::destinations::Md3NavigationRailLabelType;
use crate::core::layout::Md3EdgeInsets;
use bevy::color::Color;
use bevy::ecs::resource::Resource;

/// Optional badge theme overrides (`BadgeThemeData`,
/// `badge_theme.dart`).
///
/// Flutter's `smallSize`/`largeSize`/`offset`/`alignment` fields are
/// builder-owned geometry here (the badge builder's concrete
/// defaults are the M3 values), so only the colour and padding
/// slots — which have `Option` builder parameters — are modelled.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3BadgeThemeData {
    /// Badge fill role (`BadgeThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Label text role (`BadgeThemeData.textColor`).
    pub text_color: Option<SemanticToken>,
    /// Label pill padding in dp (`BadgeThemeData.padding`).
    pub padding_dp: Option<f32>,
}

impl Md3BadgeThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.text_color.is_none() {
                self.text_color = fallback.text_color;
            }
            if self.padding_dp.is_none() {
                self.padding_dp = fallback.padding_dp;
            }
        }
        self
    }
}

/// Optional banner theme overrides (`material_banner_theme.dart`
/// `BannerThemeData`).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3BannerThemeData {
    /// Surface fill role (`BannerThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Closing divider role (`BannerThemeData.dividerColor`).
    pub divider_color: Option<SemanticToken>,
    /// Surface elevation (`BannerThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Content padding (`BannerThemeData.contentPadding`).
    pub padding: Option<Md3EdgeInsets>,
    /// Leading icon padding (`BannerThemeData.leadingPadding`).
    pub leading_padding: Option<Md3EdgeInsets>,
}

impl Md3BannerThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.divider_color.is_none() {
                self.divider_color = fallback.divider_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.padding.is_none() {
                self.padding = fallback.padding;
            }
            if self.leading_padding.is_none() {
                self.leading_padding = fallback.leading_padding;
            }
        }
        self
    }
}

/// Optional bottom-sheet theme overrides (`BottomSheetThemeData`,
/// `bottom_sheet_theme.dart`).
///
/// Completed in WP-26-1/F32: the shadow/tint/drag-handle slots join the
/// WP-24-5 set (`shadowColor`, `surfaceTintColor`, `dragHandleColor`,
/// `dragHandleSize`, `showDragHandle`, `bottom_sheet_theme.dart:54-97`),
/// plus the continuous `elevation`/`modalElevation` doubles Flutter carries.
/// The discrete level fields stay as aliases and lose to the `*_dp` field
/// when both are set.
///
/// Concrete colours paint at spawn (snapshot semantics, like every explicit
/// surface colour in this crate); the token background slots keep the runtime
/// repaint. WP-27-3/F33+F34 add the `clipBehavior` and `constraints` slots
/// (`bottom_sheet_theme.dart:101-109`), decomposed per edge.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3BottomSheetThemeData {
    /// Standard sheet fill role (`BottomSheetThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Modal sheet fill role (`BottomSheetThemeData.modalBackgroundColor`
    /// as a token; the concrete-colour form is not modelled).
    pub modal_background_color: Option<SemanticToken>,
    /// Standard sheet elevation (`BottomSheetThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Modal sheet elevation (`BottomSheetThemeData.modalElevation`).
    pub modal_elevation: Option<ElevationLevel>,
    /// Standard sheet elevation as a continuous height in dp
    /// (Flutter's `elevation` double; wins over [`Self::elevation`]).
    pub elevation_dp: Option<f32>,
    /// Modal sheet elevation as a continuous height in dp (wins over
    /// [`Self::modal_elevation`]).
    pub modal_elevation_dp: Option<f32>,
    /// Sheet corner geometry (`BottomSheetThemeData.shape`).
    pub shape: Option<ShapeSpec>,
    /// Shadow colour under the sheet
    /// (`BottomSheetThemeData.shadowColor`); Flutter's M3 default is
    /// transparent, so an unset slot paints the theme shadow role at
    /// the sheet's elevation.
    pub shadow_color: Option<Color>,
    /// Surface tint colour (`BottomSheetThemeData.surfaceTintColor`),
    /// composited over the fill at the sheet's elevation opacity.
    pub surface_tint_color: Option<Color>,
    /// Whether the drag handle shows by default
    /// (`BottomSheetThemeData.showDragHandle`); a builder
    /// `drag_handle(…)` call still wins.
    pub show_drag_handle: Option<bool>,
    /// Drag-handle pill colour (`BottomSheetThemeData.dragHandleColor`);
    /// unset keeps the M3 `onSurfaceVariant` role.
    pub drag_handle_color: Option<Color>,
    /// Drag-handle pill size in dp as `(width, height)`
    /// (`BottomSheetThemeData.dragHandleSize`, Flutter default
    /// `Size(32, 4)`); non-positive/non-finite edges fall back to the
    /// default per edge at spawn.
    pub drag_handle_size: Option<(f32, f32)>,
    /// Content clipping (`BottomSheetThemeData.clipBehavior`,
    /// `bottom_sheet_theme.dart:101-104`); unset keeps the Flutter
    /// default `Clip.none` (WP-27-3/F33).
    pub clip_behavior: Option<crate::components::containment::Md3BottomSheetClipBehavior>,
    /// Width floor in dp (`BottomSheetThemeData.constraints.minWidth`,
    /// `bottom_sheet_theme.dart:105-109`; WP-27-3/F34).
    pub min_width_dp: Option<f32>,
    /// Height floor in dp (`constraints.minHeight`; WP-27-3/F34).
    pub min_height_dp: Option<f32>,
    /// Width cap in dp (`constraints.maxWidth`; Flutter's M3 default
    /// slot carries `640` — see
    /// [`Md3BottomSheet`](crate::components::containment::Md3BottomSheet)).
    /// Tri-state: `None` leaves the 640 dp default, `Some(f32::INFINITY)`
    /// is an explicit unbounded width (Flutter
    /// `BoxConstraints(maxWidth: infinity)`), and `Some(dp)` caps at dp
    /// (WP-28-2/F34).
    pub max_width_dp: Option<f32>,
    /// Height cap in dp (`constraints.maxHeight`; WP-27-3/F34).
    pub max_height_dp: Option<f32>,
}

impl Md3BottomSheetThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.modal_background_color.is_none() {
                self.modal_background_color = fallback.modal_background_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.modal_elevation.is_none() {
                self.modal_elevation = fallback.modal_elevation;
            }
            if self.elevation_dp.is_none() {
                self.elevation_dp = fallback.elevation_dp;
            }
            if self.modal_elevation_dp.is_none() {
                self.modal_elevation_dp = fallback.modal_elevation_dp;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
            if self.shadow_color.is_none() {
                self.shadow_color = fallback.shadow_color;
            }
            if self.surface_tint_color.is_none() {
                self.surface_tint_color = fallback.surface_tint_color;
            }
            if self.show_drag_handle.is_none() {
                self.show_drag_handle = fallback.show_drag_handle;
            }
            if self.drag_handle_color.is_none() {
                self.drag_handle_color = fallback.drag_handle_color;
            }
            if self.drag_handle_size.is_none() {
                self.drag_handle_size = fallback.drag_handle_size;
            }
            if self.clip_behavior.is_none() {
                self.clip_behavior = fallback.clip_behavior;
            }
            if self.min_width_dp.is_none() {
                self.min_width_dp = fallback.min_width_dp;
            }
            if self.min_height_dp.is_none() {
                self.min_height_dp = fallback.min_height_dp;
            }
            if self.max_width_dp.is_none() {
                self.max_width_dp = fallback.max_width_dp;
            }
            if self.max_height_dp.is_none() {
                self.max_height_dp = fallback.max_height_dp;
            }
        }
        self
    }
}

/// Optional carousel theme overrides (`CarouselThemeData`,
/// `carousel_theme.dart`).
///
/// The item surface slots: the token fill and its concrete-colour form, the
/// continuous elevation, the per-corner shape, the item padding, the overlay
/// colour, and the item clip behaviour (WP-27-2/F28 completes the set Flutter
/// carries on `carousel_theme.dart:37-79`).
///
/// Flutter's `constraints`/`itemSnapping` fields stay builder parameters
/// (layout owns them per widget).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3CarouselThemeData {
    /// Item fill role (`CarouselThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Item fill as a concrete colour (Flutter's `backgroundColor`
    /// itself is a `Color`); wins over the token
    /// [`Self::background_color`] when set (WP-27-2/F28).
    pub background_color_value: Option<Color>,
    /// Item elevation as a continuous height in dp
    /// (`CarouselThemeData.elevation`, Flutter default `0.0`).
    pub elevation_dp: Option<f32>,
    /// Item corner geometry (`CarouselThemeData.shape`); all four
    /// corner radii resolve onto the item surface (WP-27-2/F28).
    pub shape: Option<ShapeSpec>,
    /// Space around each item (`CarouselThemeData.padding`,
    /// Flutter default `EdgeInsets.all(4.0)`,
    /// `carousel.dart:332-334`).
    pub padding: Option<Md3EdgeInsets>,
    /// Uniform pressed/hovered/focused overlay tint
    /// (`CarouselThemeData.overlayColor`); the per-state opacities
    /// stay the M3 token alphas (`0.10`/`0.08`/`0.10`,
    /// `carousel.dart:637-651`). The per-state slots below override
    /// their own state (WP-28-1/F28-rest).
    pub overlay_color: Option<Color>,
    /// Overlay tint while pressed/dragged
    /// (`overlayColor` resolved for `WidgetState.pressed`).
    pub pressed_overlay_color: Option<Color>,
    /// Overlay tint while hovered (`overlayColor` resolved for
    /// `WidgetState.hovered`).
    pub hovered_overlay_color: Option<Color>,
    /// Overlay tint while keyboard-focused (`overlayColor`
    /// resolved for `WidgetState.focused`).
    pub focused_overlay_color: Option<Color>,
    /// Backdrop colour for the item shape-clip occluders
    /// (WP-28-1/F28-rest); defaults to the scheme `surface`.
    pub clip_backdrop_color: Option<Color>,
    /// Item content clip (`CarouselThemeData.itemClipBehavior`,
    /// Flutter default `Clip.antiAlias`).
    pub item_clip_behavior: Option<crate::components::containment::Md3CarouselItemClipBehavior>,
}

impl Md3CarouselThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.background_color_value.is_none() {
                self.background_color_value = fallback.background_color_value;
            }
            if self.elevation_dp.is_none() {
                self.elevation_dp = fallback.elevation_dp;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
            if self.padding.is_none() {
                self.padding = fallback.padding;
            }
            if self.overlay_color.is_none() {
                self.overlay_color = fallback.overlay_color;
            }
            if self.pressed_overlay_color.is_none() {
                self.pressed_overlay_color = fallback.pressed_overlay_color;
            }
            if self.hovered_overlay_color.is_none() {
                self.hovered_overlay_color = fallback.hovered_overlay_color;
            }
            if self.focused_overlay_color.is_none() {
                self.focused_overlay_color = fallback.focused_overlay_color;
            }
            if self.clip_backdrop_color.is_none() {
                self.clip_backdrop_color = fallback.clip_backdrop_color;
            }
            if self.item_clip_behavior.is_none() {
                self.item_clip_behavior = fallback.item_clip_behavior;
            }
        }
        self
    }
}

/// Optional data-table theme overrides (`DataTableThemeData`,
/// `data_table_theme.dart`).
///
/// Only the colour slots are modelled: the table builder's metric
/// fields (row heights, margins, spacing) are concrete defaults
/// with explicit setters, so theme metric values would need
/// per-setter explicitness tracking the builder does not carry.
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct Md3DataTableThemeData {
    /// Row divider role (`DataTableThemeData.dividerColor`).
    pub divider_color: Option<SemanticToken>,
    /// Heading label role (`DataTableThemeData.headingTextStyle`
    /// colour component).
    pub heading_text_color: Option<SemanticToken>,
    /// Data cell label role (`DataTableThemeData.dataTextStyle`
    /// colour component).
    pub data_text_color: Option<SemanticToken>,
}

impl Md3DataTableThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.divider_color.is_none() {
                self.divider_color = fallback.divider_color;
            }
            if self.heading_text_color.is_none() {
                self.heading_text_color = fallback.heading_text_color;
            }
            if self.data_text_color.is_none() {
                self.data_text_color = fallback.data_text_color;
            }
        }
        self
    }
}

/// Which paint role one calendar day takes (THEME-03).
///
/// The picker spawn/sync classifies each day into exactly one kind
/// (bounds-first: disabled beats selected, selected beats today,
/// today beats the range interior) and resolves its colours through
/// [`Md3DatePickerThemeData::resolve_day`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Md3DatePickerDayKind {
    /// Enabled, unselected, not today, outside any range.
    Default,
    /// A selection endpoint (single date or range start/end).
    Selected,
    /// The current date (outlined, unless also selected).
    Today,
    /// Strictly inside a selected range (the band interior).
    Range,
    /// Outside the bounds or otherwise unselectable.
    Disabled,
}

/// Optional date-picker theme overrides (`DatePickerThemeData`,
/// `date_picker_theme.dart`; completed in WP-31/THEME-03).
///
/// Beyond the dialog surface slots (background role, elevation, shape), the
/// per-day/state slots Flutter carries paint inside the calendar grid:
/// selected/today/range/disabled day colours, weekday and header colours and
/// text styles, year-grid colours, the header divider, and the cancel/confirm
/// action foregrounds.
///
/// Colour slots are semantic tokens so the themed entities repaint with the
/// scheme through their `Theme*Color` bindings; every field defaults to
/// `None`, which keeps the previous M3 defaults untouched (see
/// [`Self::resolve_day`] for the exact fallback table).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3DatePickerThemeData {
    /// Picker surface fill role (`DatePickerThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Surface elevation (`DatePickerThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Surface corner geometry (`DatePickerThemeData.shape`).
    pub shape: Option<ShapeSpec>,
    /// Shadow colour under the picker (`DatePickerThemeData.shadowColor`).
    pub shadow_color: Option<Color>,
    /// Surface tint colour (`DatePickerThemeData.surfaceTintColor`),
    /// composited over the fill at the picker elevation.
    pub surface_tint_color: Option<Color>,
    /// Header block fill role (`DatePickerThemeData.headerBackgroundColor`);
    /// unset keeps the header transparent.
    pub header_background_color: Option<SemanticToken>,
    /// Help/headline text role (`DatePickerThemeData.headerForegroundColor`).
    pub header_foreground_color: Option<SemanticToken>,
    /// Month-row title role (`DatePickerThemeData.subHeaderForegroundColor`).
    pub sub_header_foreground_color: Option<SemanticToken>,
    /// Headline type scale (`DatePickerThemeData.headerHeadlineStyle`).
    pub header_headline_style: Option<TypeScaleToken>,
    /// Help-text type scale (`DatePickerThemeData.headerHelpStyle`).
    pub header_help_style: Option<TypeScaleToken>,
    /// Weekday-label type scale (`DatePickerThemeData.weekdayStyle`).
    pub weekday_style: Option<TypeScaleToken>,
    /// Weekday-label role (`DatePickerThemeData.weekdayStyle` colour).
    pub weekday_foreground_color: Option<SemanticToken>,
    /// Day-number type scale (`DatePickerThemeData.dayStyle`).
    pub day_style: Option<TypeScaleToken>,
    /// Plain-day label role (`DatePickerThemeData.dayForegroundColor`
    /// default slot).
    pub day_foreground_color: Option<SemanticToken>,
    /// Plain-day fill role (`DatePickerThemeData.dayBackgroundColor`
    /// default slot); unset keeps days transparent.
    pub day_background_color: Option<SemanticToken>,
    /// Selected-day fill role (Flutter's `dayBackgroundColor` selected
    /// slot; default `primary`).
    pub selected_day_background_color: Option<SemanticToken>,
    /// Selected-day label role (default `onPrimary`).
    pub selected_day_foreground_color: Option<SemanticToken>,
    /// Today label role (`DatePickerThemeData.todayForegroundColor`;
    /// default `primary`).
    pub today_foreground_color: Option<SemanticToken>,
    /// Today fill role (`DatePickerThemeData.todayBackgroundColor`);
    /// unset follows `day_background_color`/transparent.
    pub today_background_color: Option<SemanticToken>,
    /// Today outline role (`DatePickerThemeData.todayBorder` colour;
    /// default `primary`).
    pub today_border_color: Option<SemanticToken>,
    /// Today outline width in dp (`todayBorder` width; default 1).
    pub today_border_width_dp: Option<f32>,
    /// Range-band fill role
    /// (`DatePickerThemeData.rangeSelectionBackgroundColor`; default
    /// `secondaryContainer`).
    pub range_selection_background_color: Option<SemanticToken>,
    /// Range-interior label role (default `onSecondaryContainer`).
    pub range_selection_foreground_color: Option<SemanticToken>,
    /// Disabled-day label role (default `onSurfaceVariant`).
    pub disabled_day_foreground_color: Option<SemanticToken>,
    /// Year-grid label type scale (`DatePickerThemeData.yearStyle`).
    pub year_style: Option<TypeScaleToken>,
    /// Year-grid label role (default `onSurface`).
    pub year_foreground_color: Option<SemanticToken>,
    /// Visible-year label role (default `primary`).
    pub selected_year_foreground_color: Option<SemanticToken>,
    /// Header divider role (`DatePickerThemeData.dividerColor`);
    /// unset spawns no divider (the previous layout).
    pub divider_color: Option<SemanticToken>,
    /// Cancel action label role (`DatePickerThemeData.cancelButtonStyle`
    /// foreground; default `primary`).
    pub cancel_button_foreground_color: Option<SemanticToken>,
    /// Confirm action label role (`DatePickerThemeData.confirmButtonStyle`
    /// foreground; default `primary`).
    pub confirm_button_foreground_color: Option<SemanticToken>,
}

impl Md3DatePickerThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
            if self.shadow_color.is_none() {
                self.shadow_color = fallback.shadow_color;
            }
            if self.surface_tint_color.is_none() {
                self.surface_tint_color = fallback.surface_tint_color;
            }
            if self.header_background_color.is_none() {
                self.header_background_color = fallback.header_background_color;
            }
            if self.header_foreground_color.is_none() {
                self.header_foreground_color = fallback.header_foreground_color;
            }
            if self.sub_header_foreground_color.is_none() {
                self.sub_header_foreground_color = fallback.sub_header_foreground_color;
            }
            if self.header_headline_style.is_none() {
                self.header_headline_style = fallback.header_headline_style;
            }
            if self.header_help_style.is_none() {
                self.header_help_style = fallback.header_help_style;
            }
            if self.weekday_style.is_none() {
                self.weekday_style = fallback.weekday_style;
            }
            if self.weekday_foreground_color.is_none() {
                self.weekday_foreground_color = fallback.weekday_foreground_color;
            }
            if self.day_style.is_none() {
                self.day_style = fallback.day_style;
            }
            if self.day_foreground_color.is_none() {
                self.day_foreground_color = fallback.day_foreground_color;
            }
            if self.day_background_color.is_none() {
                self.day_background_color = fallback.day_background_color;
            }
            if self.selected_day_background_color.is_none() {
                self.selected_day_background_color = fallback.selected_day_background_color;
            }
            if self.selected_day_foreground_color.is_none() {
                self.selected_day_foreground_color = fallback.selected_day_foreground_color;
            }
            if self.today_foreground_color.is_none() {
                self.today_foreground_color = fallback.today_foreground_color;
            }
            if self.today_background_color.is_none() {
                self.today_background_color = fallback.today_background_color;
            }
            if self.today_border_color.is_none() {
                self.today_border_color = fallback.today_border_color;
            }
            if self.today_border_width_dp.is_none() {
                self.today_border_width_dp = fallback.today_border_width_dp;
            }
            if self.range_selection_background_color.is_none() {
                self.range_selection_background_color = fallback.range_selection_background_color;
            }
            if self.range_selection_foreground_color.is_none() {
                self.range_selection_foreground_color = fallback.range_selection_foreground_color;
            }
            if self.disabled_day_foreground_color.is_none() {
                self.disabled_day_foreground_color = fallback.disabled_day_foreground_color;
            }
            if self.year_style.is_none() {
                self.year_style = fallback.year_style;
            }
            if self.year_foreground_color.is_none() {
                self.year_foreground_color = fallback.year_foreground_color;
            }
            if self.selected_year_foreground_color.is_none() {
                self.selected_year_foreground_color = fallback.selected_year_foreground_color;
            }
            if self.divider_color.is_none() {
                self.divider_color = fallback.divider_color;
            }
            if self.cancel_button_foreground_color.is_none() {
                self.cancel_button_foreground_color = fallback.cancel_button_foreground_color;
            }
            if self.confirm_button_foreground_color.is_none() {
                self.confirm_button_foreground_color = fallback.confirm_button_foreground_color;
            }
        }
        self
    }

    /// Resolves the `(fill, label)` roles of one calendar day: themed
    /// slots win, unset slots keep the previous M3 defaults exactly
    /// (selected `primary`/`onPrimary`, today `primary` label,
    /// range-interior `onSecondaryContainer`, disabled
    /// `onSurfaceVariant`, plain `onSurface`).
    #[must_use]
    pub fn resolve_day(
        &self,
        kind: Md3DatePickerDayKind,
    ) -> (Option<SemanticToken>, SemanticToken) {
        match kind {
            Md3DatePickerDayKind::Selected => (
                Some(
                    self.selected_day_background_color
                        .unwrap_or(SemanticToken::Primary),
                ),
                self.selected_day_foreground_color
                    .unwrap_or(SemanticToken::OnPrimary),
            ),
            Md3DatePickerDayKind::Today => (
                self.today_background_color.or(self.day_background_color),
                self.today_foreground_color
                    .unwrap_or(SemanticToken::Primary),
            ),
            Md3DatePickerDayKind::Range => (
                self.day_background_color,
                self.range_selection_foreground_color
                    .unwrap_or(SemanticToken::OnSecondaryContainer),
            ),
            Md3DatePickerDayKind::Disabled => (
                self.day_background_color,
                self.disabled_day_foreground_color
                    .unwrap_or(SemanticToken::OnSurfaceVariant),
            ),
            Md3DatePickerDayKind::Default => (
                self.day_background_color,
                self.day_foreground_color
                    .unwrap_or(SemanticToken::OnSurface),
            ),
        }
    }

    /// Resolves the today outline `(role, width_dp)`: themed slots
    /// win, unset slots keep the previous `primary` 1 dp outline.
    #[must_use]
    pub fn today_border(&self) -> (SemanticToken, f32) {
        let width_dp = match self.today_border_width_dp {
            Some(width) if width.is_finite() && width >= 0.0 => width,
            _ => 1.0,
        };
        (
            self.today_border_color.unwrap_or(SemanticToken::Primary),
            width_dp,
        )
    }

    /// Resolves the range-band fill role (default `secondaryContainer`).
    #[must_use]
    pub fn range_background(&self) -> SemanticToken {
        self.range_selection_background_color
            .unwrap_or(SemanticToken::SecondaryContainer)
    }
}

/// Optional expansion-tile theme overrides (`ExpansionTileThemeData`,
/// `expansion_tile_theme.dart`).
///
/// The colour slots mirror `Md3ExpansionTileStyle`'s token fields.
/// WP-27-2/F27 completes the geometry slots Flutter carries here: the
/// separate expanded/collapsed `shape`/`collapsedShape` corner radii and the
/// header `splashColor`.
///
/// Flutter's `tilePadding` stays builder-owned (the tile builder owns its
/// padding slot).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3ExpansionTileThemeData {
    /// Chevron role while expanded (`ExpansionTileThemeData.iconColor`).
    pub icon_color: Option<SemanticToken>,
    /// Chevron role while collapsed
    /// (`ExpansionTileThemeData.collapsedIconColor`).
    pub collapsed_icon_color: Option<SemanticToken>,
    /// Header title role while expanded
    /// (`ExpansionTileThemeData.textColor`).
    pub text_color: Option<SemanticToken>,
    /// Header title role while collapsed
    /// (`ExpansionTileThemeData.collapsedTextColor`).
    pub collapsed_text_color: Option<SemanticToken>,
    /// Tile background role while expanded
    /// (`ExpansionTileThemeData.backgroundColor`); only ever sets a
    /// role — forcing transparency stays the style default.
    pub background_color: Option<SemanticToken>,
    /// Tile background role while collapsed
    /// (`ExpansionTileThemeData.collapsedBackgroundColor`).
    pub collapsed_background_color: Option<SemanticToken>,
    /// Corner geometry while expanded (`ExpansionTileThemeData.shape`,
    /// `expansion_tile_theme.dart:88`); only the corner radii resolve
    /// onto the tile root (WP-27-2/F27).
    pub shape: Option<ShapeSpec>,
    /// Corner geometry while collapsed
    /// (`ExpansionTileThemeData.collapsedShape`,
    /// `expansion_tile_theme.dart:91`).
    pub collapsed_shape: Option<ShapeSpec>,
    /// Header ink splash colour (`ExpansionTile.splashColor` form;
    /// Flutter's theme carries no splash slot, so this is the crate's
    /// theme-level extension of the widget field,
    /// `expansion_tile.dart:433`). A builder
    /// [`Md3ExpansionTile::splash_color`](crate::components::containment::Md3ExpansionTile::splash_color)
    /// still wins.
    pub splash_color: Option<Color>,
}

impl Md3ExpansionTileThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.icon_color.is_none() {
                self.icon_color = fallback.icon_color;
            }
            if self.collapsed_icon_color.is_none() {
                self.collapsed_icon_color = fallback.collapsed_icon_color;
            }
            if self.text_color.is_none() {
                self.text_color = fallback.text_color;
            }
            if self.collapsed_text_color.is_none() {
                self.collapsed_text_color = fallback.collapsed_text_color;
            }
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.collapsed_background_color.is_none() {
                self.collapsed_background_color = fallback.collapsed_background_color;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
            if self.collapsed_shape.is_none() {
                self.collapsed_shape = fallback.collapsed_shape;
            }
            if self.splash_color.is_none() {
                self.splash_color = fallback.splash_color;
            }
        }
        self
    }
}

/// Optional ambient icon theme (`IconThemeData`,
/// `icon_theme_data.dart:27-180`, completed in WP-27-1/MAT-01-Rest).
///
/// Carried twice on `Md3Theme` (`icon_theme` and `primary_icon_theme`,
/// `theme_data.dart:1278-1281`): the `AppBar` reads its
/// `iconTheme`/`actionsIconTheme` slots first (WP-20-1), then the primary icon
/// theme, then the ambient icon theme.
///
/// The colour role is the slot the builders repaint through token bindings;
/// the geometry/variation fields carry Flutter's values with
/// [`Self::fallback`] as the concrete default (size 24, fill 0, weight 400,
/// grade 0, optical size 48, opacity 1, `applyTextScaling` false).
///
/// Widget-owned glyph sizes (button icon sizes, destination icons) stay with
/// their builders — a themed `size_dp` applies where a builder resolves its
/// icon size through this theme (navigation destinations) instead of
/// repainting every glyph tree. `shadows` has no Bevy text/icon paint slot and
/// is not modelled.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct Md3IconThemeData {
    /// Icon tint role (`IconThemeData.color`).
    pub color: Option<SemanticToken>,
    /// Default icon size in dp (`IconThemeData.size`; fallback 24).
    pub size_dp: Option<f32>,
    /// Variable-font fill axis (`IconThemeData.fill`, `0.0..=1.0`;
    /// fallback 0).
    pub fill: Option<f32>,
    /// Variable-font weight axis (`IconThemeData.weight`; fallback
    /// 400).
    pub weight: Option<f32>,
    /// Variable-font grade axis (`IconThemeData.grade`; fallback 0).
    pub grade: Option<f32>,
    /// Optical size in dp (`IconThemeData.opticalSize`; fallback 48).
    pub optical_size_dp: Option<f32>,
    /// Opacity applied to explicit and default icon colours
    /// (`IconThemeData.opacity`, clamped `0.0..=1.0`; fallback 1).
    pub opacity: Option<f32>,
    /// Whether text scaling applies to the icon size
    /// (`IconThemeData.applyTextScaling`; fallback false).
    pub apply_text_scaling: Option<bool>,
}

impl Md3IconThemeData {
    /// Flutter `IconThemeData.fallback()` (`icon_theme_data.dart:50-59`).
    ///
    /// Size 24, fill 0, weight 400, grade 0, optical size 48, opacity 1,
    /// `applyTextScaling` false, colour unset (the fallback black is
    /// brightness-dependent in Material apps, so the token slot stays the
    /// builder's to resolve).
    pub const FALLBACK: Self = Self {
        color: None,
        size_dp: Some(24.0),
        fill: Some(0.0),
        weight: Some(400.0),
        grade: Some(0.0),
        optical_size_dp: Some(48.0),
        opacity: Some(1.0),
        apply_text_scaling: Some(false),
    };

    /// Returns the concrete fallback theme (see [`Self::FALLBACK`]).
    #[must_use]
    pub const fn fallback() -> Self {
        Self::FALLBACK
    }

    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.color.is_none() {
                self.color = fallback.color;
            }
            if self.size_dp.is_none() {
                self.size_dp = fallback.size_dp;
            }
            if self.fill.is_none() {
                self.fill = fallback.fill;
            }
            if self.weight.is_none() {
                self.weight = fallback.weight;
            }
            if self.grade.is_none() {
                self.grade = fallback.grade;
            }
            if self.optical_size_dp.is_none() {
                self.optical_size_dp = fallback.optical_size_dp;
            }
            if self.opacity.is_none() {
                self.opacity = fallback.opacity;
            }
            if self.apply_text_scaling.is_none() {
                self.apply_text_scaling = fallback.apply_text_scaling;
            }
        }
        self
    }

    /// Returns the sanitised icon size in dp: the themed size when it
    /// is finite and positive, else `default_dp` (Flutter's `Icon.size`
    /// defaulting chain, `icon_theme_data.dart:136-139`).
    #[must_use]
    pub const fn size_dp_or(self, default_dp: f32) -> f32 {
        match self.size_dp {
            Some(size) if size.is_finite() && size > 0.0 => size,
            _ => default_dp,
        }
    }

    /// Returns the sanitised opacity (clamped `0.0..=1.0`), or `1.0`
    /// when unset/invalid.
    #[must_use]
    pub const fn opacity_or_one(self) -> f32 {
        match self.opacity {
            Some(opacity) if opacity.is_finite() => {
                if opacity < 0.0 {
                    0.0
                } else if opacity > 1.0 {
                    1.0
                } else {
                    opacity
                }
            }
            _ => 1.0,
        }
    }
}

/// Optional list-tile theme overrides (`ListTileThemeData`,
/// `list_tile_theme.dart`, simplified).
///
/// Flutter's tile colours are plain `Color?` fields resolved
/// `widget > theme > defaults` per selection state; the token form
/// below keeps the runtime repaint. Text styles and paddings stay
/// builder slots (the tile builder owns its type/padding tiers).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct Md3ListTileThemeData {
    /// Unselected tile fill role (`ListTileThemeData.tileColor`).
    pub tile_color: Option<SemanticToken>,
    /// Selected tile fill role
    /// (`ListTileThemeData.selectedTileColor`).
    pub selected_tile_color: Option<SemanticToken>,
    /// Headline text role while unselected
    /// (`ListTileThemeData.textColor`).
    pub text_color: Option<SemanticToken>,
    /// Leading/trailing icon role (`ListTileThemeData.iconColor`).
    pub icon_color: Option<SemanticToken>,
}

impl Md3ListTileThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.tile_color.is_none() {
                self.tile_color = fallback.tile_color;
            }
            if self.selected_tile_color.is_none() {
                self.selected_tile_color = fallback.selected_tile_color;
            }
            if self.text_color.is_none() {
                self.text_color = fallback.text_color;
            }
            if self.icon_color.is_none() {
                self.icon_color = fallback.icon_color;
            }
        }
        self
    }
}

/// Optional navigation-drawer theme overrides
/// (`NavigationDrawerThemeData`, `navigation_drawer_theme.dart:45-93`;
/// WP-31/NAV-01 completes the Flutter field list).
///
/// Flutter's drawer *panel* `shape` is placement-shaped (trailing
/// corners only, mirroring the dock side); the crate derives that
/// radius from the placement, so a symmetric panel `ShapeSpec` cannot
/// slot in and is not modelled — the destination `indicatorShape`
/// below is the symmetric pill shape and does slot in.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3NavigationDrawerThemeData {
    /// Drawer surface fill role
    /// (`NavigationDrawerThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Surface elevation (`NavigationDrawerThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Scrim colour (`NavigationDrawerThemeData.scrimColor`; concrete
    /// colour form — Flutter's is a plain `Color`, not a state property).
    pub scrim_color: Option<Color>,
    /// Destination row height in dp (`NavigationDrawerThemeData.tileHeight`).
    pub tile_height_dp: Option<f32>,
    /// Surface elevation as a continuous height in dp (Flutter's
    /// `elevation` double); wins over [`Self::elevation`] when set.
    pub elevation_dp: Option<f32>,
    /// Shadow colour (`NavigationDrawerThemeData.shadowColor`), routed
    /// through the `ThemeShadowColor` elevation channel above the
    /// legacy drawer theme.
    pub shadow_color: Option<Color>,
    /// Surface tint colour (`NavigationDrawerThemeData.surfaceTintColor`),
    /// composited over the fill at the drawer elevation's opacity.
    pub surface_tint_color: Option<Color>,
    /// Active-indicator fill role
    /// (`NavigationDrawerThemeData.indicatorColor`).
    pub indicator_color: Option<SemanticToken>,
    /// Active-indicator corner geometry
    /// (`NavigationDrawerThemeData.indicatorShape`); the uniform
    /// radius is the portable component.
    pub indicator_shape: Option<ShapeSpec>,
    /// Active-indicator width in dp
    /// (`NavigationDrawerThemeData.indicatorSize` width component).
    pub indicator_width_dp: Option<f32>,
    /// Active-indicator height in dp (`indicatorSize` height
    /// component); wins over [`Self::tile_height_dp`] for the row's
    /// minimum height because the drawer row *is* its indicator.
    pub indicator_height_dp: Option<f32>,
    /// Destination label type scale
    /// (`NavigationDrawerThemeData.labelTextStyle`); only the scale
    /// token is portable.
    pub label_text_style: Option<TypeScaleToken>,
    /// Destination icon colour property
    /// (`NavigationDrawerThemeData.iconTheme` colour part), resolved
    /// against the selected/resting states.
    pub icon_theme_color: Option<Md3StateProperty<SemanticToken>>,
}

impl Md3NavigationDrawerThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.scrim_color.is_none() {
                self.scrim_color = fallback.scrim_color;
            }
            if self.tile_height_dp.is_none() {
                self.tile_height_dp = fallback.tile_height_dp;
            }
            if self.elevation_dp.is_none() {
                self.elevation_dp = fallback.elevation_dp;
            }
            if self.shadow_color.is_none() {
                self.shadow_color = fallback.shadow_color;
            }
            if self.surface_tint_color.is_none() {
                self.surface_tint_color = fallback.surface_tint_color;
            }
            if self.indicator_color.is_none() {
                self.indicator_color = fallback.indicator_color;
            }
            if self.indicator_shape.is_none() {
                self.indicator_shape = fallback.indicator_shape;
            }
            if self.indicator_width_dp.is_none() {
                self.indicator_width_dp = fallback.indicator_width_dp;
            }
            if self.indicator_height_dp.is_none() {
                self.indicator_height_dp = fallback.indicator_height_dp;
            }
            if self.label_text_style.is_none() {
                self.label_text_style = fallback.label_text_style;
            }
            if self.icon_theme_color.is_none() {
                self.icon_theme_color = fallback.icon_theme_color;
            }
        }
        self
    }
}

/// Optional navigation-rail theme overrides (`NavigationRailThemeData`,
/// `navigation_rail_theme.dart:43-106`; WP-31/NAV-01 completes the
/// Flutter field list).
///
/// The per-destination slots (selected/unselected label type scales
/// and icon colours) land on the rail's `Md3NavigationRailStyle` at
/// spawn, so the destination spawns and the runtime expand/collapse
/// sync read them from the same resolved style.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3NavigationRailThemeData {
    /// Rail container role (`NavigationRailThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Active indicator fill role
    /// (`NavigationRailThemeData.indicatorColor`).
    pub indicator_color: Option<SemanticToken>,
    /// Rail surface elevation (`NavigationRailThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Rail elevation as a continuous height in dp (Flutter's
    /// `elevation` double); wins over [`Self::elevation`] when set.
    pub elevation_dp: Option<f32>,
    /// Active-indicator corner geometry
    /// (`NavigationRailThemeData.indicatorShape`); the uniform radius
    /// is the portable component.
    pub indicator_shape: Option<ShapeSpec>,
    /// Selected destination label type scale
    /// (`NavigationRailThemeData.selectedLabelTextStyle`); only the
    /// scale token is portable.
    pub selected_label_text_style: Option<TypeScaleToken>,
    /// Unselected destination label type scale
    /// (`NavigationRailThemeData.unselectedLabelTextStyle`).
    pub unselected_label_text_style: Option<TypeScaleToken>,
    /// Selected destination icon colour role
    /// (`NavigationRailThemeData.selectedIconTheme` colour part).
    pub selected_icon_theme_color: Option<SemanticToken>,
    /// Unselected destination icon colour role
    /// (`NavigationRailThemeData.unselectedIconTheme` colour part).
    pub unselected_icon_theme_color: Option<SemanticToken>,
    /// Destination-group alignment (`NavigationRailThemeData.groupAlignment`,
    /// `-1.0..=1.0`, clamped at spawn).
    pub group_alignment: Option<f32>,
    /// Collapsed label visibility (`NavigationRailThemeData.labelType`).
    pub label_type: Option<Md3NavigationRailLabelType>,
    /// Whether selected destinations paint the indicator pill
    /// (`NavigationRailThemeData.useIndicator`).
    pub use_indicator: Option<bool>,
    /// Collapsed rail width in dp (`NavigationRailThemeData.minWidth`).
    pub min_width_dp: Option<f32>,
    /// Extended rail width in dp
    /// (`NavigationRailThemeData.minExtendedWidth`).
    pub min_extended_width_dp: Option<f32>,
}

impl Md3NavigationRailThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.indicator_color.is_none() {
                self.indicator_color = fallback.indicator_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.elevation_dp.is_none() {
                self.elevation_dp = fallback.elevation_dp;
            }
            if self.indicator_shape.is_none() {
                self.indicator_shape = fallback.indicator_shape;
            }
            if self.selected_label_text_style.is_none() {
                self.selected_label_text_style = fallback.selected_label_text_style;
            }
            if self.unselected_label_text_style.is_none() {
                self.unselected_label_text_style = fallback.unselected_label_text_style;
            }
            if self.selected_icon_theme_color.is_none() {
                self.selected_icon_theme_color = fallback.selected_icon_theme_color;
            }
            if self.unselected_icon_theme_color.is_none() {
                self.unselected_icon_theme_color = fallback.unselected_icon_theme_color;
            }
            if self.group_alignment.is_none() {
                self.group_alignment = fallback.group_alignment;
            }
            if self.label_type.is_none() {
                self.label_type = fallback.label_type;
            }
            if self.use_indicator.is_none() {
                self.use_indicator = fallback.use_indicator;
            }
            if self.min_width_dp.is_none() {
                self.min_width_dp = fallback.min_width_dp;
            }
            if self.min_extended_width_dp.is_none() {
                self.min_extended_width_dp = fallback.min_extended_width_dp;
            }
        }
        self
    }
}

/// Optional progress-indicator theme overrides
/// (`ProgressIndicatorThemeData`, `progress_indicator_theme.dart`,
/// simplified).
#[derive(Resource, Debug, Clone, Default, PartialEq, Eq)]
pub struct Md3ProgressIndicatorThemeData {
    /// Active indicator role (`ProgressIndicatorThemeData.color`).
    pub color: Option<SemanticToken>,
    /// Track role (`ProgressIndicatorThemeData.linearTrackColor` /
    /// `circularTrackColor` — one token slot; both shapes resolve
    /// the same track role in the crate's painters).
    pub track_color: Option<SemanticToken>,
    /// Stop-dot role (`ProgressIndicatorThemeData.stopIndicatorColor`,
    /// linear only).
    pub stop_color: Option<SemanticToken>,
}

impl Md3ProgressIndicatorThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.color.is_none() {
                self.color = fallback.color;
            }
            if self.track_color.is_none() {
                self.track_color = fallback.track_color;
            }
            if self.stop_color.is_none() {
                self.stop_color = fallback.stop_color;
            }
        }
        self
    }
}

/// Optional search-bar theme overrides (`SearchBarThemeData`).
///
/// Simplified from `search_bar_theme.dart`; completed in md-nav
/// WP-26-6/NAV-13 with the shadow/tint/overlay/side/padding slots
/// Flutter carries on the widget (`search_anchor.dart:1422-1429`).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3SearchBarThemeData {
    /// Bar fill role (`SearchBarThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Bar elevation (`SearchBarThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Bar elevation as a continuous height in dp (Flutter's
    /// `elevation` double, M3 default `6.0`); wins over
    /// [`Self::elevation`] when set.
    pub elevation_dp: Option<f32>,
    /// Bar corner geometry (`SearchBarThemeData.shape`); only the
    /// top-left radius is portable to the uniform bar radius.
    pub shape: Option<ShapeSpec>,
    /// Shadow colour under the bar (`SearchBarThemeData.shadowColor`);
    /// routed through the `ThemeShadowColor` elevation channel.
    pub shadow_color: Option<Color>,
    /// Surface tint colour (`SearchBarThemeData.surfaceTintColor`),
    /// composited over the fill at the bar elevation's opacity.
    pub surface_tint_color: Option<Color>,
    /// State overlay colour (`SearchBarThemeData.overlayColor`);
    /// carried on the bar container as `Md3SearchBarOverlayColor`
    /// (the crate's search bar has no state-layer painter yet).
    pub overlay_color: Option<Color>,
    /// Border side colour (`SearchBarThemeData.side`); the side
    /// width stays the builder's border-width slot.
    pub side_color: Option<Color>,
    /// Horizontal bar padding in dp (`SearchBarThemeData.padding`,
    /// horizontal edges only; the vertical padding stays `8` dp).
    pub padding_x_dp: Option<f32>,
}

impl Md3SearchBarThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
            if self.elevation_dp.is_none() {
                self.elevation_dp = fallback.elevation_dp;
            }
            if self.shadow_color.is_none() {
                self.shadow_color = fallback.shadow_color;
            }
            if self.surface_tint_color.is_none() {
                self.surface_tint_color = fallback.surface_tint_color;
            }
            if self.overlay_color.is_none() {
                self.overlay_color = fallback.overlay_color;
            }
            if self.side_color.is_none() {
                self.side_color = fallback.side_color;
            }
            if self.padding_x_dp.is_none() {
                self.padding_x_dp = fallback.padding_x_dp;
            }
        }
        self
    }
}

/// Optional search-view theme overrides (`SearchViewThemeData`,
/// `search_view_theme.dart`, simplified).
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3SearchViewThemeData {
    /// Panel fill role (`SearchViewThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Panel elevation (`SearchViewThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Panel corner geometry (`SearchViewThemeData.shape`).
    pub shape: Option<ShapeSpec>,
}

impl Md3SearchViewThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
        }
        self
    }
}

/// Optional snack-bar theme overrides (`SnackBarThemeData`,
/// `snack_bar_theme.dart`, simplified).
///
/// Flutter's `shape` is an `OutlinedBorder`; the crate's snackbar
/// surface paints a uniform corner radius (`shape_radius_override`
/// builder slot), so only the radius in dp is modelled.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3SnackBarThemeData {
    /// Surface fill role (`SnackBarThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Surface elevation (`SnackBarThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Surface corner radius in dp (`SnackBarThemeData.shape`).
    pub shape_radius_dp: Option<f32>,
}

impl Md3SnackBarThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.shape_radius_dp.is_none() {
                self.shape_radius_dp = fallback.shape_radius_dp;
            }
        }
        self
    }
}

/// Optional time-picker theme overrides (`TimePickerThemeData`,
/// `time_picker_theme.dart`; completed in WP-31/THEME-03).
///
/// Beyond the dialog surface slots (background role, elevation, shape), the
/// dial/input/help/period slots Flutter carries paint inside the picker: dial
/// fill/hand/labels (active and inactive), hour/minute field tiles and labels,
/// day-period segment colours (with the badge label role as their text
/// fallback), the entry-mode toggle glyph, the input tiles, the selector
/// separator, and the cancel/confirm action foregrounds.
///
/// Colour slots are semantic tokens repainted through `Theme*Color`
/// bindings; every field defaults to `None`, keeping the previous M3 defaults
/// untouched.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3TimePickerThemeData {
    /// Picker surface fill role (`TimePickerThemeData.backgroundColor`).
    pub background_color: Option<SemanticToken>,
    /// Surface elevation (`TimePickerThemeData.elevation`).
    pub elevation: Option<ElevationLevel>,
    /// Surface corner geometry (`TimePickerThemeData.shape`).
    pub shape: Option<ShapeSpec>,
    /// Shadow colour under the picker (`TimePickerThemeData.shadowColor`).
    pub shadow_color: Option<Color>,
    /// Surface tint colour (`TimePickerThemeData.surfaceTintColor`),
    /// composited over the fill at the picker elevation.
    pub surface_tint_color: Option<Color>,
    /// Help-text label role (`TimePickerThemeData.helpTextStyle` colour).
    pub help_text_foreground_color: Option<SemanticToken>,
    /// Help-text type scale (`TimePickerThemeData.helpTextStyle`).
    pub help_text_style: Option<TypeScaleToken>,
    /// Dial disc fill role (`TimePickerThemeData.dialBackgroundColor`;
    /// default `surfaceContainerHighest`).
    pub dial_background_color: Option<SemanticToken>,
    /// Dial hand and centre-dot role (`TimePickerThemeData.dialHandColor`;
    /// default `primary`).
    pub dial_hand_color: Option<SemanticToken>,
    /// Inactive dial-marker label role (default `onSurface`).
    pub dial_text_color: Option<SemanticToken>,
    /// Active dial-marker label role (default `onPrimary`).
    pub selected_dial_text_color: Option<SemanticToken>,
    /// Active dial-marker fill role (default `primary`).
    pub selected_dial_background_color: Option<SemanticToken>,
    /// Dial-marker type scale (`TimePickerThemeData.dialTextStyle`).
    pub dial_text_style: Option<TypeScaleToken>,
    /// Active hour/minute field tile fill role
    /// (`TimePickerThemeData.hourMinuteColor`; default
    /// `primaryContainer`).
    pub hour_minute_background_color: Option<SemanticToken>,
    /// Inactive dialog field tile fill role (default
    /// `surfaceContainerHighest`; the inline headline stays transparent).
    pub hour_minute_inactive_background_color: Option<SemanticToken>,
    /// Active field label role (default `onPrimaryContainer`).
    pub hour_minute_selected_text_color: Option<SemanticToken>,
    /// Inactive field label role (default `onSurface`).
    pub hour_minute_text_color: Option<SemanticToken>,
    /// Field label type scale (`TimePickerThemeData.hourMinuteTextStyle`).
    pub hour_minute_text_style: Option<TypeScaleToken>,
    /// Field tile corner geometry (`TimePickerThemeData.hourMinuteShape`);
    /// only the top-left radius resolves onto the tile.
    pub hour_minute_shape: Option<ShapeSpec>,
    /// Unselected day-period segment fill role
    /// (`TimePickerThemeData.dayPeriodColor`); unset keeps the
    /// unselected half transparent (the M3 default). The selected
    /// half paints [`Self::selected_day_period_background_color`]
    /// instead.
    pub day_period_background_color: Option<SemanticToken>,
    /// Selected day-period segment fill role (default
    /// `tertiaryContainer`).
    pub selected_day_period_background_color: Option<SemanticToken>,
    /// Unselected segment label role (default `onSurfaceVariant`,
    /// falling back to [`Self::period_badge_text_color`] when unset).
    pub day_period_text_color: Option<SemanticToken>,
    /// Selected segment label role (default `onTertiaryContainer`,
    /// falling back to [`Self::period_badge_text_color`] when unset).
    pub selected_day_period_text_color: Option<SemanticToken>,
    /// Fallback day-period label role for either segment half when
    /// its specific text role above is unset (the former toggling
    /// badge's label role; unset keeps each half's own M3 default).
    pub period_badge_text_color: Option<SemanticToken>,
    /// Day-period control corner geometry
    /// (`TimePickerThemeData.dayPeriodShape`); the badge tile's radius
    /// resolves from it when set.
    pub day_period_shape: Option<ShapeSpec>,
    /// Dial/input toggle glyph role
    /// (`TimePickerThemeData.entryModeIconColor`; default
    /// `onSurfaceVariant`).
    pub entry_mode_icon_color: Option<SemanticToken>,
    /// `HH : MM` separator label role
    /// (`TimePickerThemeData.timeSelectorSeparatorColor`; default
    /// `onSurface`).
    pub time_selector_separator_color: Option<SemanticToken>,
    /// `HH : MM` separator type scale
    /// (`TimePickerThemeData.timeSelectorSeparatorTextStyle`).
    pub time_selector_separator_style: Option<TypeScaleToken>,
    /// Input tile fill role (default `surfaceContainerHighest`).
    pub input_background_color: Option<SemanticToken>,
    /// Input digit label role (default `onSurface`).
    pub input_text_color: Option<SemanticToken>,
    /// Cancel action label role (`TimePickerThemeData.cancelButtonStyle`
    /// foreground; default `primary`).
    pub cancel_button_foreground_color: Option<SemanticToken>,
    /// Confirm action label role (`TimePickerThemeData.confirmButtonStyle`
    /// foreground; default `primary`).
    pub confirm_button_foreground_color: Option<SemanticToken>,
}

impl Md3TimePickerThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    #[allow(clippy::too_many_lines)]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.elevation.is_none() {
                self.elevation = fallback.elevation;
            }
            if self.shape.is_none() {
                self.shape = fallback.shape;
            }
            if self.shadow_color.is_none() {
                self.shadow_color = fallback.shadow_color;
            }
            if self.surface_tint_color.is_none() {
                self.surface_tint_color = fallback.surface_tint_color;
            }
            if self.help_text_foreground_color.is_none() {
                self.help_text_foreground_color = fallback.help_text_foreground_color;
            }
            if self.help_text_style.is_none() {
                self.help_text_style = fallback.help_text_style;
            }
            if self.dial_background_color.is_none() {
                self.dial_background_color = fallback.dial_background_color;
            }
            if self.dial_hand_color.is_none() {
                self.dial_hand_color = fallback.dial_hand_color;
            }
            if self.dial_text_color.is_none() {
                self.dial_text_color = fallback.dial_text_color;
            }
            if self.selected_dial_text_color.is_none() {
                self.selected_dial_text_color = fallback.selected_dial_text_color;
            }
            if self.selected_dial_background_color.is_none() {
                self.selected_dial_background_color = fallback.selected_dial_background_color;
            }
            if self.dial_text_style.is_none() {
                self.dial_text_style = fallback.dial_text_style;
            }
            if self.hour_minute_background_color.is_none() {
                self.hour_minute_background_color = fallback.hour_minute_background_color;
            }
            if self.hour_minute_inactive_background_color.is_none() {
                self.hour_minute_inactive_background_color =
                    fallback.hour_minute_inactive_background_color;
            }
            if self.hour_minute_selected_text_color.is_none() {
                self.hour_minute_selected_text_color = fallback.hour_minute_selected_text_color;
            }
            if self.hour_minute_text_color.is_none() {
                self.hour_minute_text_color = fallback.hour_minute_text_color;
            }
            if self.hour_minute_text_style.is_none() {
                self.hour_minute_text_style = fallback.hour_minute_text_style;
            }
            if self.hour_minute_shape.is_none() {
                self.hour_minute_shape = fallback.hour_minute_shape;
            }
            if self.day_period_background_color.is_none() {
                self.day_period_background_color = fallback.day_period_background_color;
            }
            if self.selected_day_period_background_color.is_none() {
                self.selected_day_period_background_color =
                    fallback.selected_day_period_background_color;
            }
            if self.day_period_text_color.is_none() {
                self.day_period_text_color = fallback.day_period_text_color;
            }
            if self.selected_day_period_text_color.is_none() {
                self.selected_day_period_text_color = fallback.selected_day_period_text_color;
            }
            if self.period_badge_text_color.is_none() {
                self.period_badge_text_color = fallback.period_badge_text_color;
            }
            if self.day_period_shape.is_none() {
                self.day_period_shape = fallback.day_period_shape;
            }
            if self.entry_mode_icon_color.is_none() {
                self.entry_mode_icon_color = fallback.entry_mode_icon_color;
            }
            if self.time_selector_separator_color.is_none() {
                self.time_selector_separator_color = fallback.time_selector_separator_color;
            }
            if self.time_selector_separator_style.is_none() {
                self.time_selector_separator_style = fallback.time_selector_separator_style;
            }
            if self.input_background_color.is_none() {
                self.input_background_color = fallback.input_background_color;
            }
            if self.input_text_color.is_none() {
                self.input_text_color = fallback.input_text_color;
            }
            if self.cancel_button_foreground_color.is_none() {
                self.cancel_button_foreground_color = fallback.cancel_button_foreground_color;
            }
            if self.confirm_button_foreground_color.is_none() {
                self.confirm_button_foreground_color = fallback.confirm_button_foreground_color;
            }
        }
        self
    }

    /// Resolves the `(fill, label)` roles of one dial marker: themed
    /// slots win, unset slots keep the previous M3 defaults (active
    /// `primary`/`onPrimary`, inactive transparent/`onSurface`).
    #[must_use]
    pub fn dial_digit_colors(&self, active: bool) -> (Option<SemanticToken>, SemanticToken) {
        if active {
            (
                Some(
                    self.selected_dial_background_color
                        .unwrap_or(SemanticToken::Primary),
                ),
                self.selected_dial_text_color
                    .unwrap_or(SemanticToken::OnPrimary),
            )
        } else {
            (
                None,
                self.dial_text_color.unwrap_or(SemanticToken::OnSurface),
            )
        }
    }

    /// Resolves the selected day-period segment fill role
    /// (default `tertiaryContainer`).
    #[must_use]
    pub fn selected_day_period_background(&self) -> SemanticToken {
        self.selected_day_period_background_color
            .unwrap_or(SemanticToken::TertiaryContainer)
    }
}

/// Optional tooltip theme overrides (`TooltipThemeData`,
/// `tooltip_theme.dart`, simplified).
///
/// Flutter's `decoration` box combines colour and radius; the
/// crate's tooltip surfaces paint a fixed radius per surface kind,
/// so only the fill role is modelled from it. Margins, heights, and
/// durations stay builder parameters.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct Md3TooltipThemeData {
    /// Surface fill role (`TooltipThemeData.decoration` colour).
    pub background_color: Option<SemanticToken>,
    /// Message text role (`TooltipThemeData.textStyle` colour).
    pub text_color: Option<SemanticToken>,
    /// Uniform content padding in dp (`TooltipThemeData.padding`
    /// horizontal component; the crate's plain surface insets
    /// uniformly).
    pub padding_dp: Option<f32>,
}

impl Md3TooltipThemeData {
    /// Returns this theme with `None` fields filled from `fallback`.
    #[must_use]
    pub const fn filled_from_opt(mut self, fallback: Option<&Self>) -> Self {
        if let Some(fallback) = fallback {
            if self.background_color.is_none() {
                self.background_color = fallback.background_color;
            }
            if self.text_color.is_none() {
                self.text_color = fallback.text_color;
            }
            if self.padding_dp.is_none() {
                self.padding_dp = fallback.padding_dp;
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Md3BadgeThemeData, Md3BannerThemeData, Md3BottomSheetThemeData, Md3CarouselThemeData,
        Md3DataTableThemeData, Md3DatePickerThemeData, Md3ExpansionTileThemeData, Md3IconThemeData,
        Md3ListTileThemeData, Md3NavigationDrawerThemeData, Md3NavigationRailThemeData,
        Md3ProgressIndicatorThemeData, Md3SearchBarThemeData, Md3SearchViewThemeData,
        Md3SnackBarThemeData, Md3TimePickerThemeData, Md3TooltipThemeData,
    };
    use crate::foundations::color::SemanticToken;

    #[test]
    fn new_component_theme_defaults_are_empty_and_fill_per_field() {
        // Every field defaults to `None` (= M3 default), matching
        // Flutter's all-nullable `*ThemeData` constructors.
        assert_eq!(Md3BadgeThemeData::default().background_color, None);
        assert_eq!(Md3BannerThemeData::default().elevation, None);
        assert_eq!(Md3BottomSheetThemeData::default().shape, None);
        assert_eq!(Md3CarouselThemeData::default().background_color, None);
        assert_eq!(Md3DataTableThemeData::default().divider_color, None);
        assert_eq!(Md3DatePickerThemeData::default().elevation, None);
        assert_eq!(Md3ExpansionTileThemeData::default().icon_color, None);
        assert_eq!(Md3IconThemeData::default().color, None);
        assert_eq!(Md3ListTileThemeData::default().tile_color, None);
        assert_eq!(Md3NavigationDrawerThemeData::default().scrim_color, None);
        assert_eq!(Md3NavigationRailThemeData::default().indicator_color, None);
        assert_eq!(Md3ProgressIndicatorThemeData::default().color, None);
        assert_eq!(Md3SearchBarThemeData::default().background_color, None);
        assert_eq!(Md3SearchViewThemeData::default().elevation, None);
        assert_eq!(Md3SnackBarThemeData::default().shape_radius_dp, None);
        assert_eq!(Md3TimePickerThemeData::default().shape, None);
        assert_eq!(Md3TooltipThemeData::default().text_color, None);

        // Per-field fill: builder values win, theme values fill gaps.
        let filled = Md3BadgeThemeData {
            background_color: Some(SemanticToken::Error),
            ..Md3BadgeThemeData::default()
        }
        .filled_from_opt(Some(&Md3BadgeThemeData {
            background_color: Some(SemanticToken::Primary),
            text_color: Some(SemanticToken::OnError),
            padding_dp: Some(6.0),
        }));
        assert_eq!(filled.background_color, Some(SemanticToken::Error));
        assert_eq!(filled.text_color, Some(SemanticToken::OnError));
        assert_eq!(filled.padding_dp, Some(6.0));
    }
}
