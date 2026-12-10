// now-hacked 설정 창 (GNOME 45 - 48)
import Adw from 'gi://Adw';
import Gio from 'gi://Gio';
import Gtk from 'gi://Gtk';

import {ExtensionPreferences} from 'resource:///org/gnome/Shell/Extensions/js/extensions/prefs.js';

export default class NowHackedPreferences extends ExtensionPreferences {
    fillPreferencesWindow(window) {
        const settings = this.getSettings();
        window._settings = settings;

        const page = new Adw.PreferencesPage({title: 'now-hacked', icon_name: 'preferences-system-symbolic'});
        const group = new Adw.PreferencesGroup({
            title: '피드 확인',
            description: 'https://now-hacked.com/feed.xml 한 곳만 받아 옵니다.',
        });
        page.add(group);

        const poll = new Adw.SpinRow({
            title: '확인 주기 (분)',
            subtitle: '5분에서 60분 사이. 저사양 PC라면 길게 두는 편이 가벼워요.',
            adjustment: new Gtk.Adjustment({lower: 5, upper: 60, step_increment: 1, page_increment: 5}),
        });
        settings.bind('poll-interval', poll, 'value', Gio.SettingsBindFlags.DEFAULT);
        group.add(poll);

        const max = new Adw.SpinRow({
            title: '목록에 보일 사건 수',
            adjustment: new Gtk.Adjustment({lower: 5, upper: 30, step_increment: 1, page_increment: 5}),
        });
        settings.bind('max-items', max, 'value', Gio.SettingsBindFlags.DEFAULT);
        group.add(max);

        const notify = new Adw.SwitchRow({
            title: '새 사건 알림',
            subtitle: '처음 불러올 때는 알리지 않아요.',
        });
        settings.bind('notify', notify, 'active', Gio.SettingsBindFlags.DEFAULT);
        group.add(notify);

        window.add(page);
    }
}
