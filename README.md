# now-hacked-desk

[now-hacked.com](https://now-hacked.com/)의 RSS 피드([feed.xml](https://now-hacked.com/feed.xml))를 받아 보여주는 데스크톱 클라이언트입니다. 비공식 프로그램이고, 사이트 운영자와는 관련이 없습니다.

Windows를 먼저 보고 만들었고, Linux용 패키지도 있습니다.

![실행 화면](docs/screenshot.png)

## 기능

- 기본 창 크기는 520×680입니다. 가장자리를 드래그해 400×480까지 줄이거나 더 넓게 쓸 수 있습니다. 타이틀바는 앱에서 직접 그립니다.
- 창을 닫거나 최소화하면 종료되지 않고 트레이로 들어갑니다. 작업 표시줄에는 남지 않습니다. 처음 트레이로 내려갈 때 한 번 알려 줍니다. 트레이 아이콘을 누르면 다시 열 수 있고, 메뉴에서 새로고침이나 종료를 고를 수 있습니다.
- 피드는 5분마다 받아 오며, 새로고침 버튼으로 바로 받아 올 수도 있습니다.
- 이미 본 글은 기기의 `seen.json`에 남겨 둡니다. 새 글이 뜨면(창이 앞에 있지 않을 때) 토스트 알림이 갑니다. 글 식별은 피드의 `guid`를 쓰고, 없으면 `link`를 씁니다.
- 카드에는 제목, 요약, 분류, 상대 시간이 들어 있습니다. `pubDate`는 GMT라서 화면에는 한국 시간으로 바꿉니다. 분류(해킹·침해, 개인정보 유출, 랜섬웨어 등)마다 색이 다른 칩이 붙고, 위쪽에서 분류별로 걸러 볼 수 있습니다. 카드를 누르면 해당 글을 기본 브라우저로 엽니다.
- 설정에서 항상 위에 두기, 로그인 시 자동 실행(트레이에 숨긴 채로 시작), 창 투명도(60%~100%, 기본 100%), 라이트 모드를 켤 수 있습니다. 투명도는 배경만 바뀌고 글자는 그대로입니다.
- 라이트 모드는 블러, 그림자, 전환 애니메이션을 끄고 목록을 30건으로 줄이며, 주기는 15분으로 바꿉니다. 투명도는 쓰지 않습니다. 시스템에서 움직임 줄이기(`prefers-reduced-motion`)가 켜져 있으면 직접 정하기 전까지 라이트 모드가 자동으로 켜집니다.

## 설치

Windows는 [Releases](https://github.com/KaiHT-Ladiant/now-hacked-desk/releases)에서 `now-hacked-desk_1.0.1_x64-setup.exe`를 받아 실행하면 됩니다. 현재 사용자 폴더에 설치되고, 시작 메뉴 바로가기가 생깁니다. 바탕화면 바로가기는 설치가 끝날 때 선택할 수 있습니다.

설치 파일에 코드 서명이 없어서 SmartScreen 경고가 뜰 수 있습니다. "추가 정보"를 누른 다음 "실행"을 고르면 됩니다.

이 프로그램은 WebView2를 씁니다. Windows 10/11에는 대부분 이미 들어 있고, 없으면 설치 과정에서 받습니다.

Linux는 같은 릴리스의 `now-hacked-desk_1.0.1_amd64.deb`를 쓰면 됩니다. Ubuntu 22.04 이상(glibc 2.34+)이 필요하고, `libwebkit2gtk-4.1-0` 같은 의존 패키지를 같이 받습니다. AppImage도 빌드할 수 있지만 용량이 크고 비교적 최신 배포판에서만 돌아갑니다. 테스트용으로는 `.deb`를 권합니다.

## 소스에서 빌드

Node.js와 Rust가 필요합니다. Linux에서 빌드할 때는 `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libssl-dev`도 설치해 두세요.

```
npm i
npm test
npm run build:linux
```

macOS에서는 Xcode Command Line Tools, Node.js, Rust를 설치한 뒤 아래 명령을 실행합니다. 현재 Mac의 아키텍처용 앱이 `src-tauri/target/release/bundle/macos/지금 털린 곳.app`에 생성됩니다.

```sh
npm ci
npm test
npm run build:mac
open "src-tauri/target/release/bundle/macos/지금 털린 곳.app"
```

Windows용 설치 파일은 Windows에서 `npx tauri build --bundles nsis`로 만들 수 있습니다. Linux에서 크로스 컴파일하려면 `nsis`, `lld`, `clang`을 설치하고, `rustup target add x86_64-pc-windows-msvc`와 `cargo install --locked cargo-xwin`을 한 뒤 `npm run build:win`을 실행합니다.

## 구조

```
src/                 UI (HTML/CSS/JS, 번들러 없음)
src-tauri/           Tauri 2 / Rust
  src/feed.rs        RSS 파싱, 새 글 판별, 링크 검사
  src/lib.rs         폴링, 트레이, 알림, 자동 시작
tests/               피드 fixture와 스모크 테스트
```

설정과 본 글 목록은 Windows에서는 `%APPDATA%\kr.kaiht.now-hacked-desk\`, Linux에서는 `~/.local/share/kr.kaiht.now-hacked-desk\`에 저장됩니다.

## 보안

피드 내용의 HTML은 Rust 쪽에서 태그를 뺀 뒤, 화면에서는 `textContent`로만 넣습니다. CSP를 걸어 두었고, 브라우저로 여는 주소는 `https://now-hacked.com`만 허용합니다.

## 알려진 제한

- 설치 파일이 서명되지 않아 SmartScreen 경고가 납니다.
- 토스트 알림을 눌러도 창이 앞으로 오지는 않습니다.
- 처음 실행할 때는 이미 올라와 있는 글을 새 글로 알리지 않습니다. 그 이후부터 새로 들어온 글만 알립니다.
- 창을 숨겨 둔 채로 받은 새 글은 알림은 오지만, 프로그램을 완전히 종료했다가 다시 켜면 NEW 표시는 남아 있지 않습니다.

## 라이선스

MIT. Copyright (c) 2026 KaiHT-Ladiant
