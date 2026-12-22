//! `DefaultTextStyle` inheritance, `Directionality` resolution, and
//! media-query text overrides for `UiText` (found-text-input WP-4:
//! T04/T05/T10/T11 plus re-audit TXT-01/TXT-02).

use bevy::color::Color;
use bevy::ecs::entity::Entity;
use bevy::text::{
    FontSize, FontWeight, FontWidth, Justify, LetterSpacing, LineBreak, LineHeight,
    TextBackgroundColor, TextColor, TextFont, TextLayout,
};
use bevy_ui_foundation::prelude::*;

use super::common::{children_of, spawn_root, test_app, test_app_with_ui, text_content};

/// Spawns `element` under `parent` and flushes the command queue.
fn spawn_under(app: &mut bevy::app::App, parent: Entity, element: impl IntoUiElement) -> Entity {
    let mut commands = app.world_mut().commands();
    let entity = element.spawn_into(&mut commands, Some(parent));
    drop(commands);
    app.world_mut().flush();
    entity
}

fn font_of(app: &bevy::app::App, entity: Entity) -> TextFont {
    app.world()
        .entity(entity)
        .get::<TextFont>()
        .expect("font")
        .clone()
}

fn color_of(app: &bevy::app::App, entity: Entity) -> Color {
    app.world()
        .entity(entity)
        .get::<TextColor>()
        .expect("color")
        .0
}

#[test]
fn ancestor_default_fills_only_unset_props_and_explicit_wins() {
    // Flutter `widgets/text.dart:726-733`: the effective style is
    // `defaultStyle.merge(style)` — authored properties win, the rest
    // inherit from the nearest `DefaultTextStyle`.
    let red = Color::srgb(1.0, 0.0, 0.0);
    let blue = Color::srgb(0.0, 0.0, 1.0);
    let mut app = test_app();
    let parent = app
        .world_mut()
        .spawn(
            UiDefaultTextStyle::new()
                .color(red)
                .font_size(20.0)
                .font_weight(FontWeight::BOLD)
                .letter_spacing(2.0)
                .locale("de-DE"),
        )
        .id();

    let inherit = spawn_under(&mut app, parent, UiText::new("inherit"));
    let explicit = spawn_under(
        &mut app,
        parent,
        UiText::new("explicit")
            .color(blue)
            .size(10.0)
            .weight(FontWeight::LIGHT),
    );
    app.update();

    // Unset fields inherit wholesale.
    let font = font_of(&app, inherit);
    assert_eq!(color_of(&app, inherit), red);
    assert_eq!(font.font_size, FontSize::Px(20.0), "inherited size");
    assert_eq!(font.weight, FontWeight::BOLD, "inherited weight");
    assert_eq!(
        app.world().entity(inherit).get::<LetterSpacing>(),
        Some(&LetterSpacing::Px(2.0)),
        "inherited letter spacing"
    );
    assert_eq!(
        app.world()
            .entity(inherit)
            .get::<UiTextLocale>()
            .map(UiTextLocale::locale),
        Some("de-DE"),
        "inherited locale metadata"
    );

    // Explicit fields win; unset letter spacing still inherits.
    let font = font_of(&app, explicit);
    assert_eq!(color_of(&app, explicit), blue, "explicit colour wins");
    assert_eq!(font.font_size, FontSize::Px(10.0), "explicit size wins");
    assert_eq!(font.weight, FontWeight::LIGHT, "explicit weight wins");
    assert_eq!(
        app.world().entity(explicit).get::<LetterSpacing>(),
        Some(&LetterSpacing::Px(2.0)),
        "unset letter spacing inherits"
    );

    // A live ancestor change re-derives the inheriting text only.
    let mut style = app
        .world_mut()
        .get_mut::<UiDefaultTextStyle>(parent)
        .expect("ancestor style");
    style.color = Some(Color::srgb(0.0, 1.0, 0.0));
    drop(style);
    app.update();
    assert_eq!(
        color_of(&app, inherit),
        Color::srgb(0.0, 1.0, 0.0),
        "ancestor change reaches inheriting text live"
    );
    assert_eq!(color_of(&app, explicit), blue, "explicit colour unaffected");
}

