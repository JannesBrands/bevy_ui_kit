//! Gallery sections for the Cupertino (Apple HIG) design system.
//!
//! Mirrors the Flutter Cupertino showcase
//! section by section: Buttons, Selection, Navigation, Lists, Dialogs, Pickers, Text
//! Inputs, and Feedback. Every section registers its title through
//! [`spawn_section`], so `--section` filtering and the `--capture-dir` runs
//! keep working exactly like the Material categories.
//!
//! The widgets come from the standalone `bevy_ui_cupertino` crate; the gallery only
//! links it as a dev-dependency so the unified showcase binary can render both
//! design systems. The two libraries stay decoupled and never depend on each
//! other.
//!
//! The `CupertinoIcons` font ships in the gallery assets
//! (`assets/fonts/CupertinoIcons.ttf`); `gallery.rs` loads it in `setup` and
//! registers it as the `CupertinoIconFontOverride`, so icon glyphs render
//! with the real Cupertino icon font.
#![allow(
    clippy::module_name_repetitions,
    reason = "the `spawn_cupertino_*` section spawns and `sync_cupertino_theme` repeat the `cupertino` module name"
)]

use super::cupertino_extra::{
    spawn_dialogs_section, spawn_feedback_section, spawn_lists_section, spawn_pickers_section,
    spawn_text_inputs_section,
};
use super::*;

use bevy_ui_cupertino::components::actions::{
    CupertinoActivated, CupertinoButton, CupertinoContextMenu, CupertinoContextMenuAction,
};
use bevy_ui_cupertino::components::navigation::{
    CupertinoNavigationBar, CupertinoPageScaffold, CupertinoSliverNavigationBar, CupertinoTabBar,
    CupertinoTabItem,
};
use bevy_ui_cupertino::components::selection::{
    CupertinoCheckbox, CupertinoMenuAnchor, CupertinoRadio, CupertinoSegmentedControl,
    CupertinoSlider, CupertinoSliderChanged, CupertinoSlidingSegmentedControl, CupertinoSwitch,
};
use bevy_ui_cupertino::foundations::colors::{
    CupertinoBrightness, CupertinoColors, CupertinoDynamicColor,
};
use bevy_ui_cupertino::foundations::icons::CupertinoIcon;
use bevy_ui_cupertino::foundations::theme::{
    CupertinoBgColor, CupertinoTextColor, CupertinoTextDirection, CupertinoThemeData,
};

use bevy::ecs::component::Component;
use bevy::ui::{BorderRadius, Overflow};

/// Builds the Cupertino theme that mirrors the gallery's shared theme state.
///
/// The control bar toggles one [`Md3Theme`]; the Cupertino catalog follows its
/// appearance, high-contrast flag, reduced-motion preference, text scale, and
/// writing direction.
#[must_use]
fn cupertino_theme(theme: &Md3Theme) -> CupertinoThemeData {
    let mut cupertino = CupertinoThemeData::default().with_text_scale(theme.effective_text_scale());
    cupertino = cupertino.with_brightness(if theme.is_dark() {
        CupertinoBrightness::Dark
    } else {
        CupertinoBrightness::Light
    });
    cupertino.high_contrast = matches!(theme.effective_contrast(), ContrastLevel::High);
    cupertino.reduced_motion = theme.reduced_motion;
    cupertino.direction = if theme.direction.is_rtl() {
        CupertinoTextDirection::Rtl
    } else {
        CupertinoTextDirection::Ltr
    };
    cupertino
}

/// Mirrors the gallery theme into the [`CupertinoThemeData`] resource.
///
/// The Cupertino systems (switch/slider drag direction, scrollbars, sheets,
/// expansion tiles, activity indicators) read the resource, so this keeps them
/// in sync with the shared control bar even when the preview subtree is not
/// rebuilt (for example on an RTL toggle).
pub(crate) fn sync_cupertino_theme(
    theme: Res<Md3Theme>,
    mut cupertino: ResMut<CupertinoThemeData>,
) {
    if !theme.is_changed() {
        return;
    }
    *cupertino = cupertino_theme(&theme);
}

