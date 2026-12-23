package kr.kaiht.now_hacked_desk.widget

import android.content.Context
import android.util.Xml
import org.json.JSONArray
import org.json.JSONObject
import org.xmlpull.v1.XmlPullParser
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URL
import java.text.SimpleDateFormat
import java.util.Locale
import java.util.TimeZone

/** 위젯 한 줄. 피드 문자열은 정리한 뒤에만 담는다. */
data class FeedEntry(val title: String, val link: String, val category: String, val pubMs: Long)

/**
 * now-hacked.com 피드를 받고, 앱 전용 저장소(SharedPreferences)에 몇 건만 남긴다.
 * 네트워크는 이 파일의 fetch() 한 곳에서만 나간다. 주소는 고정이다.
 */
object FeedRepository {
    private const val FEED_URL = "https://now-hacked.com/feed.xml"
    private const val PREFS = "now_hacked_widget"
    private const val KEY_ITEMS = "items"
    private const val KEY_FETCHED = "fetched_at"
    private const val MAX_BYTES = 2 * 1024 * 1024
    private const val KEEP = 12
    /** 본 앱과 같은 최소 간격 5분. 위젯을 여러 개 놓거나 연달아 눌러도 그 안에서는 다시 받지 않는다. */
    const val MIN_INTERVAL_MS = 5 * 60 * 1000L

    fun cached(ctx: Context): List<FeedEntry> {
        val raw = prefs(ctx).getString(KEY_ITEMS, null) ?: return emptyList()
        return try {
            val arr = JSONArray(raw)
            (0 until arr.length()).mapNotNull { i ->
                val o = arr.getJSONObject(i)
                val link = o.optString("link")
                if (!isOpenable(link)) null
                else FeedEntry(o.optString("title"), link, o.optString("category"), o.optLong("pub"))
            }
        } catch (e: Exception) {
            emptyList()
        }
    }

    fun fetchedAt(ctx: Context): Long = prefs(ctx).getLong(KEY_FETCHED, 0L)

    /** 최소 간격이 지났으면 받아서 저장한다. 실패하면 이전 목록을 그대로 둔다. */
    @Synchronized
    fun refreshIfDue(ctx: Context, now: Long = System.currentTimeMillis()): Boolean {
        val last = fetchedAt(ctx)
        if (last in 1..now && now - last < MIN_INTERVAL_MS) return false
        // 시도한 시각을 먼저 남긴다. 실패해도 5분 안에는 다시 치지 않는다.
        prefs(ctx).edit().putLong(KEY_FETCHED, now).apply()
        val items = try { fetch() } catch (e: Exception) { return false }
        if (items.isEmpty()) return false
        val arr = JSONArray()
        items.take(KEEP).forEach {
            arr.put(JSONObject().put("title", it.title).put("link", it.link).put("category", it.category).put("pub", it.pubMs))
        }
        prefs(ctx).edit().putString(KEY_ITEMS, arr.toString()).putLong(KEY_FETCHED, now).apply()
        return true
    }

    private fun prefs(ctx: Context) = ctx.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)

    private fun fetch(): List<FeedEntry> {
        val conn = URL(FEED_URL).openConnection() as HttpURLConnection
        try {
            conn.connectTimeout = 10_000
            conn.readTimeout = 10_000
            conn.instanceFollowRedirects = false
            conn.setRequestProperty("User-Agent", "now-hacked-desk-widget")
            if (conn.responseCode != 200) return emptyList()
            return conn.inputStream.use { parse(Capped(it, MAX_BYTES)) }
        } finally {
            conn.disconnect()
        }
    }

    fun parse(input: InputStream): List<FeedEntry> {
        val p = Xml.newPullParser()
        p.setFeature(XmlPullParser.FEATURE_PROCESS_NAMESPACES, false)
        p.setInput(input, "UTF-8")
        val out = ArrayList<FeedEntry>()
        var inItem = false
        var tag = ""
        val cur = HashMap<String, String>()
        var ev = p.eventType
        while (ev != XmlPullParser.END_DOCUMENT && out.size < KEEP) {
            when (ev) {
                XmlPullParser.DOCDECL -> return emptyList() // DTD 가 붙은 문서는 받지 않는다
                XmlPullParser.START_TAG -> {
                    tag = p.name
                    if (tag == "item") { inItem = true; cur.clear() }
                }
                XmlPullParser.TEXT, XmlPullParser.CDSECT, XmlPullParser.ENTITY_REF -> if (inItem && tag.isNotEmpty()) {
                    cur[tag] = (cur[tag] ?: "") + (p.text ?: "")
                }
                XmlPullParser.END_TAG -> {
                    if (p.name == "item") {
                        inItem = false
                        val link = (cur["link"] ?: cur["guid"] ?: "").trim()
                        val title = clean(cur["title"] ?: "")
                        if (title.isNotEmpty() && isOpenable(link)) {
                            out.add(FeedEntry(title.take(160), link, clean(cur["category"] ?: "").take(20), parseDate(cur["pubDate"])))
                        }
                    }
                    tag = ""
                }
            }
            ev = p.nextToken()
        }
        return out
    }

    /** 앱과 같은 규칙: https://now-hacked.com 또는 www 만 연다. */
    fun isOpenable(url: String): Boolean {
        if (!url.startsWith("https://") || url.any { it.isWhitespace() }) return false
        val host = url.removePrefix("https://").split('/', '?', '#').first()
        return host == "now-hacked.com" || host == "www.now-hacked.com"
    }

    /** 태그와 제어 문자를 지우고 공백을 정리한다. 화면에는 일반 텍스트로만 넣는다. */
    fun clean(s: String): String {
        val noTags = s.replace(Regex("<[^>]*>"), " ")
            .replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">")
            .replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
        return noTags.filter { !it.isISOControl() }.split(Regex("\\s+")).filter { it.isNotEmpty() }.joinToString(" ")
    }

    private fun parseDate(s: String?): Long {
        if (s.isNullOrBlank()) return 0L
        return try {
            val f = SimpleDateFormat("EEE, dd MMM yyyy HH:mm:ss zzz", Locale.US)
            f.timeZone = TimeZone.getTimeZone("GMT")
            f.parse(s.trim())?.time ?: 0L
        } catch (e: Exception) {
            0L
        }
    }

    /** 응답을 정해진 크기까지만 읽는다. */
    private class Capped(private val inner: InputStream, private var left: Int) : InputStream() {
        override fun read(): Int {
            if (left <= 0) return -1
            val b = inner.read()
            if (b >= 0) left--
            return b
        }
        override fun read(b: ByteArray, off: Int, len: Int): Int {
            if (left <= 0) return -1
            val n = inner.read(b, off, minOf(len, left))
            if (n > 0) left -= n
            return n
        }
        override fun close() = inner.close()
    }
}
