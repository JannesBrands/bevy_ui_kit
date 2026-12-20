//! Serde roundtrip tests for the foundation token types carrying
//! `#[derive(Serialize, Deserialize)]` under the default `serde`
//! feature (28 derive sites across the `foundations/**` modules).
//!
//! Gated on the crate `serde` feature by the `#[cfg]` on this module
//! in `foundations_and_contrast.rs`, so the default-feature test run
//! covers them without `--all-features`.

use serde::Serialize;
use serde::de::DeserializeOwned;

use bevy_ui_material::foundations::breakpoints::{
    Breakpoint, DisplayFeature, DisplayFeatureState, DisplayFeatureType, DisplayRect,
    HeightBreakpoint, Md3ViewportContext, SafeAreaInsets,
};
use bevy_ui_material::foundations::color::{ContrastLevel, SchemeVariant, SemanticToken};
use bevy_ui_material::foundations::elevation::{ElevationLevel, ThemeElevation};
use bevy_ui_material::foundations::hct::{HctColor, TonalPalette};
use bevy_ui_material::foundations::motion::{
    DurationToken, EasingToken, MotionTokens, SpringPreset,
};
use bevy_ui_material::foundations::shape::{MorphShapeId, ShapeSpec, ShapeToken, ThemeShape};
use bevy_ui_material::foundations::theme::{
    LayoutDirection, ResolvedTheme, ThemeBackgroundColor, ThemeBorderColor, ThemeContext,
    ThemeIconColor, ThemeMode, ThemeTextColor,
};
use bevy_ui_material::foundations::typography::TypeScaleToken;

/// Serializes `value` to JSON and back, asserting exact equality.
fn roundtrip<T>(value: T)
where
    T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let json = serde_json::to_string(&value).expect("value serializes");
    let decoded: T = serde_json::from_str(&json).expect("value deserializes");
    assert_eq!(decoded, value, "roundtrip via {json}");
}

#[test]
fn breakpoints_roundtrip() {
    roundtrip(Breakpoint::Medium);
    roundtrip(HeightBreakpoint::Expanded);
    roundtrip(SafeAreaInsets::new(1.0, 2.0, 3.0, 4.0));
    roundtrip(Md3ViewportContext::new(1000.0, 500.0).with_safe_area(SafeAreaInsets::uniform(8.0)));
    roundtrip(
        Md3ViewportContext::new(1000.0, 500.0)
            .with_view_insets(SafeAreaInsets::new(0.0, 0.0, 300.0, 0.0)),
    );
    // WP-24-10/ADAPT-03: display features (bounds + type + posture)
    // roundtrip through the foundation serde derives.
    roundtrip(
        Md3ViewportContext::new(1600.0, 900.0).with_display_features(vec![DisplayFeature::new(
            DisplayRect::new(790.0, 0.0, 810.0, 900.0),
            DisplayFeatureType::Hinge,
            DisplayFeatureState::PostureHalfOpened,
        )]),
    );
}

#[test]
fn viewport_context_without_display_features_deserializes_to_empty() {
    // Payloads written before `display_features` existed (WP-24-10)
    // keep loading: the field carries `#[serde(default)]`.
    let legacy = r#"{"width_dp":1600.0,"height_dp":900.0,"device_pixel_ratio":1.0,"safe_area":{"top":0.0,"right":0.0,"bottom":0.0,"left":0.0},"view_insets":{"top":0.0,"right":0.0,"bottom":0.0,"left":0.0},"view_padding":{"top":0.0,"right":0.0,"bottom":0.0,"left":0.0},"system_gesture_insets":{"top":0.0,"right":0.0,"bottom":0.0,"left":0.0}}"#;
    let decoded: Md3ViewportContext =
        serde_json::from_str(legacy).expect("legacy payload deserializes");
    assert_eq!(decoded.display_features, Vec::new());
    assert_eq!(decoded.width_breakpoint(), Breakpoint::ExtraLarge);
    assert_eq!(
        decoded.effective_width_breakpoint(),
        Breakpoint::ExtraLarge,
        "no features: the usable width is the window width"
    );
}