/// Spawns the eight Cupertino showcase sections into the gallery grid.
pub(super) fn spawn_cupertino_sections(commands: &mut Commands, grid: Entity, theme: &Md3Theme) {
    let cupertino = cupertino_theme(theme);
    spawn_buttons_section(commands, grid, theme, &cupertino);
    spawn_selection_section(commands, grid, theme, &cupertino);
    spawn_navigation_section(commands, grid, theme, &cupertino);
    spawn_lists_section(commands, grid, theme, &cupertino);
    spawn_dialogs_section(commands, grid, theme, &cupertino);
    spawn_pickers_section(commands, grid, theme, &cupertino);
    spawn_text_inputs_section(commands, grid, theme, &cupertino);
    spawn_feedback_section(commands, grid, theme, &cupertino);
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// Builds the full-width, gap-free body column for a Cupertino section.
///
/// It is full-width and gap-free: `flex_direction: Column` with no row gap,
/// unlike the shared `spawn_column` whose 10 dp gap would drift every band.
/// It also carries the section's tuned top/bottom padding.
///
/// The eight Cupertino sections differ only in those paddings (tops
/// 5/5/3/3/5/5/5/5 dp, bottom always 0), so the per-section values are passed
/// in and the node shape lives here once.
pub(super) fn spawn_cupertino_body(
    commands: &mut Commands,
    parent: Entity,
    top_dp: f32,
    bottom_dp: f32,
) -> Entity {
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect {
                    top: Val::Px(top_dp),
                    bottom: Val::Px(bottom_dp),
                    ..default()
                },
                ..default()
            },
            ChildOf(parent),
        ))
        .id()
}

/// Caption line above a Cupertino demo group (Flutter's `_CupertinoCaption`).
///
/// This is intentionally *not* `shared::spawn_caption`: that helper is typed
/// on `Md3Theme` (Material `OnSurfaceVariant` token, scaled-sp sizing),
/// while Cupertino captions are typed on `CupertinoThemeData`
/// (`SECONDARY_LABEL`, dp sizing) and carry a padded holder node. The local
/// helper is the shared Cupertino equivalent.
pub(super) fn spawn_cupertino_caption(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
    text: &str,
) {
    spawn_cupertino_caption_with_bottom_padding(commands, parent, theme, text, 6.0);
}

/// Spawns a caption line with an explicit bottom padding.
///
/// Flutter's `_Section` column stretches its children (`main.dart:2052`), so
/// the caption `Text` spans the full section width at 13 px tall (11 pt
/// Inter). The holder is therefore a column (the stretch cross-axis makes the
/// label fill the width instead of shrink-wrapping in the default row
/// direction) and the label carries an absolute 13 px line height instead of
/// Bevy's natural 14 px line box.
///
/// The holder's bottom padding is `bottom_dp + 1` so the caption block height
/// stays exactly what the tuned sections measured before (callers passing
/// 5 dp get Flutter's true 31 dp block: 12 + 13 + 6); only the text rect
/// itself changes.
pub(super) fn spawn_cupertino_caption_with_bottom_padding(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
    text: &str,
    bottom_dp: f32,
) {
    let holder = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect {
                    top: Val::Px(12.0),
                    bottom: Val::Px(bottom_dp + 1.0),
                    ..default()
                },
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let label = spawn_label(
        commands,
        holder,
        theme,
        text,
        11.0,
        CupertinoColors::SECONDARY_LABEL,
    );
    let font_px = theme.scaled_font_size(11.0);
    commands
        .entity(label)
        .insert(LineHeight::Px(font_px * 13.0 / 11.0));
}

