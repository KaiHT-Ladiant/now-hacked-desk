// now-hacked GNOME Shell 확장 (GNOME 42 - 44, imports.* 방식)
//
// 하는 일: https://now-hacked.com/feed.xml 을 HTTPS GET 으로만 받아서
// 상단 바 아이콘 + 드롭다운으로 최근 사건을 보여 준다.
// 네트워크는 위 주소 한 곳, 파일은 확장 폴더 안의 아이콘(읽기)과 GSettings 뿐이다.
// 서브프로세스는 만들지 않고, 링크는 기본 처리기로만 연다.

const {Clutter, Gio, GLib, GObject, Pango, St} = imports.gi;

const Main = imports.ui.main;
const PanelMenu = imports.ui.panelMenu;
const PopupMenu = imports.ui.popupMenu;
const ExtensionUtils = imports.misc.extensionUtils;

const Me = ExtensionUtils.getCurrentExtension();
const Core = Me.imports.rssCore;

// GNOME 42 는 libsoup 2.4, 43 이상은 libsoup 3 를 쓴다. 셸이 이미 올려 둔 버전을 그대로 따른다.
try {
    if (imports.gi.versions.Soup === undefined) {
        const major = parseInt(imports.misc.config.PACKAGE_VERSION.split('.')[0], 10);
        imports.gi.versions.Soup = major >= 43 ? '3.0' : '2.4';
    }
} catch (e) {
    // 이미 로드된 경우 그대로 쓴다.
}
const Soup = imports.gi.Soup;
// send_and_read_async 가 있으면 libsoup 3, 없으면 2.4
const SOUP3 = typeof Soup.Session.prototype.send_and_read_async === 'function';

const FIRST_FETCH_DELAY_SECONDS = 5;
const MAX_TRACKED_GUIDS = 300;
const MAX_NOTIFY_INDIVIDUAL = 3;

