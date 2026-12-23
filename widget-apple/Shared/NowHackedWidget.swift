import SwiftUI
import WidgetKit

struct NHEntry: TimelineEntry {
    let date: Date
    let items: [FeedItem]
    let fetchedAt: Date?
}

/// 30분마다 피드를 다시 받는다. 그 사이에는 10분 간격 항목으로 "n분 전" 표시만 갱신한다.
struct NHProvider: TimelineProvider {
    func placeholder(in context: Context) -> NHEntry {
        NHEntry(date: Date(), items: NHSample.items, fetchedAt: Date())
    }

    func getSnapshot(in context: Context, completion: @escaping (NHEntry) -> Void) {
        let cached = FeedStore.cached()
        if context.isPreview && cached.isEmpty {
            completion(placeholder(in: context))
        } else {
            completion(NHEntry(date: Date(), items: cached, fetchedAt: FeedStore.fetchedAt()))
        }
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<NHEntry>) -> Void) {
        let now = Date()
        FeedStore.refresh(now: now) { items, fetched in
            let entries = stride(from: 0, through: 90, by: 10).map { min in
                NHEntry(date: now.addingTimeInterval(Double(min) * 60), items: items, fetchedAt: fetched)
            }
            completion(Timeline(entries: entries, policy: .after(now.addingTimeInterval(30 * 60))))
        }
    }
}

struct NHEntryView: View {
    @Environment(\.widgetFamily) private var family
    let entry: NHEntry

    private var nhFamily: NHFamily {
        // 잠금 화면 크기는 iOS 16 에만 있다. 이름을 직접 비교하지 않고 나머지를 잠금 화면으로 본다.
        if family == .systemSmall { return .small }
        if family == .systemMedium { return .medium }
        if family == .systemLarge { return .large }
        if #available(iOS 15.0, macOS 14.0, *) {
            if family == .systemExtraLarge { return .extraLarge }
        }
        return .accessory
    }

    var body: some View {
        // 탭하면 앱이 열린다. 위젯은 링크를 브라우저로 바로 열 수 없고, 앱에 URL 처리기를 더하지 않았다.
        NHWidgetView(family: nhFamily, items: entry.items, now: entry.date, fetchedAt: entry.fetchedAt)
            .nhWidgetBackground(accessory: nhFamily == .accessory)
    }
}

extension View {
    @ViewBuilder
    func nhWidgetBackground(accessory: Bool) -> some View {
        if #available(iOS 17.0, macOS 14.0, *) {
            if accessory {
                self.containerBackground(for: .widget) { Color.clear }
            } else {
                self.containerBackground(for: .widget) { NHStyle.background }
            }
        } else if accessory {
            self
        } else {
            self.padding(14).background(NHStyle.background)
        }
    }
}

@main
struct NowHackedWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "kr.kaiht.now-hacked-desk.feed", provider: NHProvider()) { entry in
            NHEntryView(entry: entry)
        }
        .configurationDisplayName("지금 털린 곳")
        .description("now-hacked.com 최근 사건")
        .supportedFamilies(NHFamilies.all)
    }
}

enum NHFamilies {
    static var all: [WidgetFamily] {
        var f: [WidgetFamily] = [.systemSmall, .systemMedium, .systemLarge]
        #if os(iOS)
        f.append(.systemExtraLarge)
        if #available(iOS 16.0, *) {
            f.append(.accessoryRectangular)
        }
        #endif
        #if os(macOS)
        if #available(macOS 14.0, *) {
            f.append(.systemExtraLarge)
        }
        #endif
        return f
    }
}
