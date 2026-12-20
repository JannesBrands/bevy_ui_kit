//! Navigation drawer headers: the generic `DrawerHeader` block and the
//! `UserAccountsDrawerHeader` alias (md-nav WP-3 extraction from
//! `drawer.rs` for the file-size limit).

use super::model::{
    Md3NavigationDrawerDetailsPressed, Md3NavigationDrawerHeaderMarker, Md3NavigationIcon,
    NAVIGATION_DRAWER_HEADER_BOTTOM_PADDING_DP, NAVIGATION_DRAWER_HEADER_HEIGHT_DP,
    NAVIGATION_DRAWER_HEADER_INLINE_INSET_DP, NAVIGATION_DRAWER_HEADER_MARGIN_DP,
    NAVIGATION_DRAWER_HEADER_OTHER_PICTURE_DP, NAVIGATION_DRAWER_HEADER_PICTURE_DP,
    NAVIGATION_DRAWER_HEADER_TOP_PADDING_DP, NAVIGATION_DRAWER_TILE_PADDING_DP,
};
use super::visuals::on_drawer_pointer_drag_end;
use crate::components::actions::buttons::md3_icon_glyph;
use crate::components::text_inputs::labels::{Md3BuiltInLabel, md3_builtin_label};
use crate::core::a11y::{Md3A11yMeta, Md3A11yRole, Md3FocusRing};
use crate::core::assets::{Md3ButtonIcon, Md3IconId};
use crate::foundations::color::SemanticToken;
use crate::foundations::safe_area_sync::{Md3SafeAreaPolicy, sanitize_safe_area_inset};
use crate::foundations::theme::{Md3Theme, ThemeBackgroundColor, ThemeBorderColor, ThemeTextColor};
use crate::foundations::typography::{ThemeTypography, TypeScaleToken};
use bevy::color::Color;
use bevy::ecs::bundle::Bundle;
use bevy::ecs::component::Component;
use bevy::ecs::entity::Entity;
use bevy::ecs::hierarchy::{ChildOf, ChildSpawnerCommands};
use bevy::ecs::observer::On;
use bevy::ecs::system::{Commands, Query};
use bevy::input_focus::tab_navigation::TabIndex;
use bevy::picking::Pickable;
use bevy::picking::hover::PickingInteraction;
use bevy::text::{FontSize, TextColor, TextFont};
use bevy::ui::{
    AlignItems, BackgroundColor, BorderColor, FlexDirection, JustifyContent, Node, PositionType,
    UiRect, Val, widget::Text,
};
use bevy::ui_widgets::{Activate, Button as UiButton};

/// Sanitises a header picture edge length in dp: finite positive values
/// win, anything else falls back to `fallback` (Flutter's square sizes,
/// `material/user_accounts_drawer_header.dart:296-297`).
const fn sanitize_picture_size_dp(size_dp: f32, fallback: f32) -> f32 {
    if size_dp.is_finite() && size_dp > 0.0 {
        size_dp
    } else {
        fallback
    }
}

/// Fluent builder for the top-most region of a Material Design 3 drawer.
///
/// Mirrors Flutter's `DrawerHeader` (`material/drawer_header.dart`): 161 dp
/// high (160 dp plus the divider edge), an 8 dp bottom margin, a 16/16/16/8 dp
/// content inset, `bodyLarge` text, and a 1 dp `outlineVariant` bottom divider.
/// `NavigationDrawer.header` places one above the destination list.
///
/// ```ignore
/// let header = Md3NavigationDrawerHeader::new()
///     .leading(Md3IconId::Home)
///     .title("Workspace")
///     .subtitle("Planning")
///     .spawn(parent, theme);
/// let drawer = Md3NavigationDrawer::new(destinations).header(header);
/// ```
pub struct Md3NavigationDrawerHeader<A: Bundle = ()> {
    title: Option<String>,
    subtitle: Option<String>,
    leading: Option<Md3IconId>,
    picture: Option<Entity>,
    child: Option<Entity>,
    background: Option<SemanticToken>,
    padding: Option<UiRect>,
    details: bool,
    maintain_top: bool,
    top_inset_dp: Option<f32>,
    other_pictures: Vec<Entity>,
    picture_size_dp: f32,
    other_pictures_size_dp: f32,
    arrow_color: Option<SemanticToken>,
    decoration: Option<Entity>,
    margin: Option<UiRect>,
    action: A,
}

