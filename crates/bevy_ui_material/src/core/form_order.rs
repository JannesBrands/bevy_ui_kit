//! Monotonic spawn order of Material Design 3 form fields
//! (found-text-input WP-29-1/TXT-09 rest).
//!
//! Flutter's `FormState._validate` walks `_fields` in registration
//! (form/widget) order and announces only the first error
//! (`widgets/form.dart:395-431`). The ECS form syncs resolve that order
//! through a stable spawn ordinal rather than entity indices, which can
//! be reused after despawns.

#![allow(
    clippy::redundant_pub_crate,
    reason = "crate-private order helper lives in a crate-private submodule of the public core module"
)]

use bevy::ecs::component::Component;
use std::sync::atomic::{AtomicU64, Ordering};

/// Stable spawn ordinal assigned to a Material form-field root.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Md3FormFieldOrder(pub(crate) u64);

static NEXT_FORM_FIELD_ORDER: AtomicU64 = AtomicU64::new(0);

/// Allocates the next form-field spawn ordinal.
pub(crate) fn next_form_field_order() -> Md3FormFieldOrder {
    Md3FormFieldOrder(NEXT_FORM_FIELD_ORDER.fetch_add(1, Ordering::Relaxed))
}
