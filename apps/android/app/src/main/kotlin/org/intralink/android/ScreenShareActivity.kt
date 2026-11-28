package org.intralink.android

import android.Manifest
import android.app.Activity
import android.app.NotificationManager
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.media.projection.MediaProjectionConfig
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.text.InputFilter
import android.text.InputType
import android.view.View
import android.view.WindowInsets
import android.view.WindowManager
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONObject
import java.io.File
import java.nio.CharBuffer
import java.nio.charset.StandardCharsets

/** One visible screen-only preview for a reviewed, previously paired BASE. */
class ScreenShareActivity : Activity() {
    private val handler = Handler(Looper.getMainLooper())
    private lateinit var review: ScrollView
    private lateinit var form: LinearLayout
    private lateinit var password: EditText
    private lateinit var address: EditText
    private lateinit var port: EditText
    private lateinit var relay: EditText
    private var nativeMode = false
    private var combinedMode = false
    private lateinit var canvasConsent: CheckBox
    private lateinit var canvas: InputCanvas
    private lateinit var canvasStatus: TextView
    private lateinit var canvasStop: Button
    private var approvedDisplay: NativeDisplayObservation? = null
    private lateinit var status: TextView
    private lateinit var start: Button
    private lateinit var stop: Button
    private lateinit var navigation: CheckBox
    private var approvedNavigation = false
    private var foreground = false
    private val consentGate = ProjectionConsentGate()
    private val asking: Boolean get() = consentGate.isAsking()
    private var request: String? = null
    private var pass: ByteArray? = null
    private var consent: Intent? = null
    private var session = 0L
    private var name = ""
    private var identity = ""

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // Android 12L+ has the aspect-preserving virtual-display scaling
        // required by this first portable 16:9 screen preview.
        if (Build.VERSION.SDK_INT < 32) { finish(); return }
        name = intent.getStringExtra(EXTRA_NAME).orEmpty()
        identity = intent.getStringExtra(EXTRA_IDENTITY).orEmpty()
        nativeMode = intent.getBooleanExtra(EXTRA_NATIVE, false)
        combinedMode = intent.getBooleanExtra(EXTRA_COMBINED, false)
        if (combinedMode && !nativeMode) { finish(); return }
        if (!name.matches(Regex("[A-Za-z0-9_-]{1,48}")) || identity.length !in 1..128) {
            finish()
            return
        }
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE or WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        val body = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(20), dp(20), dp(20))
            setBackgroundColor(InterfaceStyle.background)
        }
        body.addView(TextView(this).apply {
            textSize = 24f
            setTextColor(InterfaceStyle.ink)
            setText(if (combinedMode) R.string.native_combined_title
                else if (nativeMode) R.string.native_screen_share else R.string.screen_share_title)
        })
        review = ScrollView(this).apply { isFillViewport = false }
        val details = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        details.addView(TextView(this).apply {
            text = getString(if (combinedMode) R.string.native_combined_review else R.string.screen_share_review, name, identity)
            setTextColor(InterfaceStyle.ink)
            setTextIsSelectable(true)
        })
        if (nativeMode) details.addView(TextView(this).apply {
            setText(if (combinedMode) R.string.native_combined_route_review else R.string.native_screen_review)
            setTextColor(InterfaceStyle.muted)
        })
        form = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        address = field(R.string.local_ip, 15).apply {
            if (!nativeMode) setText(ConnectionCard.localAddress(this@ScreenShareActivity).orEmpty())
        }
        port = field(R.string.port, 5).apply {
            inputType = InputType.TYPE_CLASS_NUMBER
            setText(R.string.default_port)
        }
        password = field(R.string.vault_passphrase, 1024).apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO
        }
        relay = field(R.string.native_relay_hint, 512).apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
        }
        if (nativeMode) form.addView(relay) else {
            form.addView(address)
            form.addView(port)
        }
        form.addView(password)
        navigation = CheckBox(this).apply {
            setText(R.string.screen_share_navigation)
            isChecked = false
            isSaveEnabled = false
        }
        if (combinedMode) {
            canvasConsent = CheckBox(this).apply {
                setText(R.string.native_combined_canvas_consent)
                isChecked = false
                isSaveEnabled = false
            }
            form.addView(canvasConsent)
        } else form.addView(navigation)
        details.addView(form)
        review.addView(details)
        body.addView(review, LinearLayout.LayoutParams(-1, 0, 2f))
        if (combinedMode) {
            canvas = InputCanvas(this)
            body.addView(canvas, LinearLayout.LayoutParams(-1, 0, 1f))
            canvasStatus = TextView(this).apply {
                setText(R.string.input_inactive)
                setTextColor(InterfaceStyle.ink)
                accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
            }
            body.addView(canvasStatus)
        } else body.addView(PreviewFixture(this), LinearLayout.LayoutParams(-1, 0, 1f))
        status = TextView(this).apply {
            setText(R.string.capture_idle)
            setTextColor(InterfaceStyle.ink)
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        body.addView(status)
        start = Button(this).apply {
            InterfaceStyle.button(this, InterfaceStyle.Action.PRIMARY)
            setText(R.string.screen_share_approve)
            setOnClickListener { requestConsent() }
        }
        stop = Button(this).apply {
            InterfaceStyle.button(this, InterfaceStyle.Action.DESTRUCTIVE)
            setText(if (combinedMode) R.string.native_combined_stop_screen else R.string.capture_stop)
            setOnClickListener {
                if (combinedMode && session != 0L) {
                    ScreenShareRun.cancelScreen(session)
                    window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
                    refresh()
                } else cancel()
            }
        }
        body.addView(start)
        body.addView(stop)
        if (combinedMode) {
            canvasStop = Button(this).apply {
                InterfaceStyle.button(this, InterfaceStyle.Action.DESTRUCTIVE)
                setText(R.string.native_combined_stop_canvas)
                setOnClickListener {
                    canvas.stop()
                    if (session != 0L) ScreenShareRun.cancelCanvas(session)
                    refresh()
                }
            }
            body.addView(canvasStop)
        }
        body.addView(Button(this).apply {
            InterfaceStyle.button(this)
            setText(R.string.cancel)
            setOnClickListener { cancel(); finish() }
        })
        setContentView(body)
        body.setOnApplyWindowInsetsListener { view, insets ->
            val safe = insets.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout() or WindowInsets.Type.ime())
            view.setPadding(dp(20) + safe.left, dp(20) + safe.top, dp(20) + safe.right, dp(20) + safe.bottom)
            insets
        }
        body.requestApplyInsets()
        refresh()
    }

    private fun dp(n: Int) = (n * resources.displayMetrics.density).toInt()
    private fun field(hintId: Int, limit: Int) = EditText(this).apply {
        setHint(hintId)
        setSingleLine(true)
        filters = arrayOf(InputFilter.LengthFilter(limit))
        isSaveEnabled = false
        InterfaceStyle.field(this)
    }

    private fun takePassword(): ByteArray {
        val chars = CharArray(password.text.length) { password.text[it] }
        password.text.clear()
        return try {
            val encoded = StandardCharsets.UTF_8.encode(CharBuffer.wrap(chars))
            try {
                ByteArray(encoded.remaining()).also { encoded.get(it) }
            } finally {
                if (encoded.hasArray()) encoded.array().fill(0)
            }
        } finally { chars.fill('\u0000') }
    }

    private fun clearPending() {
        pass?.fill(0)
        pass = null
        request = null
        consent = null
        approvedDisplay = null
        approvedNavigation = false
        consentGate.clear()
        handler.removeCallbacks(expiry)
    }

    private val expiry = Runnable {
        clearPending()
        if (!isFinishing && !isDestroyed && ::status.isInitialized) {
            status.setText(R.string.capture_error)
            refresh()
        }
    }

    @Suppress("DEPRECATION")
    private fun requestConsent() {
        if (!foreground || !hasWindowFocus() || asking || pass != null || busy()) return
        if (combinedMode && !canvasConsent.isChecked) {
            status.setText(R.string.native_combined_consent_required)
            return
        }
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            password.text.clear()
            status.setText(R.string.capture_notifications_required)
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), NOTIFICATIONS)
            return
        }
        if (!getSystemService(NotificationManager::class.java).areNotificationsEnabled()) {
            status.setText(R.string.capture_notifications_required)
            return
        }
        val ip = address.text.toString().trim()
        val udp = port.text.toString().toIntOrNull()
        val origin = relay.text.toString().trim()
        if (nativeMode && !origin.startsWith("https://")) {
            status.setText(R.string.native_relay_invalid)
            return
        }
        if (!nativeMode && (ip.isEmpty() || udp == null || udp !in 1..65535)) {
            status.setText(R.string.pair_invalid)
            return
        }
        // Both LAN and native modes capture the reviewed full default display.
        val observed = try {
            NativeDisplayObservation.read(this).also {
                val bounds = windowManager.maximumWindowMetrics.bounds
                check(it.matchesWindow(display?.displayId, bounds.width(),
                    bounds.height(), resources.displayMetrics.densityDpi))
            }
        } catch (_: Exception) {
            password.text.clear()
            status.setText(R.string.native_display_changed)
            return
        }
        val secret = takePassword()
        if (secret.size !in 12..1024) {
            secret.fill(0)
            status.setText(R.string.passphrase_length)
            return
        }
        approvedNavigation = !combinedMode && navigation.isChecked
        val payload = JSONObject().put("name", name).put("peer_id", identity)
            .put("height", 1080).put("fps", 60)
            .put("seconds", if (approvedNavigation) 90 else 15)
        if (nativeMode) payload.put("online_relay", origin).put("display", observed.json())
        else payload.put("host", ip).put("port", udp)
        approvedDisplay = observed
        request = if (combinedMode) JSONObject().put("screen", payload)
            .put("canvas", JSONObject().put("name", name).put("peer_id", identity)
                .put("online_relay", origin)).toString() else payload.toString()
        val requestCode = consentGate.begin(SystemClock.elapsedRealtime())
        if (requestCode == null) {
            secret.fill(0)
            clearPending()
            status.setText(R.string.capture_error)
            refresh()
            return
        }
        // An optional scope is one-shot even if system consent is denied or
        // expires. The next attempt must explicitly check it again.
        if (combinedMode) canvasConsent.isChecked = false else navigation.isChecked = false
        pass = secret
        session = 0
        getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(password.windowToken, 0)
        review.visibility = View.GONE
        refresh()
        try {
            val manager = getSystemService(MediaProjectionManager::class.java)
            val system = if (Build.VERSION.SDK_INT >= 34)
                manager.createScreenCaptureIntent(MediaProjectionConfig.createConfigForDefaultDisplay())
                else manager.createScreenCaptureIntent()
            handler.postDelayed(expiry, ProjectionConsentGate.TIMEOUT_MS)
            startActivityForResult(system, requestCode)
        } catch (_: Exception) {
            clearPending()
            status.setText(R.string.capture_error)
            refresh()
        }
    }

    @Suppress("DEPRECATION", "OVERRIDE_DEPRECATION")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        when (consentGate.resolve(requestCode,
            resultCode == RESULT_OK && data != null && !isFinishing && !isDestroyed,
            SystemClock.elapsedRealtime())) {
            ProjectionConsentGate.Decision.IGNORE -> return
            ProjectionConsentGate.Decision.DENY -> {
                clearPending()
                status.setText(R.string.capture_denied)
                refresh()
            }
            ProjectionConsentGate.Decision.ACCEPT -> {
                consent = data
                begin()
            }
        }
    }

    private fun begin() {
        if (!foreground || !hasWindowFocus() || !::start.isInitialized) return
        val token = consent ?: return
        val secret = pass ?: return
        val payload = request ?: return
        if (!consentGate.permitsStart(SystemClock.elapsedRealtime())) {
            clearPending(); refresh(); return
        }
        // Clear the local password UI before removing FLAG_SECURE. Only this
        // preview Activity stays visible; leaving it immediately cancels.
        if (Build.VERSION.SDK_INT < 32) {
            clearPending()
            return
        }
        val bounds = windowManager.maximumWindowMetrics.bounds
        val observed = approvedDisplay
        val unchanged = try {
            observed != null && NativeDisplayObservation.read(this) == observed &&
                observed.matchesWindow(display?.displayId, bounds.width(),
                    bounds.height(), resources.displayMetrics.densityDpi)
        } catch (_: Exception) { false }
        if (!unchanged || observed == null) {
            clearPending()
            status.setText(R.string.native_display_changed)
            refresh()
            return
        }
        var approvalId = 0L
        val combined = if (combinedMode) ScreenShareRun.Combined(canvas.begin(
            onSharedFinished = { success -> ScreenShareRun.finishCanvas(approvalId, success) },
            onListening = {
                if (session == approvalId && foreground) canvasStatus.setText(R.string.input_listening)
            }
        )) else null
        val id = try {
            ScreenShareRun.reserve(File(filesDir, "profile.vault").absolutePath,
                payload, secret, bounds.width(), bounds.height(), resources.displayMetrics.densityDpi,
                approvedNavigation, observed, combined)
        } catch (_: Exception) { 0L } catch (_: LinkageError) { 0L }
        if (id == 0L) {
            if (combinedMode) canvas.stop()
            clearPending()
            status.setText(R.string.probe_busy)
            refresh()
            return
        }
        pass = null // ownership transferred to the process-local approval
        clearPending()
        approvalId = id
        session = id
        if (combinedMode) {
            canvasConsent.isChecked = false
            canvasStatus.setText(R.string.input_waiting)
        }
        window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        try {
            startForegroundService(Intent(this, ScreenShareService::class.java)
                .setAction(ScreenShareService.START)
                .putExtra(ScreenShareService.EXTRA_ID, id)
                .putExtra(ScreenShareService.EXTRA_CONSENT, token))
        } catch (_: Exception) {
            ScreenShareRun.finish(id, false)
        }
        refresh()
    }

    private fun busy(): Boolean {
        val phase = ScreenShareRun.snapshot().phase
        return phase == ScreenShareRun.Phase.WAITING || phase == ScreenShareRun.Phase.STOPPING
    }

    private fun cancel() {
        clearPending()
        if (session != 0L) ScreenShareRun.cancel(session)
        if (::canvas.isInitialized) canvas.stop()
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        refresh()
    }

    override fun onResume() {
        super.onResume()
        foreground = true
        if (::start.isInitialized) {
            begin()
            handler.post(tick)
        }
    }

    override fun onPause() {
        foreground = false
        if (::password.isInitialized) password.text.clear()
        if (session != 0L && ScreenShareRun.active(session) && !ScreenShareRun.mayNavigate(session)) cancel()
        if (!asking && consent == null) clearPending()
        handler.removeCallbacks(tick)
        super.onPause()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (!::start.isInitialized) return
        if (hasFocus) begin()
        else if (session != 0L && ScreenShareRun.active(session) && !ScreenShareRun.mayNavigate(session)) cancel()
    }

    override fun onDestroy() {
        if (::start.isInitialized) cancel() else clearPending()
        handler.removeCallbacks(tick)
        super.onDestroy()
    }

    private val tick = object : Runnable {
        override fun run() {
            refresh()
            if (foreground) handler.postDelayed(this, 250)
        }
    }

    private fun refresh() {
        if (!::start.isInitialized) return
        val group = ScreenShareRun.snapshot()
        val current = ScreenShareRun.screenSnapshot()
        val running = session != 0L && group.id == session && busy()
        val screenRunning = running && ScreenShareRun.screenActive(session)
        start.isEnabled = !asking && pass == null && !busy()
        stop.isEnabled = screenRunning || asking || pass != null
        review.visibility = if (start.isEnabled) View.VISIBLE else View.GONE
        start.visibility = if (running) View.GONE else View.VISIBLE
        if (combinedMode) {
            val input = ScreenShareRun.canvasSnapshot()
            canvasStop.isEnabled = running && input.id == session &&
                input.phase == ScreenShareRun.Phase.WAITING
            if (session != 0L && input.id == session && input.phase != ScreenShareRun.Phase.WAITING) {
                canvasStatus.setText(when (input.phase) {
                    ScreenShareRun.Phase.COMPLETE -> R.string.input_complete
                    ScreenShareRun.Phase.ERROR -> R.string.native_canvas_failed
                    ScreenShareRun.Phase.STOPPING -> R.string.capture_stopping
                    else -> R.string.input_stopped
                })
            }
        }
        if (session == 0L || current.id != session) return
        if (!screenRunning) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        when (current.phase) {
            ScreenShareRun.Phase.WAITING -> status.setText(
                if (ScreenShareRun.mayNavigate(session)) R.string.screen_share_navigation_active
                else if (combinedMode) R.string.native_combined_screen_waiting else R.string.screen_share_waiting)
            ScreenShareRun.Phase.STOPPING -> status.setText(R.string.capture_stopping)
            ScreenShareRun.Phase.STOPPED -> status.setText(R.string.capture_stopped)
            ScreenShareRun.Phase.ERROR -> status.setText(
                if (nativeMode) R.string.native_screen_failed else R.string.screen_share_failed)
            ScreenShareRun.Phase.COMPLETE -> {
                val stats = current.result?.let { JSONObject(it) }
                status.text = getString(R.string.screen_share_result,
                    stats?.optLong("frames") ?: 0L, stats?.optLong("media_bytes") ?: 0L,
                    stats?.optLong("screen_elapsed_ms") ?: 0L)
            }
        }
    }

    private class PreviewFixture(activity: Activity) : View(activity) {
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
        override fun onDraw(canvas: Canvas) {
            canvas.drawColor(Color.rgb(20, 36, 54))
            val radius = minOf(width, height) * 0.12f
            paint.color = Color.rgb(104, 216, 191)
            val phase = (SystemClock.elapsedRealtime() % 2000) / 2000f
            canvas.drawCircle(radius + (width - radius * 2).coerceAtLeast(0f) * phase,
                height / 2f, radius, paint)
            if (isShown) postInvalidateOnAnimation()
        }
    }

    companion object {
        const val EXTRA_NAME = "screen_peer_name"
        const val EXTRA_IDENTITY = "screen_peer_identity"
        const val EXTRA_NATIVE = "screen_native_route"
        const val EXTRA_COMBINED = "screen_native_combined"
        private const val NOTIFICATIONS = 2406
    }
}
