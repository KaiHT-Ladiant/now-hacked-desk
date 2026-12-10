// now-hacked: RSS 파싱과 시간 표시용 순수 함수 모음.
// GNOME Shell API를 쓰지 않아서 gjs/node 어디서든 같은 코드로 테스트할 수 있다.
// 레거시(GNOME 42-44) 모듈에서는 최상위 var/function 선언이 그대로 export 되므로
// const/let 대신 var와 function 선언만 사용한다.

var FEED_URL = 'https://now-hacked.com/feed.xml';
var SITE_ORIGIN = 'https://now-hacked.com';
var SITE_HOSTS = ['now-hacked.com', 'www.now-hacked.com'];
var MAX_FEED_BYTES = 2 * 1024 * 1024;
var KST_OFFSET_MS = 9 * 60 * 60 * 1000;

var CATEGORY_COLORS = {
    '해킹·침해': {bg: '#c62828', fg: '#ffffff'},
    '개인정보 유출': {bg: '#e65100', fg: '#ffffff'},
    '랜섬웨어': {bg: '#6a1b9a', fg: '#ffffff'},
    '디도스': {bg: '#1565c0', fg: '#ffffff'},
};
var DEFAULT_CATEGORY_COLOR = {bg: '#546e7a', fg: '#ffffff'};

function categoryColors(category) {
    if (Object.prototype.hasOwnProperty.call(CATEGORY_COLORS, category))
        return CATEGORY_COLORS[category];
    return DEFAULT_CATEGORY_COLOR;
}

function decodeEntities(s) {
    // 한 번에 치환해서 &amp;lt; 같은 문자열이 두 번 풀리지 않게 한다.
    return s.replace(/&(#x[0-9a-fA-F]+|#[0-9]+|amp|lt|gt|quot|apos);/g, (m, e) => {
        switch (e) {
        case 'amp': return '&';
        case 'lt': return '<';
        case 'gt': return '>';
        case 'quot': return '"';
        case 'apos': return "'";
        }
        const code = e[1] === 'x' || e[1] === 'X'
            ? parseInt(e.slice(2), 16)
            : parseInt(e.slice(1), 10);
        if (!Number.isFinite(code) || code <= 0 || code > 0x10FFFF ||
            (code >= 0xD800 && code <= 0xDFFF))
            return '';
        return String.fromCodePoint(code);
    });
}

// CDATA 구간은 그대로, 나머지는 엔티티를 풀어서 이어 붙인다.
function xmlText(raw) {
    const re = /<!\[CDATA\[([\s\S]*?)\]\]>/g;
    let out = '';
    let last = 0;
    let m;
    while ((m = re.exec(raw)) !== null) {
        out += decodeEntities(raw.slice(last, m.index)) + m[1];
        last = re.lastIndex;
    }
    return out + decodeEntities(raw.slice(last));
}

// 화면에 찍을 평문으로 정리한다: 태그 제거, 제어문자 제거, 공백 정리, 길이 제한.
function toPlain(s, maxLen) {
    let t = String(s)
        .replace(/<(script|style)\b[\s\S]*?<\/\1\s*>/gi, ' ')
        .replace(/<[^>]*>/g, ' ')
        .replace(/[\u0000-\u0008\u000B\u000C\u000E-\u001F\u007F-\u009F\u200B-\u200F\u202A-\u202E\u2066-\u2069\uFEFF]/g, '')
        .replace(/\s+/g, ' ')
        .trim();
    if (t.length > maxLen)
        t = t.slice(0, maxLen - 1).trimEnd() + '…';
    return t;
}

function tagContent(block, tag) {
    const re = new RegExp('<' + tag + '(?:\\s[^>]*)?>([\\s\\S]*?)</' + tag + '\\s*>');
    const m = re.exec(block);
    return m ? xmlText(m[1]) : '';
}

