part of '../main.dart';

/// Shared no-op handler so an omitted `onPressed` stays interactive.
void _noop() {}

/// Emphasis levels shared by the gallery's action previews.
enum _ActionVariant { filled, tonal, outlined, elevated, text }

/// Icon-button emphasis levels.
enum _IconButtonVariant { standard, filled, tonal, outlined }

/// Label font family of the gallery theme.
const String _actionFontFamily = 'Inter';

/// Visual size tiers shared by buttons, icon buttons, and split buttons.
///
/// [baseline] mirrors the crate's `Md3ButtonSize::Baseline`: a 40 dp surface
/// clamped to the 48 dp touch target, which is the height the reference
/// gallery shows for every default button.
enum _ActionSize { xs, small, baseline, medium, large, xl }

extension _ActionSizeMetrics on _ActionSize {
  /// Visible container height in logical pixels.
  double get height => switch (this) {
    _ActionSize.xs => 32,
    _ActionSize.small || _ActionSize.baseline => 40,
    _ActionSize.medium => 56,
    _ActionSize.large => 96,
    _ActionSize.xl => 136,
  };

  /// Rendered surface height, clamped to the 48 dp touch target like the crate.
  double get hitHeight => height < 48 ? 48 : height;

  /// Icon-button height, clamped to the 48 dp touch target.
  double get iconHeight => hitHeight;

  /// Minimum visual width in logical pixels.
  ///
  /// Mirrors the crate's `common_button_extent`: the Material 3 baseline tier
  /// keeps Flutter's 64 dp minimum width, every expressive tier sizes down to
  /// the 48 dp touch target.
  double get minWidth => this == _ActionSize.baseline ? 64 : 48;

  /// Horizontal content padding in logical pixels.
  ///
  /// Material 3 Expressive defaults (`elevated_button_defaults_m3e.g.dart` ›
  /// `padding`): `12 / 16 / 24 / 24 / 48 / 64` dp for XS–XL, matching
  /// `Md3ButtonSize::horizontal_padding_dp`.
  double get horizontalPadding => switch (this) {
    _ActionSize.xs => 12,
    _ActionSize.small => 16,
    _ActionSize.baseline => 24,
    _ActionSize.medium => 24,
    _ActionSize.large => 48,
    _ActionSize.xl => 64,
  };

  /// Leading icon edge length of a common button in logical pixels.
  ///
  /// Expressive defaults `20 / 20 / 24 / 32 / 40` for XS–XL, Flutter's
  /// Material 3 baseline `18` (`Md3ButtonSize::icon_size_dp`).
  double get iconSize => switch (this) {
    _ActionSize.xs => 20,
    _ActionSize.small => 20,
    _ActionSize.baseline => 18,
    _ActionSize.medium => 24,
    _ActionSize.large => 32,
    _ActionSize.xl => 40,
  };

  /// Glyph edge length of an icon button in logical pixels.
  ///
  /// Icon buttons follow their own expressive scale
  /// (`icon_button_defaults_m3e.g.dart` › `iconSize`):
  /// `20 / 24 / 24 / 32 / 40` (`Md3ButtonSize::icon_button_icon_size_dp`).
  double get iconButtonGlyphSize => switch (this) {
    _ActionSize.xs => 20,
    _ActionSize.small || _ActionSize.baseline || _ActionSize.medium => 24,
    _ActionSize.large => 32,
    _ActionSize.xl => 40,
  };

  /// Gap between the leading icon and the label in logical pixels.
  ///
  /// Expressive defaults `4 / 8 / 8 / 8 / 12 / 16`
  /// (`Md3ButtonSize::icon_label_gap_dp`).
  double get iconLabelGap => switch (this) {
    _ActionSize.xs => 4,
    _ActionSize.small || _ActionSize.baseline || _ActionSize.medium => 8,
    _ActionSize.large => 12,
    _ActionSize.xl => 16,
  };

  /// Label font size in logical pixels.
  ///
  /// `labelLarge` 14, `titleMedium` 16, `headlineSmall` 24, and
  /// `headlineLarge` 32, mirroring `Md3ButtonSize::label_token`.
  double get fontSize => switch (this) {
    _ActionSize.xs || _ActionSize.small || _ActionSize.baseline => 14,
    _ActionSize.medium => 16,
    _ActionSize.large => 24,
    _ActionSize.xl => 32,
  };

  /// Label font weight; the headline tiers use the regular brand weight.
  FontWeight get fontWeight => switch (this) {
    _ActionSize.xs ||
    _ActionSize.small ||
    _ActionSize.baseline ||
    _ActionSize.medium => FontWeight.w500,
    _ActionSize.large || _ActionSize.xl => FontWeight.w400,
  };

  /// Corner radius used by square variants.
  ///
  /// Expressive defaults `8 / 8 / 12 / 12 / 16 / 16`
  /// (`Md3ButtonSize::square_corner_dp`).
  double get squareRadius => switch (this) {
    _ActionSize.xs || _ActionSize.small => 8,
    _ActionSize.baseline || _ActionSize.medium => 12,
    _ActionSize.large || _ActionSize.xl => 16,
  };
}

/// Paints the crate's Material 3 shadow behind [child] and lets it rise on
/// hover like an M3 elevation transition.
///
/// The reference gallery derives its shadows from `ElevationLevel`: level 1
/// (lowered FABs) uses a 20% shadow with a 3 dp blur and a 1 dp down offset,
/// level 3 (FABs and extended FABs) uses 24%, 10 dp, and 4 dp. Flutter's engine
/// shadow is offset and blurred differently, so the gallery paints the crate's
/// geometry directly and interpolates between the resting and hovered levels
/// over `kThemeChangeDuration`.
class _ActionShadow extends StatefulWidget {
  const _ActionShadow({
    required this.borderRadius,
    required this.child,
    this.level = 3,
    this.hoverLevel = 4,
  });

  final BorderRadius borderRadius;
  final Widget child;

  /// Resting elevation level of the surface.
  final int level;

  /// Elevation level painted while a pointer hovers the surface.
  final int hoverLevel;

  @override
  State<_ActionShadow> createState() => _ActionShadowState();
}

class _ActionShadowState extends State<_ActionShadow> {
  bool _hovered = false;