#[test]
fn nested_defaults_resolve_per_field_with_the_nearest_winning() {
    // `DefaultTextStyle.merge` chain (`widgets/text.dart:111-138`):
    // each property takes the nearest ancestor that sets it.
    let red = Color::srgb(1.0, 0.0, 0.0);
    let mut app = test_app();
    let outer = app
        .world_mut()
        .spawn(UiDefaultTextStyle::new().color(red).font_size(20.0))
        .id();
    let inner = app
        .world_mut()
        .spawn((
            UiDefaultTextStyle::new().font_weight(FontWeight::BOLD),
            bevy::ecs::hierarchy::ChildOf(outer),
        ))
        .id();
    let text = spawn_under(&mut app, inner, UiText::new("nested"));
    app.update();
    let font = font_of(&app, text);
    assert_eq!(
        color_of(&app, text),
        red,
        "outer colour flows through inner"
    );
    assert_eq!(
        font.font_size,
        FontSize::Px(20.0),
        "outer size flows through"
    );
    assert_eq!(font.weight, FontWeight::BOLD, "inner weight wins its field");
}

#[test]
fn default_text_style_builder_establishes_the_ancestor_style() {
    let green = Color::srgb(0.0, 1.0, 0.0);
    let mut app = test_app();
    let host = spawn_root(
        &mut app,
        DefaultTextStyle::new(UiDefaultTextStyle::new().color(green).font_size(18.0))
            .child(UiText::new("inside")),
    );
    app.update();
    let text = children_of(&app, host)[0];
    assert_eq!(color_of(&app, text), green);
    assert_eq!(font_of(&app, text).font_size, FontSize::Px(18.0));
}

#[test]
fn bold_text_and_media_spacing_overrides_drive_ui_text_live() {
    // Flutter `widgets/text.dart:731-750`: `boldText` merges a bold
    // weight over the effective style; the line-height / letter
    // spacing overrides replace those fields outright.
    let mut app = test_app();
    let text = spawn_root(
        &mut app,
        UiText::new("x")
            .weight(FontWeight::LIGHT)
            .line_height(1.1)
            .letter_spacing(1.0),
    );
    app.update();
    assert_eq!(font_of(&app, text).weight, FontWeight::LIGHT);

    {
        let mut media = app.world_mut().resource_mut::<MediaQueryData>();
        media.bold_text = true;
        media.line_height_scale_factor_override = Some(1.6);
        media.letter_spacing_override = Some(-0.5);
        media.word_spacing_override = Some(4.0);
    }
    app.update();
    let font = font_of(&app, text);
    assert_eq!(font.weight, FontWeight::BOLD, "boldText forces bold");
    assert_eq!(
        app.world().entity(text).get::<LineHeight>(),
        Some(&LineHeight::RelativeToFont(1.6)),
        "line-height override replaces the authored height"
    );
    assert_eq!(
        app.world().entity(text).get::<LetterSpacing>(),
        Some(&LetterSpacing::Px(-0.5)),
        "letter-spacing override replaces the authored spacing"
    );
    // `wordSpacingOverride` is stored only (no Bevy component).
    assert_eq!(
        app.world()
            .resource::<MediaQueryData>()
            .word_spacing_override,
        Some(4.0)
    );

    {
        let mut media = app.world_mut().resource_mut::<MediaQueryData>();
        media.bold_text = false;
        media.line_height_scale_factor_override = None;
        media.letter_spacing_override = None;
    }
    app.update();
    assert_eq!(
        font_of(&app, text).weight,
        FontWeight::LIGHT,
        "clearing boldText restores the authored weight"
    );
    assert_eq!(
        app.world().entity(text).get::<LineHeight>(),
        Some(&LineHeight::RelativeToFont(1.1)),
        "clearing the override restores the authored height"
    );
    assert_eq!(
        app.world().entity(text).get::<LetterSpacing>(),
        Some(&LetterSpacing::Px(1.0)),
        "clearing the override restores the authored spacing"
    );
}

