//! Material Design 3 containment surfaces: cards, dividers, and dialogs.
//!
//! Cards group related content on a raised or outlined surface. Dividers
//! separate content with a hairline in the `SemanticToken::OutlineVariant`
//! role. Dialogs present a modal decision surface above a scrim that blocks
//! pointer input from reaching the application behind it.

mod card;
mod dialog;
mod dialog_actions;
mod dialog_route;
mod dialog_sections;
mod dialog_surface;
mod dialog_viewport;
mod divider;
mod scrim;
mod shape_sync;
mod simple_dialog;

pub use dialog_viewport::Md3DialogAlignment;
pub(crate) use dialog_viewport::sync_md3_dialog_viewport_system;
pub use shape_sync::{
    sync_card_disabled_system, sync_card_theme_bindings_system, sync_theme_shape_system,
};

pub use card::{
    CARD_CORNER_RADIUS_DP, Md3Card, Md3CardBorderOverlay, Md3CardClipBehavior, Md3CardVariant,
    md_card,
};
pub use dialog::{
    DIALOG_BASIC_MAX_WIDTH_DP, DIALOG_BASIC_MAX_WIDTH_PERCENT, DIALOG_BASIC_MIN_WIDTH_DP,
    DIALOG_BASIC_WIDTH_DP, DIALOG_CORNER_RADIUS_DP, DIALOG_HORIZONTAL_PADDING_DP,
    DIALOG_INSET_PADDING, Md3Dialog, Md3DialogClipBehavior, Md3DialogKind, Md3DialogOpened,
    Md3DialogSemantics, Md3DialogState, dismiss, md_dialog, open_dialog,
    scaled_dialog_horizontal_padding_dp,
};
pub use dialog_actions::{Md3DialogAction, Md3DialogActionActivated};
pub use dialog_route::{
    Md3DialogCompletion, Md3DialogOutcomeReceiver, Md3DialogRoute, Md3DialogRouteOutcome,
    show_dialog, show_dialog_with_content, show_dialog_with_outcome_and_content,
    show_dialog_with_outcome_channel, show_dialog_with_value, show_dialog_with_value_and_content,
};
pub use divider::{
    DIVIDER_INSET_DP, DIVIDER_THICKNESS_DP, Md3Divider, Md3DividerHairline, Md3DividerInset,
    Md3DividerOrientation, Md3DividerSpec, divider_hairline_thickness_dp,
    sync_md3_divider_hairlines_system,
};
pub use scrim::{DIALOG_BARRIER_ALPHA, MODAL_SCRIM_ALPHA, Md3DialogInsetPadding, Md3ModalScrim};
#[allow(
    unused_imports,
    reason = "re-exported at `containment::surfaces` so the sibling surface modules (dialog/scrim) import the scrim helpers through this facade"
)]
pub(super) use scrim::{
    DIALOG_BARRIER_REVERSED_POINTS, DIALOG_FADE_REVERSED_POINTS, DIALOG_FADE_SECS,
    DIALOG_INSET_ANIMATION_SECS, DIALOG_INSET_CURVE_POINTS, Md3BarrierPressPending, Md3ModalState,
    Md3ScrimFade, Md3SheetScrimSolve, contain_modal_pointer_click, contain_modal_pointer_press,
    md3_dialog_barrier_fade, md3_dialog_fade, md3_dialog_inset_duration_secs,
    md3_dialog_scrim_entry_fade, md3_scrim_padding, md3_scrim_visibility, md3_surface_visibility,
    nearest_modal_scrim, on_md3_scrim_transition_completed, record_md3_barrier_press,
    spawn_modal_scrim, take_md3_barrier_press,
};
pub(crate) use scrim::{
    Md3RouteDisplayFeatureSubScreen, Md3RouteLayout, sync_md3_route_directionality_system,
    sync_md3_scrim_fade_system, sync_md3_scrim_theme_system,
};
pub use simple_dialog::{
    Md3SimpleDialog, Md3SimpleDialogOption, Md3SimpleDialogOptionButton, Md3SimpleDialogSelected,
    SIMPLE_DIALOG_CONTENT_PADDING, SIMPLE_DIALOG_OPTION_PADDING, SIMPLE_DIALOG_TITLE_PADDING,
};
