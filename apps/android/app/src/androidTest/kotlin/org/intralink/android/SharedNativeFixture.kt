package org.intralink.android

import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.graphics.Color
import android.graphics.Paint
import android.os.Bundle
import android.os.SystemClock
import android.view.Surface
import android.view.View
import android.view.ViewGroup
import org.json.JSONObject
import java.io.File
import java.nio.file.Files
import java.security.SecureRandom
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

/**
 * Explicit test-only JNI acceptance over native rendezvous. A disposable
 * vault, real visible app canvas and generated Surface pixels only.
 * Never invokes MediaProjection, captures a user screen or injects OS input.
 */
internal object SharedNativeFixture {
    private class GeneratedSurface(private val canvasDone: AtomicBoolean) :
        PortableFrameSource.Producer {
        private var surface: Surface? = null
        private val paint = Paint()
        private var after = 0
        override fun attach(surface: Surface, width: Int, height: Int) {
            check(this.surface == null && width == 960 && height == 540)
            this.surface = surface
        }
        override fun demand() {
            check(!complete())
            val changed = canvasDone.get()
            val output = requireNotNull(surface)
            val canvas = output.lockCanvas(null)
            try {
                canvas.drawColor(Color.rgb(42, 42, 42))
                if (changed) {
                    paint.color = Color.rgb(83, 83, 83)
                    canvas.drawRect(0f, 0f, 32f, 32f, paint)
                    after++
                }
            } finally { output.unlockCanvasAndPost(canvas) }
        }
        override fun complete(): Boolean = after >= 10
        override fun close() { surface = null }
    }

    private fun find(view: View): InputCanvas? {
        if (view is InputCanvas) return view
        if (view is ViewGroup) for (i in 0 until view.childCount) {
            find(view.getChildAt(i))?.let { return it }
        }
        return null
    }