  static BoxShadow _boxShadow(ColorScheme scheme, int level) {
    final (
      double alpha,
      double offsetY,
      double spread,
      double blur,
    ) = switch (level) {
      1 => (0.20, 1.0, 0.5, 3.0),
      2 => (0.22, 2.0, 1.0, 6.0),
      3 => (0.24, 4.0, 1.5, 10.0),
      _ => (0.26, 6.0, 2.0, 14.0),
    };
    return BoxShadow(
      color: scheme.shadow.withValues(alpha: alpha),
      offset: Offset(0, offsetY),
      spreadRadius: spread,
      blurRadius: blur,
    );
  }

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final int level = _hovered ? widget.hoverLevel : widget.level;
    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: AnimatedContainer(
        // Reduced motion snaps the elevation instead of tweening it.
        duration: MediaQuery.of(context).disableAnimations
            ? Duration.zero
            : kThemeChangeDuration,
        curve: Curves.easeInOut,
        decoration: BoxDecoration(
          borderRadius: widget.borderRadius,
          boxShadow: <BoxShadow>[_boxShadow(scheme, level)],
        ),
        child: widget.child,
      ),
    );
  }
}

/// Builds one of Flutter's Material 3 button styles around [child].
///
/// The elevation is deliberately left to the Material defaults, so an elevated
/// button rests at 1 dp and rises to the M3 3 dp hover level over
/// `kThemeChangeDuration` instead of being pinned flat by the gallery.
Widget _rawActionButton(
  _ActionVariant variant, {
  required Widget child,
  VoidCallback? onPressed,
  ButtonStyle? style,
}) {
  return switch (variant) {
    _ActionVariant.filled => FilledButton(
      onPressed: onPressed,
      style: style,
      child: child,
    ),
    _ActionVariant.tonal => FilledButton.tonal(
      onPressed: onPressed,
      style: style,
      child: child,
    ),
    _ActionVariant.outlined => OutlinedButton(
      onPressed: onPressed,
      style: style,
      child: child,
    ),
    _ActionVariant.elevated => ElevatedButton(
      onPressed: onPressed,
      style: style,
      child: child,
    ),
    _ActionVariant.text => TextButton(
      onPressed: onPressed,
      style: style,
      child: child,
    ),
  };
}

/// Mirrors the M3 disabled action palette (`StateLayerTokens`).
///
/// A disabled action keeps its shape but paints an `onSurface` container /
/// outline at 12 % and an `onSurface` label / icon at 38 %, at elevation
/// level 0. The alpha values are the crate's `DISABLED_CONTAINER` /
/// `DISABLED_CONTENT` tokens.
ButtonStyle _disabledButtonStyle(
  ColorScheme scheme, {
  bool contained = false,
  bool outlined = false,
}) {
  final Color container = scheme.onSurface.withValues(alpha: 0.12);
  final Color content = scheme.onSurface.withValues(alpha: 0.38);
  return ButtonStyle(
    backgroundColor: contained
        ? WidgetStatePropertyAll<Color>(container)
        : const WidgetStatePropertyAll<Color>(Colors.transparent),
    foregroundColor: WidgetStatePropertyAll<Color>(content),
    iconColor: WidgetStatePropertyAll<Color>(content),
    overlayColor: const WidgetStatePropertyAll<Color>(Colors.transparent),
    elevation: const WidgetStatePropertyAll<double>(0),
    shadowColor: const WidgetStatePropertyAll<Color>(Colors.transparent),
    side: outlined
        ? WidgetStatePropertyAll<BorderSide>(BorderSide(color: container))
        : const WidgetStatePropertyAll<BorderSide>(BorderSide.none),
  );
}

/// Builds a labelled common button with an optional leading icon.
Widget _actionButton(
  _ActionVariant variant,
  String label, {
  IconData? icon,
  double? iconSize,
  double iconLabelGap = 8,
  bool enabled = true,
  ButtonStyle? style,
  VoidCallback? onPressed,
}) {
  final Widget child = icon == null
      ? Text(label)
      : Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(icon, size: iconSize),
            SizedBox(width: iconLabelGap),
            Text(label),
          ],
        );
  return _rawActionButton(
    variant,
    child: child,
    style: style ?? _sizeButtonStyle(_ActionSize.baseline),
    onPressed: onPressed ?? (enabled ? () {} : null),
  );
}

/// Builds a common button through the framework's own `.icon` constructor so
/// the real `IconAlignment` parameter decides the icon/label order.
Widget _alignedIconButton(
  _ActionVariant variant,
  String label, {
  required IconData icon,
  required IconAlignment alignment,
  ButtonStyle? style,
}) {
  final Widget labelText = Text(label);
  final Widget leadingIcon = Icon(icon);
  final ButtonStyle effectiveStyle =
      style ?? _sizeButtonStyle(_ActionSize.baseline);
  final VoidCallback onPressed = _noop;
  return switch (variant) {
    _ActionVariant.filled => FilledButton.icon(
      onPressed: onPressed,
      style: effectiveStyle,
      icon: leadingIcon,
      label: labelText,
      iconAlignment: alignment,
    ),
    _ActionVariant.tonal => FilledButton.tonalIcon(
      onPressed: onPressed,
      style: effectiveStyle,
      icon: leadingIcon,
      label: labelText,
      iconAlignment: alignment,
    ),
    _ActionVariant.outlined => OutlinedButton.icon(
      onPressed: onPressed,
      style: effectiveStyle,
      icon: leadingIcon,
      label: labelText,
      iconAlignment: alignment,
    ),
    _ActionVariant.elevated => ElevatedButton.icon(
      onPressed: onPressed,
      style: effectiveStyle,
      icon: leadingIcon,
      label: labelText,
      iconAlignment: alignment,
    ),
    _ActionVariant.text => TextButton.icon(
      onPressed: onPressed,
      style: effectiveStyle,
      icon: leadingIcon,
      label: labelText,
      iconAlignment: alignment,
    ),
  };
}

/// Style for the XS–XL size tiers.
ButtonStyle _sizeButtonStyle(_ActionSize size, {bool square = false}) {
  return ButtonStyle(
    minimumSize: WidgetStatePropertyAll<Size>(
      Size(size.minWidth, size.hitHeight),
    ),
    padding: WidgetStatePropertyAll<EdgeInsetsGeometry>(
      EdgeInsets.symmetric(horizontal: size.horizontalPadding),
    ),
    textStyle: WidgetStatePropertyAll<TextStyle>(
      TextStyle(
        fontFamily: _actionFontFamily,
        fontSize: size.fontSize,
        fontWeight: size.fontWeight,
      ),
    ),
    iconSize: WidgetStatePropertyAll<double>(size.iconSize),
    shape: WidgetStatePropertyAll<OutlinedBorder>(
      RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(
          square ? size.squareRadius : size.hitHeight / 2,
        ),
      ),
    ),
  );
}

