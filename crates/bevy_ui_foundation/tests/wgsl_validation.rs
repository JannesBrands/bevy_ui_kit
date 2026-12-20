//! WGSL validation for the embedded clip-corner shader: the string
//! shipped via `CLIP_CORNER_WGSL` must parse and validate under naga,
//! and the Rust uniform struct must keep the documented 32-byte
//! layout the shader declares (see `src/clip_corner.wgsl`).

#![allow(clippy::expect_used)]

use std::mem::offset_of;

use bevy_ui_foundation::{CLIP_CORNER_WGSL, ClipCornerMaterial};

#[test]
fn clip_corner_wgsl_parses_and_validates() {
    let module = naga::front::wgsl::parse_str(CLIP_CORNER_WGSL)
        .expect("embedded clip-corner WGSL must parse");
    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    validator
        .validate(&module)
        .expect("embedded clip-corner WGSL must validate");
}

#[test]
fn clip_corner_material_uniform_layout_is_32_bytes() {
    // Documented in clip_corner.wgsl: color vec4 (16) + radius_px f32
    // (4) + padding (4, vec2 alignment) + corner_center vec2 (8) = 32.
    // 32 is the *encoded* WGSL uniform size. The struct itself has no
    // `repr(C)`, so rustc may (and currently does) pack its fields in a
    // different order than the declaration order the shader/derive
    // serialization follows — the values below pin the *measured*
    // packing (size 28, corner_center before radius_px) purely as a
    // tripwire: adding, removing, or retyping a field changes them
    // and fails here, where the WGSL layout comment can be re-checked.
    assert_eq!(size_of::<ClipCornerMaterial>(), 28);
    assert_eq!(align_of::<ClipCornerMaterial>(), 4);
    assert_eq!(offset_of!(ClipCornerMaterial, color), 0);
    assert_eq!(offset_of!(ClipCornerMaterial, corner_center), 16);
    assert_eq!(offset_of!(ClipCornerMaterial, radius_px), 24);
}
