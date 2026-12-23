import Foundation

/// 위젯 갤러리 미리보기와 렌더 확인용 예시. 실제 피드가 아니다.
enum NHSample {
    static let items: [FeedItem] = [
        FeedItem(title: "예시: 쇼핑몰 회원 정보 유출 정황", link: "https://now-hacked.com/", category: "개인정보 유출", pub: Date().addingTimeInterval(-12 * 60)),
        FeedItem(title: "예시: 제조사 랜섬웨어 감염으로 생산 차질", link: "https://now-hacked.com/", category: "랜섬웨어", pub: Date().addingTimeInterval(-55 * 60)),
        FeedItem(title: "예시: 공공기관 홈페이지 해킹 시도 탐지", link: "https://now-hacked.com/", category: "해킹·침해", pub: Date().addingTimeInterval(-3 * 3600)),
        FeedItem(title: "예시: 택배 사칭 스미싱 문자 확산", link: "https://now-hacked.com/", category: "피싱", pub: Date().addingTimeInterval(-5 * 3600)),
        FeedItem(title: "예시: 금융권 디도스 공격으로 접속 지연", link: "https://now-hacked.com/", category: "디도스", pub: Date().addingTimeInterval(-26 * 3600)),
        FeedItem(title: "예시: 대학 포털 계정 무단 접근", link: "https://now-hacked.com/", category: "해킹·침해", pub: Date().addingTimeInterval(-50 * 3600)),
        FeedItem(title: "예시: 병원 예약 시스템 개인정보 노출", link: "https://now-hacked.com/", category: "개인정보 유출", pub: Date().addingTimeInterval(-60 * 3600)),
        FeedItem(title: "예시: 게임사 랜섬웨어 감염 공지", link: "https://now-hacked.com/", category: "랜섬웨어", pub: Date().addingTimeInterval(-72 * 3600)),
        FeedItem(title: "예시: 은행 사칭 피싱 사이트 확산", link: "https://now-hacked.com/", category: "피싱", pub: Date().addingTimeInterval(-80 * 3600)),
        FeedItem(title: "예시: 관공서 디도스 공격으로 민원 지연", link: "https://now-hacked.com/", category: "디도스", pub: Date().addingTimeInterval(-96 * 3600)),
        FeedItem(title: "예시: 클라우드 저장소 설정 오류로 자료 노출", link: "https://now-hacked.com/", category: "개인정보 유출", pub: Date().addingTimeInterval(-110 * 3600)),
        FeedItem(title: "예시: 쇼핑몰 관리자 계정 탈취 정황", link: "https://now-hacked.com/", category: "해킹·침해", pub: Date().addingTimeInterval(-130 * 3600)),
    ]
}
