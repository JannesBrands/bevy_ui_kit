# Md3NavigationBar

`Md3NavigationBar` is the compact bottom navigation surface for Material Design 3. Use it for a small set of top-level destinations at the bottom of the screen.

## Usage

Create destinations as `Md3NavigationDestination::new(id, label, icon)` values. Use `3` to `5` destinations.

Pass them to `Md3NavigationBar::new(vec![...])`. Configure the bar. Then call `.spawn(parent, theme)`.

Destination options are `.selected_icon(...)`, `.with_badge("3")`, `.tooltip(...)`, `.disabled(true)`, and `.custom(entity)`.

## Options

| Method | Effect |
| --- | --- |
| `.selected_index(...)` | Sets the selected destination index. |
| `.labels(bool)` | Shows or hides labels. |
| `.label_behavior(Md3NavigationLabelBehavior::AlwaysShow)` | Always shows labels. This is the default rule. |
| `.label_behavior(Md3NavigationLabelBehavior::AlwaysHide)` | Always hides labels. |
| `.label_behavior(Md3NavigationLabelBehavior::OnlyShowSelected)` | Shows the label on the selected destination only. |
| `.background(token)` | Sets the background token. |
| `.indicator(token)` | Sets the indicator token. |
| `.height_dp(dp)` | Sets the height. |
| `.label_style(TypeScaleToken)` | Sets the label text style. |
| `.theme_data(...)` | Overrides theming for this bar. |
| Safe-area options | Handle the bottom safe area. |
| `.action(bundle)` | Sets the action bundle. |

## Behaviour

- The default bar is `80 dp` tall. Its background is `surfaceContainer`. Its active pill is `secondaryContainer`. Its labels use `labelMedium`.
- Badges format counts through `format_badge_text`. Zero hides the badge. Above `99` becomes `99+`. Text truncates to four characters.
- Activating an enabled destination selects it in `Md3NavigationState`. It mirrors `Md3Selected` and accessibility selection on siblings. It triggers `Md3SelectionChanged` on the bar.
- Disabled destinations dim to `38 %`. They ignore activation.
- The label slot stays reserved in every label behaviour. Height never jumps.
- Bottom safe-area handling grows the bar above its base height. It adds padding.
- The demo shows a `3`-destination bar, a `5`-destination bar with badges and a disabled `Reports` destination, a labels-hidden bar, and an only-selected-label bar.
- Select destinations to move the active pill. Read the bar caption plus selected index in the status pill. Confirm `Reports` stays dimmed and inert.

## Accessibility

- The bar exposes a labelled `TabList` semantic role.
- Activation mirrors accessibility selection on siblings.

## Limitations

- Destination counts outside `3`–`5` assert in debug builds. Release clamps selection.
- Custom destination widgets own their layout. They must ignore picking at their root.
- The bar rests shadow-free unless themed elevation opts in.

## Interactive demo

<iframe src="../../demo/material/?sample=material-md3navigationbar" title="Md3NavigationBar interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/material/?sample=material-md3navigationbar)

## Try it

- Compare the `3`-destination bar, the `5`-destination bar with badges, the labels-hidden bar, and the only-selected-label bar.
- Select destinations. Watch the active pill move. Read the bar caption plus selected index in the status pill.
- Confirm `Reports` stays dimmed and inert.

## Minimal example

```rust
use bevy::prelude::*;
use bevy_ui_material::components::navigation::{
    Md3NavigationBar, Md3NavigationDestination,
};
use bevy_ui_material::{Md3IconId, Md3Theme};

fn spawn_nav_bar(parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) {
    Md3NavigationBar::new(vec![
        Md3NavigationDestination::new(0, "Documents", Md3IconId::Home),
        Md3NavigationDestination::new(1, "Planning", Md3IconId::CalendarToday).with_badge("3"),
        Md3NavigationDestination::new(2, "Settings", Md3IconId::Settings),
    ])
    .selected_index(0)
    .spawn(parent, theme);
}
```