impl Md3NavigationDrawerHeader<()> {
    /// Creates an empty drawer header.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            title: None,
            subtitle: None,
            leading: None,
            picture: None,
            child: None,
            background: None,
            padding: None,
            details: false,
            maintain_top: true,
            top_inset_dp: None,
            other_pictures: Vec::new(),
            picture_size_dp: NAVIGATION_DRAWER_HEADER_PICTURE_DP,
            other_pictures_size_dp: NAVIGATION_DRAWER_HEADER_OTHER_PICTURE_DP,
            arrow_color: None,
            decoration: None,
            margin: None,
            action: (),
        }
    }
}

impl Default for Md3NavigationDrawerHeader<()> {
    fn default() -> Self {
        Self::new()
    }
}

impl<A: Bundle> Md3NavigationDrawerHeader<A> {
    /// Sets the `bodyLarge` headline.
    #[must_use]
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the `bodyMedium` supporting line.
    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    /// Sets a leading Material Symbols icon.
    #[must_use]
    pub fn leading(mut self, icon: Md3IconId) -> Self {
        self.leading = Some(icon);
        self
    }

    /// Places a 72 dp account picture before the text block.
    ///
    /// Mirrors Flutter's `UserAccountsDrawerHeader.currentAccountPicture`
    /// (`Size.square(72)`).
    #[must_use]
    pub const fn picture(mut self, picture: Entity) -> Self {
        self.picture = Some(picture);
        self
    }

    /// Sets the current-account picture edge length in dp
    /// (`currentAccountPictureSize`, default 72; md-nav WP-3, NAV-F7).
    ///
    /// Flutter takes a `Size`; the crate takes its square edge length
    /// (`Size.square(72.0)`, `material/user_accounts_drawer_header.dart:296`).
    /// Non-finite or non-positive values fall back to 72 dp.
    #[must_use]
    pub const fn picture_size_dp(mut self, size_dp: f32) -> Self {
        self.picture_size_dp =
            sanitize_picture_size_dp(size_dp, NAVIGATION_DRAWER_HEADER_PICTURE_DP);
        self
    }

    /// Places other accounts' pictures in a 40 dp row at the header's
    /// end edge (`otherAccountsPictures`; md-nav WP-3, NAV-F7).
    ///
    /// Mirrors Flutter's `_AccountPictures`: up to three pictures
    /// (`take(3)`, `material/user_accounts_drawer_header.dart:43`) in a
    /// row at the top-end corner, each in a square
    /// `otherAccountsPicturesSize` box (default 40 dp, `:297`); extra
    /// entities are dropped. The crate stacks the row above the text
    /// block instead of overlaying Flutter's `Stack`.
    #[must_use]
    pub fn other_pictures(mut self, pictures: Vec<Entity>) -> Self {
        self.other_pictures = pictures;
        self
    }

    /// Sets each other-account picture's edge length in dp
    /// (`otherAccountsPicturesSize`, default 40; md-nav WP-3, NAV-F7).
    /// Non-finite or non-positive values fall back to 40 dp.
    #[must_use]
    pub const fn other_pictures_size_dp(mut self, size_dp: f32) -> Self {
        self.other_pictures_size_dp =
            sanitize_picture_size_dp(size_dp, NAVIGATION_DRAWER_HEADER_OTHER_PICTURE_DP);
        self
    }

    /// Overrides the account-details arrow colour
    /// (`UserAccountsDrawerHeader.arrowColor`; md-nav WP-3, NAV-F7).
    ///
    /// Flutter takes a `Color` (default `Colors.white`,
    /// `material/user_accounts_drawer_header.dart:301`); the crate
    /// takes the equivalent theme token. Without it the arrow keeps
    /// the header's `onSurfaceVariant` glyph role.
    #[must_use]
    pub const fn arrow_color(mut self, token: SemanticToken) -> Self {
        self.arrow_color = Some(token);
        self
    }