// 사이트 안의 https 주소만 허용한다. 상대 경로는 사이트 주소를 붙인다.
function resolveLink(link) {
    const s = String(link || '').trim();
    if (!s)
        return null;
    if (s.startsWith('/') && !s.startsWith('//'))
        return SITE_ORIGIN + s;
    const m = /^https:\/\/([^\/?#:@]+)(?::443)?([\/?#].*)?$/i.exec(s);
    if (m && SITE_HOSTS.includes(m[1].toLowerCase()))
        return SITE_ORIGIN + (m[2] || '/');
    return null;
}

var MONTHS = {jan: 0, feb: 1, mar: 2, apr: 3, may: 4, jun: 5, jul: 6, aug: 7, sep: 8, oct: 9, nov: 10, dec: 11};

// RFC 822 날짜 (예: "Thu, 10 Dec 2026 02:26:25 GMT")를 epoch ms로 바꾼다. 실패하면 0.
function parsePubDate(s) {
    const m = /^\s*(?:[A-Za-z]{3,9},?\s+)?(\d{1,2})\s+([A-Za-z]{3})[A-Za-z]*\s+(\d{4})\s+(\d{1,2}):(\d{2})(?::(\d{2}))?\s*(GMT|UTC|UT|Z|[+-]\d{4})?/.exec(String(s || ''));
    if (m) {
        const mon = MONTHS[m[2].toLowerCase()];
        if (mon !== undefined) {
            let ms = Date.UTC(+m[3], mon, +m[1], +m[4], +m[5], m[6] ? +m[6] : 0);
            const z = m[7];
            if (z && (z[0] === '+' || z[0] === '-')) {
                const off = (+z.slice(1, 3) * 60 + +z.slice(3, 5)) * 60000;
                ms -= z[0] === '+' ? off : -off;
            }
            return ms;
        }
    }
    const t = Date.parse(String(s || ''));
    return Number.isFinite(t) ? t : 0;
}

// <item> 블록을 훑어서 사건 목록을 만든다. 형식이 이상한 항목은 건너뛴다.
function parseFeed(xml, maxItems) {
    const limit = maxItems || 100;
    const items = [];
    const seen = new Set();
    const re = /<item(?:\s[^>]*)?>([\s\S]*?)<\/item\s*>/g;
    let m;
    while ((m = re.exec(String(xml))) !== null && items.length < limit) {
        const block = m[1];
        const title = toPlain(tagContent(block, 'title'), 200);
        if (!title)
            continue;
        const link = resolveLink(toPlain(tagContent(block, 'link'), 300));
        let guid = toPlain(tagContent(block, 'guid'), 200) || link || title;
        if (seen.has(guid))
            continue;
        seen.add(guid);
        items.push({
            guid,
            title,
            link,
            pubMs: parsePubDate(toPlain(tagContent(block, 'pubDate'), 64)),
            category: toPlain(tagContent(block, 'category'), 30),
            description: toPlain(tagContent(block, 'description'), 300),
        });
    }
    // 피드는 최신순이지만 순서가 섞여 와도 최신이 위로 오게 안정 정렬한다.
    return items
        .map((it, i) => [it, i])
        .sort((a, b) => (b[0].pubMs - a[0].pubMs) || (a[1] - b[1]))
        .map(p => p[0]);
}

function kstParts(ms) {
    const d = new Date(ms + KST_OFFSET_MS);
    return {
        y: d.getUTCFullYear(), mo: d.getUTCMonth() + 1, d: d.getUTCDate(),
        h: d.getUTCHours(), mi: d.getUTCMinutes(),
    };
}

function pad2(n) {
    return n < 10 ? '0' + n : String(n);
}

// "14:05" 형태의 한국시간 시각
function formatKstClock(ms) {
    const p = kstParts(ms);
    return pad2(p.h) + ':' + pad2(p.mi);
}

// 한국시간 기준 상대 시각. 일주일이 넘으면 날짜로 보여 준다.
function formatRelativeKst(ms, nowMs) {
    if (!ms)
        return '시간 미상';
    const diff = nowMs - ms;
    if (diff < 60 * 1000)
        return '방금 전';
    const min = Math.floor(diff / 60000);
    if (min < 60)
        return min + '분 전';
    const hour = Math.floor(min / 60);
    if (hour < 24)
        return hour + '시간 전';
    const day = Math.floor(hour / 24);
    if (day < 7)
        return day + '일 전';
    const p = kstParts(ms);
    const cur = kstParts(nowMs);
    const date = (p.y === cur.y ? '' : p.y + '년 ') + p.mo + '월 ' + p.d + '일';
    return date + ' ' + pad2(p.h) + ':' + pad2(p.mi);
}

// 알림 본문에 마크업이 섞여 들어가지 않게 꺾쇠를 눈에 안 띄는 문자로 바꾼다.
function notifySafe(s) {
    return String(s).replace(/</g, '‹').replace(/>/g, '›');
}

// 이미 본 guid 목록을 합친다. 새 것이 앞에 오고 최대 cap개까지만 남긴다.
function mergeGuids(fresh, old, cap) {
    const out = [];
    const set = new Set();
    for (const g of fresh.concat(old)) {
        if (set.has(g))
            continue;
        set.add(g);
        out.push(g);
        if (out.length >= cap)
            break;
    }
    return out;
}