/// Spawns a themed Cupertino text label and returns its entity.
///
/// Mirrors the Flutter gallery's `_cupertinoTextStyle`
/// (`CupertinoTheme.of(context).textTheme.textStyle`, 17 pt with `-0.41`
/// tracking, `cupertino/text_theme.dart:19-27`): call sites override only
/// the size, so the theme style's tracking rides along at every size.
pub(super) fn spawn_label(
    commands: &mut Commands,
    parent: Entity,
    theme: &CupertinoThemeData,
    content: impl Into<String>,
    size_dp: f32,
    color: CupertinoDynamicColor,
) -> Entity {
    commands
        .spawn((
            Text::new(content),
            TextFont {
                font_size: FontSize::Px(theme.scaled_font_size(size_dp)),
                ..default()
            },
            TextColor(theme.resolved_color(&color)),
            CupertinoTextColor(color),
            LetterSpacing::Px(theme.text_theme.text.letter_spacing),
            ChildOf(parent),
        ))
        .id()
}

/// Spawns a fixed-height frame that hosts an inline preview of a widget which
/// normally fills the screen (dialogs, sheets, toolbars).
///
/// Absolute-positioned children are laid out against this frame, which is the
/// `bevy_ui` equivalent of Flutter's `_CupertinoPreviewFrame` narrowing
/// `MediaQuery.size`.
pub(super) fn spawn_cupertino_preview_frame(
    commands: &mut Commands,
    parent: Entity,
    height: f32,
) -> Entity {
    let mut frame = Container::new().w_full().h_px(height).rounded(12.0);
    frame.style_mut().overflow = Overflow::clip();
    frame.spawn_into(commands, Some(parent))
}

/// Marker for the live tap counter under the button row.
#[derive(Component, Default)]
struct CupertinoTapCount(u32);

/// Marker for the continuous-slider percentage label.
#[derive(Component)]
struct CupertinoSliderValue;

/// Increments the tap counter whenever a Cupertino button activates.
fn on_cupertino_button_tap(
    _activated: On<CupertinoActivated>,
    mut counters: Query<(&mut CupertinoTapCount, &mut Text)>,
) {
    for (mut count, mut text) in &mut counters {
        count.0 = count.0.saturating_add(1);
        text.0 = format!("Taps: {}", count.0);
    }
}