    /// Places `decoration` as the header's background layer
    /// (`UserAccountsDrawerHeader.decoration` / `DrawerHeader.decoration`;
    /// md-nav WP-3, NAV-F7).
    ///
    /// The entity becomes an absolutely positioned, full-bleed first
    /// child of the header root (`inset = 0`, pick-ignored); its own
    /// `Node` is replaced by that inset node, so hosts should carry
    /// only the visual components (fill/image) on it. Without a
    /// decoration, [`Self::background`] paints the root instead.
    #[must_use]
    pub const fn decoration(mut self, decoration: Entity) -> Self {
        self.decoration = Some(decoration);
        self
    }

    /// Overrides the margin around the header (`DrawerHeader.margin`,
    /// default bottom 8 dp; md-nav WP-3, NAV-F7).
    ///
    /// Flutter's default is `EdgeInsets.only(bottom: 8.0)`
    /// (`material/user_accounts_drawer_header.dart:291`).
    #[must_use]
    pub const fn margin(mut self, margin: UiRect) -> Self {
        self.margin = Some(margin);
        self
    }

    /// Shows the account-details affordance.
    ///
    /// Flutter makes the account block a menu trigger when
    /// `onDetailsPressed` is non-null and rotates an arrow; the crate spawns
    /// the arrow as a focusable button and emits
    /// [`Md3NavigationDrawerDetailsPressed`] on the header when activated.
    #[must_use]
    pub const fn details(mut self, details: bool) -> Self {
        self.details = details;
        self
    }

    /// Replaces the auto text block with an arbitrary entity tree (WP-8,
    /// N-26): when set, the title/subtitle/picture/details block is not
    /// spawned at all (Flutter's `DrawerHeader.child` semantics).
    #[must_use]
    pub const fn child(mut self, child: Entity) -> Self {
        self.child = Some(child);
        self
    }

    /// Overrides the container role.
    ///
    /// Flutter's `DrawerHeader.decoration` is `null` by default, so the header
    /// shows the drawer surface behind it.
    #[must_use]
    pub const fn background(mut self, token: SemanticToken) -> Self {
        self.background = Some(token);
        self
    }

    /// Overrides the padded content inset.
    ///
    /// The default is Flutter's `EdgeInsets.fromLTRB(16, 16, 16, 8)` for a
    /// standalone header (WP-8, N-26); inside `Md3NavigationDrawer` the
    /// drawer builder reduces the horizontal padding by its tile padding
    /// so the effective inset stays 16 dp.
    #[must_use]
    pub const fn padding(mut self, padding: UiRect) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Sets whether the header avoids the top system inset
    /// (default `true` here; Flutter always adds the status-bar
    /// height, `material/drawer_header.dart:84-90`).
    ///
    /// The maintained inset grows the 161 dp height and the top
    /// padding by the same amount (Flutter:
    /// `height: statusBarHeight + _kDrawerHeaderHeight`, padding
    /// `add(EdgeInsets.only(top: statusBarHeight))`), so the
    /// content box keeps its height. A custom [`Self::padding`]
    /// top is the base the inset is added to. Calling
    /// [`Self::top_inset_dp`] afterwards re-enables it with the
    /// pinned value.
    #[must_use]
    pub const fn maintain_top(mut self, maintain: bool) -> Self {
        self.maintain_top = maintain;
        self
    }

    /// Pins a hard top inset in `dp` instead of reading the
    /// viewport.
    ///
    /// The value wins over `Md3ViewportContext.safe_area.top` and
    /// also applies when no viewport context exists; negative or
    /// non-finite values sanitise to `0.0`. Setting it re-enables
    /// [`Self::maintain_top`].
    #[must_use]
    pub const fn top_inset_dp(mut self, inset_dp: f32) -> Self {
        self.maintain_top = true;
        self.top_inset_dp = Some(sanitize_safe_area_inset(inset_dp));
        self
    }

