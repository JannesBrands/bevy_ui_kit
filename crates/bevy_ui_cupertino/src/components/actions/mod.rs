//! Cupertino actions: buttons, context menus, and their activation event.
//!
//! Mirrors Flutter's `cupertino/button.dart`, `context_menu.dart`, and
//! `context_menu_action.dart`:
//!
//! * [`CupertinoButton`] - plain, tinted, and filled `iOS` buttons.
//!
//!   Pointer down fades the whole surface to
//!   [`CupertinoButton::pressed_opacity`] over
//!   [`CUPERTINO_BUTTON_PRESS_FADE_SECS`]. Release restores full
//!   opacity over [`CUPERTINO_BUTTON_RELEASE_FADE_SECS`].
//!
//!   Dragging away or a pointer cancel abandons the activation.
//!   Pointer, keyboard, and semantic activation all emit
//!   [`CupertinoActivated`] through the single foundation
//!   `GestureActivated` path (F-14). The tap observers only paint
//!   the fade.
//!
//! * [`CupertinoContextMenu`] - a long-press anchor that opens a
//!   [`CupertinoContextMenuAction`] list in an [`OverlayPortal`].
//!
//!   Secondary click is an explicit opt-in trigger. The preview
//!   scale already grows while the press is held, before the long
//!   press fires. A downward swipe past Flutter's dismiss
//!   threshold closes the menu.
//!
//!   Selecting an action emits [`CupertinoActivated`] for the
//!   action entity without closing the menu. This matches Flutter,
//!   where the action tap is only `onTap: widget.onPressed`
//!   (`context_menu_action.dart:111`).
//!
//!   `Escape`, the scrim (background tap), and the swipe close it
//!   without an event.
//!
//! The press fade is stored as plain ECS state
//! ([`CupertinoButtonState`] plus [`UiOpacity`]) and advanced by
//! [`step_cupertino_button_fades_system`]. The whole module runs
//! headless under `MinimalPlugins`, without a renderer, window,
//! or asset server.

use std::collections::HashSet;

use crate::foundation::{
    AppInteractionUiExt, GestureActivated, GestureDetector, GestureLongPressed,
    GestureSecondaryTapped, GestureState, GestureTapCancelled, GestureTapDown, GestureTapUp,
    IntoUiElement, K_TOUCH_SLOP, OverlayPortal, OverlayPortalBuilder, Styled, UiMotionConfig,
    UiOpacity, handle_overlay_escape_system,
};
use crate::foundations::colors::{CupertinoColors, CupertinoDynamicColor};
use crate::foundations::icons::{CupertinoIcon, CupertinoIconGlyph};
use crate::foundations::theme::{
    CupertinoBgColor, CupertinoBorderColor, CupertinoIconColor, CupertinoTextColor,
    CupertinoThemeData,
};
use accesskit::Role;
use bevy::app::{App, Plugin, Update};
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::event::EntityEvent;
use bevy::ecs::hierarchy::{ChildOf, Children};
use bevy::ecs::observer::On;
use bevy::ecs::resource::Resource;
use bevy::ecs::schedule::IntoScheduleConfigs;
use bevy::ecs::system::{Commands, Query, Res};
use bevy::input::ButtonInput;
use bevy::input::keyboard::KeyCode;
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::math::Vec2;
use bevy::picking::Pickable;
use bevy::picking::events::{
    PointerDrag, PointerDragEnd, PointerDragStart, PointerMove, PointerOut, PointerPress,
};
use bevy::prelude::{
    AlignItems, BackgroundColor, BorderRadius, Color, FlexDirection, JustifyContent, Node, Text,
    TextColor, UiRect, Val,
};
use bevy::text::{FontSize, FontWeight, TextFont};
use bevy::time::Time;
use bevy::ui::{
    ComputedNode, InteractionDisabled, Overflow, PositionType, UiGlobalTransform, UiTransform,
    Val2, ZIndex,
};

mod button;
mod button_fade;
mod button_pointer;
mod button_solve;
mod button_sync;
mod context_menu;
mod context_menu_runtime;
mod context_menu_state;
mod easing;

