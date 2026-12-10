// 파서 테스트 본문. node와 gjs 양쪽 러너에서 같이 쓴다.
function runCases(Core, log, liveXml) {
    let fails = 0;
    const eq = (name, a, b) => {
        const ok = JSON.stringify(a) === JSON.stringify(b);
        if (!ok) fails++;
        log((ok ? 'PASS ' : 'FAIL ') + name + (ok ? '' : '  got=' + JSON.stringify(a) + ' want=' + JSON.stringify(b)));
    };

    const sample = '<?xml version="1.0"?><rss><channel><title>x</title>' +
        '<item><title>A &amp; B &lt;b&gt;굵게&lt;/b&gt; &#x41;&#66;</title><link>/incidents/1</link><guid isPermaLink="true">https://now-hacked.com/incidents/1</guid>' +
        '<pubDate>Thu, 10 Dec 2026 02:26:25 GMT</pubDate><category>해킹·침해</category><description><![CDATA[<script>alert(1)<\/script>본문 & 내용]]> 끝</description></item>' +
        '<item><title><![CDATA[CDATA 제목 <i>x</i>]]></title><link>https://evil.example/phish</link><guid>g2</guid><pubDate>Thu, 10 Dec 2026 12:00:00 +0900</pubDate><category>랜섬웨어</category></item>' +
        '<item><title>중복</title><guid>g2</guid></item>' +
        '<item><link>/incidents/9</link></item>' +
        '<item><title>링크 없음 &amp;amp; 이중</title><guid>g4</guid><link>http://now-hacked.com/incidents/4</link><pubDate>garbage</pubDate></item>' +
        '</channel></rss>';
    const it = Core.parseFeed(sample, 50);
    eq('item count (빈 title/중복 guid 제외)', it.length, 3);
    const a = it.find(x => x.guid === 'https://now-hacked.com/incidents/1');
    eq('entity + 태그 제거 title', a.title, 'A & B 굵게 AB');
    eq('상대 링크 보정', a.link, 'https://now-hacked.com/incidents/1');
    eq('GMT 파싱', a.pubMs, Date.UTC(2026, 11, 10, 2, 26, 25));
    eq('category', a.category, '해킹·침해');
    eq('CDATA 안 태그는 평문으로', a.description, '본문 & 내용 끝');
    const b = it.find(x => x.guid === 'g2');
    eq('CDATA title', b.title, 'CDATA 제목 x');
    eq('외부 도메인 링크 거부', b.link, null);
    eq('+0900 오프셋', b.pubMs, Date.UTC(2026, 11, 10, 3, 0, 0));
    const d = it.find(x => x.guid === 'g4');
    eq('이중 엔티티는 한 번만 풀림', d.title, '링크 없음 &amp; 이중');
    eq('http 링크 거부', d.link, null);
    eq('잘못된 날짜는 0', d.pubMs, 0);
    eq('최신순 정렬', it.map(x => x.guid), ['g2', 'https://now-hacked.com/incidents/1', 'g4']);

    const now = Date.UTC(2026, 11, 10, 3, 0, 0);
    eq('방금 전', Core.formatRelativeKst(now - 20000, now), '방금 전');
    eq('5분 전', Core.formatRelativeKst(now - 5 * 60000, now), '5분 전');
    eq('3시간 전', Core.formatRelativeKst(now - 3 * 3600000, now), '3시간 전');
    eq('2일 전', Core.formatRelativeKst(now - 2 * 86400000, now), '2일 전');
    // 2026-12-01 14:30 UTC = 12월 1일 23:30 KST
    eq('7일 넘으면 KST 날짜', Core.formatRelativeKst(Date.UTC(2026, 11, 1, 14, 30), now), '12월 1일 23:30');
    eq('다른 해', Core.formatRelativeKst(Date.UTC(2025, 11, 30, 3, 0), now), '2025년 12월 30일 12:00');
    eq('KST 시계', Core.formatKstClock(Date.UTC(2026, 11, 10, 15, 4)), '00:04');
    eq('resolveLink 상대', Core.resolveLink('/incidents/60061'), 'https://now-hacked.com/incidents/60061');
    eq('resolveLink //', Core.resolveLink('//evil.example/x'), null);
    eq('resolveLink userinfo', Core.resolveLink('https://now-hacked.com@evil.example/x'), null);
    eq('resolveLink 서브도메인 위장', Core.resolveLink('https://now-hacked.com.evil.example/x'), null);
    eq('mergeGuids', Core.mergeGuids(['a', 'b'], ['b', 'c', 'd'], 3), ['a', 'b', 'c']);
    eq('notifySafe', Core.notifySafe('<b>x</b>'), '‹b›x‹/b›');
    eq('색상 폴백', Core.categoryColors('알수없음').bg, '#546e7a');
    eq('prototype 키 방어', Core.categoryColors('constructor').bg, '#546e7a');

    if (liveXml) {
        const live = Core.parseFeed(liveXml, 100);
        log('LIVE items: ' + live.length);
        const bad = live.filter(x => !x.title || !x.link || !x.pubMs || !x.guid);
        eq('실제 피드: 빠진 필드 없음', bad.length, 0);
        const cats = {};
        live.forEach(x => cats[x.category] = (cats[x.category] || 0) + 1);
        log('LIVE categories: ' + JSON.stringify(cats));
        log('LIVE first: ' + JSON.stringify(live[0]));
        log('LIVE first rel: ' + Core.formatRelativeKst(live[0].pubMs, Date.now()) + ' / ' + Core.formatKstClock(live[0].pubMs) + ' KST');
        const sorted = live.every((x, i) => i === 0 || live[i - 1].pubMs >= x.pubMs);
        eq('실제 피드: 최신순', sorted, true);
    }
    log(fails ? ('FAILED: ' + fails) : 'ALL PASSED');
    return fails;
}