const Indicator = GObject.registerClass(
class NowHackedIndicator extends PanelMenu.Button {
    _init() {
        super._init(0.0, 'now-hacked');

        this._settings = ExtensionUtils.getSettings('org.gnome.shell.extensions.now-hacked');
        this._items = [];
        this._readSet = new Set(this._settings.get_strv('read-guids'));
        this._lastOkMs = 0;
        this._lastError = '';
        this._fetching = false;
        this._alive = true;
        this._timerId = 0;
        this._firstFetchId = 0;
        this._cancellable = new Gio.Cancellable();
        this._session = null;
        this._settingsIds = [];

        this._buildPanelButton();
        this._buildMenu();
        this._render();

        this._settingsIds.push(
            this._settings.connect('changed::poll-interval', () => this._armTimer()),
            this._settings.connect('changed::max-items', () => this._render()));
        this.menu.connect('open-state-changed', (_menu, open) => {
            if (open)
                this._render();
        });

        this._armTimer();
        this._firstFetchId = GLib.timeout_add_seconds(
            GLib.PRIORITY_DEFAULT, FIRST_FETCH_DELAY_SECONDS, () => {
                this._firstFetchId = 0;
                this._fetch();
                return GLib.SOURCE_REMOVE;
            });
    }

    _buildPanelButton() {
        const box = new St.BoxLayout({style_class: 'panel-status-menu-box'});
        const iconFile = Gio.File.new_for_path(
            GLib.build_filenamev([Me.path, 'icons', 'now-hacked-symbolic.svg']));
        this._icon = new St.Icon({
            gicon: new Gio.FileIcon({file: iconFile}),
            style_class: 'system-status-icon',
        });
        this._badge = new St.Label({
            style_class: 'now-hacked-badge',
            y_align: Clutter.ActorAlign.CENTER,
            visible: false,
        });
        box.add_child(this._icon);
        box.add_child(this._badge);
        this.add_child(box);
    }

    _buildMenu() {
        this._statusItem = new PopupMenu.PopupMenuItem('불러오는 중…', {
            reactive: false,
            can_focus: false,
        });
        this._statusItem.label.add_style_class_name('now-hacked-status');
        this.menu.addMenuItem(this._statusItem);
        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        this._list = new PopupMenu.PopupMenuSection();
        const scroll = new St.ScrollView({
            style_class: 'now-hacked-scroll',
            hscrollbar_policy: St.PolicyType.NEVER,
            vscrollbar_policy: St.PolicyType.AUTOMATIC,
            overlay_scrollbars: true,
        });
        scroll.add_actor(this._list.actor);
        const wrap = new PopupMenu.PopupMenuSection();
        wrap.actor.add_actor(scroll);
        this.menu.addMenuItem(wrap);

        this.menu.addMenuItem(new PopupMenu.PopupSeparatorMenuItem());

        const refresh = new PopupMenu.PopupMenuItem('새로고침');
        refresh.connect('activate', () => this._fetch());
        this.menu.addMenuItem(refresh);

        const markRead = new PopupMenu.PopupMenuItem('모두 읽음');
        markRead.connect('activate', () => this._markAllRead());
        this.menu.addMenuItem(markRead);

        const site = new PopupMenu.PopupMenuItem('사이트 열기');
        site.connect('activate', () => this._open(Core.SITE_ORIGIN + '/'));
        this.menu.addMenuItem(site);
    }

    // ---- 화면 갱신 ----

    _render() {
        const now = Date.now();
        const max = this._settings.get_int('max-items');
        const shown = this._items.slice(0, max);

        this._list.removeAll();
        if (shown.length === 0) {
            const empty = new PopupMenu.PopupMenuItem(
                this._lastError ? '사건을 불러오지 못했어요' : '아직 불러온 사건이 없어요',
                {reactive: false, can_focus: false});
            this._list.addMenuItem(empty);
        }
        for (const it of shown)
            this._list.addMenuItem(this._buildItem(it, now));

        const unread = shown.filter(it => !this._readSet.has(it.guid)).length;
        this._badge.visible = unread > 0;
        this._badge.text = unread > 99 ? '99+' : String(unread);

        if (this._lastError) {
            const when = this._lastOkMs
                ? ' (마지막 성공 ' + Core.formatKstClock(this._lastOkMs) + ' KST)' : '';
            this._statusItem.label.text = '갱신 실패: ' + this._lastError + when;
        } else if (this._lastOkMs) {
            this._statusItem.label.text = '지금 털린 곳 · 마지막 갱신 ' +
                Core.formatKstClock(this._lastOkMs) + ' KST';
        } else {
            this._statusItem.label.text = '불러오는 중…';
        }
    }

    _buildItem(it, now) {
        const unread = !this._readSet.has(it.guid);
        const item = new PopupMenu.PopupBaseMenuItem({style_class: 'now-hacked-item'});

        const col = new St.BoxLayout({vertical: true, x_expand: true, style_class: 'now-hacked-col'});
        const meta = new St.BoxLayout({style_class: 'now-hacked-meta'});

        if (unread)
            meta.add_child(new St.Label({
                text: '●',
                style_class: 'now-hacked-dot',
                y_align: Clutter.ActorAlign.CENTER,
            }));
        if (it.category) {
            // 색상 값은 코드 안의 상수에서만 오고, 피드 문자열은 text 로만 들어간다.
            const c = Core.categoryColors(it.category);
            meta.add_child(new St.Label({
                text: it.category,
                style_class: 'now-hacked-chip',
                style: 'background-color: ' + c.bg + '; color: ' + c.fg + ';',
                y_align: Clutter.ActorAlign.CENTER,
            }));
        }
        meta.add_child(new St.Label({
            text: Core.formatRelativeKst(it.pubMs, now),
            style_class: 'now-hacked-time',
            y_align: Clutter.ActorAlign.CENTER,
        }));

        const title = new St.Label({
            text: it.title,
            style_class: unread ? 'now-hacked-title now-hacked-title-unread' : 'now-hacked-title',
            x_expand: true,
        });
        title.clutter_text.line_wrap = true;
        title.clutter_text.line_wrap_mode = Pango.WrapMode.WORD_CHAR;
        title.clutter_text.ellipsize = Pango.EllipsizeMode.NONE;

        col.add_child(meta);
        col.add_child(title);
        item.add_child(col);

        item.connect('activate', () => {
            this._markRead([it.guid]);
            this._open(it.link || Core.SITE_ORIGIN + '/');
        });
        return item;
    }

    // ---- 읽음 상태 ----

    _markRead(guids) {
        let changed = false;
        for (const g of guids) {
            if (!this._readSet.has(g)) {
                this._readSet.add(g);
                changed = true;
            }
        }
        if (!changed)
            return;
        this._settings.set_strv('read-guids',
            Core.mergeGuids(guids, this._settings.get_strv('read-guids'), MAX_TRACKED_GUIDS));
        this._render();
    }

    _markAllRead() {
        this._markRead(this._items.map(it => it.guid));
    }

    // ---- 열기 ----

    _open(uri) {
        // 사이트 안의 https 주소만 연다.
        const safe = Core.resolveLink(uri);
        if (!safe)
            return;
        try {
            Gio.AppInfo.launch_default_for_uri(safe, global.create_app_launch_context(0, -1));
        } catch (e) {
            log('[now-hacked] 링크를 열지 못했어요: ' + e.message);
        }
    }

    // ---- 주기 확인 ----

    _armTimer() {
        if (this._timerId) {
            GLib.Source.remove(this._timerId);
            this._timerId = 0;
        }
        const minutes = Math.min(60, Math.max(5, this._settings.get_int('poll-interval')));
        this._timerId = GLib.timeout_add_seconds(GLib.PRIORITY_DEFAULT, minutes * 60, () => {
            this._fetch();
            return GLib.SOURCE_CONTINUE;
        });
    }

    _fetch() {
        if (this._fetching || !this._alive)
            return;
        this._fetching = true;

        if (!this._session) {
            this._session = new Soup.Session({timeout: 20, idle_timeout: 20});
            this._session.user_agent =
                'now-hacked-gnome/1.0 (+https://github.com/KaiHT-Ladiant/now-hacked-desk)';
        }

        const message = Soup.Message.new('GET', Core.FEED_URL);
        message.request_headers.append('Accept', 'application/rss+xml, application/xml;q=0.9, */*;q=0.1');
        // 리다이렉트는 따라가지 않는다. 다른 주소로 넘어가면 실패로 처리한다.
        message.set_flags(Soup.MessageFlags.NO_REDIRECT);

        if (SOUP3) {
            const cancellable = this._cancellable;
            this._session.send_and_read_async(message, GLib.PRIORITY_DEFAULT, cancellable, (session, res) => {
                let bytes = null;
                let error = null;
                try {
                    bytes = session.send_and_read_finish(res);
                } catch (e) {
                    error = e;
                }
                if (!this._alive || cancellable.is_cancelled())
                    return;
                this._onResponse(error, message.status_code, bytes ? bytes.get_data() : null);
            });
        } else {
            this._session.queue_message(message, (_session, msg) => {
                if (!this._alive)
                    return;
                let data = null;
                if (msg.status_code === 200 && msg.response_body)
                    data = msg.response_body.flatten().get_data();
                this._onResponse(null, msg.status_code, data);
            });
        }
    }

    _onResponse(error, status, data) {
        this._fetching = false;
        try {
            if (error) {
                this._fail('네트워크 오류');
            } else if (status !== 200) {
                this._fail('HTTP ' + status);
            } else if (!data || data.length === 0 || data.length > Core.MAX_FEED_BYTES) {
                this._fail('피드 크기가 이상해요');
            } else {
                this._applyFeed(new TextDecoder('utf-8').decode(data));
            }
        } catch (e) {
            log('[now-hacked] 처리 중 오류: ' + e.message);
            this._fail('처리 오류');
        }
    }

    _fail(reason) {
        this._lastError = reason;
        this._render();
    }

    _applyFeed(xml) {
        const parsed = Core.parseFeed(xml, 100);
        if (parsed.length === 0) {
            this._fail('피드에서 항목을 찾지 못했어요');
            return;
        }

        const guids = parsed.map(it => it.guid);
        if (!this._settings.get_boolean('initialized')) {
            // 처음 받은 목록은 기준선으로만 삼고 알리지 않는다.
            const base = Core.mergeGuids(guids, [], MAX_TRACKED_GUIDS);
            this._settings.set_strv('seen-guids', base);
            this._settings.set_strv('read-guids', base);
            this._settings.set_boolean('initialized', true);
            this._readSet = new Set(base);
        } else {
            const seen = new Set(this._settings.get_strv('seen-guids'));
            const fresh = parsed.filter(it => !seen.has(it.guid));
            if (fresh.length > 0) {
                this._settings.set_strv('seen-guids', Core.mergeGuids(
                    fresh.map(it => it.guid), this._settings.get_strv('seen-guids'), MAX_TRACKED_GUIDS));
                if (this._settings.get_boolean('notify'))
                    this._notifyNew(fresh);
            }
        }

        this._items = parsed;
        this._lastError = '';
        this._lastOkMs = Date.now();
        this._render();
    }

    _notifyNew(fresh) {
        try {
            if (fresh.length <= MAX_NOTIFY_INDIVIDUAL) {
                for (const it of fresh.slice().reverse()) {
                    const head = it.category ? '새 사건 · ' + it.category : '새 사건';
                    Main.notify(Core.notifySafe(head), Core.notifySafe(it.title));
                }
            } else {
                Main.notify('새 사건 ' + fresh.length + '건',
                    Core.notifySafe(fresh[0].title) + ' 외 ' + (fresh.length - 1) + '건');
            }
        } catch (e) {
            log('[now-hacked] 알림을 띄우지 못했어요: ' + e.message);
        }
    }

    destroy() {
        this._alive = false;
        this._cancellable.cancel();
        if (this._timerId) {
            GLib.Source.remove(this._timerId);
            this._timerId = 0;
        }
        if (this._firstFetchId) {
            GLib.Source.remove(this._firstFetchId);
            this._firstFetchId = 0;
        }
        for (const id of this._settingsIds)
            this._settings.disconnect(id);
        this._settingsIds = [];
        if (this._session) {
            this._session.abort();
            this._session = null;
        }
        this._settings = null;
        this._items = [];
        super.destroy();
    }
});

class Extension {
    constructor(uuid) {
        this._uuid = uuid;
    }

    enable() {
        this._indicator = new Indicator();
        Main.panel.addToStatusArea(this._uuid, this._indicator);
    }

    disable() {
        if (this._indicator) {
            this._indicator.destroy();
            this._indicator = null;
        }
    }
}

function init(meta) {
    return new Extension(meta.uuid);
}
