import 'package:cupertino_ui/cupertino_ui.dart';
import 'package:widget_parity/faults.dart';

/// Every deliberate Cupertino mistake, by file name.
///
/// Same contract as `faults.dart`: the comparison must report each one
/// against the reference shot of its case.
final Map<String, Fault> cupertinoFaults = <String, Fault>{
  // The large button's corner radius is 12; a 40 radius pill is a
  // different silhouette.
  'cupertino_button_radius_40': Fault(
    'cupertino_button_filled',
    (_) => const CupertinoButton.filled(
      onPressed: _noop,
      borderRadius: BorderRadius.all(Radius.circular(40)),
      child: Text('Save'),
    ),
    system: 'cupertino',
  ),
  // The switch of the case starts off; showing it on changes the track
  // colour and the thumb position.
  'cupertino_switch_on': Fault(
    'cupertino_switch',
    (_) => const CupertinoSwitch(value: true, onChanged: _noopBool),
    system: 'cupertino',
  ),
  // The checkbox of the case starts unchecked; showing it checked
  // changes the fill and adds the check glyph.
  'cupertino_checkbox_checked': Fault(
    'cupertino_checkbox',
    (_) => const CupertinoCheckbox(value: true, onChanged: _noopNullableBool),
    system: 'cupertino',
  ),
  // The tab bar of the case starts on its first tab; starting on the
  // third tab swaps every active tint and the filled glyphs.
  'cupertino_tab_bar_third_selected': Fault(
    'cupertino_tab_bar',
    (_) => CupertinoTabBar(
      currentIndex: 2,
      onTap: _noopInt,
      items: const <BottomNavigationBarItem>[
        BottomNavigationBarItem(
          icon: Icon(CupertinoIcons.home),
          activeIcon: Icon(CupertinoIcons.house_fill),
          label: 'Home',
        ),
        BottomNavigationBarItem(
          icon: Icon(CupertinoIcons.map),
          activeIcon: Icon(CupertinoIcons.map_fill),
          label: 'Map',
        ),
        BottomNavigationBarItem(
          icon: Icon(CupertinoIcons.bell),
          activeIcon: Icon(CupertinoIcons.bell_fill),
          label: 'Alerts',
        ),
      ],
    ),
    system: 'cupertino',
  ),
};

void _noopInt(int value) {}

void _noop() {}

void _noopBool(bool value) {}

void _noopNullableBool(bool? value) {}
