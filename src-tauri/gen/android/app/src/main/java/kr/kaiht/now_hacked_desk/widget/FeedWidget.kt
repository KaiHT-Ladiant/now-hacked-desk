package kr.kaiht.now_hacked_desk.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.view.View
import android.widget.RemoteViews
import kr.kaiht.now_hacked_desk.MainActivity
import kr.kaiht.now_hacked_desk.R
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone

/**
 * 홈 화면 위젯. 시스템이 updatePeriodMillis(30분)마다 onUpdate 를 부른다.
 * WorkManager 를 쓰지 않는다. WorkManager 는 부팅 수신·웨이크락 같은 권한을 더하기 때문이다.
 * 필요한 권한은 INTERNET 하나다.
 */
abstract class BaseFeedWidget(private val layout: Int, private val rows: Int) : AppWidgetProvider() {

    override fun onUpdate(ctx: Context, mgr: AppWidgetManager, ids: IntArray) {
        // 받아 둔 목록을 먼저 그린 다음, 간격이 지났으면 백그라운드에서 받아 다시 그린다.
        ids.forEach { mgr.updateAppWidget(it, build(ctx, it, false)) }
        refreshAsync(ctx)
    }

    override fun onReceive(ctx: Context, intent: Intent) {
        super.onReceive(ctx, intent)
        if (intent.action == ACTION_REFRESH) {
            val mgr = AppWidgetManager.getInstance(ctx)
            val ids = mgr.getAppWidgetIds(ComponentName(ctx, javaClass))
            ids.forEach { mgr.updateAppWidget(it, build(ctx, it, true)) }
            refreshAsync(ctx)
        }
    }

    private fun refreshAsync(ctx: Context) {
        val pending = goAsync()
        val app = ctx.applicationContext
        Thread {
            try {
                FeedRepository.refreshIfDue(app)
                redrawAll(app)
            } finally {
                pending.finish()
            }
        }.start()
    }

    fun build(ctx: Context, widgetId: Int, loading: Boolean): RemoteViews {
        val v = RemoteViews(ctx.packageName, layout)
        val items = FeedRepository.cached(ctx)
        val now = System.currentTimeMillis()
        val fetched = FeedRepository.fetchedAt(ctx)
        v.setTextViewText(R.id.w_time, when {
            loading -> "갱신 중…"
            fetched > 0 -> clock(fetched) + " KST"
            else -> ""
        })

        // 머리글을 누르면 앱을 연다
        val open = Intent(ctx, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        v.setOnClickPendingIntent(R.id.w_head, PendingIntent.getActivity(ctx, widgetId * 10, open, FLAGS))
        val refresh = Intent(ctx, javaClass).setAction(ACTION_REFRESH)
        v.setOnClickPendingIntent(R.id.w_refresh, PendingIntent.getBroadcast(ctx, widgetId * 10 + 9, refresh, FLAGS))

        v.setViewVisibility(R.id.w_empty, if (items.isEmpty()) View.VISIBLE else View.GONE)
        for (i in 0 until ROW_IDS.size) {
            val ids = ROW_IDS[i]
            val e = items.getOrNull(i)
            if (i >= rows || e == null) {
                v.setViewVisibility(ids[0], View.GONE)
                continue
            }
            v.setViewVisibility(ids[0], View.VISIBLE)
            val cat = catKey(e.category)
            v.setTextViewText(ids[1], e.category.ifEmpty { "기타" })
            v.setTextColor(ids[1], CAT_COLOR.getValue(cat))
            v.setInt(ids[1], "setBackgroundResource", CAT_BG.getValue(cat))
            v.setTextViewText(ids[2], relTime(now, e.pubMs))
            v.setTextViewText(ids[3], e.title)
            // 사건 줄을 누르면 해당 사건 페이지를 브라우저로 연다. 허용된 주소만 cached() 를 통과한다.
            val view = Intent(Intent.ACTION_VIEW, Uri.parse(e.link)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            v.setOnClickPendingIntent(ids[0], PendingIntent.getActivity(ctx, widgetId * 10 + 1 + i, view, FLAGS))
        }
        return v
    }

    private fun redrawAll(ctx: Context) {
        val mgr = AppWidgetManager.getInstance(ctx)
        for (cls in listOf(FeedWidgetSmall::class.java, FeedWidgetMedium::class.java)) {
            val provider = (if (cls == FeedWidgetSmall::class.java) FeedWidgetSmall() else FeedWidgetMedium())
            mgr.getAppWidgetIds(ComponentName(ctx, cls)).forEach {
                mgr.updateAppWidget(it, provider.build(ctx, it, false))
            }
        }
    }

    companion object {
        const val ACTION_REFRESH = "kr.kaiht.now_hacked_desk.widget.REFRESH"
        private const val FLAGS = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE

        private val ROW_IDS = arrayOf(
            intArrayOf(R.id.row0, R.id.chip0, R.id.rel0, R.id.title0),
            intArrayOf(R.id.row1, R.id.chip1, R.id.rel1, R.id.title1),
            intArrayOf(R.id.row2, R.id.chip2, R.id.rel2, R.id.title2),
            intArrayOf(R.id.row3, R.id.chip3, R.id.rel3, R.id.title3),
        )

        private val CAT_COLOR = mapOf(
            "hack" to 0xFFFF4D4D.toInt(), "leak" to 0xFFFFA23D.toInt(), "ransom" to 0xFFB57BFF.toInt(),
            "phish" to 0xFF4DA3FF.toInt(), "ddos" to 0xFF2FD6C4.toInt(), "other" to 0xFF8B92A5.toInt(),
        )
        private val CAT_BG = mapOf(
            "hack" to R.drawable.widget_chip_hack, "leak" to R.drawable.widget_chip_leak,
            "ransom" to R.drawable.widget_chip_ransom, "phish" to R.drawable.widget_chip_phish,
            "ddos" to R.drawable.widget_chip_ddos, "other" to R.drawable.widget_chip_other,
        )

        /** 앱의 util.js catKey 와 같은 규칙 */
        fun catKey(n: String): String = when {
            n.contains("랜섬") -> "ransom"
            n.contains("유출") -> "leak"
            n.contains("해킹") || n.contains("침해") -> "hack"
            n.contains("피싱") || n.contains("스미싱") -> "phish"
            n.contains("디도스") || n.lowercase(Locale.ROOT).contains("ddos") -> "ddos"
            else -> "other"
        }

        fun relTime(now: Long, ts: Long): String {
            if (ts <= 0) return ""
            val s = maxOf(0L, (now - ts) / 1000)
            if (s < 60) return "방금 전"
            val m = s / 60
            if (m < 60) return "${m}분 전"
            val h = m / 60
            if (h < 24) return "${h}시간 전"
            val d = h / 24
            if (d < 30) return "${d}일 전"
            return SimpleDateFormat("yyyy.MM.dd", Locale.KOREA).apply { timeZone = KST }.format(Date(ts))
        }

        private val KST: TimeZone = TimeZone.getTimeZone("Asia/Seoul")
        private fun clock(ts: Long): String =
            SimpleDateFormat("HH:mm", Locale.KOREA).apply { timeZone = KST }.format(Date(ts))
    }
}

/** 2x2: 두 건 */
class FeedWidgetSmall : BaseFeedWidget(R.layout.widget_feed_small, 2)

/** 4x2: 세 건, 제목 한 줄 */
class FeedWidgetMedium : BaseFeedWidget(R.layout.widget_feed_medium, 3)