/// Square corner treatment with a size-dependent radius.
ButtonStyle _squareStyle(double radius) {
  return ButtonStyle(
    shape: WidgetStatePropertyAll<OutlinedBorder>(
      RoundedRectangleBorder(borderRadius: BorderRadius.circular(radius)),
    ),
  );
}

/// Style for an icon button in one size tier.
ButtonStyle _iconButtonStyle(_ActionSize size, {bool square = false}) {
  return IconButton.styleFrom(
    minimumSize: Size(48, size.iconHeight),
    fixedSize: Size(48, size.iconHeight),
    padding: EdgeInsets.zero,
    iconSize: size.iconButtonGlyphSize,
    tapTargetSize: MaterialTapTargetSize.shrinkWrap,
    shape: RoundedRectangleBorder(
      borderRadius: BorderRadius.circular(
        square ? size.squareRadius : size.iconHeight / 2,
      ),
    ),
  );
}

/// Disabled icon-button palette (`_IconButtonDefaultsM3`).
///
/// Filled and tonal surfaces keep an `onSurface` container at 12 %, an outlined
/// toggle keeps it only while selected (an unselected outlined button keeps the
/// transparent surface and a 12 % outline), and every glyph is `onSurface` at
/// 38 % — the same roles as the crate's disabled `IconButton::colors`.
ButtonStyle _disabledIconButtonStyle(
  ColorScheme scheme, {
  bool contained = false,
  bool outlined = false,
  bool selected = false,
  _ActionSize size = _ActionSize.medium,
}) {
  final Color container = scheme.onSurface.withValues(alpha: 0.12);
  final Color content = scheme.onSurface.withValues(alpha: 0.38);
  final bool filled = contained || (outlined && selected);
  return _iconButtonStyle(size).copyWith(
    foregroundColor: WidgetStatePropertyAll<Color>(content),
    backgroundColor: WidgetStatePropertyAll<Color>(
      filled ? container : Colors.transparent,
    ),
    side: WidgetStatePropertyAll<BorderSide>(
      outlined && !selected ? BorderSide(color: container) : BorderSide.none,
    ),
  );
}

/// Builds one icon-button variant with a shared size and shape.
Widget _iconButton(
  _IconButtonVariant variant, {
  required IconData icon,
  required String tooltip,
  IconData? selectedIcon,
  _ActionSize size = _ActionSize.medium,
  bool square = false,
  bool? isSelected,
  ButtonStyle? style,
  VoidCallback? onPressed = _noop,
}) {
  final ButtonStyle effectiveStyle =
      style ?? _iconButtonStyle(size, square: square);
  final Widget child = Icon(icon);
  final Widget? selectedChild = selectedIcon == null
      ? null
      : Icon(selectedIcon);
  return switch (variant) {
    _IconButtonVariant.standard => IconButton(
      onPressed: onPressed,
      tooltip: tooltip,
      isSelected: isSelected,
      style: effectiveStyle,
      icon: child,
      selectedIcon: selectedChild,
    ),
    _IconButtonVariant.filled => IconButton.filled(
      onPressed: onPressed,
      tooltip: tooltip,
      isSelected: isSelected,
      style: effectiveStyle,
      icon: child,
      selectedIcon: selectedChild,
    ),
    _IconButtonVariant.tonal => IconButton.filledTonal(
      onPressed: onPressed,
      tooltip: tooltip,
      isSelected: isSelected,
      style: effectiveStyle,
      icon: child,
      selectedIcon: selectedChild,
    ),
    _IconButtonVariant.outlined => IconButton.outlined(
      onPressed: onPressed,
      tooltip: tooltip,
      isSelected: isSelected,
      style: effectiveStyle,
      icon: child,
      selectedIcon: selectedChild,
    ),
  };
}

/// One entry of the connected button-group row.
class _ButtonGroupEntry {
  const _ButtonGroupEntry(this.variant, this.label);

  final _ActionVariant variant;
  final String label;
}

/// Style that flattens the inner corners of a connected group.
ButtonStyle _connectedGroupStyle(int index, int length) {
  final double radius = _ActionSize.small.hitHeight / 2;
  final BorderRadius borderRadius;
  if (index == 0) {
    borderRadius = BorderRadius.horizontal(left: Radius.circular(radius));
  } else if (index == length - 1) {
    borderRadius = BorderRadius.horizontal(right: Radius.circular(radius));
  } else {
    borderRadius = BorderRadius.zero;
  }
  return _sizeButtonStyle(_ActionSize.small).copyWith(
    shape: WidgetStatePropertyAll<OutlinedBorder>(
      RoundedRectangleBorder(borderRadius: borderRadius),
    ),
  );
}

/// A split button: a primary action plus an adjacent menu trigger.
class _SplitButton extends StatelessWidget {
  const _SplitButton({
    required this.variant,
    required this.label,
    this.size = _ActionSize.medium,
    this.enabled = true,
  });

  final _ActionVariant variant;
  final String label;
  final _ActionSize size;
  final bool enabled;

  @override
  Widget build(BuildContext context) {
    final ColorScheme scheme = Theme.of(context).colorScheme;
    final double radius = size.hitHeight / 2;
    final ButtonStyle baseStyle = _sizeButtonStyle(size);
    final ButtonStyle primaryStyle =
        (enabled
                ? baseStyle
                : baseStyle.merge(
                    _disabledButtonStyle(
                      scheme,
                      contained:
                          variant == _ActionVariant.filled ||
                          variant == _ActionVariant.tonal ||
                          variant == _ActionVariant.elevated,
                      outlined: variant == _ActionVariant.outlined,
                    ),
                  ))
            .copyWith(
              shape: WidgetStatePropertyAll<OutlinedBorder>(
                RoundedRectangleBorder(
                  borderRadius: BorderRadius.horizontal(
                    left: Radius.circular(radius),
                  ),
                ),
              ),
            );
    final ButtonStyle triggerStyle = IconButton.styleFrom(
      minimumSize: Size(48, size.hitHeight),
      fixedSize: Size(48, size.hitHeight),
      padding: EdgeInsets.zero,
      // The trigger is a real icon button, so it follows the icon-button glyph
      // scale rather than the common-button icon size.
      iconSize: size.iconButtonGlyphSize,
      tapTargetSize: MaterialTapTargetSize.shrinkWrap,
      disabledForegroundColor: scheme.onSurface.withValues(alpha: 0.38),
      side: enabled
          ? null
          : BorderSide(color: scheme.onSurface.withValues(alpha: 0.12)),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.horizontal(right: Radius.circular(radius)),
      ),
    );
    final VoidCallback? onPressed = enabled ? () {} : null;
    final Widget triggerIcon = const Icon(Icons.arrow_drop_down);

