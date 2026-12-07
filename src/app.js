(function () {
  'use strict';
  const U = window.Util;
  const T = window.__TAURI__;
  const invoke = T.core.invoke;
  const listen = T.event.listen;
  const $ = (id) => document.getElementById(id);

  const state = {
    items: [], newIds: new Set(), filter: '전체', lite: false,
    settings: null, fetchedAt: null, error: null, loading: false, first: true,
  };
  const reducedMq = window.matchMedia('(prefers-reduced-motion: reduce)');

  /* ---------- 렌더 ---------- */
  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text; // 항상 textContent — 피드 내용은 HTML 로 해석되지 않음
    return e;
  }

  function card(item, idx, animate) {
    const c = el('article', 'card');
    c.tabIndex = 0;
    c.setAttribute('role', 'link');
    c.dataset.id = item.id;
    c.dataset.cat = U.catKey(item.category);
    if (animate) { c.classList.add('enter'); c.style.setProperty('--i', Math.min(idx, 12)); }
    if (state.newIds.has(item.id)) c.classList.add('is-new');

    const top = el('div', 'card-top');
    top.appendChild(el('span', 'chip', item.category || '기타'));
    const nb = el('span', 'badge-new', 'NEW');
    top.appendChild(nb);
    const t = el('time', 'time', U.relTime(Date.now(), item.pub_ts));
    t.dataset.ts = item.pub_ts == null ? '' : String(item.pub_ts);
    t.title = U.fmtKstFull(item.pub_ts);
    top.appendChild(t);
    c.appendChild(top);

    c.appendChild(el('h3', 'title', item.title));
    c.appendChild(el('p', 'desc', item.description));
    const foot = el('div', 'card-foot');
    foot.appendChild(el('span', 'kst', U.fmtKst(item.pub_ts)));
    foot.appendChild(el('span', 'open', '자세히 보기 ↗'));
    c.appendChild(foot);

    const open = () => { clearNew(c); if (item.link) invoke('open_link', { url: item.link }).catch(() => {}); };
    c.addEventListener('click', open);
    c.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); open(); } });
    c.addEventListener('mouseenter', () => clearNew(c));
    return c;
  }

  function clearNew(c) {
    if (c.classList.contains('is-new')) { c.classList.remove('is-new'); state.newIds.delete(c.dataset.id); }
  }

  function visibleItems() {
    let items = U.capItems(state.items, state.lite);
    if (state.filter !== '전체') items = items.filter((i) => i.category === state.filter);
    return items;
  }

  function renderFilters() {
    const box = $('filters');
    const items = U.capItems(state.items, state.lite);
    const counts = new Map();
    items.forEach((i) => counts.set(i.category, (counts.get(i.category) || 0) + 1));
    if (state.filter !== '전체' && !counts.has(state.filter)) state.filter = '전체';
    box.textContent = '';
    const mk = (name, n) => {
      const b = el('button', 'fchip' + (state.filter === name ? ' on' : ''));
      b.dataset.cat = name === '전체' ? 'all' : U.catKey(name);
      b.appendChild(document.createTextNode(name));
      b.appendChild(el('span', 'n', String(n)));
      b.addEventListener('click', () => { state.filter = name; renderFilters(); renderList('all'); $('list').scrollTop = 0; });
      box.appendChild(b);
    };
    mk('전체', items.length);
    Array.from(counts.entries()).sort((a, b) => b[1] - a[1]).forEach(([k, n]) => mk(k, n));
  }

  function renderList(mode) {
    const list = $('list');
    const items = visibleItems();
    list.textContent = '';
    if (!items.length) {
      list.appendChild(el('div', 'empty', state.loading ? '' : '표시할 사건이 없습니다'));
      return;
    }
    const frag = document.createDocumentFragment();
    items.forEach((it, i) => {
      const isNew = state.newIds.has(it.id);
      const animate = mode === 'all' || (mode === 'new' && isNew);
      frag.appendChild(card(it, mode === 'new' ? 0 : i, animate));
    });
    list.appendChild(frag);
  }

  function updateTimes() {
    const now = Date.now();
    document.querySelectorAll('time.time').forEach((t) => {
      if (t.dataset.ts) t.textContent = U.relTime(now, Number(t.dataset.ts));
    });
  }

  function renderStatus() {
    const s = $('status');
    const poll = state.settings ? state.settings.poll_minutes : 5;
    if (state.loading) s.textContent = '갱신 중…';
    else if (state.fetchedAt) s.textContent = '마지막 갱신 ' + U.fmtClock(state.fetchedAt) + ' · ' + poll + '분마다';
    else s.textContent = '불러오는 중…';
    const eb = $('errbar');
    if (state.error) { eb.hidden = false; eb.textContent = '피드를 가져오지 못했습니다 — ' + state.error; }
    else eb.hidden = true;
  }

  function showBanner() {
    const b = $('newbanner');
    const n = state.newIds.size;
    if (!state.error && n > 0 && $('list').scrollTop > 120) {
      b.textContent = '새 사건 ' + n + '건 · 맨 위로';
      b.classList.add('show');
    } else b.classList.remove('show');
  }

  /* ---------- 데이터 ---------- */
  function applyPayload(p, opts) {
    state.error = p.error || null;
    if (!p.error) state.fetchedAt = p.fetched_at;
    else if (!state.fetchedAt && p.items.length) state.fetchedAt = p.fetched_at;
    const changed = !U.sameIds(state.items, p.items);
    (p.new_ids || []).forEach((id) => state.newIds.add(id));
    state.items = p.items.length ? p.items : state.items;
    renderStatus();
    if (state.first || changed || opts.force) {
      renderFilters();
      renderList(state.first ? 'all' : (p.new_ids && p.new_ids.length ? 'new' : 'none'));
      state.first = false;
    }
    showBanner();
  }

  let loadStart = 0;
  async function doRefresh(startup) {
    if (state.loading) return;
    state.loading = true;
    loadStart = Date.now();
    document.body.classList.add('loading');
    renderStatus();
    try {
      const p = await invoke('refresh', { startup: !!startup });
      applyPayload(p, {});
    } catch (e) {
      state.error = String(e);
    }
    const wait = Math.max(0, 700 - (Date.now() - loadStart)); // 인디케이터가 깜빡이지 않도록 최소 표시 시간
    setTimeout(() => {
      state.loading = false;
      document.body.classList.remove('loading');
      renderStatus();
    }, wait);
  }

  /* ---------- 설정 ---------- */
  function paintOpacity(pct) {
    const a = Math.max(60, Math.min(100, pct)) / 100;
    document.documentElement.style.setProperty('--bg-a', String(a));
    document.documentElement.style.setProperty('--card-a', String(Math.max(0.88, a)));
  }

  function applySettings(s) {
    state.settings = s;
    $('opt-pin').checked = s.always_on_top;
    $('opt-autostart').checked = s.autostart;
    $('opt-lite').checked = s.lite;
    $('btn-pin').classList.toggle('on', s.always_on_top);
    $('btn-pin').setAttribute('aria-pressed', String(s.always_on_top));
    $('ver').textContent = 'v' + s.version;
    $('poll').textContent = s.poll_minutes;
    const liteChanged = state.lite !== s.lite;
    state.lite = s.lite;
    document.body.classList.toggle('lite', s.lite);
    const op = s.lite ? 100 : (s.opacity || 100);
    $('opt-opacity').value = String(op);
    $('opt-opacity').disabled = !!s.lite;
    $('opacity-val').textContent = op + '%';
    $('opacity-note').textContent = s.lite
      ? '라이트 모드에서는 투명도를 쓰지 않습니다'
      : '배경만 투명해지고, 글자는 그대로입니다';
    paintOpacity(op);
    renderStatus();
    if (liteChanged && state.items.length) { renderFilters(); renderList('none'); }
  }

  function setSheet(open) {
    $('sheet').classList.toggle('open', open);
    $('scrim').classList.toggle('open', open);
    $('sheet').setAttribute('aria-hidden', String(!open));
    $('btn-settings').classList.toggle('on', open);
    $('btn-settings').setAttribute('aria-pressed', String(open));
  }

  /* ---------- 이벤트 ---------- */
  $('btn-refresh').addEventListener('click', () => doRefresh(false));
  $('btn-min').addEventListener('click', () => invoke('win_minimize'));
  $('btn-close').addEventListener('click', () => invoke('win_hide'));
  $('btn-pin').addEventListener('click', () => invoke('set_pin', { on: !state.settings.always_on_top }));
  $('btn-settings').addEventListener('click', () => setSheet(!$('sheet').classList.contains('open')));
  $('scrim').addEventListener('click', () => setSheet(false));
  $('opt-pin').addEventListener('change', (e) => invoke('set_pin', { on: e.target.checked }));
  $('opt-autostart').addEventListener('change', (e) =>
    invoke('set_autostart', { on: e.target.checked }).catch(() => { e.target.checked = !e.target.checked; }));
  $('opt-lite').addEventListener('change', (e) => invoke('set_lite', { on: e.target.checked, user: true }));
  $('opt-opacity').addEventListener('input', (e) => {
    if (state.settings && state.settings.lite) return;
    const v = Number(e.target.value);
    $('opacity-val').textContent = v + '%';
    paintOpacity(v);
  });
  $('opt-opacity').addEventListener('change', (e) => {
    if (state.settings && state.settings.lite) return;
    invoke('set_opacity', { value: Number(e.target.value) });
  });
  $('btn-site').addEventListener('click', () => invoke('open_link', { url: 'https://now-hacked.com/' }));
  $('btn-quit').addEventListener('click', () => invoke('quit_app'));
  $('newbanner').addEventListener('click', () => { $('list').scrollTo({ top: 0, behavior: state.lite ? 'auto' : 'smooth' }); });
  $('list').addEventListener('scroll', showBanner, { passive: true });
  document.addEventListener('keydown', (e) => { if (e.key === 'Escape') setSheet(false); });
  document.addEventListener('contextmenu', (e) => e.preventDefault());
  // 피드 내용이 어떤 경로로든 웹뷰를 이동시키지 못하도록
  document.addEventListener('click', (e) => { const a = e.target.closest && e.target.closest('a'); if (a) e.preventDefault(); });

  listen('feed', (ev) => applyPayload(ev.payload, {}));
  listen('settings', (ev) => applySettings(ev.payload));

  reducedMq.addEventListener('change', () => {
    if (state.settings && !state.settings.lite_user_set) invoke('set_lite', { on: reducedMq.matches, user: false });
  });

  setInterval(() => { if (!document.hidden) updateTimes(); }, 60000);
  document.addEventListener('visibilitychange', () => { if (!document.hidden) { updateTimes(); showBanner(); } });

  /* ---------- 시작 ---------- */
  (async function init() {
    let s = await invoke('get_settings');
    if (!s.lite_user_set && s.lite !== reducedMq.matches) {
      // prefers-reduced-motion 이면 자동으로 라이트 모드
      await invoke('set_lite', { on: reducedMq.matches, user: false });
      s = await invoke('get_settings');
    }
    applySettings(s);
    doRefresh(true);
  })();
})();
