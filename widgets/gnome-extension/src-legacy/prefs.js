// now-hacked 설정 창 (GNOME 42 - 44, GTK 4)
const {Gio, Gtk} = imports.gi;
const ExtensionUtils = imports.misc.extensionUtils;

function init() {
}

function buildPrefsWidget() {
    const settings = ExtensionUtils.getSettings('org.gnome.shell.extensions.now-hacked');

    const grid = new Gtk.Grid({
        margin_top: 24,
        margin_bottom: 24,
        margin_start: 24,
        margin_end: 24,
        row_spacing: 14,
        column_spacing: 18,
    });

    const addRow = (row, title, hint, widget) => {
        const box = new Gtk.Box({orientation: Gtk.Orientation.VERTICAL, hexpand: true});
        box.append(new Gtk.Label({label: title, halign: Gtk.Align.START}));
        const sub = new Gtk.Label({label: hint, halign: Gtk.Align.START, wrap: true, xalign: 0});
        sub.add_css_class('dim-label');
        box.append(sub);
        grid.attach(box, 0, row, 1, 1);
        widget.valign = Gtk.Align.CENTER;
        grid.attach(widget, 1, row, 1, 1);
    };

    const poll = new Gtk.SpinButton({
        adjustment: new Gtk.Adjustment({lower: 5, upper: 60, step_increment: 1, page_increment: 5}),
        numeric: true,
    });
    settings.bind('poll-interval', poll, 'value', Gio.SettingsBindFlags.DEFAULT);
    addRow(0, '확인 주기 (분)', '5분에서 60분 사이. 저사양 PC라면 길게 두는 편이 가벼워요.', poll);

    const max = new Gtk.SpinButton({
        adjustment: new Gtk.Adjustment({lower: 5, upper: 30, step_increment: 1, page_increment: 5}),
        numeric: true,
    });
    settings.bind('max-items', max, 'value', Gio.SettingsBindFlags.DEFAULT);
    addRow(1, '목록에 보일 사건 수', '드롭다운에 보여 줄 최근 사건의 개수.', max);

    const notify = new Gtk.Switch();
    settings.bind('notify', notify, 'active', Gio.SettingsBindFlags.DEFAULT);
    addRow(2, '새 사건 알림', '처음 불러올 때는 알리지 않아요.', notify);

    return grid;
}