    // The elevated and text variants use a standard icon-button trigger, just
    // like the Rust split button does.
    final Widget trigger = switch (variant) {
      _ActionVariant.filled => IconButton.filled(
        onPressed: onPressed,
        tooltip: 'Open menu',
        style: triggerStyle,
        icon: triggerIcon,
      ),
      _ActionVariant.tonal => IconButton.filledTonal(
        onPressed: onPressed,
        tooltip: 'Open menu',
        style: triggerStyle,
        icon: triggerIcon,
      ),
      _ActionVariant.outlined => IconButton.outlined(
        onPressed: onPressed,
        tooltip: 'Open menu',
        style: triggerStyle,
        icon: triggerIcon,
      ),
      _ActionVariant.elevated || _ActionVariant.text => IconButton(
        onPressed: onPressed,
        tooltip: 'Open menu',
        style: triggerStyle,
        icon: triggerIcon,
      ),
    };

    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        _actionButton(variant, label, enabled: enabled, style: primaryStyle),
        const SizedBox(width: 2),
        trigger,
      ],
    );
  }
}

/// An extended FAB in the 56 / 80 / 96 dp expressive tiers.
class _ExtendedFab extends StatelessWidget {
  const _ExtendedFab({
    required this.label,
    required this.height,
    required this.iconSize,
    required this.fontSize,
    required this.horizontalPadding,
    this.background,
    this.foreground,
    this.enabled = true,
  });

  final String label;
  final double height;
  final double iconSize;
  final double fontSize;
  final EdgeInsetsGeometry horizontalPadding;

  /// Container colour; defaults to the primary container role.
  final Color? background;

  /// Icon and label colour; defaults to the on-primary-container role.
  final Color? foreground;
  final bool enabled;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    // M3 disabled FAB: an `onSurface` container at 12 %, `onSurface` content at
    // 38 % and no cast shadow (elevation level 0).
    final Color container = enabled
        ? (background ?? scheme.primaryContainer)
        : scheme.onSurface.withValues(alpha: 0.12);
    final Color content = enabled
        ? (foreground ?? scheme.onPrimaryContainer)
        : scheme.onSurface.withValues(alpha: 0.38);

    final Widget surface = Material(
      color: container,
      elevation: 0,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
      child: InkWell(
        onTap: enabled ? () {} : null,
        borderRadius: BorderRadius.circular(16),
        child: Container(
          height: height,
          padding: horizontalPadding,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(Icons.edit_outlined, size: iconSize, color: content),
              const SizedBox(width: 8),
              Text(
                label,
                style: TextStyle(
                  fontFamily: _actionFontFamily,
                  fontSize: fontSize,
                  fontWeight: FontWeight.w500,
                  color: content,
                ),
              ),
            ],
          ),
        ),
      ),
    );

    if (!enabled) {
      return surface;
    }
    return _ActionShadow(
      borderRadius: BorderRadius.circular(16),
      level: 3,
      hoverLevel: 4,
      child: surface,
    );
  }
}

/// Extended FAB in one colour role at the small tier.
Widget _extendedColorFab(String label, Color background, Color foreground) {
  return _ExtendedFab(
    label: label,
    height: 56,
    iconSize: 24,
    fontSize: 14,
    horizontalPadding: const EdgeInsets.only(left: 16, right: 20),
    background: background,
    foreground: foreground,
  );
}

/// A Material 3 FAB with an explicit diameter, corner radius, and icon size.
///
/// Flutter only ships regular/small/large constructors; the theme override
/// lets the gallery expose the exact expressive dp tiers.
Widget _fab(
  BuildContext context, {
  required String tooltip,
  IconData icon = Icons.add,
  double diameter = 56,
  double radius = 16,
  double iconSize = 24,
  Color? background,
  Color? foreground,
  int shadowLevel = 3,
  VoidCallback? onPressed = _noop,
}) {
  final scheme = Theme.of(context).colorScheme;
  final bool enabled = onPressed != null;
  // M3 disabled FAB: `onSurface` at 12 % container, 38 % content, level 0.
  final Color container = enabled
      ? (background ?? scheme.primaryContainer)
      : scheme.onSurface.withValues(alpha: 0.12);
  final Color content = enabled
      ? (foreground ?? scheme.onPrimaryContainer)
      : scheme.onSurface.withValues(alpha: 0.38);

  final Widget fab = Theme(
    data: Theme.of(context).copyWith(
      floatingActionButtonTheme: FloatingActionButtonThemeData(
        sizeConstraints: BoxConstraints.tightFor(
          width: diameter,
          height: diameter,
        ),
        iconSize: iconSize,
      ),
    ),
    child: FloatingActionButton(
      heroTag: null,
      tooltip: tooltip,
      onPressed: onPressed,
      elevation: 0,
      disabledElevation: 0,
      backgroundColor: container,
      foregroundColor: content,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(radius),
      ),
      child: Icon(icon),
    ),
  );

  if (!enabled) {
    return fab;
  }
  return _ActionShadow(
    borderRadius: BorderRadius.circular(radius),
    level: shadowLevel,
    hoverLevel: shadowLevel <= 1 ? 2 : 4,
    child: fab,
  );
}

/// Expandable FAB menu with an anchored close button and two actions.
class _FabMenu extends StatefulWidget {
  const _FabMenu({this.initiallyOpen = false, this.disabled = false});

  final bool initiallyOpen;
  final bool disabled;

  @override
  State<_FabMenu> createState() => _FabMenuState();
}

class _FabMenuState extends State<_FabMenu> {
  late bool _open = widget.initiallyOpen;

