import Foundation

/// 위젯 한 줄. 피드 문자열은 정리한 뒤에만 담는다.
struct FeedItem: Codable, Hashable {
    let title: String
    let link: String
    let category: String
    let pub: Date?
}

/// now-hacked.com 피드를 받고 확장 자신의 UserDefaults 에 몇 건만 남긴다.
/// 앱 그룹이나 공유 컨테이너는 쓰지 않는다. 네트워크는 fetch 한 곳에서만 나간다.
enum FeedStore {
    static let feedURL = URL(string: "https://now-hacked.com/feed.xml")!
    static let keep = 20
    static let maxBytes = 2 * 1024 * 1024
    /// 본 앱과 같은 최소 간격
    static let minInterval: TimeInterval = 5 * 60
    private static let itemsKey = "items"
    private static let fetchedKey = "fetchedAt"

    static func cached() -> [FeedItem] {
        guard let data = UserDefaults.standard.data(forKey: itemsKey),
              let items = try? JSONDecoder().decode([FeedItem].self, from: data) else { return [] }
        return items.filter { isOpenable($0.link) }
    }

    static func fetchedAt() -> Date? {
        let t = UserDefaults.standard.double(forKey: fetchedKey)
        return t > 0 ? Date(timeIntervalSince1970: t) : nil
    }

    /// 최소 간격이 지났으면 받아서 저장한다. 실패하면 이전 목록을 돌려준다.
    static func refresh(now: Date = Date(), completion: @escaping ([FeedItem], Date?) -> Void) {
        if let last = fetchedAt(), last <= now, now.timeIntervalSince(last) < minInterval {
            completion(cached(), last)
            return
        }
        UserDefaults.standard.set(now.timeIntervalSince1970, forKey: fetchedKey)
        let cfg = URLSessionConfiguration.ephemeral
        cfg.timeoutIntervalForRequest = 15
        cfg.timeoutIntervalForResource = 20
        cfg.httpCookieStorage = nil
        cfg.urlCache = nil
        cfg.httpAdditionalHeaders = ["User-Agent": "now-hacked-desk-widget"]
        let session = URLSession(configuration: cfg)
        session.dataTask(with: feedURL) { data, resp, _ in
            defer { session.finishTasksAndInvalidate() }
            guard let http = resp as? HTTPURLResponse, http.statusCode == 200,
                  let data = data, data.count <= maxBytes else {
                completion(cached(), fetchedAt())
                return
            }
            let items = FeedParser.parse(data, limit: keep)
            if !items.isEmpty, let enc = try? JSONEncoder().encode(items) {
                UserDefaults.standard.set(enc, forKey: itemsKey)
                completion(items, now)
            } else {
                completion(cached(), fetchedAt())
            }
        }.resume()
    }

    /// 앱과 같은 규칙: https://now-hacked.com 또는 www 만 연다.
    static func isOpenable(_ s: String) -> Bool {
        guard s.hasPrefix("https://"), !s.contains(where: { $0.isWhitespace }) else { return false }
        let host = s.dropFirst("https://".count).split(whereSeparator: { "/?#".contains($0) }).first.map(String.init) ?? ""
        return host == "now-hacked.com" || host == "www.now-hacked.com"
    }

    /// 태그와 제어 문자를 지우고 공백을 정리한다.
    static func clean(_ s: String) -> String {
        var out = ""
        var inTag = false
        for ch in s {
            if ch == "<" { inTag = true; continue }
            if ch == ">" && inTag { inTag = false; out.append(" "); continue }
            if !inTag { out.append(ch) }
        }
        out = out.replacingOccurrences(of: "&nbsp;", with: " ")
        let scalars = out.unicodeScalars.filter { !CharacterSet.controlCharacters.contains($0) || $0 == "\n" }
        return String(String.UnicodeScalarView(scalars))
            .split(whereSeparator: { $0.isWhitespace })
            .joined(separator: " ")
    }
}

/// RSS 2.0 파서. DTD·엔티티 선언이 있으면 멈추고 빈 목록을 돌려준다.
final class FeedParser: NSObject, XMLParserDelegate {
    private var items: [FeedItem] = []
    private var cur: [String: String] = [:]
    private var inItem = false
    private var tag = ""
    private var rejected = false
    private let limit: Int

    private init(limit: Int) { self.limit = limit }

    static func parse(_ data: Data, limit: Int) -> [FeedItem] {
        let p = XMLParser(data: data)
        p.shouldResolveExternalEntities = false
        p.shouldProcessNamespaces = false
        let d = FeedParser(limit: limit)
        p.delegate = d
        p.parse()
        return d.rejected ? [] : d.items
    }

    private static let dateFormatter: DateFormatter = {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.timeZone = TimeZone(identifier: "GMT")
        f.dateFormat = "EEE, dd MMM yyyy HH:mm:ss zzz"
        return f
    }()

    func parser(_ parser: XMLParser, didStartElement name: String, namespaceURI: String?, qualifiedName: String?, attributes: [String: String] = [:]) {
        tag = name
        if name == "item" { inItem = true; cur = [:] }
    }

    func parser(_ parser: XMLParser, foundCharacters string: String) {
        guard inItem, !tag.isEmpty else { return }
        cur[tag, default: ""] += string
    }

    func parser(_ parser: XMLParser, foundCDATA block: Data) {
        guard inItem, !tag.isEmpty, let s = String(data: block, encoding: .utf8) else { return }
        cur[tag, default: ""] += s
    }

    func parser(_ parser: XMLParser, didEndElement name: String, namespaceURI: String?, qualifiedName: String?) {
        if name == "item" {
            inItem = false
            let link = (cur["link"] ?? cur["guid"] ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
            let title = FeedStore.clean(cur["title"] ?? "")
            if !title.isEmpty, FeedStore.isOpenable(link) {
                let date = cur["pubDate"].flatMap { FeedParser.dateFormatter.date(from: $0.trimmingCharacters(in: .whitespacesAndNewlines)) }
                items.append(FeedItem(title: String(title.prefix(160)), link: link,
                                      category: String(FeedStore.clean(cur["category"] ?? "").prefix(20)), pub: date))
                if items.count >= limit { parser.abortParsing() }
            }
        }
        tag = ""
    }

    func parser(_ parser: XMLParser, foundInternalEntityDeclarationWithName name: String, value: String?) { reject(parser) }
    func parser(_ parser: XMLParser, foundExternalEntityDeclarationWithName name: String, publicID: String?, systemID: String?) { reject(parser) }
    func parser(_ parser: XMLParser, foundElementDeclarationWithName elementName: String, model: String) { reject(parser) }

    private func reject(_ parser: XMLParser) {
        rejected = true
        parser.abortParsing()
    }
}