pub(crate) use self::button::button_semantics;
pub use self::button::{
    CUPERTINO_BUTTON_BORDER_RADIUS_DP, CUPERTINO_BUTTON_CAPSULE_BORDER_RADIUS_DP,
    CUPERTINO_BUTTON_CONTROLLER_SECS, CUPERTINO_BUTTON_DEFAULT_PRESS_SLOP_DP,
    CUPERTINO_BUTTON_LARGE_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_LARGE_PADDING_VERTICAL_DP,
    CUPERTINO_BUTTON_MEDIUM_MIN_SIZE_DP, CUPERTINO_BUTTON_MEDIUM_PADDING_HORIZONTAL_DP,
    CUPERTINO_BUTTON_MEDIUM_PADDING_VERTICAL_DP, CUPERTINO_BUTTON_MIN_SIZE_DP,
    CUPERTINO_BUTTON_PRESS_FADE_SECS, CUPERTINO_BUTTON_PRESSED_OPACITY,
    CUPERTINO_BUTTON_RELEASE_FADE_SECS, CUPERTINO_BUTTON_SMALL_MIN_SIZE_DP,
    CUPERTINO_BUTTON_SMALL_PADDING_HORIZONTAL_DP, CUPERTINO_BUTTON_SMALL_PADDING_VERTICAL_DP,
    CUPERTINO_BUTTON_TAP_MOVE_SLOP_DP, CupertinoActivated, CupertinoButton,
    CupertinoButtonAlignment, CupertinoButtonFocusChanged, CupertinoButtonLabel,
    CupertinoButtonLongPress, CupertinoButtonSize, CupertinoButtonVariant,
};
pub use self::button_fade::{CupertinoButtonPendingFade, CupertinoButtonState};
pub use self::button_sync::sync_cupertino_button_fonts_system;
pub use self::context_menu::{
    CUPERTINO_CONTEXT_MENU_ACTION_HEIGHT_DP, CUPERTINO_CONTEXT_MENU_ANIMATION_OPENS_AT,
    CUPERTINO_CONTEXT_MENU_BACKGROUND, CUPERTINO_CONTEXT_MENU_BARRIER_RGB,
    CUPERTINO_CONTEXT_MENU_BLUR_SIGMA, CUPERTINO_CONTEXT_MENU_CORNER_RADIUS_DP,
    CUPERTINO_CONTEXT_MENU_DRAG_DAMPING, CUPERTINO_CONTEXT_MENU_DRAG_MIN_SCALE,
    CUPERTINO_CONTEXT_MENU_DRAG_PADDING_DP, CUPERTINO_CONTEXT_MENU_DRAG_RETURN_SECS,
    CUPERTINO_CONTEXT_MENU_DRAG_SHEET_FADE_SECS, CUPERTINO_CONTEXT_MENU_DRAG_SHEET_RETURN_SECS,
    CUPERTINO_CONTEXT_MENU_DRAG_SHEET_THRESHOLD, CUPERTINO_CONTEXT_MENU_FLING_EXTRA_DY_DP,
    CUPERTINO_CONTEXT_MENU_FLING_PRE_PHASE_SECS, CUPERTINO_CONTEXT_MENU_MIN_FLING_VELOCITY_DP_S,
    CUPERTINO_CONTEXT_MENU_MIN_OPEN_SCALE, CUPERTINO_CONTEXT_MENU_OPEN_SCALE,
    CUPERTINO_CONTEXT_MENU_POPUP_SECS, CUPERTINO_CONTEXT_MENU_PRESSED_COLOR,
    CUPERTINO_CONTEXT_MENU_PREVIEW_ACCEPT_SECS, CUPERTINO_CONTEXT_MENU_PREVIEW_BEGIN_PAUSE_WEIGHT,
    CUPERTINO_CONTEXT_MENU_PREVIEW_OPEN_WEIGHT, CUPERTINO_CONTEXT_MENU_PREVIEW_RADIUS_DP,
    CUPERTINO_CONTEXT_MENU_PREVIEW_SECS, CUPERTINO_CONTEXT_MENU_PREVIEW_SHADOW_ALPHA,
    CUPERTINO_CONTEXT_MENU_PREVIEW_SHADOW_BLUR_DP, CUPERTINO_CONTEXT_MENU_PREVIEW_SHADOW_SPREAD_DP,
    CUPERTINO_CONTEXT_MENU_REFERENCE_HEIGHT_DP, CUPERTINO_CONTEXT_MENU_SCRIM_OPACITY,
    CUPERTINO_CONTEXT_MENU_SEPARATOR, CUPERTINO_CONTEXT_MENU_TOTAL_SECS,
    CUPERTINO_CONTEXT_MENU_WIDTH_DP, CUPERTINO_CONTEXT_MENU_Z_INDEX, CupertinoContextMenu,
    CupertinoContextMenuAction, CupertinoContextMenuPhase, CupertinoContextMenuPreviewBuilder,
    CupertinoContextMenuPreviewBuilderFn, CupertinoContextMenuPreviewSurface,
    CupertinoContextMenuSheetScrollView, CupertinoContextMenuState, CupertinoContextMenuTrigger,
    MenuDrag,
};
use self::context_menu::{
    CupertinoContextMenuScaledText, CupertinoContextMenuTextKind, context_menu_barrier_color,
};
use self::context_menu_runtime::{
    on_context_menu_action_activated, on_context_menu_action_tap_cancelled,
    on_context_menu_action_tap_down, on_context_menu_action_tap_up, on_context_menu_activated,
    on_context_menu_drag, on_context_menu_drag_end, on_context_menu_drag_start,
    on_context_menu_long_press, on_context_menu_pointer_move, on_context_menu_secondary_click,
    on_context_menu_tap_cancelled, on_context_menu_tap_down, on_context_menu_tap_up,
};
pub use self::context_menu_runtime::{
    step_cupertino_button_fades_system, step_cupertino_context_menu_system,
};
pub use self::context_menu_state::ContextMenuPortalOwner;
use self::context_menu_state::{ContextMenuActionOwner, spawn_context_menu_action};
use self::easing::{ease_in_back, ease_in_elastic, ease_out_back, ease_out_sine};

