// ESM prefs.js 를 resource:// 임포트만 가짜로 바꿔서 gjs -m 로 실행해 본다.  xvfb-run 필요.
import GLib from 'gi://GLib';
import Gio from 'gi://Gio';
import Gtk from 'gi://Gtk?version=4.0';
import Adw from 'gi://Adw';
const extDir = GLib.getenv('EXTDIR');
Gtk.init();
Adw.init();
let src = new TextDecoder().decode(GLib.file_get_contents(extDir + '/prefs.js')[1]);
src = src.replace(/import \{ExtensionPreferences\}[^\n]*\n/, 'class ExtensionPreferences { getSettings() { return globalThis.__settings; } }\n')
    .replace(/^import .*\n/gm, '')
    .replace('export default class', 'globalThis.__Prefs = class');
globalThis.__settings = new Gio.Settings({settings_schema: Gio.SettingsSchemaSource.new_from_directory(extDir + '/schemas', Gio.SettingsSchemaSource.get_default(), false).lookup('org.gnome.shell.extensions.now-hacked', false)});
new Function('Adw', 'Gtk', 'Gio', src)(Adw, Gtk, Gio);
const win = new Adw.PreferencesWindow();
new globalThis.__Prefs().fillPreferencesWindow(win);
print('ok: pages built, poll=' + globalThis.__settings.get_int('poll-interval'));