#[test]
fn ambient_directionality_resolves_start_and_end_at_spawn() {
    // Re-audit TXT-02 / Flutter `widgets/text.dart:620-621,766-768`:
    // without an explicit direction, `UiText` takes the ambient
    // `Directionality` — RTL flips `start` to the physical right.
    let mut app = test_app();
    let rtl_start = spawn_root(
        &mut app,
        Directionality::rtl().child(UiText::new("x").align(UiTextAlign::Start)),
    );
    // `Directionality` is transparent: the returned root is the text.
    assert_eq!(
        app.world()
            .entity(rtl_start)
            .get::<TextLayout>()
            .expect("layout")
            .justify,
        Justify::Right,
        "ambient RTL resolves start to the right at spawn"
    );

    let rtl = spawn_root(
        &mut app,
        Directionality::rtl().child(
            UiText::new("y")
                .align(UiTextAlign::Start)
                .direction(Some(TextDirection::Ltr)),
        ),
    );
    assert_eq!(
        app.world()
            .entity(rtl)
            .get::<TextLayout>()
            .expect("layout")
            .justify,
        Justify::Start,
        "an explicit direction beats the ambient scope"
    );
}

#[test]
fn runtime_ui_directionality_component_re_resolves_alignment_live() {
    // A component-form ancestor direction (imperative tree) drives
    // the same start/end resolution through the style sync.
    let mut app = test_app();
    let parent = app.world_mut().spawn(UiDirectionality::rtl()).id();
    let text = spawn_under(&mut app, parent, UiText::new("x").align(UiTextAlign::Start));
    app.update();
    assert_eq!(
        app.world()
            .entity(text)
            .get::<TextLayout>()
            .expect("layout")
            .justify,
        Justify::Right,
        "component RTL resolves start to the right"
    );

    let mut direction = app
        .world_mut()
        .get_mut::<UiDirectionality>(parent)
        .expect("direction");
    *direction = UiDirectionality::ltr();
    drop(direction);
    app.update();
    assert_eq!(
        app.world()
            .entity(text)
            .get::<TextLayout>()
            .expect("layout")
            .justify,
        Justify::Start,
        "switching the ancestor direction re-resolves live"
    );
}

#[test]
fn background_width_and_locale_reach_the_text_node() {
    // T05/T10: the fields Bevy 0.20 actually has (`TextBackgroundColor`,
    // `TextFont.width`) pass through; locale is carried metadata.
    let yellow = Color::srgb(1.0, 1.0, 0.0);
    let mut app = test_app();
    let text = spawn_root(
        &mut app,
        UiText::new("x")
            .background_color(yellow)
            .font_width(FontWidth::EXPANDED)
            .locale("en-US"),
    );
    assert_eq!(
        app.world().entity(text).get::<TextBackgroundColor>(),
        Some(&TextBackgroundColor(yellow)),
        "background paints through TextBackgroundColor"
    );
    assert_eq!(font_of(&app, text).width, FontWidth::EXPANDED);
    assert_eq!(
        app.world()
            .entity(text)
            .get::<UiTextLocale>()
            .map(UiTextLocale::locale),
        Some("en-US")
    );

    // And the background/width inherit from an ancestor default too.
    let green = Color::srgb(0.0, 1.0, 0.0);
    let parent = app
        .world_mut()
        .spawn(
            UiDefaultTextStyle::new()
                .background_color(green)
                .font_width(FontWidth::CONDENSED),
        )
        .id();
    let inherited = spawn_under(&mut app, parent, UiText::new("y"));
    app.update();
    assert_eq!(
        app.world().entity(inherited).get::<TextBackgroundColor>(),
        Some(&TextBackgroundColor(green)),
        "ancestor background fills the unset field"
    );
    assert_eq!(font_of(&app, inherited).width, FontWidth::CONDENSED);
}