/// Marker resource making [`CupertinoActionsPlugin`] idempotent.
#[derive(Resource, Debug, Default)]
struct CupertinoActionsRegistered;

/// Registers the Cupertino action widgets' runtime.
///
/// The plugin is idempotent and headless-safe.
///
/// It initialises `ButtonInput<KeyCode>` for `Escape` dismissal and
/// registers the gesture, overlay, press-fade, and live
/// button-font-scaling systems. [`sync_cupertino_button_fonts_system`]
/// owns label and icon sizes at the resolved subtree text scale
/// (WP-3/C-03). No renderer or window is required.
#[derive(Default)]
pub struct CupertinoActionsPlugin;

impl Plugin for CupertinoActionsPlugin {
    fn is_unique(&self) -> bool {
        false
    }

    fn build(&self, app: &mut App) {
        if app
            .world()
            .contains_resource::<CupertinoActionsRegistered>()
        {
            return;
        }
        if !app.is_plugin_added::<bevy::ui_widgets::ButtonPlugin>() {
            app.add_plugins(bevy::ui_widgets::ButtonPlugin);
        }
        app.init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<CupertinoActionsRegistered>()
            .register_interaction_primitives()
            // `handle_overlay_escape_system` / `sync_overlay_portals_system`
            // are registered by `register_interaction_primitives` above
            // (with position-before-sync ordering); registering them here
            // too would duplicate the systems and make those ordering
            // edges ambiguous.
            //
            // The context-menu step must run *after* the escape handler:
            // it converts a portal hidden by Escape into the animated
            // reverse close within the same frame (reading `portal.open`
            // after the handler wrote it). That edge is explicit now —
            // foundation schedule changes (e.g. WP-14's dismissible slot
            // sync) must not flip the previously implicit ordering.
            .add_systems(
                Update,
                (
                    step_cupertino_button_fades_system,
                    sync_cupertino_button_fonts_system,
                    step_cupertino_context_menu_system.after(handle_overlay_escape_system),
                )
                    .chain()
                    // Colour bindings written here show in the same frame.
                    .before(crate::foundations::theme::sync_cupertino_theme_colors_system),
            );
    }
}
