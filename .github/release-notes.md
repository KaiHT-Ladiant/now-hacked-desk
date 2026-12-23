이번 버전에서 사건 범위를 고를 수 있습니다. 기본은 전체이고 피드는 https://now-hacked.com/feed.xml 입니다. 국내를 고르면 feed.xml?region=domestic 만 보여 줍니다. 새로고침은 범위마다 최소 5분이고, 그 전이면 마지막 갱신 시각과 남은 시간을 보여 줍니다.

데스크톱은 서명 공개키가 들어 있는 빌드에서 새 버전을 확인하고 설치할 수 있습니다. 공개키가 없으면 최신 릴리스가 있는지 확인한 뒤, 새 버전이 있으면 릴리스 페이지를 열 수 있습니다.

이번 버전에서 위젯이 생겼습니다. 플랫폼마다 쓸 수 있는 방식이 달라서 아래에 따로 적었습니다.

- Windows, Linux: 앱 안의 "바탕화면 위젯". 설정이나 트레이 메뉴에서 켜면 최근 사건 몇 건이 작은 창으로 바탕화면에 붙습니다. 끌어서 옮길 수 있고 위치는 기억합니다. 로그인 시 자동 실행을 켜 두면 위젯도 같이 뜹니다.
- macOS: 알림 센터 위젯(WidgetKit)을 앱에 넣었습니다. 서명이 애드혹이라 시스템이 위젯을 목록에 올리지 않을 수 있습니다. 그럴 때는 앱 안의 바탕화면 위젯을 쓰면 됩니다.
- Android: 홈 화면 위젯 두 가지. 위젯 높이에 들어가는 만큼 최근 사건을 보여 줍니다. 30분마다 갱신되고, 새로고침 버튼으로 바로 받을 수도 있습니다. 권한은 더 늘지 않았습니다.
- iOS: 홈 화면 위젯(작게, 보통, 크게, 아주 크게)과 잠금 화면 위젯(iOS 16 이상). 높이에 들어가는 만큼 보여 주고, 작은 위젯은 최대 2건입니다. 재서명할 때 위젯 확장도 같이 서명되어야 합니다.

위젯도 피드는 now-hacked.com/feed.xml 하나만 읽고, 최소 5분 간격을 지킵니다. 누르면 앱이 열리고, 데스크톱 위젯은 사건 페이지를 바로 엽니다.

이 프로그램은 now-hacked.com 운영과 무관한 비공식 프로그램입니다. 공개된 RSS 피드만 읽습니다.

Windows x64: now-hacked-desk___VERSION___x64-setup.exe
Windows ARM64: now-hacked-desk___VERSION___arm64-setup.exe
서명이 없어서 SmartScreen 경고가 뜰 수 있습니다. "추가 정보"를 누른 다음 "실행"을 고르면 됩니다.

Linux amd64: now-hacked-desk___VERSION___amd64.deb (Ubuntu 22.04 이상)
Linux ARM64: now-hacked-desk___VERSION___arm64.deb (Ubuntu 22.04 이상)

macOS: now-hacked-desk___VERSION___universal.dmg. 서명과 공증이 없습니다. 처음 열 때는 Finder에서 앱을 우클릭하고 '열기'를 고르거나, 터미널에서 `xattr -dr com.apple.quarantine "/Applications/지금 털린 곳.app"` 를 실행하세요.

Android: now-hacked-desk___VERSION___universal.apk. 알 수 없는 앱 설치를 허용해야 합니다. 저장소 비밀에 고정 키스토어가 없으면 CI가 만든 키로 서명하므로, 키가 바뀌면 지우고 다시 설치해야 합니다.

iOS: now-hacked-desk___VERSION___unsigned.ipa. 서명이 없습니다. AltStore나 Sideloadly로 개인 Apple ID를 써서 다시 서명한 뒤 설치하세요. 무료 계정은 7일 뒤 만료되고, 위젯 확장도 앱 ID를 하나 더 씁니다.

체크섬은 SHA256SUMS.txt를 보시면 됩니다.
