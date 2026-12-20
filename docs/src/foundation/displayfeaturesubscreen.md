# DisplayFeatureSubScreen

`DisplayFeatureSubScreen` positions its children within the display sub-screen closest to an anchor point while avoiding features that split the screen, equivalent to Flutter's widget of the same name. Display features are described by `DisplayFeature`, which pairs a `DisplayRect` in logical view coordinates with `DisplayFeatureType` (`Unknown`, `Fold`, `Hinge`, or `Cutout`) and `DisplayFeatureState` (`Unknown`, `PostureFlat`, or `PostureHalfOpened`). A display feature splits the view when its bounds have a positive shortest side, and a half-opened fold splits even at zero area; hinges and cutouts are the physically obstructing types while folds are not. `DisplayFeature::new(bounds, feature_type, state)` sanitizes bounds and forces cutouts to `Unknown` posture. Bevy and winit report no hardware features, so values are host-fed through `MediaQueryData::display_features`.

Construct the wrapper with `DisplayFeatureSubScreen::new()` and add children normally. Set the selection anchor with `.anchor_point(Vec2)` or `.anchor_point_opt(Option<Vec2>)`; a point inside a sub-screen chooses it, otherwise the closest edge wins, and the point is capped into the view size at resolve time. `.rtl_fallback(bool)` controls whether a missing anchor falls back to the top-right sub-screen instead of the top-left. The builder spawns a wrapper whose padding is the offset of the chosen sub-screen plus any author padding, and it carries a `MediaQueryDataComponent` containing `MediaQueryData::remove_display_features` applied with the sub-screen size, so nested safe areas and media lookups see the shrunk pane.

With no splitting features, the wrapper is a passthrough with zero padding and the source media query unchanged. The resolve and apply systems recompute padding and media data live whenever the resource, ancestor pane, feature layout, or posture changes, repadding in place without respawning children. Direction-sensitive fallback for an absent anchor is explicit rather than inferred from a directionality walk. Coordinates are logical pixels.

## Interactive demo

<iframe src="../../demo/foundation/?sample=foundation-displayfeaturesubscreen" title="DisplayFeatureSubScreen interactive demo" loading="lazy" style="width:100%;height:640px;border:1px solid #3a3f4b;border-radius:8px" allowfullscreen></iframe>

[Open demo in a new tab](../../demo/foundation/?sample=foundation-displayfeaturesubscreen)

## Try it

Click **Toggle anchor pane** to switch the `DisplayFeatureSubScreen` anchor between the left (24, 30) and right (310, 30) panes of the fixed 336×150 stage, and watch the Pane content jump to the chosen sub-screen. The stage carries one flat `Fold` strip with fixed bounds (a 4 px vertical split); there are no feature-type, rotation, posture, drag-anchor, or feature-toggle controls.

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
