// GNOME 42-44 변형의 확장 코드를 셸 없이 gjs 에서 돌려 보는 하네스.
// St/Clutter/Pango 와 imports.ui.* 는 가짜로 대체하고, Gio/GLib/GObject/Soup(2.4 또는 3.0)는 진짜를 쓴다.
//   GSETTINGS_BACKEND=memory gjs run.js <확장 디렉터리> <2|3>
imports.gi.versions.Soup = ARGV[1] === '2' ? '2.4' : '3.0';
const {Gio, GLib, GObject} = imports.gi;
const extDir = ARGV[0];
const log_ = msg => print(msg);

class W {
    constructor(props) { Object.assign(this, props || {}); this.children = []; this.clutter_text = {}; this.classes = []; }
    add_child(c) { this.children.push(c); }
    add_actor(c) { this.children.push(c); }
    set_child(c) { this.children.push(c); }
    add_style_class_name(n) { this.classes.push(n); }
}
const St = {Label: W, BoxLayout: W, Icon: W, ScrollView: W, PolicyType: {NEVER: 0, AUTOMATIC: 1}};
const Clutter = {ActorAlign: {CENTER: 2}};
const Pango = {WrapMode: {WORD_CHAR: 2}, EllipsizeMode: {NONE: 0}};

class MenuItem extends W {
    constructor(text, params) { super(params); this.label = new W({text}); this.handlers = {}; }
    connect(sig, cb) { this.handlers[sig] = cb; return 1; }
    emit(sig, ...a) { this.handlers[sig](this, ...a); }
}
class Section extends W {
    constructor() { super(); this.actor = new W(); this.items = []; }
    addMenuItem(i) { this.items.push(i); }
    removeAll() { this.items = []; }
    _getMenuItems() { return this.items; }
}
const notes = [];
const stubs = {
    Main: {notify: (a, b) => notes.push([a, b]), panel: {statusArea: {}, addToStatusArea(k, v) { this.statusArea[k] = v; }}},
    PanelMenu: {Button: GObject.registerClass(class StubButton extends GObject.Object {
        _init(a, b) { super._init(); this.menu = new Section(); this.menu.connect = () => 1; this.children = []; this.add_child = c => this.children.push(c); }
        destroy() { this.destroyed = true; }
    })},
    PopupMenu: {PopupMenuItem: MenuItem, PopupBaseMenuItem: MenuItem, PopupSeparatorMenuItem: W, PopupMenuSection: Section},
    ExtensionUtils: {
        getCurrentExtension: () => ({path: extDir, imports}),
        getSettings: id => new Gio.Settings({
            settings_schema: Gio.SettingsSchemaSource.new_from_directory(extDir + '/schemas', Gio.SettingsSchemaSource.get_default(), false).lookup(id, false)}),
    },
};
imports.searchPath.unshift(extDir);
globalThis.global = {create_app_launch_context: () => null};

let src = new TextDecoder().decode(GLib.file_get_contents(extDir + '/extension.js')[1]);
src = src
    .replace("const {Clutter, Gio, GLib, GObject, Pango, St} = imports.gi;", "const {Gio, GLib, GObject} = imports.gi; const {Clutter, Pango, St} = STUBS;")
    .replace("const Main = imports.ui.main;", "const Main = STUBS.Main;")
    .replace("const PanelMenu = imports.ui.panelMenu;", "const PanelMenu = STUBS.PanelMenu;")
    .replace("const PopupMenu = imports.ui.popupMenu;", "const PopupMenu = STUBS.PopupMenu;")
    .replace("const ExtensionUtils = imports.misc.extensionUtils;", "const ExtensionUtils = STUBS.ExtensionUtils;")
    .replace("imports.misc.config.PACKAGE_VERSION", "'" + (ARGV[1] === '2' ? '42.9' : '44.0') + "'");
const STUBS = {Main: stubs.Main, PanelMenu: stubs.PanelMenu, PopupMenu: stubs.PopupMenu, ExtensionUtils: stubs.ExtensionUtils, Clutter, Pango, St};
const mod = new Function('STUBS', 'imports', 'log', src + '\n; return {init, SOUP3};')(STUBS, imports, print);

const ext = mod.init({uuid: 'now-hacked@kaiht.kr'});
print('SOUP3 branch = ' + mod.SOUP3 + ' (Soup major ' + (imports.gi.Soup.get_major_version ? imports.gi.Soup.get_major_version() : '2.x') + ')');
ext.enable();
const ind = ext._indicator;
const loop = new GLib.MainLoop(null, false);
GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 10, () => {
    print('items=' + ind._items.length + ' err="' + ind._lastError + '" badge=' + ind._badge.visible + ' status="' + ind._statusItem.label.text + '"');
    print('first=' + JSON.stringify(ind._items[0] && [ind._items[0].title, ind._items[0].link]));
    print('list menu items=' + ind._list.items.length + ' notifications(first load)=' + notes.length);
    // 새 사건 시뮬레이션: 상위 2개를 seen/read 에서 빼고 다시 받는다.
    const s = ind._settings;
    const drop = ind._items.slice(0, 2).map(x => x.guid);
    s.set_strv('seen-guids', s.get_strv('seen-guids').filter(g => !drop.includes(g)));
    s.set_strv('read-guids', s.get_strv('read-guids').filter(g => !drop.includes(g)));
    ind._readSet = new Set(s.get_strv('read-guids'));
    ind._fetch();
    GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, 6, () => {
        print('after simulated new: badge=' + ind._badge.text + ' notifications=' + JSON.stringify(notes));
        ext.disable();
        print('disabled: destroyed=' + ind.destroyed + ' timerId=' + ind._timerId + ' firstFetchId=' + ind._firstFetchId + ' session=' + ind._session);
        loop.quit();
        return GLib.SOURCE_REMOVE;
    });
    return GLib.SOURCE_REMOVE;
});
loop.run();