#[test]
fn viewport_context_without_view_insets_deserializes_to_zero() {
    // Payloads written before `view_insets` existed must keep loading:
    // the field carries `#[serde(default)]` (zero insets).
    let legacy = r#"{"width_dp":400.0,"height_dp":800.0,"width_breakpoint":"Compact","height_breakpoint":"Medium","safe_area":{"top":0.0,"right":0.0,"bottom":24.0,"left":0.0}}"#;
    let decoded: Md3ViewportContext =
        serde_json::from_str(legacy).expect("legacy payload deserializes");
    assert_eq!(decoded.safe_area.bottom, 24.0);
    assert!(decoded.view_insets.is_zero());
    // The derived classes recompute from the stored dimensions
    // (400 dp is Compact, 800 dp is Medium height) — WP-10 removed
    // the stored copies.
    assert_eq!(decoded.width_breakpoint(), Breakpoint::Compact);
    assert_eq!(decoded.height_breakpoint(), HeightBreakpoint::Medium);
    assert_eq!(decoded.scale_factor(), 1.0);
}

#[test]
fn viewport_context_legacy_derived_entries_are_ignored() {
    // WP-10/A15 migration: pre-cleanup payloads carry stored
    // `width_breakpoint`/`height_breakpoint`/`orientation`/
    // `scale_factor` entries that may be stale (or, for the old
    // duplicate pixel-ratio field, silently meaningless). Loading
    // ignores them and derives every value from
    // `width_dp`/`height_dp`/`device_pixel_ratio`.
    let legacy = r#"{"width_dp":1000.0,"height_dp":300.0,"width_breakpoint":"Compact","height_breakpoint":"Expanded","orientation":"Portrait","device_pixel_ratio":2.0,"scale_factor":9.0,"safe_area":{"top":0.0,"right":0.0,"bottom":24.0,"left":0.0}}"#;
    let decoded: Md3ViewportContext =
        serde_json::from_str(legacy).expect("legacy payload deserializes");
    assert_eq!(decoded.width_breakpoint(), Breakpoint::Expanded);
    assert_eq!(decoded.height_breakpoint(), HeightBreakpoint::Compact);
    assert!(decoded.is_landscape());
    // `device_pixel_ratio` is the single stored ratio; the stale
    // duplicate `scale_factor` entry does not leak through.
    assert_eq!(decoded.scale_factor(), 2.0);

    // A payload carrying only the legacy duplicate ratio (written
    // by a host that direct-wrote the old field) loads with the
    // default ratio instead of resurrecting the ignored entry.
    let ratio_only = r#"{"width_dp":1000.0,"height_dp":300.0,"scale_factor":3.0,"safe_area":{"top":0.0,"right":0.0,"bottom":0.0,"left":0.0}}"#;
    let decoded: Md3ViewportContext =
        serde_json::from_str(ratio_only).expect("legacy payload deserializes");
    assert_eq!(decoded.scale_factor(), 1.0);
}

#[test]
fn colour_tokens_roundtrip() {
    roundtrip(SchemeVariant::Vibrant);
    roundtrip(SemanticToken::PrimaryContainer);
    roundtrip(ContrastLevel::High);
    roundtrip(HctColor::new(120.0, 40.0, 50.0));
    roundtrip(TonalPalette::new(200.0, 30.0));
}

#[test]
fn elevation_and_shape_tokens_roundtrip() {
    roundtrip(ElevationLevel::Level3);
    roundtrip(ThemeElevation::new(ElevationLevel::Level2));
    roundtrip(ShapeToken::Medium);
    roundtrip(ShapeSpec::corners([1.0, 2.0, 3.0, 4.0]));
    roundtrip(MorphShapeId::Burst);
    roundtrip(ThemeShape(ShapeSpec::symmetrical(8.0)));
}

#[test]
fn motion_tokens_roundtrip() {
    roundtrip(EasingToken::Standard);
    roundtrip(EasingToken::EmphasizedCubic);
    roundtrip(DurationToken::Medium2);
    roundtrip(SpringPreset::DefaultSpatial);
    roundtrip(MotionTokens::new());
}

#[test]
fn theme_tokens_roundtrip() {
    roundtrip(ThemeMode::Dark);
    roundtrip(ResolvedTheme::Light);
    roundtrip(LayoutDirection::Rtl);
    roundtrip(ThemeContext::Dialog);
    roundtrip(ThemeBackgroundColor::new(SemanticToken::Surface));
    roundtrip(ThemeBorderColor::new(SemanticToken::OutlineVariant));
    roundtrip(ThemeTextColor::new(SemanticToken::OnSurface));
    roundtrip(ThemeIconColor::new(SemanticToken::Primary));
}

#[test]
fn typography_tokens_roundtrip() {
    roundtrip(TypeScaleToken::BodyMedium);
}