#[test]
fn spans_resolve_through_the_root_chain() {
    // Span → root → ancestor: an explicit span colour wins, every
    // other unset field (including the span's weight/size bases)
    // resolves like the root's.
    let red = Color::srgb(1.0, 0.0, 0.0);
    let blue = Color::srgb(0.0, 0.0, 1.0);
    let mut app = test_app();
    let parent = app
        .world_mut()
        .spawn(
            UiDefaultTextStyle::new()
                .color(red)
                .font_size(20.0)
                .font_weight(FontWeight::BOLD),
        )
        .id();
    let root = spawn_under(
        &mut app,
        parent,
        UiText::new("root").spans([
            UiTextSpan::new("explicit").color(blue),
            UiTextSpan::new("plain"),
        ]),
    );
    app.update();
    assert_eq!(color_of(&app, root), red);
    let children = children_of(&app, root);
    assert_eq!(children.len(), 2);
    assert_eq!(color_of(&app, children[0]), blue, "span colour wins");
    assert_eq!(
        font_of(&app, children[0]).weight,
        FontWeight::BOLD,
        "unset span weight inherits the ancestor weight"
    );
    assert_eq!(
        color_of(&app, children[1]),
        red,
        "plain span inherits colour"
    );
    assert_eq!(
        font_of(&app, children[1]).font_size,
        FontSize::Px(20.0),
        "plain span inherits the ancestor size through its base"
    );
}

#[test]
fn ancestor_layout_fields_drive_descendant_without_own_fields() {
    // Flutter `widgets/text.dart:63-73,140-177,766-804`: the
    // `DefaultTextStyle` layout properties (`textAlign`, `softWrap`,
    // `overflow`, `maxLines`, `textWidthBasis`) fall back onto a
    // `Text` that does not set them itself.
    let mut app = test_app();
    let parent = app
        .world_mut()
        .spawn(
            UiDefaultTextStyle::new()
                .align(UiTextAlign::Center)
                .soft_wrap(false)
                .overflow(UiTextOverflow::Ellipsis)
                .max_lines(2)
                .text_width_basis(UiTextWidthBasis::LongestLine),
        )
        .id();
    let text = spawn_under(&mut app, parent, UiText::new("wrapped descendant"));
    app.update();

    let layout = app
        .world()
        .entity(text)
        .get::<TextLayout>()
        .expect("layout");
    assert_eq!(layout.justify, Justify::Center, "ancestor textAlign lands");
    assert_eq!(
        layout.linebreak,
        LineBreak::NoWrap,
        "ancestor softWrap=false writes LineBreak::NoWrap"
    );
    assert_eq!(
        app.world().entity(text).get::<UiTextLimits>(),
        Some(&UiTextLimits {
            max_lines: Some(2),
            overflow: UiTextOverflow::Ellipsis,
        }),
        "ancestor maxLines/overflow register the limits component"
    );
    assert_eq!(
        app.world().entity(text).get::<UiTextWidthBasis>().copied(),
        Some(UiTextWidthBasis::LongestLine),
        "ancestor textWidthBasis resolves onto the root"
    );

    // A live ancestor layout change re-derives the inheriting text
    // (and un-registers limits the resolved style no longer needs).
    {
        let mut style = app
            .world_mut()
            .get_mut::<UiDefaultTextStyle>(parent)
            .expect("ancestor style");
        style.align = Some(UiTextAlign::End);
        style.soft_wrap = Some(true);
        style.overflow = Some(UiTextOverflow::Clip);
        style.max_lines = None;
        style.text_width_basis = Some(UiTextWidthBasis::Parent);
    }
    app.update();
    let layout = app
        .world()
        .entity(text)
        .get::<TextLayout>()
        .expect("layout");
    assert_eq!(layout.justify, Justify::End, "live align change lands");
    assert_eq!(
        layout.linebreak,
        LineBreak::WordBoundary,
        "live softWrap=true restores wrapping"
    );
    assert_eq!(
        app.world().entity(text).get::<UiTextLimits>(),
        Some(&UiTextLimits {
            max_lines: None,
            overflow: UiTextOverflow::Clip,
        }),
        "clip + wrap + unlimited downgrades the earlier registration \
         to the no-op limits (the limits system only acts on \
         registered entities, so removing it would strand truncated \
         text)"
    );
    assert_eq!(
        app.world().entity(text).get::<UiTextWidthBasis>().copied(),
        Some(UiTextWidthBasis::Parent),
        "live width-basis change lands"
    );
}