    /// Replaces the action bundle attached to the header root.
    #[must_use]
    pub fn action<B: Bundle>(self, action: B) -> Md3NavigationDrawerHeader<B> {
        let Self {
            title,
            subtitle,
            leading,
            picture,
            child,
            background,
            padding,
            details,
            maintain_top,
            top_inset_dp,
            other_pictures,
            picture_size_dp,
            other_pictures_size_dp,
            arrow_color,
            decoration,
            margin,
            ..
        } = self;
        Md3NavigationDrawerHeader {
            title,
            subtitle,
            leading,
            picture,
            child,
            background,
            padding,
            details,
            maintain_top,
            top_inset_dp,
            other_pictures,
            picture_size_dp,
            other_pictures_size_dp,
            arrow_color,
            decoration,
            margin,
            action,
        }
    }

    /// Spawns the drawer header as a child of `parent` and returns its entity.
    #[allow(
        clippy::too_many_lines,
        reason = "cohesive spawn of the widget subtree and its observers"
    )]
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let Self {
            title,
            subtitle,
            leading,
            picture,
            child,
            background,
            padding,
            details,
            maintain_top,
            top_inset_dp,
            other_pictures,
            picture_size_dp,
            other_pictures_size_dp,
            arrow_color,
            decoration,
            margin,
            action,
        } = self;
        let scheme = theme.color_scheme();
        // WP-8 (N-26): standalone default is Flutter's full 16 dp inset;
        // the drawer builder reduces it by its tile padding on attach.
        let inset = NAVIGATION_DRAWER_HEADER_INLINE_INSET_DP + NAVIGATION_DRAWER_TILE_PADDING_DP;
        let label = title.clone().unwrap_or_else(|| "Drawer header".to_owned());

        let mut root = parent.spawn((
            Md3NavigationDrawerHeaderMarker,
            Md3A11yMeta::new(Md3A11yRole::Generic).with_label(label),
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(NAVIGATION_DRAWER_HEADER_HEIGHT_DP),
                margin: margin
                    .unwrap_or_else(|| UiRect::bottom(Val::Px(NAVIGATION_DRAWER_HEADER_MARGIN_DP))),
                padding: padding.unwrap_or(UiRect {
                    left: Val::Px(inset),
                    right: Val::Px(inset),
                    top: Val::Px(NAVIGATION_DRAWER_HEADER_TOP_PADDING_DP),
                    bottom: Val::Px(NAVIGATION_DRAWER_HEADER_BOTTOM_PADDING_DP),
                }),
                border: UiRect::bottom(Val::Px(1.0)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexStart,
                justify_content: JustifyContent::FlexStart,
                row_gap: Val::Px(2.0),
                ..Default::default()
            },
            BackgroundColor(background.map_or(Color::NONE, |token| scheme.color(token))),
            BorderColor::all(scheme.color(SemanticToken::OutlineVariant)),
            action,
        ));
        if let Some(token) = background {
            root.insert(ThemeBackgroundColor::new(token));
        }
        root.insert(ThemeBorderColor::new(SemanticToken::OutlineVariant));
        // Status-bar inset (Flutter `height: statusBarHeight + 161`
        // with the same amount added to the top padding,
        // `material/drawer_header.dart:84-90`).
        if maintain_top || top_inset_dp.is_some() {
            let mut policy = Md3SafeAreaPolicy::top_primary().maintain_top(maintain_top);
            if let Some(inset) = top_inset_dp {
                policy = policy.top_inset_dp(inset);
            }
            root.insert(policy);
        }
        let owner = root.id();

        // Md-nav WP-3 (NAV-F7): the decoration paints behind every
        // header child as an absolute full-bleed layer.
        if let Some(decoration) = decoration {
            root.commands().entity(decoration).insert((
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(0.0),
                    top: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    ..Default::default()
                },
                Pickable::IGNORE,
            ));
            root.add_child(decoration);
        }

        let has_child = child.is_some();
        if let Some(child) = child {
            root.add_child(child);
        }

        // Md-nav WP-3 (NAV-F7): other accounts' pictures row at the
        // end edge (Flutter `_AccountPictures`, top-end in a Stack;
        // the crate stacks it above the text block instead). At most
        // three pictures show, like Flutter's `take(3)`.
        if !has_child && !other_pictures.is_empty() {
            let justify_content = if theme.direction.is_rtl() {
                JustifyContent::FlexStart
            } else {
                JustifyContent::FlexEnd
            };
            root.with_children(|header| {
                header
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        justify_content,
                        column_gap: Val::Px(8.0),
                        ..Default::default()
                    })
                    .with_children(|row| {
                        for other in other_pictures.iter().copied().take(3) {
                            let mut picture_box = row.spawn(Node {
                                width: Val::Px(other_pictures_size_dp),
                                height: Val::Px(other_pictures_size_dp),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..Default::default()
                            });
                            picture_box.add_one_related::<ChildOf>(other);
                        }
                    });
            });
        }

        // WP-8 (N-26): a set `child` replaces the auto text block.
        if !has_child
            && (picture.is_some() || leading.is_some() || title.is_some() || subtitle.is_some())
        {
            root.with_children(|header| {
                header
                    .spawn(Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(12.0),
                        ..Default::default()
                    })
                    .with_children(|row| {
                        if let Some(picture) = picture {
                            let mut picture_box = row.spawn(Node {
                                width: Val::Px(picture_size_dp),
                                height: Val::Px(picture_size_dp),
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..Default::default()
                            });
                            picture_box.add_one_related::<ChildOf>(picture);
                        }
                        if let Some(icon) = &leading {
                            row.spawn((
                                Md3NavigationIcon,
                                Md3ButtonIcon { icon: icon.clone() },
                                Pickable::IGNORE,
                                Text::new(md3_icon_glyph(icon)),
                                TextFont {
                                    font_size: FontSize::Px(theme.scaled_sp(24.0)),
                                    ..Default::default()
                                },
                                TextColor(scheme.on_surface_variant),
                                ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
                            ));
                        }
                        row.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::FlexStart,
                            // The gallery stacks title and subtitle with a 2 dp
                            // `SizedBox`; Bevy's `bodyMedium` line box carries
                            // 2 dp less leading than Flutter's, hence the same
                            // 2 dp gap here lands the supporting line on the
                            // Flutter pixel row.
                            row_gap: Val::Px(2.0),
                            ..Default::default()
                        })
                        .with_children(|text| {
                            if let Some(title) = &title {
                                text.spawn((
                                    Text::new(title.clone()),
                                    TextFont {
                                        font_size: FontSize::Px(
                                            theme.scaled_sp(
                                                TypeScaleToken::BodyLarge.style().size_sp,
                                            ),
                                        ),
                                        ..Default::default()
                                    },
                                    TextColor(scheme.on_surface),
                                    ThemeTextColor::new(SemanticToken::OnSurface),
                                    ThemeTypography::new(TypeScaleToken::BodyLarge),
                                ));
                            }
                            if let Some(subtitle) = &subtitle {
                                text.spawn((
                                    Text::new(subtitle.clone()),
                                    TextFont {
                                        font_size: FontSize::Px(
                                            theme.scaled_sp(
                                                TypeScaleToken::BodyMedium.style().size_sp,
                                            ),
                                        ),
                                        ..Default::default()
                                    },
                                    TextColor(scheme.on_surface_variant),
                                    ThemeTextColor::new(SemanticToken::OnSurfaceVariant),
                                    ThemeTypography::new(TypeScaleToken::BodyMedium),
                                ));
                            }
                        });
                        if details {
                            let mut button = row.spawn((
                                UiButton,
                                PickingInteraction::default(),
                                Md3NavigationDetailsButton { header: owner },
                                TabIndex(0),
                                Md3FocusRing::new(),
                                Md3A11yMeta::new(Md3A11yRole::Button).with_label(
                                    md3_builtin_label(
                                        &theme.locale,
                                        Md3BuiltInLabel::AccountDetails,
                                    ),
                                ),
                                // WP-2 (N-28): 48 dp hit area (the M3
                                // minimum touch target); the glyph inside
                                // stays 24 dp.
                                Node {
                                    margin: UiRect::left(Val::Auto),
                                    width: Val::Px(48.0),
                                    height: Val::Px(48.0),
                                    align_items: AlignItems::Center,
                                    justify_content: JustifyContent::Center,
                                    ..Default::default()
                                },
                                BackgroundColor(Color::NONE),
                            ));
                            button.observe(on_drawer_details_activated);
                            // Same consumed-drag-end guarantee as the
                            // destination items: a drawer drag starting on
                            // this button must still settle.
                            button.observe(on_drawer_pointer_drag_end);
                            // Md-nav WP-3 (NAV-F7): the configured
                            // arrow token wins over the default glyph
                            // role (Flutter `arrowColor`).
                            let arrow_token =
                                arrow_color.unwrap_or(SemanticToken::OnSurfaceVariant);
                            button.with_children(|button| {
                                button.spawn((
                                    Md3NavigationIcon,
                                    Md3ButtonIcon {
                                        icon: Md3IconId::ArrowDropDown,
                                    },
                                    Pickable::IGNORE,
                                    Text::new(md3_icon_glyph(&Md3IconId::ArrowDropDown)),
                                    TextFont {
                                        font_size: FontSize::Px(theme.scaled_sp(24.0)),
                                        ..Default::default()
                                    },
                                    TextColor(scheme.color(arrow_token)),
                                    ThemeTextColor::new(arrow_token),
                                ));
                            });
                        }
                    });
            });
        }

        owner
    }
}

