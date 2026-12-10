// GTK4 설정 위젯(GNOME 42-44)이 만들어지고 GSettings 와 묶이는지 확인한다.  xvfb-run 필요.
imports.gi.versions.Gtk = '4.0';
const {Gio, GLib, Gtk} = imports.gi;
const extDir = ARGV[0];
Gtk.init();
imports.searchPath.unshift(extDir);
let src = new TextDecoder().decode(GLib.file_get_contents(extDir + '/prefs.js')[1]);
src = src.replace("const {Gio, Gtk} = imports.gi;", "const {Gio, Gtk} = imports.gi;")
    .replace("const ExtensionUtils = imports.misc.extensionUtils;", "const ExtensionUtils = {getSettings: id => new imports.gi.Gio.Settings({settings_schema: imports.gi.Gio.SettingsSchemaSource.new_from_directory(extDir + '/schemas', imports.gi.Gio.SettingsSchemaSource.get_default(), false).lookup(id, false)})};");
const m = new Function('extDir', src + '; return {init, buildPrefsWidget};')(extDir);
m.init();
const w = m.buildPrefsWidget();
print('widget=' + w.constructor.name);
let n = 0; let c = w.get_first_child(); const kinds = []; while (c) { kinds.push(c.constructor.name); c = c.get_next_sibling(); }
print('children=' + kinds.join(','));
