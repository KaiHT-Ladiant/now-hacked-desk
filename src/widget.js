// 바탕화면 위젯 창. 피드는 직접 받지 않는다. 본 앱이 받아 둔 목록을 보여 주기만 한다.
(function () {
  'use strict';
  const T = window.__TAURI__;
  const invoke = T.core.invoke;
  const listen = T.event.listen;
  const U = window.Util;
  const $ = (id) => document.getElementById(id);
  const state = { items: [], lite: false, fetchedAt: 0, ids: '' };

  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text; // 피드 문자열은 textContent 로만 넣는다
    return e;
  }

  function fitVisible() {
    const list = $('w-list');
    const rows = Array.from(list.children);
    rows.forEach((li) => { li.hidden = false; });
    if (!rows.length) return;
    const avail = list.clientHeight;
    const h = rows[0].getBoundingClientRect().height;
    const n = U.widgetVisibleCount(avail, h, rows.length);
    rows.forEach((li, i) => { li.hidden = i >= n; });
  }

  function render() {
    const list = $('w-list');
    const now = Date.now();
    const ids = state.items.map((i) => i.id).join('|');
    const animate = !state.lite && ids !== state.ids && state.ids !== '';
    state.ids = ids;
    list.textContent = '';
    state.items.forEach((item, idx) => {
      const li = el('li', 'w-item' + (animate ? ' enter' : ''));
      li.dataset.cat = U.catKey(item.category);
      li.tabIndex = 0;
      if (animate) li.style.animationDelay = (idx * 40) + 'ms';
      const meta = el('div', 'w-meta');
      meta.appendChild(el('span', 'w-chip', item.category || '기타'));
      meta.appendChild(el('span', 'w-rel', U.relTime(now, item.pub_ts)));
      li.appendChild(meta);
      li.appendChild(el('div', 'w-title', item.title));
      li.title = (item.title || '') + (item.pub_ts ? '\n' + U.fmtKstFull(item.pub_ts) : '');
      const open = () => { if (item.link) invoke('open_link', { url: item.link }).catch(() => {}); };
      li.addEventListener('click', open);
      li.addEventListener('keydown', (e) => { if (e.key === 'Enter') open(); });
      list.appendChild(li);
    });
    const empty = $('w-empty');
    empty.hidden = state.items.length > 0;
    list.hidden = state.items.length === 0;
    $('w-time').textContent = state.fetchedAt ? U.fmtClock(state.fetchedAt) + ' KST' : '';
    fitVisible();
    requestAnimationFrame(fitVisible);
  }

  function apply(v) {
    if (!v) return;
    state.items = Array.isArray(v.items) ? v.items : [];
    state.lite = !!v.lite;
    state.fetchedAt = v.fetched_at || 0;
    document.body.classList.toggle('lite', state.lite);
    if (!state.items.length) $('w-empty').textContent = '아직 받아 온 사건이 없습니다';
    render();
  }

  function reload() { invoke('widget_items').then(apply).catch(() => {}); }

  $('w-open').addEventListener('click', () => invoke('widget_open_app').catch(() => {}));
  $('w-close').addEventListener('click', () => invoke('set_widget', { on: false }).catch(() => {}));
  const grip = document.querySelector('.w-resize');
  if (grip) {
    grip.addEventListener('mousedown', (e) => {
      e.preventDefault();
      const win = T.window && T.window.getCurrentWindow && T.window.getCurrentWindow();
      if (win && win.startResizeDragging) win.startResizeDragging('SouthEast').catch(() => {});
    });
  }
  // 본 앱이 피드를 새로 받거나 설정을 바꾸면 다시 읽는다
  listen('feed', reload);
  listen('widget-refresh', reload);
  listen('settings', reload);
  window.addEventListener('resize', fitVisible);
  // 상대 시간만 1분마다 다시 그린다. 네트워크 요청은 없다.
  setInterval(render, 60 * 1000);
  reload();
})();
