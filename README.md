# now-hacked-desk

[now-hacked.com](https://now-hacked.com/)의 RSS 피드([feed.xml](https://now-hacked.com/feed.xml))를 받아 보여주는 데스크톱 클라이언트입니다. 비공식 프로그램이고, 사이트 운영자와는 관련이 없습니다.

Windows(x64·ARM64), Linux(amd64·ARM64), macOS(universal DMG), Android APK, iOS IPA를 [Releases](https://github.com/KaiHT-Ladiant/now-hacked-desk/releases)에서 받을 수 있습니다.

![실행 화면](docs/screenshot.png)

## 고지

이 프로그램은 now-hacked.com과 별개로 만든 비공식 프로그램입니다. 사이트 운영과는 무관하며, 운영자가 만들거나 승인·제휴한 앱이 아닙니다.

읽는 것은 공개된 RSS 피드뿐입니다. 기본 범위는 전체이고 주소는 `https://now-hacked.com/feed.xml`입니다. 국내를 고르면 같은 사이트의 `https://now-hacked.com/feed.xml?region=domestic`를 받습니다. 두 범위는 5분 간격을 따로 셉니다. 창의 새로고침 버튼, 트레이와 macOS 메뉴 막대의 ‘지금 새로고침’, 시작할 때의 조회, 백그라운드 폴링 모두 그 범위의 마지막 요청 이후 5분이 지나기 전에는 피드를 다시 받아 오지 않습니다. 자동 갱신 주기는 5분이고, 라이트 모드에서는 15분입니다. 피드 CDN은 `Cache-Control: max-age=600`이라 백그라운드 조회는 최대 10분 정도 늦을 수 있습니다. 새로고침 버튼과 트레이의 ‘지금 새로고침’은 그 간격이 지난 뒤에만, 캐시를 우회하는 쿼리를 붙여 다시 받습니다.

## 기능

- 창 크기는 400×680으로 고정됩니다. 타이틀바는 앱에서 직접 그립니다.
- 창을 닫거나 최소화하면 종료되지 않고 트레이로 들어갑니다. 작업 표시줄에는 남지 않습니다. 처음 트레이로 내려갈 때 한 번 알려 줍니다. 트레이 아이콘을 누르면 다시 열 수 있고, 메뉴에서 새로고침, 업데이트 확인, 종료를 고를 수 있습니다.
- 범위는 전체(기본)와 국내입니다. 전체는 `feed.xml`이고, 국내는 `feed.xml?region=domestic`입니다. 분류 칩은 그 목록 안에서 다시 거릅니다. 메인 사이트의 기본 필터는 국내일 수 있지만, 이 앱의 기본은 전체입니다.
- 피드는 5분마다 받아 옵니다. 새로고침 버튼과 트레이의 ‘지금 새로고침’도 그 범위의 마지막 요청 이후 5분이 지나야 동작하고, 그 전이면 남은 시간과 마지막 갱신 시각을 알려 줍니다. 시작하거나 범위를 바꿀 때 간격 안이면 경고 대신 받아 둔 목록을 보여 줍니다.
- 이미 본 글은 기기의 `seen.json`에 남겨 둡니다. 새 글이 뜨면(창이 앞에 있지 않을 때) 토스트 알림이 갑니다. 글 식별은 피드의 `guid`를 쓰고, 없으면 `link`를 씁니다.
- 카드에는 제목, 요약, 분류, 상대 시간이 들어 있습니다. `pubDate`는 GMT라서 화면에는 한국 시간으로 바꿉니다. 분류(해킹·침해, 개인정보 유출, 랜섬웨어 등)마다 색이 다른 칩이 붙고, 위쪽에서 분류별로 걸러 볼 수 있습니다. 카드를 누르면 앱 안에서 피드 요약을 보여 주고, 원문 열기 버튼으로 해당 글을 기본 브라우저에서 엽니다. 요약 화면의 ‘목록으로’로 돌아갑니다.
- 설정에서 항상 위에 두기, 로그인 시 자동 실행(트레이에 숨긴 채로 시작), 바탕화면 위젯, 창 투명도(60%~100%, 기본 100%), 라이트 모드를 켤 수 있습니다. 투명도는 배경만 바뀌고 글자는 그대로입니다.
- 라이트 모드는 블러, 그림자, 전환 애니메이션을 끄고 목록을 30건으로 줄이며, 주기는 15분으로 바꿉니다. 투명도는 쓰지 않습니다. 시스템에서 움직임 줄이기(`prefers-reduced-motion`)가 켜져 있으면 직접 정하기 전까지 라이트 모드가 자동으로 켜집니다.

## 위젯

1.2.0부터 위젯을 쓸 수 있습니다. 플랫폼마다 위젯을 만드는 방법이 달라서, 쓸 수 있는 곳은 시스템 위젯으로, 그렇지 않은 곳은 앱 안의 바탕화면 위젯으로 만들었습니다. 어느 쪽이든 최근 사건의 제목, 분류 색 칩, 상대 시간(한국 시간 기준)을 보여 줍니다.

| 플랫폼 | 방식 | 크기 | 갱신 |
| --- | --- | --- | --- |
| Windows | 앱 안의 바탕화면 위젯 | 창 높이에 들어가는 만큼 | 앱이 받을 때마다 |
| Linux | 앱 안의 바탕화면 위젯 | 창 높이에 들어가는 만큼 | 앱이 받을 때마다 |
| macOS | 알림 센터 위젯(WidgetKit), 안 되면 바탕화면 위젯 | 위젯 높이에 들어가는 만큼(작게는 최대 2건, 잠금 화면 1건) | 30분마다 |
| Android | 홈 화면 위젯 | 위젯 높이에 들어가는 만큼 | 30분마다, 새로고침 버튼 |
| iOS | 홈 화면, 잠금 화면 위젯(WidgetKit) | 위젯 높이에 들어가는 만큼(작게는 최대 2건, 잠금 화면 1건) | 30분마다 |

바탕화면 위젯은 설정의 "바탕화면 위젯"이나 트레이 메뉴에서 켭니다. 테두리 없는 작은 창이 다른 창 아래쪽에 붙고, 작업 표시줄에는 나오지 않습니다. 머리 부분을 끌어서 옮기면 위치를 기억하고, 오른쪽 아래를 끌어 크기를 바꾸면 들어가는 줄 수가 늘어납니다. 로그인 시 자동 실행을 켜 두었다면 다음 로그인 때 위젯도 같이 뜹니다. 사건을 누르면 브라우저로 열고, 오른쪽 위 버튼으로 앱을 열거나 위젯을 끕니다. 위젯은 피드를 따로 받지 않고 앱이 받아 둔 목록을 그대로 씁니다. 라이트 모드에서는 애니메이션과 반투명 배경을 끕니다.

Windows 11의 위젯 보드는 쓰지 않았습니다. 보드에 올리려면 MSIX 패키지와 Windows App SDK의 위젯 공급자, Adaptive Cards 템플릿이 필요하고, 패키지에 서명해야 설치됩니다. 지금 배포하는 서명 없는 NSIS 설치 파일과는 맞지 않아서 바탕화면 위젯으로 대신했습니다. Linux도 같은 바탕화면 위젯을 씁니다. GNOME Shell 확장은 따로 만들고 있습니다.

macOS 위젯은 앱 안(`Contents/PlugIns/NowHackedWidget.appex`)에 들어 있고, 애드혹 서명입니다. macOS가 Developer ID로 서명되지 않은 위젯을 위젯 목록에 올리지 않는 경우가 있습니다. 앱을 응용 프로그램 폴더로 옮기고 한 번 실행한 뒤에도 위젯 목록에 없으면, 앱 안의 바탕화면 위젯을 쓰세요.

Android 위젯은 홈 화면을 길게 눌러 위젯 목록에서 "지금 털린 곳"을 고르면 됩니다. 시스템이 30분마다 갱신을 부르고, 오른쪽 위 새로고침 버튼으로 바로 받을 수도 있습니다(최소 5분 간격). 위젯 때문에 권한이 늘지는 않았습니다. 부팅 수신이나 웨이크락 권한이 붙는 WorkManager 대신 위젯 자체의 갱신 주기를 씁니다. 사건을 누르면 브라우저로 열고, 머리 부분을 누르면 앱이 열립니다.

iOS 위젯은 IPA 안의 위젯 확장(`PlugIns/NowHackedWidget.appex`)입니다. AltStore나 Sideloadly로 재서명할 때 확장도 같이 서명되어야 위젯 목록에 나옵니다. 무료 Apple ID는 확장이 앱 ID를 하나 더 쓰고, 7일 뒤 만료되면 위젯도 같이 멈춥니다. 앱을 한 번 연 뒤 홈 화면을 길게 눌러 추가하세요. 시스템 위젯은 링크를 브라우저로 바로 열 수 없어서, 누르면 앱이 열립니다.

시스템 위젯(Android, iOS, macOS)은 앱과 따로 돌아가므로 피드를 직접 받습니다. 주소는 `https://now-hacked.com/feed.xml` 하나로 고정되어 있고, 마지막 요청 이후 5분 안에는 다시 받지 않습니다. 받은 목록은 위젯 자신의 저장 공간에 몇 건만 남깁니다.

## 설치

Windows는 [Releases](https://github.com/KaiHT-Ladiant/now-hacked-desk/releases)에서 PC에 맞는 설치 파일을 받아 실행하면 됩니다. 일반 PC는 `now-hacked-desk_1.4.0_x64-setup.exe`, ARM PC는 `now-hacked-desk_1.4.0_arm64-setup.exe`입니다. 현재 사용자 폴더에 설치되고, 시작 메뉴 바로가기가 생깁니다. 바탕화면 바로가기는 설치가 끝날 때 선택할 수 있습니다.

설치 파일에 코드 서명이 없어서 SmartScreen 경고가 뜰 수 있습니다. "추가 정보"를 누른 다음 "실행"을 고르면 됩니다.

이 프로그램은 WebView2를 씁니다. Windows 10/11에는 대부분 이미 들어 있고, 없으면 설치 과정에서 받습니다.

Linux는 같은 릴리스의 `.deb`를 쓰면 됩니다. amd64는 `now-hacked-desk_1.4.0_amd64.deb`, ARM64는 `now-hacked-desk_1.4.0_arm64.deb`입니다. Ubuntu 22.04 이상(glibc 2.34+)이 필요하고, `libwebkit2gtk-4.1-0` 같은 의존 패키지를 같이 받습니다. AppImage도 빌드할 수 있지만 용량이 크고 비교적 최신 배포판에서만 돌아갑니다. 테스트용으로는 `.deb`를 권합니다.

macOS는 같은 릴리스의 `now-hacked-desk_1.4.0_universal.dmg`를 씁니다. 서명과 공증이 없습니다. 처음 열 때는 Finder에서 앱을 우클릭하고 ‘열기’를 고르거나, 터미널에서 `xattr -dr com.apple.quarantine "/Applications/지금 털린 곳.app"` 를 실행하세요.

Android는 같은 릴리스의 `now-hacked-desk_1.4.0_universal.apk`를 설치합니다. 브라우저에서 받은 앱을 허용해야 합니다. 설정에서 이 출처를 허용한 뒤 APK를 여세요. 서명 키가 바뀌면 업데이트 대신 기존 앱을 지우고 다시 설치해야 합니다.

iOS는 같은 릴리스의 `now-hacked-desk_1.4.0_unsigned.ipa`입니다. 압축 안 앱 폴더와 실행 파일은 `now-hacked-desk`이고, 홈 화면 이름은 지금 털린 곳입니다. 서명이 없어서 그대로는 설치되지 않습니다. AltStore나 Sideloadly 같은 도구로 개인 Apple ID를 써서 다시 서명한 뒤 설치하세요. 무료 계정으로 서명한 앱은 7일 뒤에 만료됩니다.

## 소스에서 빌드

Node.js와 Rust 1.90 이상이 필요합니다. Linux에서 빌드할 때는 `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libssl-dev`도 설치해 두세요.

```
npm i
npm test
npm run build:linux
```

macOS에서는 Xcode Command Line Tools, Node.js, Rust를 설치한 뒤 아래 명령을 실행합니다. 현재 Mac의 아키텍처용 앱은 `src-tauri/target/release/bundle/macos/`에, 디스크 이미지(`.dmg`)는 같은 상위 경로의 `dmg/`에 생성됩니다.

```sh
npm ci
npm test
npm run build:mac
open "src-tauri/target/release/bundle/macos/지금 털린 곳.app"
```

DMG를 열고 ‘지금 털린 곳’을 응용 프로그램 폴더로 드래그한 뒤 앱을 실행하세요. Developer ID 서명과 공증이 없는 빌드를 다운로드해 처음 열 때는 macOS가 실행을 차단할 수 있습니다. 출처를 확인한 앱이라면 이전 macOS에서는 Finder에서 앱을 우클릭하고 ‘열기’를 선택할 수 있습니다. 최신 macOS에서는 실행을 한 번 시도한 후 시스템 설정 → 개인정보 보호 및 보안 → ‘그래도 열기’를 사용하세요. [Apple의 앱 열기 안내](https://support.apple.com/ko-kr/102445)

메뉴 막대 아이콘을 클릭하면 창을 숨기거나 다시 열 수 있습니다. 창을 숨기면 Dock에서도 사라집니다. 알림은 앱을 처음 열 때 허용할 수 있으며, 나중에 시스템 설정 → 알림에서 변경할 수 있습니다.

Windows용 설치 파일은 Windows에서 `npx tauri build --bundles nsis`로 만들 수 있습니다. Linux에서 크로스 컴파일하려면 `nsis`, `lld`, `clang`을 설치하고, `rustup target add x86_64-pc-windows-msvc`와 `cargo install --locked cargo-xwin`을 한 뒤 `npm run build:win`을 실행합니다.

## 구조

```
src/                 UI (HTML/CSS/JS, 번들러 없음)
src-tauri/           Tauri 2 / Rust
  src/feed.rs        RSS 파싱, 새 글 판별, 링크 검사, 전체/국내 주소
  src/lib.rs         폴링, 트레이, 알림, 자동 시작, 범위별 캐시
  src/update.rs      데스크톱 자동 업데이트 (공개키가 있을 때만)
  src/widget.rs      바탕화면 위젯 창
  gen/android/.../widget/   Android 홈 화면 위젯
  gen/apple/project.yml     iOS 앱과 위젯 확장
widget-apple/        iOS/macOS 위젯 공통 코드(SwiftUI), macOS 패키징, 미리보기 렌더러
tests/               피드 fixture와 스모크 테스트
```

설정과 본 글 목록은 Windows에서는 `%APPDATA%\kr.kaiht.now-hacked-desk\`, Linux에서는 `~/.local/share/kr.kaiht.now-hacked-desk/`, macOS에서는 `~/Library/Application Support/kr.kaiht.now-hacked-desk/`에 저장됩니다. 마지막 피드 요청 시각과 받아 둔 항목은 같은 폴더의 `fetch.json`에 전체와 국내를 나눠 남깁니다. 프로그램을 다시 켜도 각 범위의 5분 간격이 유지됩니다. 예전 파일에 범위가 없으면 그 내용은 전체로 이어 받습니다.

## 보안

피드 내용의 HTML은 Rust 쪽에서 태그를 뺀 뒤, 화면에서는 `textContent`로만 넣습니다. CSP를 걸어 두었고, 브라우저로 여는 주소는 `https://now-hacked.com`만 허용합니다.

앱 명령은 창마다 허용 목록으로 묶었습니다. 바탕화면 위젯 창은 받아 둔 목록 읽기, 링크 열기(같은 허용 목록), 앱 열기, 위젯 끄기, 창 끌기만 할 수 있습니다. 알림이나 opener 플러그인 권한은 없습니다.

Android 위젯은 앱이 원래 쓰던 INTERNET 권한만 씁니다. iOS와 macOS 위젯 확장은 앱 그룹이나 공유 컨테이너 없이 나가는 네트워크 연결만 씁니다. macOS 확장은 샌드박스(`app-sandbox`, `network.client`)로 서명합니다. 위젯도 DTD가 붙은 피드는 받지 않고, 태그와 제어 문자를 지운 일반 텍스트만 그립니다.

## 자동 업데이트

데스크톱(Windows NSIS, Linux .deb, macOS)만 해당합니다. 모바일 설치본은 자동 업데이트를 쓰지 않습니다. 라이트 모드와 트레이 동작은 그대로입니다.

앱은 시작할 때와 트레이의 ‘업데이트 확인’, 설정의 확인 버튼에서 새 버전을 확인합니다. 서명 공개키가 들어 있는 빌드는 아래 주소를 봅니다.

`https://github.com/KaiHT-Ladiant/now-hacked-desk/releases/latest/download/latest.json`

`latest.json`에는 버전, 플랫폼별 설치 파일 주소, 서명(`signature`)이 들어 있습니다. Tauri 업데이터는 서명을 끄지 못합니다. 공개키가 비어 있으면 자동 설치는 켜지 않고, GitHub 최신 릴리스를 확인해 새 버전이 있는지 알려 줍니다. 새 버전이 있으면 창 위쪽에서 릴리스 페이지(`https://github.com/KaiHT-Ladiant/now-hacked-desk/releases/latest`)를 열 수 있습니다. 공개키가 있는 빌드에서 새 버전이 있으면 창 위쪽에 설치 버튼이 뜨고, 설치가 끝나면 앱이 다시 켜집니다. Windows 설치는 `passive`(진행 막대만, 현재 사용자 설치)입니다.

서명 키는 저장소에 넣지 않습니다. 만드는 방법은 아래와 같습니다.

```sh
npm run tauri signer generate -- -w ~/.tauri/now-hacked-desk.key
```

나온 공개키 한 줄을 `plugins.updater.pubkey`에 넣습니다. 비공개 키는 GitHub Actions 비밀 `TAURI_SIGNING_PRIVATE_KEY`에, 암호를 썼다면 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`에 넣습니다. 두 값이 있고 공개키도 있으면 릴리스 빌드가 설치 파일 옆에 `.sig`를 만들고, 릴리스에 `latest.json`을 올립니다. 공개키가 없으면 지금처럼 서명 없는 설치 파일만 나옵니다.

macOS는 위젯을 앱에 넣은 뒤 `.app.tar.gz`를 만들어 서명합니다. DMG만으로는 업데이트가 되지 않습니다. `latest.json` 키는 설치 종류마다 다릅니다. Windows NSIS는 `windows-x86_64-nsis`(없으면 `windows-x86_64`)와 `windows-aarch64-nsis`(없으면 `windows-aarch64`), Linux `.deb`는 `linux-x86_64-deb`와 `linux-aarch64-deb`, macOS 앱은 `darwin-aarch64-app`과 `darwin-x86_64-app`입니다. 유니버설 빌드는 두 macOS 키가 같은 tar.gz를 가리킵니다.

## 알려진 제한

- 설치 파일이 서명되지 않아 SmartScreen 경고가 납니다.
- macOS 빌드에는 Developer ID 서명과 공증이 없습니다.
- 모바일 앱은 백그라운드에서 피드를 받지 않습니다. 앱을 다시 열거나 목록을 아래로 당겨 새로고침하며, 그때도 마지막 요청 이후 5분이 지나야 받아 옵니다. 홈 화면 위젯은 앱과 따로 30분마다 갱신됩니다.
- 바탕화면 위젯은 Windows의 "바탕 화면 보기"(Win+D)를 누르면 다른 창과 함께 내려갑니다. Wayland 세션에서는 창을 아래쪽에 고정하는 기능이 동작하지 않을 수 있습니다.
- macOS 위젯은 애드혹 서명이라 위젯 목록에 나오지 않을 수 있습니다.
- iOS 패키지는 서명이 없는 IPA입니다. 개인 Apple ID로 다시 서명해야 하고, 무료 계정은 7일 뒤 만료됩니다.
- 토스트 알림을 눌러도 창이 앞으로 오지는 않습니다.
- 처음 실행할 때는 이미 올라와 있는 글을 새 글로 알리지 않습니다. 그 이후부터 새로 들어온 글만 알립니다.
- 창을 숨겨 둔 채로 받은 새 글은 알림은 오지만, 프로그램을 완전히 종료했다가 다시 켜면 NEW 표시는 남아 있지 않습니다.

## 라이선스

MIT. Copyright (c) 2026 KaiHT-Ladiant