#[test]
fn explicit_layout_fields_win_over_ancestor_layout_fields() {
    // Flutter `widgets/text.dart:766-804`: the `Text` widget's own
    // layout properties win over the `DefaultTextStyle` fallbacks.
    let mut app = test_app();
    let parent = app
        .world_mut()
        .spawn(
            UiDefaultTextStyle::new()
                .align(UiTextAlign::Center)
                .soft_wrap(false)
                .overflow(UiTextOverflow::Ellipsis)
                .max_lines(2)
                .text_width_basis(UiTextWidthBasis::LongestLine),
        )
        .id();
    let text = spawn_under(
        &mut app,
        parent,
        UiText::new("explicit")
            .align(UiTextAlign::Right)
            .soft_wrap(true)
            .overflow(UiTextOverflow::Visible)
            .max_lines(3)
            .text_width_basis(UiTextWidthBasis::Parent),
    );
    app.update();

    let layout = app
        .world()
        .entity(text)
        .get::<TextLayout>()
        .expect("layout");
    assert_eq!(layout.justify, Justify::Right, "explicit align wins");
    assert_eq!(
        layout.linebreak,
        LineBreak::WordBoundary,
        "explicit softWrap wins over ancestor no-wrap"
    );
    assert_eq!(
        app.world().entity(text).get::<UiTextLimits>(),
        Some(&UiTextLimits {
            max_lines: Some(3),
            overflow: UiTextOverflow::Visible,
        }),
        "explicit limits win"
    );
    assert_eq!(
        app.world().entity(text).get::<UiTextWidthBasis>().copied(),
        Some(UiTextWidthBasis::Parent),
        "explicit parent basis wins over ancestor longestLine"
    );
}

#[test]
fn inherit_false_ignores_ancestor_style_but_media_overrides_apply() {
    // Flutter `painting/text_style.dart:516-537` (`TextStyle.inherit`)
    // + `widgets/text.dart:727-750`: `inherit=false` replaces the
    // ancestor style instead of merging, but `boldText` and the
    // spacing overrides still merge over the result. The
    // widget-level layout fallbacks (`widgets/text.dart:766-804`)
    // are not style fields and still inherit.
    let red = Color::srgb(1.0, 0.0, 0.0);
    let mut app = test_app();
    let parent = app
        .world_mut()
        .spawn(
            UiDefaultTextStyle::new()
                .color(red)
                .font_size(20.0)
                .font_weight(FontWeight::BOLD)
                .letter_spacing(2.0)
                .align(UiTextAlign::Center)
                .overflow(UiTextOverflow::Ellipsis)
                .max_lines(2),
        )
        .id();
    let opted_out = spawn_under(&mut app, parent, UiText::new("opted out").inherit(false));
    let inheriting = spawn_under(&mut app, parent, UiText::new("inheriting"));
    app.update();

    // Opted out: style falls back to the `UiText` defaults
    // (`painting/text_style.dart:530-532`: white, 14 px).
    assert_eq!(color_of(&app, opted_out), Color::WHITE);
    assert_eq!(font_of(&app, opted_out).font_size, FontSize::Px(14.0));
    assert_eq!(font_of(&app, opted_out).weight, FontWeight::NORMAL);
    assert_eq!(
        app.world().entity(opted_out).get::<LetterSpacing>(),
        Some(&LetterSpacing::Px(0.0)),
        "ancestor letter spacing skipped"
    );
    // ... while layout still inherits from the ancestor default.
    let layout = app
        .world()
        .entity(opted_out)
        .get::<TextLayout>()
        .expect("layout");
    assert_eq!(
        layout.justify,
        Justify::Center,
        "layout fallback is not gated by inherit"
    );
    assert_eq!(
        app.world().entity(opted_out).get::<UiTextLimits>(),
        Some(&UiTextLimits {
            max_lines: Some(2),
            overflow: UiTextOverflow::Ellipsis,
        }),
        "layout limits still inherit with inherit=false"
    );

    // The inheriting sibling takes the whole ancestor style.
    assert_eq!(color_of(&app, inheriting), red);
    assert_eq!(font_of(&app, inheriting).font_size, FontSize::Px(20.0));
    assert_eq!(font_of(&app, inheriting).weight, FontWeight::BOLD);

    // Media overrides merge over the opted-out style regardless of
    // `inherit` (`widgets/text.dart:731-750`).
    {
        let mut media = app.world_mut().resource_mut::<MediaQueryData>();
        media.bold_text = true;
        media.letter_spacing_override = Some(-0.5);
        media.line_height_scale_factor_override = Some(1.6);
    }
    app.update();
    assert_eq!(
        font_of(&app, opted_out).weight,
        FontWeight::BOLD,
        "boldText applies despite inherit=false"
    );
    assert_eq!(
        app.world().entity(opted_out).get::<LetterSpacing>(),
        Some(&LetterSpacing::Px(-0.5)),
        "spacing override applies despite inherit=false"
    );
    assert_eq!(
        app.world().entity(opted_out).get::<LineHeight>(),
        Some(&LineHeight::RelativeToFont(1.6))
    );
    assert_eq!(
        color_of(&app, opted_out),
        Color::WHITE,
        "media overrides do not revive the ancestor colour"
    );
}

