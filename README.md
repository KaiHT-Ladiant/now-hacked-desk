# now-hacked-desk

[now-hacked.com](https://now-hacked.com/)의 RSS 피드([feed.xml](https://now-hacked.com/feed.xml))를 받아 보여주는 데스크톱 클라이언트입니다. 비공식 프로그램이고, 사이트 운영자와는 관련이 없습니다.

Windows, Linux, macOS(universal DMG), Android APK, iOS IPA를 [Releases](https://github.com/KaiHT-Ladiant/now-hacked-desk/releases)에서 받을 수 있습니다.

![실행 화면](docs/screenshot.png)

## 고지

이 프로그램은 now-hacked.com과 별개로 만든 비공식 프로그램입니다. 사이트 운영과는 무관하며, 운영자가 만들거나 승인·제휴한 앱이 아닙니다.

읽는 것은 공개된 RSS 피드(`https://now-hacked.com/feed.xml`)뿐입니다. 창의 새로고침 버튼, 트레이와 macOS 메뉴 막대의 ‘지금 새로고침’, 시작할 때의 조회, 백그라운드 폴링 모두 마지막 요청 이후 5분이 지나기 전에는 피드를 다시 받아 오지 않습니다. 자동 갱신 주기는 5분이고, 라이트 모드에서는 15분입니다.

## 기능

- 창 크기는 400×680으로 고정됩니다. 타이틀바는 앱에서 직접 그립니다.
- 창을 닫거나 최소화하면 종료되지 않고 트레이로 들어갑니다. 작업 표시줄에는 남지 않습니다. 처음 트레이로 내려갈 때 한 번 알려 줍니다. 트레이 아이콘을 누르면 다시 열 수 있고, 메뉴에서 새로고침이나 종료를 고를 수 있습니다.
- 피드는 5분마다 받아 옵니다. 새로고침 버튼과 트레이의 ‘지금 새로고침’도 마지막 요청 이후 5분이 지나야 동작하고, 그 전이면 남은 시간을 알려 줍니다.
- 이미 본 글은 기기의 `seen.json`에 남겨 둡니다. 새 글이 뜨면(창이 앞에 있지 않을 때) 토스트 알림이 갑니다. 글 식별은 피드의 `guid`를 쓰고, 없으면 `link`를 씁니다.
- 카드에는 제목, 요약, 분류, 상대 시간이 들어 있습니다. `pubDate`는 GMT라서 화면에는 한국 시간으로 바꿉니다. 분류(해킹·침해, 개인정보 유출, 랜섬웨어 등)마다 색이 다른 칩이 붙고, 위쪽에서 분류별로 걸러 볼 수 있습니다. 카드를 누르면 해당 글을 기본 브라우저로 엽니다.
- 설정에서 항상 위에 두기, 로그인 시 자동 실행(트레이에 숨긴 채로 시작), 창 투명도(60%~100%, 기본 100%), 라이트 모드를 켤 수 있습니다. 투명도는 배경만 바뀌고 글자는 그대로입니다.
- 라이트 모드는 블러, 그림자, 전환 애니메이션을 끄고 목록을 30건으로 줄이며, 주기는 15분으로 바꿉니다. 투명도는 쓰지 않습니다. 시스템에서 움직임 줄이기(`prefers-reduced-motion`)가 켜져 있으면 직접 정하기 전까지 라이트 모드가 자동으로 켜집니다.

## 설치

Windows는 [Releases](https://github.com/KaiHT-Ladiant/now-hacked-desk/releases)에서 `now-hacked-desk_1.1.4_x64-setup.exe`를 받아 실행하면 됩니다. 현재 사용자 폴더에 설치되고, 시작 메뉴 바로가기가 생깁니다. 바탕화면 바로가기는 설치가 끝날 때 선택할 수 있습니다.

설치 파일에 코드 서명이 없어서 SmartScreen 경고가 뜰 수 있습니다. "추가 정보"를 누른 다음 "실행"을 고르면 됩니다.

이 프로그램은 WebView2를 씁니다. Windows 10/11에는 대부분 이미 들어 있고, 없으면 설치 과정에서 받습니다.

Linux는 같은 릴리스의 `now-hacked-desk_1.1.4_amd64.deb`를 쓰면 됩니다. Ubuntu 22.04 이상(glibc 2.34+)이 필요하고, `libwebkit2gtk-4.1-0` 같은 의존 패키지를 같이 받습니다. AppImage도 빌드할 수 있지만 용량이 크고 비교적 최신 배포판에서만 돌아갑니다. 테스트용으로는 `.deb`를 권합니다.

macOS는 같은 릴리스의 `now-hacked-desk_1.1.4_universal.dmg`를 씁니다. 서명과 공증이 없습니다. 처음 열 때는 Finder에서 앱을 우클릭하고 ‘열기’를 고르거나, 터미널에서 `xattr -dr com.apple.quarantine "/Applications/지금 털린 곳.app"` 를 실행하세요.

Android는 같은 릴리스의 `now-hacked-desk_1.1.4_universal.apk`를 설치합니다. 브라우저에서 받은 앱을 허용해야 합니다. 설정에서 이 출처를 허용한 뒤 APK를 여세요. 서명 키가 바뀌면 업데이트 대신 기존 앱을 지우고 다시 설치해야 합니다.

iOS는 같은 릴리스의 `now-hacked-desk_1.1.4_unsigned.ipa`입니다. 압축 안 앱 폴더와 실행 파일은 `now-hacked-desk`이고, 홈 화면 이름은 지금 털린 곳입니다. 서명이 없어서 그대로는 설치되지 않습니다. AltStore나 Sideloadly 같은 도구로 개인 Apple ID를 써서 다시 서명한 뒤 설치하세요. 무료 계정으로 서명한 앱은 7일 뒤에 만료됩니다.

## 소스에서 빌드

Node.js와 Rust가 필요합니다. Linux에서 빌드할 때는 `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libssl-dev`도 설치해 두세요.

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
  src/feed.rs        RSS 파싱, 새 글 판별, 링크 검사
  src/lib.rs         폴링, 트레이, 알림, 자동 시작
tests/               피드 fixture와 스모크 테스트
```

설정과 본 글 목록은 Windows에서는 `%APPDATA%\kr.kaiht.now-hacked-desk\`, Linux에서는 `~/.local/share/kr.kaiht.now-hacked-desk/`, macOS에서는 `~/Library/Application Support/kr.kaiht.now-hacked-desk/`에 저장됩니다. 마지막 피드 요청 시각과 받아 둔 항목은 같은 폴더의 `fetch.json`에 남아, 프로그램을 다시 켜도 5분 간격이 유지됩니다.

## 보안

피드 내용의 HTML은 Rust 쪽에서 태그를 뺀 뒤, 화면에서는 `textContent`로만 넣습니다. CSP를 걸어 두었고, 브라우저로 여는 주소는 `https://now-hacked.com`만 허용합니다.

## 알려진 제한

- 설치 파일이 서명되지 않아 SmartScreen 경고가 납니다.
- macOS 빌드에는 Developer ID 서명과 공증이 없습니다.
- 모바일은 백그라운드에서 피드를 받지 않습니다. 앱을 다시 열거나 목록을 아래로 당겨 새로고침하며, 그때도 마지막 요청 이후 5분이 지나야 받아 옵니다.
- iOS 패키지는 서명이 없는 IPA입니다. 개인 Apple ID로 다시 서명해야 하고, 무료 계정은 7일 뒤 만료됩니다.
- 토스트 알림을 눌러도 창이 앞으로 오지는 않습니다.
- 처음 실행할 때는 이미 올라와 있는 글을 새 글로 알리지 않습니다. 그 이후부터 새로 들어온 글만 알립니다.
- 창을 숨겨 둔 채로 받은 새 글은 알림은 오지만, 프로그램을 완전히 종료했다가 다시 켜면 NEW 표시는 남아 있지 않습니다.

## 라이선스

MIT. Copyright (c) 2026 KaiHT-Ladiant
