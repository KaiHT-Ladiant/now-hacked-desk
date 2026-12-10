# now-hacked GNOME Shell 확장

[now-hacked.com](https://now-hacked.com/)에 올라오는 국내외 해킹·개인정보 유출·랜섬웨어 사건을 우분투 상단 바에서 바로 볼 수 있게 해 주는 확장입니다. 데스크톱 앱(Tauri)의 리눅스용 위젯 대신 쓰는 가벼운 동반 프로그램이라고 보시면 됩니다.

상단 바에 작은 방패 아이콘이 생기고, 안 읽은 사건이 있으면 숫자 배지가 붙어요. 아이콘을 누르면 최근 사건 15건이 내려옵니다. 카테고리는 색깔 칩으로 구분되고(해킹·침해는 빨강, 개인정보 유출은 주황, 랜섬웨어는 보라), 시각은 한국시간 기준으로 "5분 전", "3시간 전"처럼 보여 줘요. 항목을 누르면 기본 브라우저로 원문이 열리고, 맨 아래에는 새로고침, 모두 읽음, 사이트 열기가 있습니다.

## 어떤 파일을 쓰나

저장소에는 소스만 들어 있고, zip은 아래 "소스에서 직접 빌드"의 방법으로 만듭니다(만들어진 zip을 릴리스에 첨부해도 됩니다). 터미널에서 `gnome-shell --version`으로 버전을 먼저 확인하세요.

| GNOME Shell | 받을 파일 | 해당하는 우분투 |
| --- | --- | --- |
| 42, 43, 44 | `now-hacked-gnome42-44.zip` | 22.04, 22.10, 23.04 |
| 45, 46, 47, 48 | `now-hacked-gnome45-48.zip` | 23.10, 24.04, 24.10, 25.04 이후 |

GNOME 45부터 확장 코드가 ES 모듈 방식으로 바뀌어서 두 벌로 나눴습니다. 기능은 똑같아요. 42는 libsoup 2.4, 43 이상은 libsoup 3를 쓰는데 이 차이는 확장이 알아서 맞춥니다.

## 설치

```
gnome-extensions install --force now-hacked-gnome45-48.zip
gnome-extensions enable now-hacked@kaiht.kr
```

(42~44라면 위 파일명만 `now-hacked-gnome42-44.zip`으로 바꾸세요.)

설치만 해서는 바로 안 뜹니다. 셸이 새 확장을 다시 읽어야 해요.

- Wayland(우분투 기본): 한 번 로그아웃했다가 다시 로그인하세요.
- X11 세션: Alt+F2를 누르고 `r`을 입력한 뒤 Enter.

그다음 `enable` 명령을 다시 한 번 실행하거나, 확장 앱에서 now-hacked를 켜면 됩니다.

## 설정

`gnome-extensions prefs now-hacked@kaiht.kr` 또는 확장 앱의 설정 버튼에서 바꿀 수 있어요.

- 확인 주기: 기본 10분, 5분에서 60분까지. 저사양 PC라면 길게 두는 편이 가볍습니다.
- 목록에 보일 사건 수: 기본 15건, 5건에서 30건까지.
- 새 사건 알림: 기본 켜짐. 처음 피드를 받을 때는 알림을 띄우지 않고, 그 뒤로 새로 올라온 사건만 알려 줍니다. 한 번에 4건 이상이면 묶어서 한 번만 알려요.

## 동작 방식과 안전 관련

- 네트워크는 `https://now-hacked.com/feed.xml` 한 곳에 HTTPS GET 요청만 보냅니다. 리다이렉트는 따라가지 않고, 응답이 2MB를 넘으면 버려요.
- 새 사건은 RSS의 `guid`로 가려내고, 본 목록과 읽음 목록은 확장의 GSettings에만 저장합니다. 따로 파일을 만들지 않아요.
- 피드의 글자는 전부 평문으로만 화면에 올립니다. 태그와 제어 문자는 지우고, 링크는 now-hacked.com 안의 https 주소일 때만 엽니다.
- 외부 프로그램은 실행하지 않습니다. 링크는 기본 브라우저 연결(`Gio.AppInfo.launch_default_for_uri`)로만 열어요.
- 타이머는 확인 주기용 하나뿐이고, 확장을 끄면 타이머와 신호 연결, 진행 중이던 요청까지 모두 정리됩니다.

## 소스에서 직접 빌드

```
bash build.sh   # build/ 와 release/ 에 두 변형의 zip 과 SHA256SUMS.txt 가 생깁니다
```

`gnome-extensions`와 `glib-compile-schemas`가 필요하고, `gnome-extensions`가 없으면 같은 구성의 zip을 `zip` 명령으로 만듭니다.

- `shared/`: 두 변형이 같이 쓰는 파일 (RSS 파서·시간 표시 `rssCore.js`, 스키마, 스타일, 아이콘)
- `src-legacy/`: GNOME 42~44용 `extension.js`, `prefs.js`
- `src-esm/`: GNOME 45~48용 `extension.js`, `prefs.js`
- `tests/`: 파서 테스트(`node tests/run-node.js` 또는 `gjs tests/run-gjs.js`)와 셸 없이 레거시 코드를 돌려 보는 하네스

## 확인한 범위

GNOME Shell 48.7(헤드리스)에서 zip을 `gnome-extensions install`로 설치해 실제로 로드하고, 실제 피드 50건 수신, 팝업 렌더링, 새 사건 알림, 읽음 처리, 켜고 끄기를 반복하는 것까지 확인했습니다. 42~47에서는 직접 돌려 보지 못했습니다. 42~44용은 셸을 빼고 libsoup 2.4와 3.0 양쪽으로 실제 피드를 받아 파싱·알림·정리 동작만 확인했고, 화면 부분은 GNOME 42·44 소스를 보고 맞췄습니다. 저사양 PC에서의 메모리와 CPU는 아직 재 보지 않았어요. 문제가 있으면 이슈로 알려 주세요.