#[test]
fn direct_field_writes_after_new_stay_explicit() {
    // TXT-02: a direct field write after `UiText::new` (no builder)
    // that differs from the `UiText` default stays explicit and is
    // not overwritten by the ancestor default; pinning the default
    // value itself requires the builder (see the struct docs).
    let red = Color::srgb(1.0, 0.0, 0.0);
    let blue = Color::srgb(0.0, 0.0, 1.0);
    let mut app = test_app();
    let parent = app
        .world_mut()
        .spawn(
            UiDefaultTextStyle::new()
                .color(red)
                .font_size(20.0)
                .align(UiTextAlign::Center)
                .soft_wrap(true)
                .overflow(UiTextOverflow::Ellipsis)
                .max_lines(2)
                .text_width_basis(UiTextWidthBasis::LongestLine),
        )
        .id();

    let mut direct = UiText::new("direct");
    direct.color = blue;
    direct.font_size = 10.0;
    direct.align = UiTextAlign::End;
    direct.soft_wrap = false;
    direct.overflow = UiTextOverflow::Fade;
    direct.max_lines = Some(3);
    direct.text_width_basis = UiTextWidthBasis::LongestLine;
    let direct_entity = spawn_under(&mut app, parent, direct);

    // Builder-pinned defaults block the ancestor just the same.
    let pinned_entity = spawn_under(
        &mut app,
        parent,
        UiText::new("pinned")
            .color(Color::WHITE)
            .size(14.0)
            .align(UiTextAlign::Start)
            .overflow(UiTextOverflow::Clip)
            .text_width_basis(UiTextWidthBasis::Parent),
    );
    app.update();

    assert_eq!(color_of(&app, direct_entity), blue, "direct colour kept");
    assert_eq!(
        font_of(&app, direct_entity).font_size,
        FontSize::Px(10.0),
        "direct size kept"
    );
    let layout = app
        .world()
        .entity(direct_entity)
        .get::<TextLayout>()
        .expect("layout");
    assert_eq!(layout.justify, Justify::End, "direct align kept");
    assert_eq!(layout.linebreak, LineBreak::NoWrap, "direct softWrap kept");
    assert_eq!(
        app.world().entity(direct_entity).get::<UiTextLimits>(),
        Some(&UiTextLimits {
            max_lines: Some(3),
            overflow: UiTextOverflow::Fade,
        }),
        "direct limits kept"
    );
    assert_eq!(
        app.world()
            .entity(direct_entity)
            .get::<UiTextWidthBasis>()
            .copied(),
        Some(UiTextWidthBasis::LongestLine)
    );

    assert_eq!(color_of(&app, pinned_entity), Color::WHITE);
    assert_eq!(font_of(&app, pinned_entity).font_size, FontSize::Px(14.0));
    let layout = app
        .world()
        .entity(pinned_entity)
        .get::<TextLayout>()
        .expect("layout");
    assert_eq!(
        layout.justify,
        Justify::Start,
        "builder-pinned start blocks ancestor centre"
    );
    assert_eq!(
        app.world().entity(pinned_entity).get::<UiTextLimits>(),
        Some(&UiTextLimits {
            max_lines: Some(2),
            overflow: UiTextOverflow::Clip,
        }),
        "unset maxLines still inherits under pinned defaults"
    );
    assert_eq!(
        app.world()
            .entity(pinned_entity)
            .get::<UiTextWidthBasis>()
            .copied(),
        Some(UiTextWidthBasis::Parent),
        "builder-pinned parent basis blocks ancestor longestLine"
    );
}

