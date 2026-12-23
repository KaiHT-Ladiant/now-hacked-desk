import SwiftUI

/// 위젯 크기. WidgetKit 의 WidgetFamily 를 직접 쓰지 않아서 미리보기 렌더러에서도 그대로 쓴다.
enum NHFamily { case small, medium, large, extraLarge, accessory }

enum NHStyle {
    static let bg = Color(red: 12 / 255, green: 14 / 255, blue: 19 / 255)
    static let text = Color(red: 232 / 255, green: 234 / 255, blue: 240 / 255)
    static let muted = Color(red: 139 / 255, green: 146 / 255, blue: 165 / 255)
    static let red = Color(red: 1, green: 77 / 255, blue: 77 / 255)

    /// 앱의 util.js catKey 와 같은 규칙
    static func color(for category: String) -> Color {
        let n = category
        if n.contains("랜섬") { return Color(red: 181 / 255, green: 123 / 255, blue: 1) }
        if n.contains("유출") { return Color(red: 1, green: 162 / 255, blue: 61 / 255) }
        if n.contains("해킹") || n.contains("침해") { return red }
        if n.contains("피싱") || n.contains("스미싱") { return Color(red: 77 / 255, green: 163 / 255, blue: 1) }
        if n.contains("디도스") || n.lowercased().contains("ddos") { return Color(red: 47 / 255, green: 214 / 255, blue: 196 / 255) }
        return muted
    }

    static let kst = TimeZone(identifier: "Asia/Seoul")!

    static func relTime(now: Date, _ ts: Date?) -> String {
        guard let ts = ts else { return "" }
        let s = max(0, Int(now.timeIntervalSince(ts)))
        if s < 60 { return "방금 전" }
        let m = s / 60
        if m < 60 { return "\(m)분 전" }
        let h = m / 60
        if h < 24 { return "\(h)시간 전" }
        let d = h / 24
        if d < 30 { return "\(d)일 전" }
        let f = DateFormatter()
        f.timeZone = kst
        f.dateFormat = "yyyy.MM.dd"
        return f.string(from: ts)
    }

    static func clock(_ d: Date) -> String {
        let f = DateFormatter()
        f.timeZone = kst
        f.dateFormat = "HH:mm"
        return f.string(from: d) + " KST"
    }

    static var background: some View {
        ZStack {
            bg
            LinearGradient(colors: [red.opacity(0.16), .clear], startPoint: .top, endPoint: .center)
        }
    }
}

struct NHChip: View {
    let category: String
    var body: some View {
        let c = NHStyle.color(for: category)
        Text(category.isEmpty ? "기타" : category)
            .font(.system(size: 10, weight: .bold))
            .foregroundColor(c)
            .lineLimit(1)
            .padding(.horizontal, 6)
            .padding(.vertical, 1.5)
            .background(Capsule().fill(c.opacity(0.16)))
            .overlay(Capsule().stroke(c.opacity(0.4), lineWidth: 1))
    }
}

struct NHRow: View {
    let item: FeedItem
    let now: Date
    let titleLines: Int
    var body: some View {
        VStack(alignment: .leading, spacing: 3) {
            HStack(spacing: 5) {
                NHChip(category: item.category)
                Text(NHStyle.relTime(now: now, item.pub))
                    .font(.system(size: 10))
                    .foregroundColor(NHStyle.muted)
                    .lineLimit(1)
            }
            Text(item.title)
                .font(.system(size: 12.5, weight: .semibold))
                .foregroundColor(NHStyle.text)
                .lineLimit(titleLines)
                .fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

struct NHWidgetView: View {
    let family: NHFamily
    let items: [FeedItem]
    let now: Date
    let fetchedAt: Date?
    /// 각 줄을 감쌀 링크. 위젯에서는 Link, 미리보기에서는 그냥 둔다.
    var wrap: (FeedItem, AnyView) -> AnyView = { _, v in v }

    /// 위젯 높이에 들어가는 줄 수. 작은 위젯은 최대 2건으로 읽기 쉽게 둔다.
    static func fitCount(family: NHFamily, height: CGFloat) -> Int {
        if family == .accessory { return 1 }
        if height < 40 {
            switch family {
            case .small: return 2
            case .medium: return 3
            case .large: return 6
            case .extraLarge: return 10
            case .accessory: return 1
            }
        }
        let header: CGFloat = family == .small ? 18 : 24
        let twoLine = family != .medium
        let row: CGFloat = twoLine ? 54 : 40
        let spacing: CGFloat = (family == .large || family == .extraLarge) ? 9 : 6
        let n = Int(((height - header) + spacing) / (row + spacing))
        let maxN = family == .small ? 2 : 20
        let minN = family == .small ? 1 : 2
        return min(maxN, max(minN, n))
    }

    var body: some View {
        if family == .accessory {
            accessory
        } else {
            GeometryReader { geo in
                let count = NHWidgetView.fitCount(family: family, height: geo.size.height)
                VStack(alignment: .leading, spacing: (family == .large || family == .extraLarge) ? 9 : 6) {
                    header
                    if items.isEmpty {
                        Text("아직 받아 온 사건이 없습니다")
                            .font(.system(size: 11))
                            .foregroundColor(NHStyle.muted)
                    } else {
                        ForEach(Array(items.prefix(count).enumerated()), id: \.offset) { _, item in
                            wrap(item, AnyView(NHRow(item: item, now: now, titleLines: family == .medium ? 1 : 2)))
                        }
                    }
                    Spacer(minLength: 0)
                }
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
            }
        }
    }

    private var header: some View {
        HStack(spacing: 6) {
            RoundedRectangle(cornerRadius: 3).fill(NHStyle.red).frame(width: 10, height: 10)
            Text("지금 털린 곳")
                .font(.system(size: 12, weight: .bold))
                .foregroundColor(NHStyle.text)
                .lineLimit(1)
            Spacer(minLength: 4)
            if let f = fetchedAt, family != .small {
                Text(NHStyle.clock(f))
                    .font(.system(size: 10))
                    .foregroundColor(NHStyle.muted)
                    .lineLimit(1)
            }
        }
    }

    private var accessory: some View {
        VStack(alignment: .leading, spacing: 1) {
            if let item = items.first {
                Text("\(item.category.isEmpty ? "기타" : item.category) · \(NHStyle.relTime(now: now, item.pub))")
                    .font(.system(size: 11, weight: .semibold))
                    .lineLimit(1)
                Text(item.title)
                    .font(.system(size: 12))
                    .lineLimit(2)
            } else {
                Text("지금 털린 곳").font(.system(size: 12, weight: .semibold))
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}
