// 순수 헬퍼 (DOM 비의존) — 브라우저와 node 테스트 양쪽에서 사용
(function (root) {
  'use strict';
  const KST = 'Asia/Seoul';

  function relTime(now, ts) {
    if (ts == null) return '';
    const s = Math.max(0, Math.floor((now - ts) / 1000));
    if (s < 60) return '방금 전';
    const m = Math.floor(s / 60);
    if (m < 60) return m + '분 전';
    const h = Math.floor(m / 60);
    if (h < 24) return h + '시간 전';
    const d = Math.floor(h / 24);
    if (d < 30) return d + '일 전';
    return fmtKstDate(ts);
  }

  function parts(ts, opts) {
    const o = {};
    new Intl.DateTimeFormat('ko-KR', Object.assign({ timeZone: KST, hour12: false }, opts))
      .formatToParts(new Date(ts)).forEach(function (p) { o[p.type] = p.value; });
    return o;
  }
  function pad(n) { return String(n).padStart(2, '0'); }
  // pubDate(GMT) → KST 표기
  function fmtKst(ts) {
    if (ts == null) return '';
    const p = parts(ts, { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' });
    return p.month + '월 ' + p.day + '일 ' + pad(p.hour % 24) + ':' + p.minute;
  }
  function fmtKstFull(ts) {
    if (ts == null) return '';
    const p = parts(ts, { year: 'numeric', month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' });
    return p.year + '.' + pad(p.month) + '.' + pad(p.day) + ' ' + pad(p.hour % 24) + ':' + p.minute + ' KST';
  }
  function fmtKstDate(ts) {
    const p = parts(ts, { year: 'numeric', month: 'numeric', day: 'numeric' });
    return p.year + '.' + pad(p.month) + '.' + pad(p.day);
  }
  function fmtClock(ts) {
    const p = parts(ts, { hour: '2-digit', minute: '2-digit' });
    return pad(p.hour % 24) + ':' + p.minute;
  }

  // 카테고리 → 색상 칩 키
  function catKey(name) {
    const n = name || '';
    if (n.indexOf('랜섬') >= 0) return 'ransom';
    if (n.indexOf('유출') >= 0) return 'leak';
    if (n.indexOf('해킹') >= 0 || n.indexOf('침해') >= 0) return 'hack';
    if (n.indexOf('피싱') >= 0 || n.indexOf('스미싱') >= 0) return 'phish';
    if (n.indexOf('디도스') >= 0 || n.toLowerCase().indexOf('ddos') >= 0) return 'ddos';
    return 'other';
  }

  function capItems(items, lite) { return lite ? items.slice(0, 30) : items; }

  // 위젯 목록 영역 높이에 들어가는 줄 수. 한 줄도 안 들어가면 1건은 남긴다.
  function widgetVisibleCount(listHeight, itemHeight, total) {
    if (!(total > 0)) return 0;
    if (!(listHeight > 0) || !(itemHeight > 0)) return 1;
    return Math.max(1, Math.min(total, Math.floor(listHeight / itemHeight)));
  }

  function sameIds(a, b) {
    if (a.length !== b.length) return false;
    for (let i = 0; i < a.length; i++) if (a[i].id !== b[i].id) return false;
    return true;
  }

  // 최소 간격에 걸렸을 때 남은 시간. 1ms 라도 남으면 최소 1초.
  function fmtRemain(ms) {
    if (!(ms > 0)) return '0초';
    const total = Math.ceil(ms / 1000);
    const m = Math.floor(total / 60);
    const s = total % 60;
    if (m <= 0) return s + '초';
    if (s === 0) return m + '분';
    return m + '분 ' + s + '초';
  }

  function cooldownCopy(ms) {
    const remain = fmtRemain(ms);
    return {
      remain: remain,
      status: remain + ' 후 새로고침 가능',
      notice: '아직 새로고침할 수 없습니다. ' + remain + ' 남았습니다. 목록은 마지막에 받은 피드입니다.',
      title: remain + ' 후에 새로고침할 수 있습니다',
    };
  }

  const api = { relTime, fmtKst, fmtKstFull, fmtKstDate, fmtClock, catKey, capItems, widgetVisibleCount, sameIds, fmtRemain, cooldownCopy };
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.Util = api;
})(typeof window !== 'undefined' ? window : globalThis);