#[test]
fn clearing_ancestor_limits_restores_truncated_original() {
    // WP-19-1 live path: an ancestor `maxLines`/`overflow` truncates
    // the descendant (Flutter `widgets/text.dart:666-677`); clearing
    // both live must restore the authored original. The sync
    // downgrades the limits registration to the unlimited/`clip`
    // no-op instead of removing it, so the limits system still runs
    // the restore pass (it only acts on registered entities).
    let mut app = test_app_with_ui();
    let font = app
        .world_mut()
        .resource_mut::<bevy::asset::Assets<bevy::text::Font>>()
        .add(bevy::text::Font::from_bytes(
            include_bytes!("../../../../assets/fonts/Roboto-Regular.ttf").to_vec(),
        ));
    let original = "alpha beta gamma delta epsilon zeta eta theta";
    // The ancestor is a real UI node so the subtree participates in
    // Bevy's layout (a plain component-only parent stays outside the
    // layout tree and its text never shapes at a bound).
    let parent = app
        .world_mut()
        .spawn((
            bevy::ui::Node::default(),
            UiDefaultTextStyle::new()
                .max_lines(2)
                .overflow(UiTextOverflow::Ellipsis),
        ))
        .id();
    let text = spawn_under(
        &mut app,
        parent,
        UiText::new(original).font(font).size(16.0),
    );
    app.world_mut()
        .entity_mut(text)
        .get_mut::<bevy::ui::Node>()
        .expect("UI node")
        .width = bevy::ui::Val::Px(120.0);
    for _ in 0..6 {
        app.update();
    }
    let truncated = text_content(&app, text).expect("text component");
    assert!(
        truncated.ends_with('\u{2026}'),
        "ancestor ellipsis limits truncate the descendant, got {truncated:?}"
    );
    assert!(truncated.len() < original.len(), "text actually truncated");

    {
        let mut style = app
            .world_mut()
            .get_mut::<UiDefaultTextStyle>(parent)
            .expect("ancestor style");
        style.max_lines = None;
        style.overflow = Some(UiTextOverflow::Clip);
    }
    for _ in 0..6 {
        app.update();
    }
    assert_eq!(
        text_content(&app, text).expect("text component"),
        original,
        "clearing the ancestor limits restores the authored original"
    );
    assert_eq!(
        app.world().entity(text).get::<UiTextLimits>(),
        Some(&UiTextLimits {
            max_lines: None,
            overflow: UiTextOverflow::Clip,
        }),
        "registration downgraded to the no-op, not removed"
    );
}

#[test]
fn selectable_text_keeps_limits_suppressed_under_ancestor_limits() {
    // `UiSelectableText` strips limits at spawn because its paint
    // sync owns the text sections (module docs in
    // `display/selectable_text.rs`); the live style sync must not
    // re-register inherited ancestor limits on its text entity,
    // while the plain layout resolution (align/soft-wrap) still
    // applies.
    let mut app = test_app();
    let parent = app
        .world_mut()
        .spawn(
            UiDefaultTextStyle::new()
                .align(UiTextAlign::Center)
                .overflow(UiTextOverflow::Ellipsis)
                .max_lines(2),
        )
        .id();
    let root = spawn_under(
        &mut app,
        parent,
        UiSelectableText::new("selectable descendant").soft_wrap(false),
    );
    app.update();

    let text_entity = app
        .world()
        .entity(root)
        .get::<bevy_ui_foundation::SelectableTextState>()
        .expect("selectable state")
        .text_entity();
    assert_eq!(
        app.world().entity(text_entity).get::<UiTextLimits>(),
        None,
        "ancestor/inner limits stay stripped on the selectable paint owner"
    );
    let layout = app
        .world()
        .entity(text_entity)
        .get::<TextLayout>()
        .expect("layout");
    assert_eq!(
        layout.justify,
        Justify::Center,
        "ancestor align still resolves on the selectable text"
    );
    assert_eq!(
        layout.linebreak,
        LineBreak::NoWrap,
        "explicit softWrap=false still applies"
    );
}

