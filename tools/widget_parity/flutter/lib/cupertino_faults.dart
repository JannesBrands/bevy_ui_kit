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
};

void _noop() {}

void _noopBool(bool value) {}

void _noopNullableBool(bool? value) {}
