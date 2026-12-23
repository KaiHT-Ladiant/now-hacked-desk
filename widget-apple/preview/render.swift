// CI에서 위젯 화면을 PNG로 그려 확인한다. 위젯 확장과 같은 뷰·파서 코드를 쓴다.
// swiftc -parse-as-library ../Shared/FeedStore.swift ../Shared/WidgetViews.swift ../Shared/Sample.swift render.swift
import AppKit
import SwiftUI

@main
struct Render {
    @MainActor
    static func main() {
        let out = CommandLine.arguments.dropFirst().first ?? "."
        var items: [FeedItem] = []
        var fetched: Date?
        let sem = DispatchSemaphore(value: 0)
        FeedStore.refresh { i, f in items = i; fetched = f; sem.signal() }
        _ = sem.wait(timeout: .now() + 25)
        let live = !items.isEmpty
        print("live feed items: \(items.count)")
        for i in items { print("- [\(i.category)] \(i.title) \(i.link)") }
        if !live { items = NHSample.items; fetched = Date() }

        let sizes: [(String, NHFamily, CGSize)] = [
            ("small", .small, CGSize(width: 170, height: 170)),
            ("medium", .medium, CGSize(width: 364, height: 170)),
            ("large", .large, CGSize(width: 364, height: 382)),
            ("extralarge", .extraLarge, CGSize(width: 364, height: 764)),
            ("accessory", .accessory, CGSize(width: 172, height: 76)),
        ]
        for (name, fam, size) in sizes {
            let v = NHWidgetView(family: fam, items: items, now: Date(), fetchedAt: fetched)
                .padding(fam == .accessory ? 8 : 14)
                .frame(width: size.width, height: size.height)
                .background(fam == .accessory ? AnyView(Color.gray.opacity(0.35)) : AnyView(NHStyle.background))
                .clipShape(RoundedRectangle(cornerRadius: fam == .accessory ? 12 : 22, style: .continuous))
                .padding(10)
                .background(Color(red: 0.23, green: 0.43, blue: 0.65))
                .environment(\.colorScheme, .dark)
            let r = ImageRenderer(content: v)
            r.scale = 2
            guard let img = r.nsImage, let tiff = img.tiffRepresentation,
                  let rep = NSBitmapImageRep(data: tiff), let png = rep.representation(using: .png, properties: [:]) else {
                print("render failed: \(name)")
                exit(1)
            }
            let path = "\(out)/widget-\(name).png"
            try? png.write(to: URL(fileURLWithPath: path))
            print("wrote \(path)")
        }
        if !live { print("warning: live feed fetch failed, rendered sample data") }
    }
}