  @override
  Widget build(BuildContext context) {
    final bool enabled = !widget.disabled;
    final VoidCallback? actionPressed = enabled
        ? () => setState(() => _open = false)
        : null;
    final VoidCallback? triggerPressed = enabled
        ? () => setState(() => _open = true)
        : null;
    final VoidCallback? closePressed = enabled
        ? () => setState(() => _open = false)
        : null;

    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.end,
      children: [
        _fabSlot(
          visible: _open,
          child: _fab(
            context,
            tooltip: 'Edit',
            icon: Icons.edit_outlined,
            onPressed: actionPressed,
          ),
        ),
        const SizedBox(height: 12),
        _fabSlot(
          visible: _open,
          child: _fab(
            context,
            tooltip: 'Share',
            icon: Icons.share_outlined,
            onPressed: actionPressed,
          ),
        ),
        const SizedBox(height: 12),
        _fabSlot(
          visible: _open,
          child: _iconButton(
            _IconButtonVariant.standard,
            icon: Icons.close,
            tooltip: 'Close menu',
            onPressed: closePressed,
          ),
        ),
        const SizedBox(height: 12),
        _fabSlot(
          visible: !_open,
          child: _fab(
            context,
            tooltip: 'Open menu',
            icon: Icons.add,
            onPressed: triggerPressed,
          ),
        ),
      ],
    );
  }

  /// Reserves the slot of a hidden FAB like the crate's `Visibility::Hidden`,
  /// which keeps the closed trigger bottom-aligned with the open menu.
  Widget _fabSlot({required bool visible, required Widget child}) {
    return Visibility(
      visible: visible,
      maintainSize: true,
      maintainAnimation: true,
      maintainState: true,
      child: child,
    );
  }
}

/// How far the Flutter body has to move up to sit on the Bevy rows.
///
/// Bevy rounds the 20 sp section title into a 24 dp line box while Flutter's
/// Inter title occupies 30 dp, so the body would start 5 dp too low. The first
/// group lifts its caption by this amount and trims the same amount from the
/// caption gap, which moves the caption and every following row back onto the
/// Rust rows and keeps the section height in sync (same compensation as
/// `_liftedBody` in `selection.dart`).
const double _actionBodyLift = 5;

/// One caption plus its action row, using the crate's 10 dp column gap.
class _ActionGroup extends StatelessWidget {
  const _ActionGroup({
    required this.caption,
    required this.child,
    this.first = false,
  });

  final String caption;
  final Widget child;

  /// The first group directly follows the section title and needs no gap.
  final bool first;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final Widget captionText = Text(
      caption,
      style: TextStyle(
        fontFamily: _actionFontFamily,
        fontSize: 12,
        height: 1.25,
        color: scheme.onSurfaceVariant,
      ),
    );
    return Padding(
      padding: EdgeInsets.only(top: first ? 0 : 10),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          // The lift is paint-only, so the layout height shrinks through the
          // reduced caption gap below instead of a negative padding.
          if (first)
            Transform.translate(
              offset: const Offset(0, -_actionBodyLift),
              child: captionText,
            )
          else
            captionText,
          SizedBox(height: first ? 10 - _actionBodyLift : 10),
          child,
        ],
      ),
    );
  }
}

/// A Material 3 segmented button that mirrors `Md3SegmentedButton::spawn`.
///
/// The framework widget owns the geometry (a 48 dp touch target around the
/// 40 dp bar), the single connected 1 dp outline, the dividers between the
/// segments and the disabled 12 %/38 % tokens, so the gallery only supplies the
/// label row — including the reserved 18 dp checkmark slot — and the selection
/// callback. [multi] mirrors the crate's single/multi selection mode.
class _ActionSegmentedRow extends StatelessWidget {
  const _ActionSegmentedRow({
    required this.labels,
    required this.selected,
    required this.onTap,
    this.multi = false,
    this.selectedIcon = Icons.check,
  });

  final List<String> labels;
  final Set<int> selected;
  final ValueChanged<int>? onTap;

  /// Whether more than one segment may be selected at a time.
  final bool multi;

  /// Glyph painted in the reserved trailing slot of a selected segment.
  ///
  /// Defaults to the framework checkmark; the "Selected icon" group overrides
  /// it to mirror `Md3SegmentedButton::selected_icon`.
  final IconData selectedIcon;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final bool enabled = onTap != null;
    return Align(
      alignment: AlignmentDirectional.centerStart,
      // The unfiltered gallery grid is narrower than the connected bar;
      // scaling down keeps every label intact instead of overflowing.
      child: FittedBox(
        fit: BoxFit.scaleDown,
        alignment: AlignmentDirectional.centerStart,
        child: SegmentedButton<int>(
          segments: <ButtonSegment<int>>[
            for (var index = 0; index < labels.length; index++)
              ButtonSegment<int>(value: index, label: _segmentLabel(index)),
          ],
          selected: selected,
          multiSelectionEnabled: multi,
          // Rust's multi-select group may end up empty; the single-select
          // group keeps exactly one segment.
          emptySelectionAllowed: multi,
          // The checkmark is part of the label row so it reserves its 18 dp
          // slot like Rust's `Visibility::Hidden` node; the built-in selected
          // icon would replace the leading icon of a segment.
          showSelectedIcon: false,
          style: ButtonStyle(
            // One connected bar: 1 dp `outline` around the 40 dp surfaces and
            // 12 % `onSurface` while the whole group is disabled.
            side: WidgetStateProperty.resolveWith<BorderSide>(
              (Set<WidgetState> states) => BorderSide(
                color: states.contains(WidgetState.disabled)
                    ? scheme.onSurface.withValues(alpha: 0.12)
                    : scheme.outline,
              ),
            ),
            // Disabled fills/content use the crate's 12 %/38 % tokens; the
            // selected enabled segment keeps the M3 secondary container.
            backgroundColor: WidgetStateProperty.resolveWith<Color?>((
              Set<WidgetState> states,
            ) {
              if (states.contains(WidgetState.disabled)) {
                return states.contains(WidgetState.selected)
                    ? scheme.onSurface.withValues(alpha: 0.12)
                    : null;
              }
              return states.contains(WidgetState.selected)
                  ? scheme.secondaryContainer
                  : null;
            }),
            foregroundColor: WidgetStateProperty.resolveWith<Color>((
              Set<WidgetState> states,
            ) {
              if (states.contains(WidgetState.disabled)) {
                return scheme.onSurface.withValues(alpha: 0.38);
              }
              return states.contains(WidgetState.selected)
                  ? scheme.onSecondaryContainer
                  : scheme.onSurface;
            }),
            // 4 dp vertical padding makes up the 40 dp bar; the framework adds
            // the remaining 8 dp of the 48 dp touch target.
            padding: const WidgetStatePropertyAll<EdgeInsetsGeometry>(
              EdgeInsets.symmetric(horizontal: 12, vertical: 4),
            ),
            // Keep the 40 dp visual bar on desktop, where the default density
            // is compact and would shave a pixel off it.
            visualDensity: VisualDensity.standard,
            tapTargetSize: MaterialTapTargetSize.padded,
            shape: const WidgetStatePropertyAll<OutlinedBorder>(
              RoundedRectangleBorder(
                borderRadius: BorderRadius.all(Radius.circular(20)),
              ),
            ),
          ),
          onSelectionChanged: enabled
              ? (Set<int> next) {
                  // The gallery keeps its per-index toggle callback: the one
                  // segment that differs between the old and new sets is the
                  // segment the user pressed.
                  final Set<int> touched = next
                      .difference(selected)
                      .union(selected.difference(next));
                  if (touched.isNotEmpty) {
                    onTap!(touched.first);
                  }
                }
              : null,
        ),
      ),
    );
  }

  Widget _segmentLabel(int index) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Text(
          labels[index],
          // The colour is inherited from the segment's foreground resolver so
          // it follows selected/hover/pressed/disabled states.
          style: const TextStyle(
            fontFamily: _actionFontFamily,
            fontSize: 14,
            fontWeight: FontWeight.w500,
          ),
        ),
        const SizedBox(width: 8),
        Visibility(
          visible: selected.contains(index),
          maintainSize: true,
          maintainAnimation: true,
          maintainState: true,
          child: Icon(selectedIcon, size: 18),
        ),
      ],
    );
  }
}