/// Mirrors the continuous slider value into its percentage label.
fn on_continuous_slider_changed(
    changed: On<CupertinoSliderChanged>,
    mut labels: Query<&mut Text, With<CupertinoSliderValue>>,
) {
    let percent = (changed.value * 100.0).round();
    for mut text in &mut labels {
        text.0 = format!("{percent} %");
    }
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

/// Spawns the Cupertino buttons, tap counter and context menu section.
fn spawn_buttons_section(
    commands: &mut Commands,
    grid: Entity,
    theme: &Md3Theme,
    cupertino: &CupertinoThemeData,
) {
    let section = spawn_section(commands, grid, "Cupertino Buttons", theme);
    // Flutter's buttons section is a plain `Column` without gaps: the button
    // wrap, the tap counter, the caption and the context menu sit directly on
    // top of each other, and the caption brings its own 12 dp top / 6 dp bottom
    // padding. The shared `spawn_column` adds a 10 dp row gap before every
    // child, which pushed each following band 10 dp further down than the
    // reference.
    // The 5 dp top inset compensates the section title's line box: Flutter
    // merges the 20 sp title with the Material body style (height 1.43), so
    // its title line is ~29 dp tall while the Bevy title line is ~24 dp.
    let body = spawn_cupertino_body(commands, section, 5.0, 0.0);

    let row = spawn_row(commands, body);
    let plain = CupertinoButton::new("Plain").spawn(commands, row, cupertino);
    commands.entity(plain).insert(ParityKey("cupertino.button"));
    let _ = CupertinoButton::tinted("Tinted").spawn(commands, row, cupertino);
    let _ = CupertinoButton::filled("Filled").spawn(commands, row, cupertino);
    let _ = CupertinoButton::new("Disabled")
        .disabled(true)
        .spawn(commands, row, cupertino);

    let counter = spawn_label(
        commands,
        body,
        cupertino,
        "Taps: 0",
        12.0,
        CupertinoColors::LABEL,
    );
    commands.entity(counter).insert((
        CupertinoTapCount::default(),
        ParityKey("cupertino.buttonCount"),
    ));
    commands.entity(plain).observe(on_cupertino_button_tap);

    spawn_cupertino_caption(
        commands,
        body,
        cupertino,
        "CupertinoContextMenu · long press",
    );
    let menu = CupertinoContextMenu::new([
        CupertinoContextMenuAction::new("Copy"),
        CupertinoContextMenuAction::new("Delete").destructive(),
    ])
    .preview("Long press")
    .spawn(commands, body, cupertino);
    commands
        .entity(menu)
        .entry::<Node>()
        .and_modify(|mut node| {
            // Flutter's `_Section` column stretches its children, so the
            // context menu's 156 x 84 preview container is tightened to the
            // full section width; only the height stays authored.
            node.width = Val::Percent(100.0);
            node.height = Val::Px(84.0);
            node.align_items = AlignItems::Center;
            node.justify_content = JustifyContent::Center;
            node.border_radius = BorderRadius::all(Val::Px(14.0));
        });
    commands.entity(menu).insert((
        CupertinoBgColor(CupertinoColors::SYSTEM_GREY5),
        BackgroundColor(cupertino.resolved_color(&CupertinoColors::SYSTEM_GREY5)),
    ));
}

// ---------------------------------------------------------------------------
// Selection
// ---------------------------------------------------------------------------

/// Spawns the switch, checkbox, radio, slider and segmented-control section.
fn spawn_selection_section(
    commands: &mut Commands,
    grid: Entity,
    theme: &Md3Theme,
    cupertino: &CupertinoThemeData,
) {
    let section = spawn_section(commands, grid, "Cupertino Selection", theme);
    // Flutter's selection section is a plain `Column` without gaps: every
    // caption brings its own 12 dp top / 6 dp bottom padding. The shared
    // `spawn_column` adds a 10 dp row gap, which would push each widget a full
    // 10 dp further down than the reference for every preceding child.
    // The 5 dp top inset matches the other sections: the section title's
    // bottom margin leaves the first caption 5 dp short of Flutter's
    // (title 29 dp + 12 dp gap), and with true 31 dp caption blocks the
    // +1 px-per-caption drift that used to cancel it is gone, so the
    // inset plus 5 dp caption bottoms land every band on the reference
    // (switch row was 4 dp high, decaying to 2 dp at the slider).
    let body = spawn_cupertino_body(commands, section, 5.0, 0.0);

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoSwitch · on / off / disabled",
        5.0,
    );
    let row = spawn_row(commands, body);
    let switch = CupertinoSwitch::checked().spawn(commands, row, cupertino);
    commands
        .entity(switch)
        .insert(ParityKey("cupertino.switch"));
    let _ = CupertinoSwitch::new(false).spawn(commands, row, cupertino);
    let _ = CupertinoSwitch::checked()
        .disabled()
        .spawn(commands, row, cupertino);

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoCheckbox / CupertinoRadio",
        5.0,
    );
    let row = spawn_row(commands, body);
    // 44 dp tap target like the Flutter baselines: the recorder's
    // test platform gives `CupertinoCheckbox` the 44 dp minimum
    // interactive dimension (`checkbox.dart` `effectiveSize`), while
    // the desktop default here is the 14 dp visual size. The visual
    // box stays 14 dp either way; only the row height follows.
    let _ = CupertinoCheckbox::checked()
        .tap_target_size(44.0)
        .spawn(commands, row, cupertino);
    let _ = CupertinoCheckbox::indeterminate()
        .tap_target_size(44.0)
        .spawn(commands, row, cupertino);
    let _ = CupertinoCheckbox::checked()
        .tap_target_size(44.0)
        .disabled()
        .spawn(commands, row, cupertino);
    // Flutter nests the two radios in their own `Row(spacing: 4)` inside the
    // RadioGroup; the outer row keeps its 12 dp spacing.
    let radios = commands
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(4.0),
                ..default()
            },
            ChildOf(row),
        ))
        .id();
    let _ = CupertinoRadio::new(0)
        .selected(true)
        .spawn(commands, radios, cupertino);
    let _ = CupertinoRadio::new(1).spawn(commands, radios, cupertino);

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoSlider · continuous",
        5.0,
    );
    let slider = CupertinoSlider::new(0.4).spawn(commands, body, cupertino);
    commands
        .entity(slider)
        .insert(ParityKey("cupertino.slider"))
        .observe(on_continuous_slider_changed);
    let value = spawn_label(
        commands,
        body,
        cupertino,
        "40 %",
        12.0,
        CupertinoColors::LABEL,
    );
    commands
        .entity(value)
        .insert((CupertinoSliderValue, ParityKey("cupertino.sliderValue")));

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoSlider · divisions 5",
        5.0,
    );
    let _ = CupertinoSlider::new(3.0)
        .range(0.0, 5.0)
        .divisions(5)
        .spawn(commands, body, cupertino);

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoSegmentedControl",
        5.0,
    );
    let _ = CupertinoSegmentedControl::new([(0_u32, "One"), (1, "Two"), (2, "Three")], Some(0))
        .spawn(commands, body, cupertino);

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoSlidingSegmentedControl",
        5.0,
    );
    let sliding = CupertinoSlidingSegmentedControl::new([(0_u32, "Home"), (1, "Map"), (2, "Plan")], Some(0))
            // Flutter's thumb is as tall as its segment child: the 32 dp
            // outer height (`_kHorizontalItemPadding` vertical 2 dp around
            // the 28 dp child) leaves a 28 dp thumb. The crate insets its
            // thumb by 1 dp top/bottom (`_kThumbInsets`) from the height it
            // is given, so 30 dp here paints the same 28 dp thumb.
            .height(30.0)
            .spawn(commands, body, cupertino);
    commands
        .entity(sliding)
        .insert(ParityKey("cupertino.slidingSegmented"));

    spawn_cupertino_caption_with_bottom_padding(
        commands,
        body,
        cupertino,
        "CupertinoMenuAnchor",
        5.0,
    );
    // Flutter's `CupertinoMenuAnchor` takes an arbitrary trigger child
    // (usually a button) plus `CupertinoMenuItem`s; the crate widget owns
    // both, so the demo is a labelled trigger opening three items. The
    // labels are unique across the gallery so the `ParityKey` lookup can target
    // the trigger and items by text.
    let menu = CupertinoMenuAnchor::new("Menu Anchor")
        .item("Archive")
        .item("Duplicate")
        .item("Flag")
        .spawn(commands, body, cupertino);
    commands
        .entity(menu)
        .insert(ParityKey("cupertino.menuAnchor"));
}