fn text_alpha(app: &bevy::app::App, entity: Entity) -> f32 {
    color_of(app, entity).to_srgba().alpha
}

#[test]
fn opacity_survives_style_sync_rewrites_for_root_and_spans() {
    // #15: the default-style sync re-derives the authored `TextColor`; it
    // must never overwrite the opacity-dimmed colour `propagate_opacity_system`
    // wrote, whichever input marked the sync as changed (media query,
    // ancestor default, base style, runtime opacity, opacity removal).
    let mut app = test_app();
    let (opacity_root, text) = {
        let mut commands = app.world_mut().commands();
        let root = Opacity::new(0.5).spawn_into(&mut commands, None);
        let text = UiText::new("root")
            .spans([UiTextSpan::new("span")])
            .spawn_into(&mut commands, Some(root));
        app.world_mut().flush();
        (root, text)
    };
    let span = children_of(&app, text)[0];
    let assert_dimmed = |app: &bevy::app::App, expected: f32, what: &str| {
        let root_alpha = text_alpha(app, text);
        let span_alpha = text_alpha(app, span);
        assert!(
            (root_alpha - expected).abs() < 1e-4,
            "{what}: root alpha {root_alpha}, expected {expected}"
        );
        assert!(
            (span_alpha - expected).abs() < 1e-4,
            "{what}: span alpha {span_alpha}, expected {expected}"
        );
    };

    app.update();
    assert_dimmed(&app, 0.5, "initial opacity");

    // A media-query change forces the style sync in the same frame.
    app.world_mut().resource_mut::<MediaQueryData>().bold_text = true;
    app.update();
    assert_dimmed(&app, 0.5, "after media change");

    // An ancestor default style change re-derives the authored colour.
    app.world_mut()
        .entity_mut(opacity_root)
        .insert(UiDefaultTextStyle::new().color(Color::srgb(0.0, 1.0, 0.0)));
    app.update();
    assert_dimmed(&app, 0.5, "after ancestor default change");

    // A runtime base-style change re-derives it again.
    app.world_mut()
        .entity_mut(text)
        .get_mut::<UiTextBaseStyle>()
        .expect("base style")
        .color = Some(Color::srgb(0.0, 0.0, 1.0));
    app.update();
    assert_dimmed(&app, 0.5, "after base style change");

    // A runtime opacity change dims further.
    app.world_mut()
        .entity_mut(opacity_root)
        .get_mut::<UiOpacity>()
        .expect("opacity")
        .0 = 0.25;
    app.update();
    assert_dimmed(&app, 0.25, "after opacity change");

    // Removing the opacity restores the authored colour.
    app.world_mut()
        .entity_mut(opacity_root)
        .remove::<UiOpacity>();
    app.update();
    assert_dimmed(&app, 1.0, "after opacity removal");
}

#[test]
fn pane_media_query_overrides_shadow_the_resource_for_their_subtree() {
    // ADAPT-01: Flutter merges the *nearest* `MediaQuery`'s overrides
    // (`widgets/text.dart:731-750` reads `MediaQuery.of(context)`), so
    // a pane-hosted component's `boldText`/spacing override reaches
    // its subtree while text outside the pane keeps the (plain)
    // resource values.
    let mut app = test_app();
    let pane_data = MediaQueryData::default()
        .with_bold_text(true)
        .with_letter_spacing_override(Some(3.0));
    let pane = app
        .world_mut()
        .spawn(MediaQueryDataComponent(pane_data))
        .id();
    let inside = spawn_under(
        &mut app,
        pane,
        UiText::new("inside").weight(FontWeight::LIGHT),
    );
    let outside = spawn_root(&mut app, UiText::new("outside").weight(FontWeight::LIGHT));
    app.update();

    assert_eq!(
        font_of(&app, inside).weight,
        FontWeight::BOLD,
        "the pane boldText override wins inside the pane"
    );
    assert_eq!(
        app.world().entity(inside).get::<LetterSpacing>(),
        Some(&LetterSpacing::Px(3.0)),
        "the pane spacing override wins inside the pane"
    );
    assert_eq!(
        font_of(&app, outside).weight,
        FontWeight::LIGHT,
        "text outside the pane keeps the resource values"
    );
}