/// Outlined button that paints its 1 dp side `primary` while focused.
///
/// Flutter's `_OutlinedButtonDefaultsM3.side` keeps `outline` in every state,
/// so the gallery resolves the focus side itself — the same override the
/// crate's `sync_outlined_button_focus_borders_system` applies on the Bevy
/// side. Tapping the button requests focus, and `Tab` walks the row.
class _FocusBorderButton extends StatefulWidget {
  const _FocusBorderButton({required this.label});

  final String label;

  @override
  State<_FocusBorderButton> createState() => _FocusBorderButtonState();
}

class _FocusBorderButtonState extends State<_FocusBorderButton> {
  final FocusNode _focusNode = FocusNode(
    debugLabel: 'md3-gallery-focus-border',
  );

  @override
  void dispose() {
    _focusNode.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    final ButtonStyle style = _sizeButtonStyle(_ActionSize.baseline).copyWith(
      side: WidgetStateProperty.resolveWith<BorderSide?>((
        Set<WidgetState> states,
      ) {
        if (states.contains(WidgetState.disabled)) {
          return BorderSide(color: scheme.onSurface.withValues(alpha: 0.12));
        }
        return BorderSide(
          color: states.contains(WidgetState.focused)
              ? scheme.primary
              : scheme.outline,
        );
      }),
    );
    return OutlinedButton(
      focusNode: _focusNode,
      style: style,
      onPressed: _focusNode.requestFocus,
      child: Text(widget.label),
    );
  }
}

class _ActionsSection extends StatefulWidget {
  const _ActionsSection();

  @override
  State<_ActionsSection> createState() => _ActionsSectionState();
}

class _ActionsSectionState extends State<_ActionsSection> {
  /// Toggle labels whose selected state is currently active.
  final Set<String> _toggles = <String>{
    'Selected',
    'Filled on',
    'Star selected',
    'Filled selected',
    'Std sel',
    'Filled sel',
    'Tonal sel',
    'Outlined sel',
    'Std disabled sel',
    'Filled disabled sel',
    'Tonal disabled sel',
    'Outlined disabled sel',
  };

  Set<int> _segmentedSingle = <int>{1};
  Set<int> _segmentedMulti = <int>{0, 2};
  Set<int> _segmentedCustom = <int>{0};

  bool _isOn(String label) => _toggles.contains(label);

