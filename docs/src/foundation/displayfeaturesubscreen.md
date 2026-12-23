# DisplayFeatureSubScreen

`DisplayFeatureSubScreen` positions its children within the display sub-screen closest to an anchor point. It avoids features that split the screen. It is equivalent to Flutter's widget of the same name.

## Usage

Construct the wrapper with `DisplayFeatureSubScreen::new()`. Add children normally.

Display features are described by `DisplayFeature`. It pairs a `DisplayRect` in logical view coordinates with a `DisplayFeatureType` and a `DisplayFeatureState`.

- `DisplayFeatureType` values are `Unknown`, `Fold`, `Hinge`, and `Cutout`.
- `DisplayFeatureState` values are `Unknown`, `PostureFlat`, and `PostureHalfOpened`.
- `DisplayFeature::new(bounds, feature_type, state)` sanitizes bounds. It forces cutouts to `Unknown` posture.

## Options

| Method | Effect |
| --- | --- |
| `.anchor_point(Vec2)` | Sets the selection anchor point. |
| `.anchor_point_opt(Option<Vec2>)` | Sets the selection anchor point as an optional value. |
| `.rtl_fallback(bool)` | Force or suppress the RTL top-right fallback. Without this call, the ambient direction decides. |

## Behaviour

- A display feature splits the view when its bounds have a positive shortest side. A half-opened fold splits even at zero area.
- Hinges and cutouts are the physically obstructing types. Folds are not.
- A point inside a sub-screen chooses it. Otherwise the closest edge wins.
- The point is capped into the view size at resolve time.
- The builder spawns a wrapper. Its padding is the offset of the chosen sub-screen plus any author padding.
- The wrapper carries a `MediaQueryDataComponent`. It contains `MediaQueryData::remove_display_features` applied with the sub-screen size. Nested safe areas and media lookups see the shrunk pane.
- With no splitting features, the wrapper is a passthrough. It has zero padding. The source media query is unchanged.
- The resolve and apply systems recompute padding and media data live. They run when the resource, ancestor pane, feature layout, or posture changes. They repad in place without respawning children.
- A missing anchor uses the ambient direction. LTR uses the top-left. RTL uses the top-right. The direction is captured at spawn and re-resolved each pass from the nearest runtime direction ancestor. `.rtl_fallback(bool)` is an explicit override.
- Coordinates are logical pixels.

## Limitations

- Bevy and winit report no hardware features. Values are host-fed through `MediaQueryData::display_features`.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-displayfeaturesubscreen" title="DisplayFeatureSubScreen interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-displayfeaturesubscreen)

## Try it

- Click **Toggle anchor pane**. The `DisplayFeatureSubScreen` anchor switches between the left `(24, 30)` and right `(310, 30)` panes of the fixed `336×150` stage.
- Watch the `Pane` content jump to the chosen sub-screen.
- The stage carries one flat `Fold` strip with fixed bounds (a `4 px` vertical split). There are no feature-type, rotation, posture, drag-anchor, or feature-toggle controls.

## Minimal example

```rust
let hinge = DisplayFeature::new(
    DisplayRect::from_ltwh(390.0, 0.0, 20.0, 800.0),
    DisplayFeatureType::Hinge,
    DisplayFeatureState::PostureFlat,
);
let media = MediaQueryData::new(Vec2::new(800.0, 800.0), 2.0)
    .with_display_features(vec![hinge]);
commands.insert_resource(media);

DisplayFeatureSubScreen::new()
    .anchor_point(Vec2::new(200.0, 400.0))
    .child(UiText::new("Placed in the closest sub-screen"))
    .spawn_into(commands, Some(parent));
```