/// Details affordance of a drawer header.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Md3NavigationDetailsButton {
    /// Header entity that receives [`Md3NavigationDrawerDetailsPressed`].
    pub(super) header: Entity,
}

/// Observer that forwards a details-button activation to its header.
pub(super) fn on_drawer_details_activated(
    activate: On<Activate>,
    buttons: Query<&Md3NavigationDetailsButton>,
    mut commands: Commands,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    commands.trigger(Md3NavigationDrawerDetailsPressed {
        entity: button.header,
    });
}

/// Alias builder for Flutter's `UserAccountsDrawerHeader` (WP-8, F-10;
/// md-nav WP-3, NAV-F7 field completion).
///
/// Delegates to [`Md3NavigationDrawerHeader`]: account name maps to the
/// `bodyLarge` title, account email to the `bodyMedium` subtitle, the
/// picture entity to the 72 dp account picture, and the details flag to
/// the account-details button — no separate layout is duplicated. The
/// remaining Flutter fields delegate likewise: `otherAccountsPictures`
/// (up to three 40 dp pictures), `currentAccountPictureSize`,
/// `otherAccountsPicturesSize`, `arrowColor`, `decoration`, and
/// `margin` (`material/user_accounts_drawer_header.dart:290-339`).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Md3UserAccountsDrawerHeader {
    account_name: Option<String>,
    account_email: Option<String>,
    picture: Option<Entity>,
    details: bool,
    other_pictures: Vec<Entity>,
    current_picture_size_dp: Option<f32>,
    other_pictures_size_dp: Option<f32>,
    arrow_color: Option<SemanticToken>,
    decoration: Option<Entity>,
    margin: Option<UiRect>,
}