  void _toggle(String label) {
    setState(() {
      if (!_toggles.add(label)) {
        _toggles.remove(label);
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;

    return _Section(
      title: 'Actions',
      children: [
        _ActionGroup(
          first: true,
          caption: 'Buttons – Variants',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [
              _actionButton(_ActionVariant.filled, 'Filled'),
              _actionButton(_ActionVariant.tonal, 'Tonal'),
              _actionButton(_ActionVariant.outlined, 'Outlined'),
              _actionButton(_ActionVariant.elevated, 'Elevated'),
              _actionButton(_ActionVariant.text, 'Text'),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Buttons – Sizes',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              for (final (label, size) in [
                ('XS', _ActionSize.xs),
                ('S', _ActionSize.small),
                ('M', _ActionSize.medium),
                ('L', _ActionSize.large),
                ('XL', _ActionSize.xl),
              ])
                _actionButton(
                  _ActionVariant.filled,
                  label,
                  style: _sizeButtonStyle(size),
                ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Buttons – Sizes (square)',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              for (final (label, size) in [
                ('XS', _ActionSize.xs),
                ('S', _ActionSize.small),
                ('M', _ActionSize.medium),
                ('L', _ActionSize.large),
                ('XL', _ActionSize.xl),
              ])
                _actionButton(
                  _ActionVariant.filled,
                  label,
                  style: _sizeButtonStyle(size, square: true),
                ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Buttons – Shapes',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [
              _actionButton(_ActionVariant.filled, 'Round'),
              _actionButton(
                _ActionVariant.filled,
                'Square',
                style: _squareStyle(12),
              ),
              _actionButton(_ActionVariant.outlined, 'Outlined round'),
              _actionButton(
                _ActionVariant.outlined,
                'Outlined square',
                style: _squareStyle(12),
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Buttons – With icon',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [
              _actionButton(_ActionVariant.filled, 'Add', icon: Icons.add),
              _actionButton(
                _ActionVariant.tonal,
                'Edit',
                icon: Icons.edit_outlined,
              ),
              _actionButton(
                _ActionVariant.outlined,
                'Share',
                icon: Icons.share_outlined,
              ),
              _actionButton(
                _ActionVariant.elevated,
                'Download',
                icon: Icons.download_outlined,
              ),
              _actionButton(
                _ActionVariant.text,
                'Delete',
                icon: Icons.delete_outline,
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Buttons – Icon alignment',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [
              _alignedIconButton(
                _ActionVariant.filled,
                'Start',
                icon: Icons.add,
                alignment: IconAlignment.start,
              ),
              _alignedIconButton(
                _ActionVariant.filled,
                'End',
                icon: Icons.add,
                alignment: IconAlignment.end,
              ),
              _alignedIconButton(
                _ActionVariant.outlined,
                'Outlined start',
                icon: Icons.edit_outlined,
                alignment: IconAlignment.start,
              ),
              _alignedIconButton(
                _ActionVariant.outlined,
                'Outlined end',
                icon: Icons.edit_outlined,
                alignment: IconAlignment.end,
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Buttons – Toggle',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [
              _actionButton(
                _ActionVariant.outlined,
                'Selected',
                icon: Icons.check,
                onPressed: () => _toggle('Selected'),
              ),
              _actionButton(
                _ActionVariant.outlined,
                'Unselected',
                icon: Icons.star_border,
                onPressed: () => _toggle('Unselected'),
              ),
              _actionButton(
                _ActionVariant.filled,
                'Filled on',
                icon: Icons.check,
                onPressed: () => _toggle('Filled on'),
              ),
              _actionButton(
                _ActionVariant.tonal,
                'Tonal off',
                icon: Icons.star_border,
                onPressed: () => _toggle('Tonal off'),
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Buttons – Disabled',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [
              _actionButton(
                _ActionVariant.filled,
                'Filled',
                enabled: false,
                style: _sizeButtonStyle(_ActionSize.baseline)
                    .merge(_disabledButtonStyle(scheme, contained: true)),
              ),
              _actionButton(
                _ActionVariant.tonal,
                'Tonal',
                enabled: false,
                style: _sizeButtonStyle(_ActionSize.baseline)
                    .merge(_disabledButtonStyle(scheme, contained: true)),
              ),
              _actionButton(
                _ActionVariant.outlined,
                'Outlined',
                enabled: false,
                style: _sizeButtonStyle(_ActionSize.baseline)
                    .merge(_disabledButtonStyle(scheme, outlined: true)),
              ),
              _actionButton(
                _ActionVariant.elevated,
                'Elevated',
                enabled: false,
                style: _sizeButtonStyle(_ActionSize.baseline)
                    .merge(_disabledButtonStyle(scheme, contained: true)),
              ),
              _actionButton(
                _ActionVariant.text,
                'Text',
                enabled: false,
                style: _sizeButtonStyle(_ActionSize.baseline)
                    .merge(_disabledButtonStyle(scheme)),
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Buttons – Hover elevation',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              _actionButton(_ActionVariant.filled, 'Filled hover'),
              _actionButton(_ActionVariant.tonal, 'Tonal hover'),
              _actionButton(_ActionVariant.elevated, 'Elevated hover'),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Buttons – Outlined focus',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            children: const [
              _FocusBorderButton(label: 'Focus A'),
              _FocusBorderButton(label: 'Focus B'),
              _FocusBorderButton(label: 'Focus C'),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Icon buttons – Variants',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [
              _iconButton(
                _IconButtonVariant.standard,
                icon: Icons.favorite_border,
                tooltip: 'Favourite',
              ),
              _iconButton(
                _IconButtonVariant.filled,
                icon: Icons.add,
                tooltip: 'Add',
              ),
              _iconButton(
                _IconButtonVariant.tonal,
                icon: Icons.edit_outlined,
                tooltip: 'Edit',
              ),
              _iconButton(
                _IconButtonVariant.outlined,
                icon: Icons.delete_outline,
                tooltip: 'Delete',
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Icon buttons – Toggle',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [
              _iconButton(
                _IconButtonVariant.standard,
                icon: Icons.star_border,
                tooltip: 'Star selected',
                isSelected: _isOn('Star selected'),
                onPressed: () => _toggle('Star selected'),
              ),
              _iconButton(
                _IconButtonVariant.standard,
                icon: Icons.star_border,
                tooltip: 'Star unselected',
                isSelected: _isOn('Star unselected'),
                onPressed: () => _toggle('Star unselected'),
              ),
              _iconButton(
                _IconButtonVariant.filled,
                icon: Icons.star_border,
                tooltip: 'Filled selected',
                isSelected: _isOn('Filled selected'),
                onPressed: () => _toggle('Filled selected'),
              ),
              _iconButton(
                _IconButtonVariant.outlined,
                icon: Icons.star_border,
                tooltip: 'Outlined unselected',
                isSelected: _isOn('Outlined unselected'),
                onPressed: () => _toggle('Outlined unselected'),
              ),
              _iconButton(
                _IconButtonVariant.standard,
                icon: Icons.favorite_border,
                tooltip: 'Favourite disabled',
                style: _iconButtonStyle(_ActionSize.medium).copyWith(
                  foregroundColor: WidgetStatePropertyAll<Color>(
                    scheme.onSurface.withValues(alpha: 0.38),
                  ),
                ),
                onPressed: null,
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Icon buttons – Sizes',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              for (final (label, size) in [
                ('XS', _ActionSize.xs),
                ('S', _ActionSize.small),
                ('M', _ActionSize.medium),
                ('L', _ActionSize.large),
                ('XL', _ActionSize.xl),
              ])
                _iconButton(
                  _IconButtonVariant.standard,
                  icon: Icons.star_border,
                  tooltip: label,
                  size: size,
                ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Icon buttons – Sizes (square)',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              for (final (label, size) in [
                ('XS', _ActionSize.xs),
                ('S', _ActionSize.small),
                ('M', _ActionSize.medium),
                ('L', _ActionSize.large),
                ('XL', _ActionSize.xl),
              ])
                _iconButton(
                  _IconButtonVariant.standard,
                  icon: Icons.star_border,
                  tooltip: label,
                  size: size,
                  square: true,
                ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Icon buttons – Shapes',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              _iconButton(
                _IconButtonVariant.standard,
                icon: Icons.star_border,
                tooltip: 'Round',
              ),
              _iconButton(
                _IconButtonVariant.standard,
                icon: Icons.star_border,
                tooltip: 'Square',
                square: true,
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Icon buttons – Selected icon',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              for (final (variantLabel, variant) in const [
                ('Std', _IconButtonVariant.standard),
                ('Filled', _IconButtonVariant.filled),
                ('Tonal', _IconButtonVariant.tonal),
                ('Outlined', _IconButtonVariant.outlined),
              ])
                for (final (stateLabel, disabled) in const [
                  ('off', false),
                  ('sel', false),
                  ('disabled', true),
                  ('disabled sel', true),
                ])
                  _iconButton(
                    variant,
                    icon: Icons.check_box_outline_blank,
                    selectedIcon: Icons.check_box,
                    tooltip: '$variantLabel $stateLabel',
                    isSelected: _isOn('$variantLabel $stateLabel'),
                    style: disabled
                        ? _disabledIconButtonStyle(
                            scheme,
                            contained:
                                variant == _IconButtonVariant.filled ||
                                variant == _IconButtonVariant.tonal,
                            outlined: variant == _IconButtonVariant.outlined,
                            selected:
                                stateLabel == 'sel' ||
                                stateLabel == 'disabled sel',
                          )
                        : null,
                    onPressed: disabled
                        ? null
                        : () => _toggle('$variantLabel $stateLabel'),
                  ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'FAB – Sizes',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              _fab(context, tooltip: 'Small', diameter: 48, radius: 12),
              _fab(context, tooltip: 'Regular'),
              _fab(
                context,
                tooltip: 'Medium',
                diameter: 80,
                radius: 20,
                iconSize: 28,
              ),
              _fab(
                context,
                tooltip: 'Large',
                diameter: 96,
                radius: 28,
                iconSize: 36,
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'FAB – Colors',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              _fab(
                context,
                tooltip: 'Primary',
                background: scheme.primaryContainer,
                foreground: scheme.onPrimaryContainer,
              ),
              _fab(
                context,
                tooltip: 'Secondary',
                background: scheme.secondaryContainer,
                foreground: scheme.onSecondaryContainer,
              ),
              _fab(
                context,
                tooltip: 'Tertiary',
                background: scheme.tertiaryContainer,
                foreground: scheme.onTertiaryContainer,
              ),
              _fab(
                context,
                tooltip: 'Surface',
                background: scheme.surfaceContainerHigh,
                foreground: scheme.primary,
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'FAB – States',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              _fab(context, tooltip: 'Lowered', shadowLevel: 1),
              _fab(context, tooltip: 'Disabled', onPressed: null),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Extended FAB – Sizes',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              const _ExtendedFab(
                label: 'Small',
                height: 56,
                iconSize: 24,
                fontSize: 14,
                horizontalPadding: EdgeInsets.only(left: 16, right: 20),
              ),
              const _ExtendedFab(
                label: 'Medium',
                height: 80,
                iconSize: 28,
                fontSize: 16,
                horizontalPadding: EdgeInsets.only(left: 20, right: 24),
              ),
              const _ExtendedFab(
                label: 'Large',
                height: 96,
                iconSize: 36,
                fontSize: 16,
                horizontalPadding: EdgeInsets.only(left: 24, right: 32),
              ),
              const _ExtendedFab(
                label: 'Disabled',
                height: 80,
                iconSize: 28,
                fontSize: 16,
                horizontalPadding: EdgeInsets.only(left: 20, right: 24),
                enabled: false,
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Extended FAB – Colors',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              _extendedColorFab(
                'Primary',
                scheme.primaryContainer,
                scheme.onPrimaryContainer,
              ),
              _extendedColorFab(
                'Secondary',
                scheme.secondaryContainer,
                scheme.onSecondaryContainer,
              ),
              _extendedColorFab(
                'Tertiary',
                scheme.tertiaryContainer,
                scheme.onTertiaryContainer,
              ),
              _extendedColorFab(
                'Surface',
                scheme.surfaceContainerHigh,
                scheme.primary,
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'FAB menu',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.start,
            children: const [
              _FabMenu(),
              _FabMenu(initiallyOpen: true),
              _FabMenu(disabled: true),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Split button – Variants',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            children: [
              const _SplitButton(
                variant: _ActionVariant.filled,
                label: 'Split',
              ),
              const _SplitButton(variant: _ActionVariant.tonal, label: 'Split'),
              const _SplitButton(
                variant: _ActionVariant.outlined,
                label: 'Split',
              ),
              const _SplitButton(
                variant: _ActionVariant.elevated,
                label: 'Split',
              ),
              const _SplitButton(variant: _ActionVariant.text, label: 'Split'),
              const _SplitButton(
                variant: _ActionVariant.outlined,
                label: 'Disabled',
                enabled: false,
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Split button – Sizes',
          child: Wrap(
            spacing: 12,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: const [
              _SplitButton(
                variant: _ActionVariant.filled,
                label: 'Small',
                size: _ActionSize.small,
              ),
              _SplitButton(
                variant: _ActionVariant.filled,
                label: 'Medium',
                size: _ActionSize.medium,
              ),
              _SplitButton(
                variant: _ActionVariant.filled,
                label: 'Large',
                size: _ActionSize.large,
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Button groups – Standard',
          child: Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              _actionButton(
                _ActionVariant.outlined,
                'Cut',
                style: _sizeButtonStyle(_ActionSize.small),
              ),
              _actionButton(
                _ActionVariant.tonal,
                'Copy',
                icon: Icons.check,
                iconSize: _ActionSize.small.iconSize,
                iconLabelGap: _ActionSize.small.iconLabelGap,
                style: _sizeButtonStyle(_ActionSize.small),
              ),
              _actionButton(
                _ActionVariant.outlined,
                'Paste',
                style: _sizeButtonStyle(_ActionSize.small),
              ),
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Button groups – Connected',
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              for (final (index, entry) in const [
                _ButtonGroupEntry(_ActionVariant.outlined, 'Cut'),
                _ButtonGroupEntry(_ActionVariant.tonal, 'Copy'),
                _ButtonGroupEntry(_ActionVariant.outlined, 'Paste'),
              ].indexed) ...[
                if (index > 0) const SizedBox(width: 2),
                _actionButton(
                  entry.variant,
                  entry.label,
                  style: _connectedGroupStyle(index, 3),
                ),
              ],
            ],
          ),
        ),
        _ActionGroup(
          caption: 'Segmented buttons – Single',
          child: _ActionSegmentedRow(
            labels: const <String>['Day', 'Week', 'Month'],
            selected: _segmentedSingle,
            onTap: (index) {
              setState(() => _segmentedSingle = <int>{index});
            },
          ),
        ),
        _ActionGroup(
          caption: 'Segmented buttons – Multiple',
          child: _ActionSegmentedRow(
            labels: const <String>['Bold', 'Italic', 'Underline'],
            selected: _segmentedMulti,
            multi: true,
            onTap: (index) {
              setState(() {
                final next = Set<int>.from(_segmentedMulti);
                if (!next.remove(index)) {
                  next.add(index);
                }
                _segmentedMulti = next;
              });
            },
          ),
        ),
        _ActionGroup(
          caption: 'Segmented buttons – Selected icon',
          child: _ActionSegmentedRow(
            labels: const <String>['Bold', 'Italic', 'Underline'],
            selected: _segmentedCustom,
            selectedIcon: Icons.star,
            onTap: (index) {
              setState(() => _segmentedCustom = <int>{index});
            },
          ),
        ),
        _ActionGroup(
          caption: 'Segmented buttons – Disabled',
          child: _ActionSegmentedRow(
            labels: const <String>['Day', 'Week', 'Month'],
            selected: const <int>{0},
            onTap: null,
          ),
        ),
      ],
    );
  }
}