// ---------------------------------------------------------------------------
// Navigation
// ---------------------------------------------------------------------------

/// Spawns the nav bar, sliver nav bar, tab bar and page scaffold section.
fn spawn_navigation_section(
    commands: &mut Commands,
    grid: Entity,
    theme: &Md3Theme,
    cupertino: &CupertinoThemeData,
) {
    let section = spawn_section(commands, grid, "Cupertino Navigation", theme);
    // Flutter's `_Section` is a plain `Column` without gaps: the captions
    // carry their own 12 dp top / 6 dp bottom padding, so the shared
    // `spawn_column`'s 10 dp row gap is dropped here (same pattern as the
    // buttons/selection/lists sections). The 3 dp top inset centres the
    // band error: the Bevy title line is ~24 dp against Flutter's ~29 dp,
    // while each Bevy caption line box is 1 dp taller (32 dp vs 31 dp), so
    // a full 5 dp inset would push the later bands out by up to 4 px.
    let body = spawn_cupertino_body(commands, section, 3.0, 0.0);

    // Spawns a standalone nav-bar icon for a leading/trailing slot: a square
    // `box_dp` node with the glyph centred at `font_dp`, mirroring Flutter's
    // bare `Icon` slots and its icon-only small buttons.
    /// Spawns a square `box_dp` icon slot with the glyph centred at `font_dp`.
    fn spawn_nav_icon(
        commands: &mut Commands,
        parent: Entity,
        icon: CupertinoIcon,
        box_dp: f32,
        font_dp: f32,
        theme: &CupertinoThemeData,
    ) -> Entity {
        commands
            .spawn((
                bevy_ui_cupertino::foundations::icons::CupertinoIconGlyph(icon),
                Text::new(icon.glyph()),
                TextFont {
                    font_size: FontSize::Px(font_dp),
                    ..default()
                },
                TextColor(theme.resolved_color(&theme.primary_color)),
                bevy_ui_cupertino::foundations::theme::CupertinoIconColor(theme.primary_color),
                Node {
                    width: Val::Px(box_dp),
                    height: Val::Px(box_dp),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                ChildOf(parent),
            ))
            .id()
    }

    spawn_cupertino_caption(commands, body, cupertino, "CupertinoNavigationBar");
    // Flutter leads with a small icon-only button (28 dp box, back glyph at
    // the small action size * 1.2) and trails with the ellipsis in the same
    // kind of button, rather than the implied 30 pt back chevron.
    let back = spawn_nav_icon(
        commands,
        body,
        CupertinoIcon::ChevronBack,
        28.0,
        15.6,
        cupertino,
    );
    let more = spawn_nav_icon(commands, body, CupertinoIcon::More, 28.0, 15.6, cupertino);
    let _ = CupertinoNavigationBar::new("Settings")
        .leading(back)
        .trailing(more)
        .spawn(commands, body, cupertino);

    spawn_cupertino_caption(commands, body, cupertino, "CupertinoSliverNavigationBar");
    // Flutter frames the sliver bar in a 200 dp scroll view with the message
    // list under it. The capture viewport is landscape, where Flutter
    // collapses the large title into the middle slot (44 dp), so the demo
    // uses the collapsed variant with plain leading/trailing icons (32 dp
    // icon theme) and eight 32 dp message rows clipped by the frame.
    let frame = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(200.0),
                flex_direction: FlexDirection::Column,
                overflow: Overflow::clip(),
                ..default()
            },
            ChildOf(body),
        ))
        .id();
    let person = spawn_nav_icon(
        commands,
        frame,
        CupertinoIcon::Person,
        32.0,
        32.0,
        cupertino,
    );
    let add = spawn_nav_icon(commands, frame, CupertinoIcon::Plus, 32.0, 32.0, cupertino);
    let sliver = CupertinoSliverNavigationBar::new("Inbox")
        .collapsed()
        .leading(person)
        .trailing(add)
        .spawn(commands, frame, cupertino);
    commands
        .entity(sliver)
        .entry::<Node>()
        .and_modify(|mut node| {
            node.flex_shrink = 0.0;
        });
    for index in 1..=8 {
        let row = commands
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(32.0),
                    flex_shrink: 0.0,
                    align_items: AlignItems::Center,
                    padding: UiRect {
                        left: Val::Px(16.0),
                        right: Val::Px(16.0),
                        ..default()
                    },
                    ..default()
                },
                ChildOf(frame),
            ))
            .id();
        let _ = spawn_label(
            commands,
            row,
            cupertino,
            format!("Message {index}"),
            14.0,
            CupertinoColors::LABEL,
        );
    }

    spawn_cupertino_caption(commands, body, cupertino, "CupertinoTabBar");
    let _ = CupertinoTabBar::new([
        CupertinoTabItem::new(CupertinoIcon::Home, "Home"),
        CupertinoTabItem::new(CupertinoIcon::Map, "Map"),
        CupertinoTabItem::new(CupertinoIcon::Settings, "Settings"),
    ])
    .spawn(commands, body, cupertino);

    spawn_cupertino_caption(commands, body, cupertino, "CupertinoPageScaffold");
    let page = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(150.0),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            ChildOf(body),
        ))
        .id();
    // Flutter centres the body text in the scaffold's content area, and its
    // bar implies no back button in this context.
    let centered = commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            ChildOf(page),
        ))
        .id();
    let _ = spawn_label(
        commands,
        centered,
        cupertino,
        "Body content",
        17.0,
        CupertinoColors::LABEL,
    );
    let _ = CupertinoPageScaffold::new()
        .navigation_bar(CupertinoNavigationBar::new("Scaffold").back_button(false))
        .child(centered)
        .spawn(commands, page, cupertino);
}

// ---------------------------------------------------------------------------
// Lists
// ---------------------------------------------------------------------------