impl Md3UserAccountsDrawerHeader {
    /// Creates an empty user-accounts drawer header.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            account_name: None,
            account_email: None,
            picture: None,
            details: false,
            other_pictures: Vec::new(),
            current_picture_size_dp: None,
            other_pictures_size_dp: None,
            arrow_color: None,
            decoration: None,
            margin: None,
        }
    }

    /// Sets the account name (`accountName`).
    #[must_use]
    pub fn account_name(mut self, name: impl Into<String>) -> Self {
        self.account_name = Some(name.into());
        self
    }

    /// Sets the account email (`accountEmail`).
    #[must_use]
    pub fn account_email(mut self, email: impl Into<String>) -> Self {
        self.account_email = Some(email.into());
        self
    }

    /// Places the current-account picture entity (72 dp box).
    #[must_use]
    pub const fn picture(mut self, picture: Entity) -> Self {
        self.picture = Some(picture);
        self
    }

    /// Shows the account-details affordance (`onDetailsPressed`).
    #[must_use]
    pub const fn details(mut self, details: bool) -> Self {
        self.details = details;
        self
    }

    /// Places other accounts' pictures (`otherAccountsPictures`;
    /// md-nav WP-3, NAV-F7): up to three 40 dp pictures in a row at
    /// the header's top-end corner (`Size.square(40.0)` default,
    /// `material/user_accounts_drawer_header.dart:43,297`).
    #[must_use]
    pub fn other_pictures(mut self, pictures: Vec<Entity>) -> Self {
        self.other_pictures = pictures;
        self
    }

    /// Sets the current-account picture edge length in dp
    /// (`currentAccountPictureSize`, default 72; md-nav WP-3, NAV-F7).
    /// Non-finite or non-positive values fall back to 72 dp.
    #[must_use]
    pub const fn current_picture_size_dp(mut self, size_dp: f32) -> Self {
        self.current_picture_size_dp = Some(sanitize_picture_size_dp(
            size_dp,
            NAVIGATION_DRAWER_HEADER_PICTURE_DP,
        ));
        self
    }

    /// Sets each other-account picture's edge length in dp
    /// (`otherAccountsPicturesSize`, default 40; md-nav WP-3, NAV-F7).
    /// Non-finite or non-positive values fall back to 40 dp.
    #[must_use]
    pub const fn other_pictures_size_dp(mut self, size_dp: f32) -> Self {
        self.other_pictures_size_dp = Some(sanitize_picture_size_dp(
            size_dp,
            NAVIGATION_DRAWER_HEADER_OTHER_PICTURE_DP,
        ));
        self
    }

    /// Overrides the account-details arrow colour (`arrowColor`,
    /// Flutter default `Colors.white`; md-nav WP-3, NAV-F7).
    #[must_use]
    pub const fn arrow_color(mut self, token: SemanticToken) -> Self {
        self.arrow_color = Some(token);
        self
    }

    /// Places `decoration` as the header's background layer
    /// (`decoration`; md-nav WP-3, NAV-F7). See
    /// [`Md3NavigationDrawerHeader::decoration`] for the node contract.
    #[must_use]
    pub const fn decoration(mut self, decoration: Entity) -> Self {
        self.decoration = Some(decoration);
        self
    }

    /// Overrides the margin around the header (`margin`, Flutter
    /// default bottom 8 dp; md-nav WP-3, NAV-F7).
    #[must_use]
    pub const fn margin(mut self, margin: UiRect) -> Self {
        self.margin = Some(margin);
        self
    }

    /// Spawns the header as a child of `parent` (generic header spawn).
    pub fn spawn(self, parent: &mut ChildSpawnerCommands<'_>, theme: &Md3Theme) -> Entity {
        let mut header = Md3NavigationDrawerHeader::new().details(self.details);
        if let Some(name) = self.account_name {
            header = header.title(name);
        }
        if let Some(email) = self.account_email {
            header = header.subtitle(email);
        }
        if let Some(picture) = self.picture {
            header = header.picture(picture);
        }
        if !self.other_pictures.is_empty() {
            header = header.other_pictures(self.other_pictures);
        }
        if let Some(size_dp) = self.current_picture_size_dp {
            header = header.picture_size_dp(size_dp);
        }
        if let Some(size_dp) = self.other_pictures_size_dp {
            header = header.other_pictures_size_dp(size_dp);
        }
        if let Some(token) = self.arrow_color {
            header = header.arrow_color(token);
        }
        if let Some(decoration) = self.decoration {
            header = header.decoration(decoration);
        }
        if let Some(margin) = self.margin {
            header = header.margin(margin);
        }
        header.spawn(parent, theme)
    }
}

/// Spawns a drawer header with `title`.
pub fn md_navigation_drawer_header(
    parent: &mut ChildSpawnerCommands<'_>,
    theme: &Md3Theme,
    title: impl Into<String>,
) -> Entity {
    Md3NavigationDrawerHeader::new()
        .title(title)
        .spawn(parent, theme)
}