    fun run(instrumentation: Instrumentation, args: Bundle) {
        val result = Bundle()
        val secret = ByteArray(32).also(SecureRandom()::nextBytes)
        var directory: File? = null
        var activity: Activity? = null
        var reservation = 0L
        var worker: Thread? = null
        var target: InputCanvas.ApprovedTarget? = null
        var code = Activity.RESULT_CANCELED
        val active = AtomicBoolean(true)
        val canvasDone = AtomicBoolean(false)
        val screenDone = AtomicBoolean(false)
        val response = AtomicReference<String>()
        try {
            val context = instrumentation.targetContext
            val base = requireNotNull(args.getString("peerId"))
            val origin = requireNotNull(args.getString("onlineRelay"))
            check(base.matches(Regex("[0-9a-f]{64}")) && origin.startsWith("https://"))
            val temp = Files.createTempDirectory(context.cacheDir.toPath(), "intralink-shared-native-fixture-").toFile()
            directory = temp
            val path = File(temp, "profile.vault").absolutePath
            fun success(value: String): JSONObject = JSONObject(value).also {
                check(it.optBoolean("ok")) { "Native fixture operation rejected" }
            }
            val profile = success(NativeBridge.createProfile(path, 1, "Shared test", secret))
            val peer = JSONObject().put("name", "test-base").put("peer_id", base).put("direction", "inbound")
            success(NativeBridge.pairDevice(path, peer.toString(), secret))
            check(NativeBridge.initializeNetwork(context.applicationContext))
            val screen = instrumentation.startActivitySync(
                Intent(context, InputPreviewActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    .putExtra(ScreenShareActivity.EXTRA_NAME, "test-base")
                    .putExtra(ScreenShareActivity.EXTRA_IDENTITY, base)
                    .putExtra(ScreenShareActivity.EXTRA_NATIVE, true))
            activity = screen
            lateinit var local: InputCanvas
            instrumentation.runOnMainSync { local = requireNotNull(find(screen.window.decorView)) }
            val visibleDeadline = SystemClock.elapsedRealtime() + 5000
            var visible = false
            while (!visible && SystemClock.elapsedRealtime() < visibleDeadline) {
                instrumentation.runOnMainSync {
                    visible = local.isShown && local.hasWindowFocus() && local.width > 0 && local.height > 0
                }
                if (!visible) Thread.sleep(30)
            }
            check(visible) { "Fixture requires a visible focused app" }
            lateinit var approved: InputCanvas.ApprovedTarget
            instrumentation.runOnMainSync {
                approved = local.begin(onSharedFinished = { ok -> canvasDone.set(ok) })
            }
            target = approved
            val id = NativeBridge.reserveSharedApp()
            check(id > 0)
            reservation = id
            fun request() = JSONObject().put("name", "test-base").put("peer_id", base)
                .put("online_relay", origin)
            val media = request().put("height", 540).put("fps", 10).put("seconds", 15)
                // This metadata describes only the generated fixture, never a physical display.
                .put("display", JSONObject().put("monitor", 0).put("width", 960)
                    .put("height", 540).put("scale", 100).put("rotation", 0))
            val payload = JSONObject().put("screen", media).put("canvas", request()).toString()
            val password = secret.copyOf()
            worker = Thread({
                try {
                    PortableFrameSource(GeneratedSurface(canvasDone), 100) { active.get() }.use { source ->
                        source.onSharedFinish { ok, _, _ -> screenDone.set(ok) }
                        response.set(NativeBridge.runSharedApp(path, payload, id, password, source, approved))
                    }
                } finally { password.fill(0) }
            }, "IntraLink-shared-native-fixture")
            worker.start()
            val listening = SystemClock.elapsedRealtime() + 40000
            while (worker.isAlive && !approved.isListening() && SystemClock.elapsedRealtime() < listening)
                Thread.sleep(30)
            check(approved.isListening()) { "Combined endpoint did not become ready" }
            instrumentation.sendStatus(1, Bundle().apply {
                putString("stream", "\nSHARED_ANDROID_ID ${profile.getString("public_id")}\n")
            })
            val end = SystemClock.elapsedRealtime() + 35000
            while (worker.isAlive && SystemClock.elapsedRealtime() < end) Thread.sleep(30)
            check(!worker.isAlive) { "Combined fixture deadline" }
            val ack = success(requireNotNull(response.get()))
            check(ack.getBoolean("screen_ok") && ack.getBoolean("canvas_ok") &&
                ack.getLong("frames") >= 2 && ack.getInt("input_records") == 8 &&
                canvasDone.get() && screenDone.get())
            instrumentation.runOnMainSync {
                val observed = local.snapshot()
                check(observed.sequence == 8 && observed.moves == 1 && observed.text == "a" &&
                    observed.x == 48000 && observed.y == 41000 && observed.horizontalScroll == -2 &&
                    !observed.active && !observed.held)
                local.stop()
            }
            success(NativeBridge.revokeDevice(path, "test-base", secret))
            val next = NativeBridge.reserveProbe()
            check(next > id)
            NativeBridge.cancelProbe(next)
            result.putString("stream", "\nSHARED_ANDROID_PASSED frames=${ack.getLong("frames")} records=8 canvas_then_screen=true released=true revoked=true\n")
            code = Activity.RESULT_OK
        } catch (error: Exception) {
            result.putString("stream", "\nSHARED_ANDROID_FAILED: ${error.javaClass.simpleName}: ${error.message}\n")
        } catch (_: LinkageError) {
            result.putString("stream", "\nSHARED_ANDROID_FAILED: native boundary unavailable\n")
        } finally {
            active.set(false)
            target?.revokeSharedCanvas()
            if (reservation > 0) NativeBridge.cancelProbe(reservation)
            activity?.let { screen -> instrumentation.runOnMainSync { screen.finish() } }
            worker?.join(3000)
            secret.fill(0)
            if (worker?.isAlive != true) directory?.deleteRecursively()
        }
        instrumentation.finish(code, result)
    }
}
