package org.intralink.android

import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.os.Bundle
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.CheckBox
import java.io.File

/** Explicit device-only consent/registry check. No capture, network or vault. */
internal object SharedConsentFixture {
    private fun <T : View> find(view: View, type: Class<T>): T? {
        if (type.isInstance(view)) return type.cast(view)
        if (view is ViewGroup) for (i in 0 until view.childCount) {
            find(view.getChildAt(i), type)?.let { return it }
        }
        return null
    }

    fun run(instrumentation: Instrumentation) {
        val result = Bundle()
        var activity: Activity? = null
        var id = 0L
        var code = Activity.RESULT_CANCELED
        val password = ByteArray(32)
        try {
            val context = instrumentation.targetContext
            val screen = instrumentation.startActivitySync(
                Intent(context, ScreenShareActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    .putExtra(ScreenShareActivity.EXTRA_NAME, "shared-fixture")
                    .putExtra(ScreenShareActivity.EXTRA_IDENTITY, "0123456789abcdef".repeat(4))
                    .putExtra(ScreenShareActivity.EXTRA_NATIVE, true)
                    .putExtra(ScreenShareActivity.EXTRA_COMBINED, true)
            )
            activity = screen
            lateinit var target: InputCanvas.ApprovedTarget
            instrumentation.runOnMainSync {
                val checkbox = requireNotNull(find(screen.window.decorView, CheckBox::class.java))
                check(!checkbox.isChecked)
                check((screen.window.attributes.flags and WindowManager.LayoutParams.FLAG_SECURE) != 0)
                val canvas = requireNotNull(find(screen.window.decorView, InputCanvas::class.java))
                target = canvas.begin()
                // Only exercise reservation/state transitions. No service
                // starts, no password derivation, no socket and no projection.
                id = ScreenShareRun.reserve(File(context.cacheDir, "unused-shared-fixture.vault").absolutePath,
                    "{}", password, 1080, 2400, 400, false,
                    NativeDisplayObservation(0, 1080, 2400, 400, 250, 0),
                    ScreenShareRun.Combined(target))
                check(id > 0 && NativeBridge.reserveProbe() == 0L)
                check(ScreenShareRun.claim(id) != null && ScreenShareRun.claim(id) == null)
                check(ScreenShareRun.screenActive(id) && !ScreenShareRun.mayNavigate(id))
                ScreenShareRun.cancelCanvas(id)
                check(ScreenShareRun.screenActive(id) &&
                    ScreenShareRun.canvasSnapshot().phase == ScreenShareRun.Phase.STOPPING)
                ScreenShareRun.finishCanvas(id, false)
                check(ScreenShareRun.canvasSnapshot().phase == ScreenShareRun.Phase.STOPPED)
                ScreenShareRun.cancelScreen(id)
                check(!ScreenShareRun.screenActive(id) && ScreenShareRun.active(id))
                ScreenShareRun.finishScreen(id, false, null)
                check(NativeBridge.reserveProbe() == 0L)
                ScreenShareRun.finish(id, false)
                val next = NativeBridge.reserveProbe()
                check(next > id)
                NativeBridge.cancelSharedLane(id, 2)
                NativeBridge.cancelProbe(next)
                canvas.stop()
            }
            result.putString("stream", "\nSHARED_CONSENT_PASSED default_unchecked=true secure_review=true independent_stops=true exclusive_reservation=true\n")
            code = Activity.RESULT_OK
        } catch (error: Exception) {
            result.putString("stream", "\nSHARED_CONSENT_FAILED: " + error.javaClass.simpleName + ": " + error.message + "\n")
        } finally {
            if (id != 0L) {
                ScreenShareRun.cancel(id)
                ScreenShareRun.finish(id, false)
            }
            password.fill(0)
            activity?.let { screen -> instrumentation.runOnMainSync { screen.finish() } }
        }
        instrumentation.finish(code, result)
    }
}
