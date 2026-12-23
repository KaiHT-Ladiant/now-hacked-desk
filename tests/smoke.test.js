// node 스모크 테스트: 렌더러 순수 로직(KST 변환, 상대시간, 카테고리, lite 캡) + 실제 피드 fixture 검증
const assert = require('assert');
const fs = require('fs');
const path = require('path');
const U = require('../src/util.js');

const xml = fs.readFileSync(path.join(__dirname, 'feed.fixture.xml'), 'utf8');
const items = [...xml.matchAll(/<item>([\s\S]*?)<\/item>/g)].map((m) => {
  const g = (t) => ((m[1].match(new RegExp('<' + t + '(?: [^>]*)?>([\\s\\S]*?)</' + t + '>')) || [])[1] || '').trim();
  return { id: g('guid'), title: g('title'), pubDate: g('pubDate'), category: g('category') };
});
assert.strictEqual(items.length, 50);

// 새 항목 diff (main 로직과 동일 규칙: guid 기준)
const seen = new Set(items.slice(3).map((i) => i.id));
assert.deepStrictEqual(items.filter((i) => !seen.has(i.id)).map((i) => i.id), items.slice(0, 3).map((i) => i.id));

// GMT → KST (+9h): 00:41:33 GMT = 09:41 KST
const ts = Date.parse(items[0].pubDate);
assert.strictEqual(U.fmtKst(ts), '12월 7일 09:41');
assert.strictEqual(U.fmtKstFull(ts), '2026.12.07 09:41 KST');
assert.strictEqual(U.fmtClock(ts), '09:41');

// 상대시간
assert.strictEqual(U.relTime(ts + 10e3, ts), '방금 전');
assert.strictEqual(U.relTime(ts + 5 * 60e3, ts), '5분 전');
assert.strictEqual(U.relTime(ts + 3 * 3600e3, ts), '3시간 전');
assert.strictEqual(U.relTime(ts + 2 * 86400e3, ts), '2일 전');

// 카테고리 → 색상 키
assert.strictEqual(U.catKey('해킹·침해'), 'hack');
assert.strictEqual(U.catKey('개인정보 유출'), 'leak');
assert.strictEqual(U.catKey('랜섬웨어'), 'ransom');
assert.strictEqual(U.catKey('피싱·스미싱'), 'phish');
assert.strictEqual(U.catKey('디도스'), 'ddos');
assert.strictEqual(U.catKey('뭔가'), 'other');
for (const i of items) assert.notStrictEqual(U.catKey(i.category), 'other', i.category);

// 라이트 모드 캡
assert.strictEqual(U.capItems(items, true).length, 30);
assert.strictEqual(U.capItems(items, false).length, 50);
assert.strictEqual(U.widgetVisibleCount(180, 60, 30), 3);
assert.strictEqual(U.widgetVisibleCount(360, 60, 30), 6);
assert.strictEqual(U.widgetVisibleCount(50, 60, 30), 1);
assert.strictEqual(U.widgetVisibleCount(360, 60, 4), 4);
assert.ok(U.sameIds(items, items.slice()) && !U.sameIds(items, items.slice(1)));

// 최소 간격에 걸렸을 때 남은 시간 (Rust format_remain_ko / cooldown_notice 와 같은 문장)
assert.strictEqual(U.fmtRemain(0), '0초');
assert.strictEqual(U.fmtRemain(1), '1초');
assert.strictEqual(U.fmtRemain(1000), '1초');
assert.strictEqual(U.fmtRemain(1001), '2초');
assert.strictEqual(U.fmtRemain(59000), '59초');
assert.strictEqual(U.fmtRemain(60000), '1분');
assert.strictEqual(U.fmtRemain(61000), '1분 1초');
assert.strictEqual(U.fmtRemain(4 * 60000 + 12000), '4분 12초');
assert.strictEqual(U.fmtRemain(5 * 60000), '5분');
const blocked = U.cooldownCopy(4 * 60000 + 12000);
assert.strictEqual(blocked.notice, '아직 새로고침할 수 없습니다. 4분 12초 남았습니다. 목록은 마지막에 받은 피드입니다.');
assert.strictEqual(blocked.status, '4분 12초 후 새로고침 가능');
assert.strictEqual(blocked.title, '4분 12초 후에 새로고침할 수 있습니다');

const readme = fs.readFileSync(path.join(__dirname, '../README.md'), 'utf8');
const notice = readme.split('## 고지')[1].split('\n## ')[0];
assert.ok(notice.includes('비공식'));
assert.ok(notice.includes('무관'));
assert.ok(notice.includes('https://now-hacked.com/feed.xml'));
assert.ok(notice.includes('5분'));
assert.ok(readme.startsWith('# now-hacked-desk\n\n[now-hacked.com](https://now-hacked.com/)의 RSS 피드'));

console.log('smoke.test.js OK (items=%d)', items.length);
