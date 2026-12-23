(function () {
  'use strict';
  const U = window.Util;
  const T = window.__TAURI__;
  if (!T || !T.core || !T.event) {
    throw new Error('Tauri API가 없습니다. 화면 파일을 앱에서 불러오지 못했습니다.');
  }
  const invoke = T.core.invoke;
  const listen = T.event.listen;
  const $ = (id) => document.getElementById(id);

  const state = {
    items: [], newIds: new Set(), filter: '전체', region: 'all', lite: false,
    settings: null, fetchedAt: null, error: null, loading: false, first: true,
    cooldownUntil: 0, showCooldown: false, fetchSeq: 0,
    detailId: null, listScroll: 0,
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
    c.setAttribute('role', 'button');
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
    const openBtn = el('button', 'open', '원문 열기 ↗');
    openBtn.type = 'button';
    foot.appendChild(openBtn);
    c.appendChild(foot);

    const openExternal = (e) => {
      if (e) e.stopPropagation();
      clearNew(c);
      if (item.link) invoke('open_link', { url: item.link }).catch(() => {});
    };
    const show = () => { clearNew(c); openDetail(item); };
    openBtn.addEventListener('click', openExternal);
    c.addEventListener('click', show);
    c.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); show(); } });
    c.addEventListener('mouseenter', () => clearNew(c));
    return c;
  }

  function findItem(id) {
    return state.items.find((i) => i.id === id) || null;
  }

  function paintDetail(item) {
    const chip = $('detail-chip');
    chip.textContent = item.category || '기타';
    $('detail').dataset.cat = U.catKey(item.category);
    const t = $('detail-time');
    t.textContent = U.relTime(Date.now(), item.pub_ts);
    t.dataset.ts = item.pub_ts == null ? '' : String(item.pub_ts);
    t.title = U.fmtKstFull(item.pub_ts);
    $('detail-title').textContent = item.title || '';
    $('detail-kst').textContent = U.fmtKstFull(item.pub_ts);
    $('detail-desc').textContent = item.description || '요약이 없습니다';
    $('detail-open').disabled = !item.link;
  }

  function openDetail(item) {
    if (!item) return;
    state.listScroll = $('list').scrollTop;
    state.detailId = item.id;
    state.newIds.delete(item.id);
    paintDetail(item);
    $('list').hidden = true;
    $('detail').hidden = false;
    $('detail-back').focus();
  }

  function closeDetail() {
    if (!state.detailId) return;
    state.detailId = null;
    $('detail').hidden = true;
    $('list').hidden = false;
    $('list').scrollTop = state.listScroll || 0;
  }

  function refreshDetail() {
    if (!state.detailId) return;
    const item = findItem(state.detailId);
    if (!item) { closeDetail(); return; }
    paintDetail(item);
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
      b.addEventListener('click', () => { closeDetail(); state.filter = name; renderFilters(); renderList('all'); $('list').scrollTop = 0; });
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
      const empty = state.loading || state.error ? '' : '표시할 사건이 없습니다';
      list.appendChild(el('div', 'empty', empty));
      return;
    }
    const frag = document.createDocumentFragment();
    items.forEach((it, i) => {
      const isNew = state.newIds.has(it.id);
      const animate = mode === 'all' || (mode === 'new' && isNew);
      frag.appendChild(card(it, mode === 'new' ? 0 : i, animate));
    });
    list.appendChild(frag);
    refreshDetail();
  }

  function updateTimes() {
    const now = Date.now();
    document.querySelectorAll('time.time').forEach((t) => {
      if (t.dataset.ts) t.textContent = U.relTime(now, Number(t.dataset.ts));
    });
    const dt = $('detail-time');
    if (dt && dt.dataset.ts) dt.textContent = U.relTime(now, Number(dt.dataset.ts));
  }

  function cooldownLeft() {
    if (!state.showCooldown || !state.cooldownUntil) return 0;
    return Math.max(0, state.cooldownUntil - Date.now());
  }

  let cooldownTimer = null;
  function armCooldown() {
    if (cooldownTimer || cooldownLeft() <= 0) return;
    cooldownTimer = setInterval(() => {
      if (cooldownLeft() <= 0) {
        clearInterval(cooldownTimer);
        cooldownTimer = null;
        state.showCooldown = false;
        state.cooldownUntil = 0;
      }
      renderStatus();
    }, 1000);
  }

  function stopCooldown() {
    state.showCooldown = false;
    state.cooldownUntil = 0;
    if (cooldownTimer) {
      clearInterval(cooldownTimer);
      cooldownTimer = null;
    }
  }

  function renderStatus() {
    const s = $('status');
    const poll = state.settings ? state.settings.poll_minutes : 5;
    const left = cooldownLeft();
    const copy = left > 0 ? U.cooldownCopy(left) : null;
    if (state.loading && left <= 0) s.textContent = '갱신 중…';
    else if (copy) {
      const last = state.fetchedAt ? ('마지막 갱신 ' + U.fmtClock(state.fetchedAt) + ' · ') : '';
      s.textContent = last + copy.status + ' · ' + poll + '분마다';
    }
    else if (state.fetchedAt) s.textContent = '마지막 갱신 ' + U.fmtClock(state.fetchedAt) + ' · ' + poll + '분마다';
    else s.textContent = '불러오는 중…';
    const btn = $('btn-refresh');
    if (btn) btn.title = copy ? copy.title : '새로고침';
    const eb = $('errbar');
    if (state.error) {
      eb.hidden = false;
      eb.classList.remove('wait');
      eb.textContent = '피드를 가져오지 못했습니다 — ' + state.error;
    } else if (copy) {
      eb.hidden = false;
      eb.classList.add('wait');
      eb.textContent = copy.notice;
    } else {
      eb.hidden = true;
      eb.classList.remove('wait');
      eb.textContent = '';
    }
  }

  function pruneNewIds() {
    const have = new Set(state.items.map((i) => i.id));
    state.newIds.forEach((id) => { if (!have.has(id)) state.newIds.delete(id); });
  }

  function showBanner() {
    const b = $('newbanner');
    const n = state.newIds.size;
    if (!state.error && cooldownLeft() <= 0 && n > 0 && $('list').scrollTop > 120) {
      b.textContent = '새 사건 ' + n + '건 · 맨 위로';
      b.classList.add('show');
    } else b.classList.remove('show');
  }

  /* ---------- 데이터 ---------- */
  function paintRegion(region) {
    state.region = region === 'domestic' ? 'domestic' : 'all';
    document.querySelectorAll('#regions .fchip').forEach((b) => {
      const on = b.dataset.region === state.region;
      b.classList.toggle('on', on);
      b.setAttribute('aria-pressed', String(on));
    });
    const title = $('sub-title');
    if (title) {
      title.textContent = state.region === 'domestic'
        ? '국내 해킹·개인정보 유출 사건'
        : '전체 지역 해킹·유출 사건';
    }
  }

  function applyPayload(p, opts) {
    opts = opts || {};
    if (p.scope && p.scope !== state.region) return;
    // 먼저 끝난 요청의 결과가 나중에 도착하면, 새 글 표시만 합치고 간격 안내는 유지한다.
    if (p.fetch_seq && state.fetchSeq && p.fetch_seq < state.fetchSeq) {
      (p.new_ids || []).forEach((id) => state.newIds.add(id));
      pruneNewIds();
      if (p.new_ids && p.new_ids.length) {
        renderFilters();
        renderList('new');
        showBanner();
      }
      return;
    }
    if (p.fetch_seq) state.fetchSeq = p.fetch_seq;

    const incoming = Array.isArray(p.items) ? p.items : [];
    const waited = p.show_cooldown ? (p.retry_after_ms || 0) : 0;
    // 범위를 바꾸면 이전 목록과 NEW를 남기지 않는다. 그 외에는 빈 응답이 받아 둔 목록을 지우지 않는다.
    const replace = !!(opts.force || incoming.length);
    const next = replace ? incoming : state.items;
    const changed = !U.sameIds(state.items, next);
    if (opts.force) state.newIds = new Set();
    (p.new_ids || []).forEach((id) => state.newIds.add(id));
    state.items = next;
    pruneNewIds();

    if (waited > 0) {
      state.error = p.error || null;
      state.showCooldown = true;
      state.cooldownUntil = Date.now() + waited;
      if (p.fetched_at && (!state.fetchedAt || opts.force)) state.fetchedAt = p.fetched_at;
      renderStatus();
      if (state.first || changed || opts.force) {
        renderFilters();
        renderList(state.first || opts.force ? 'all' : 'none');
        state.first = false;
      }
      armCooldown();
      showBanner();
      return;
    }

    stopCooldown();
    state.error = p.error || null;
    if (!p.error) state.fetchedAt = p.fetched_at;
    else if (!state.fetchedAt && incoming.length) state.fetchedAt = p.fetched_at;
    renderStatus();
    if (state.first || changed || opts.force) {
      renderFilters();
      renderList(state.first ? 'all' : (p.new_ids && p.new_ids.length ? 'new' : 'none'));
      state.first = false;
    }
    showBanner();
  }

  let loadStart = 0;
  async function doRefresh(opts) {
    opts = opts || {};
    if (state.loading) return;
    const startup = !!opts.startup;
    const switched = !!opts.switched;
    if (switched) {
      closeDetail();
      paintRegion(opts.region);
      state.filter = '전체';
    }
    state.loading = true;
    loadStart = Date.now();
    const quiet = !switched && cooldownLeft() > 0;
    if (!quiet) document.body.classList.add('loading');
    renderStatus();
    let blocked = false;
    try {
      if (switched) await invoke('set_region', { region: state.region });
      const p = await invoke('refresh', { startup: startup, switched: switched });
      blocked = !!(p.show_cooldown && p.retry_after_ms);
      applyPayload(p, { force: switched });
    } catch (e) {
      state.error = String(e);
      renderStatus();
    }
    const wait = blocked || quiet ? 0 : Math.max(0, 700 - (Date.now() - loadStart)); // 인디케이터가 깜빡이지 않도록 최소 표시 시간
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
    if ($('opt-widget')) $('opt-widget').checked = !!s.widget;
    $('btn-pin').classList.toggle('on', s.always_on_top);
    $('btn-pin').setAttribute('aria-pressed', String(s.always_on_top));
    $('ver').textContent = 'v' + s.version;
    $('poll').textContent = s.poll_minutes;
    paintRegion(s.region);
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
  let mobile = document.documentElement.classList.contains('mobile-root')
    || /Android|iPhone|iPad|iPod/i.test(navigator.userAgent);
  document.body.classList.toggle('mobile', mobile);

  function bind(id, ev, fn) {
    const n = $(id);
    if (n) n.addEventListener(ev, fn);
  }
  bind('btn-refresh', 'click', () => doRefresh());
  document.querySelectorAll('#regions .fchip').forEach((b) => {
    b.addEventListener('click', () => {
      if (b.dataset.region === state.region) return;
      doRefresh({ switched: true, region: b.dataset.region });
    });
  });
  let updateInstalling = false;
  function showUpdate(u) {
    if (!u) return;
    const note = $('update-note');
    if (note) note.textContent = u.message || note.textContent;
    // 설치 중에는 확인 결과로 설치 안내 문구를 덮지 않는다. 설정 문구는 위에서 갱신한다.
    if (updateInstalling) return;
    const bar = $('updatebar');
    if (!bar) return;
    if (u.available) {
      const notes = u.notes ? ' ' + u.notes : '';
      $('update-text').textContent = u.configured
        ? ('새 버전 ' + u.version + '이 있습니다.' + notes)
        : (u.message || ('새 버전 ' + u.version + '이 있습니다. 릴리스 페이지에서 받을 수 있습니다.'));
      $('btn-update').textContent = u.configured ? '설치' : '릴리스 페이지 열기';
      bar.hidden = false;
    } else {
      bar.hidden = true;
    }
  }
  bind('btn-check-update', 'click', () => {
    if (updateInstalling) return;
    const note = $('update-note');
    if (note) note.textContent = '확인하는 중…';
    invoke('update_status').then(showUpdate).catch((e) => { if (note) note.textContent = String(e); });
  });
  bind('btn-update', 'click', () => {
    if (updateInstalling) return;
    const btn = $('btn-update');
    if (btn && btn.textContent !== '설치') {
      invoke('open_link', { url: 'https://github.com/KaiHT-Ladiant/now-hacked-desk/releases/latest' }).catch(() => {});
      return;
    }
    updateInstalling = true;
    if (btn) btn.disabled = true;
    $('update-text').textContent = '설치가 끝나면 앱이 다시 켜집니다…';
    invoke('install_update').catch((e) => {
      updateInstalling = false;
      if (btn) btn.disabled = false;
      $('update-text').textContent = String(e);
    });
  });
  bind('btn-update-later', 'click', () => { $('updatebar').hidden = true; });
  bind('btn-settings', 'click', () => setSheet(!$('sheet').classList.contains('open')));
  bind('scrim', 'click', () => setSheet(false));
  bind('opt-lite', 'change', (e) => invoke('set_lite', { on: e.target.checked, user: true }));
  if (!mobile) {
    bind('btn-min', 'click', () => invoke('win_minimize'));
    bind('btn-close', 'click', () => invoke('win_hide'));
    bind('btn-pin', 'click', () => invoke('set_pin', { on: !(state.settings && state.settings.always_on_top) }));
    bind('opt-pin', 'change', (e) => invoke('set_pin', { on: e.target.checked }));
    bind('opt-widget', 'change', (e) =>
      invoke('set_widget', { on: e.target.checked }).catch(() => { e.target.checked = !e.target.checked; }));
    bind('opt-autostart', 'change', (e) =>
      invoke('set_autostart', { on: e.target.checked }).catch(() => { e.target.checked = !e.target.checked; }));
    bind('opt-opacity', 'input', (e) => {
      if (state.settings && state.settings.lite) return;
      const v = Number(e.target.value);
      $('opacity-val').textContent = v + '%';
      paintOpacity(v);
    });
    bind('opt-opacity', 'change', (e) => {
      if (state.settings && state.settings.lite) return;
      invoke('set_opacity', { value: Number(e.target.value) });
    });
  }
  $('btn-site').addEventListener('click', () => invoke('open_link', { url: 'https://now-hacked.com/' }));
  $('btn-quit').addEventListener('click', () => invoke('quit_app'));
  $('newbanner').addEventListener('click', () => { $('list').scrollTo({ top: 0, behavior: state.lite ? 'auto' : 'smooth' }); });
  $('list').addEventListener('scroll', showBanner, { passive: true });
  bind('detail-back', 'click', closeDetail);
  bind('detail-open', 'click', () => {
    const item = findItem(state.detailId);
    if (item && item.link) invoke('open_link', { url: item.link }).catch(() => {});
  });
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape') return;
    if (state.detailId) closeDetail();
    else setSheet(false);
  });
  document.addEventListener('contextmenu', (e) => e.preventDefault());
  // 피드 내용이 어떤 경로로든 웹뷰를 이동시키지 못하도록
  document.addEventListener('click', (e) => { const a = e.target.closest && e.target.closest('a'); if (a) e.preventDefault(); });

  listen('feed', (ev) => applyPayload(ev.payload, {}));
  listen('settings', (ev) => applySettings(ev.payload));
  listen('update', (ev) => showUpdate(ev.payload));

  reducedMq.addEventListener('change', () => {
    if (state.settings && !state.settings.lite_user_set) invoke('set_lite', { on: reducedMq.matches, user: false });
  });

  setInterval(() => { if (!document.hidden) updateTimes(); }, 60000);

  function enablePullRefresh() {
    const list = $('list');
    let startY = 0;
    let pulling = false;
    list.addEventListener('touchstart', (e) => {
      if (list.scrollTop <= 0) startY = e.touches[0].clientY;
    }, { passive: true });
    list.addEventListener('touchmove', (e) => {
      if (list.scrollTop <= 0 && e.touches[0].clientY - startY > 72) pulling = true;
    }, { passive: true });
    list.addEventListener('touchend', () => {
      if (!pulling) return;
      pulling = false;
      doRefresh();
    });
  }

  document.addEventListener('visibilitychange', () => {
    if (document.hidden) return;
    updateTimes();
    showBanner();
    renderStatus();
    // 모바일은 백그라운드 폴링이 없다. 다시 열면 최소 5분 간격을 지키며 받아 온다.
    if (mobile) doRefresh();
  });

  /* ---------- 시작 ---------- */
  (async function init() {
    try {
      if (await invoke('is_mobile')) {
        mobile = true;
        document.documentElement.classList.add('mobile-root');
        document.body.classList.add('mobile');
      }
    } catch (_) {}
    let s = await invoke('get_settings');
    if (!s.lite_user_set && s.lite !== reducedMq.matches) {
      // prefers-reduced-motion 이면 자동으로 라이트 모드
      await invoke('set_lite', { on: reducedMq.matches, user: false });
      s = await invoke('get_settings');
    }
    applySettings(s);
    if (mobile) {
      enablePullRefresh();
      invoke('plugin:notification|request_permission').catch(() => {});
    }
    doRefresh({ startup: true });
  })();
})();
