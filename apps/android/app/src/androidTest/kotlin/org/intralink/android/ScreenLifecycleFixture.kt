package org.intralink.android

import android.app.Activity
import android.app.Instrumentation
import android.os.Bundle
import java.io.File

/** Local registry and actual display observation; no projection, vault or network. */
internal object ScreenLifecycleFixture {
    fun run(instrumentation: Instrumentation) {
        val result = Bundle()
        var id = 0L
        var code = Activity.RESULT_CANCELED
        val firstSecret = ByteArray(32) { 7 }
        val secondSecret = ByteArray(32) { 9 }
        try {
            val context = instrumentation.targetContext
            val display = NativeDisplayObservation.read(context)
            val path = File(context.cacheDir, "unused-screen-lifecycle.vault").absolutePath
            fun reserve(secret: ByteArray, navigation: Boolean, width: Int = display.width): Long =
                ScreenShareRun.reserve(path, "{}", secret, width, display.height, display.density,
                    navigation, display)

            check(display.valid())
            check(reserve(firstSecret, false, display.width - 1) == 0L)
            check(firstSecret.all { it == 7.toByte() }) // Caller still owns rejected approval.
            id = reserve(firstSecret, false)
            check(id > 0 && ScreenShareRun.screenActive(id))
            check(!ScreenShareRun.mayNavigate(id) && NativeBridge.reserveProbe() == 0L)
            ScreenShareRun.cancelScreen(id)
            check(!ScreenShareRun.screenActive(id) && ScreenShareRun.claim(id) == null)
            check(firstSecret.all { it == 0.toByte() })
            val old = id

            id = reserve(secondSecret, true)
            check(id > old && !ScreenShareRun.mayNavigate(id))
            ScreenShareRun.cancelScreen(old)
            ScreenShareRun.markAttached(old)
            check(ScreenShareRun.screenActive(id) && !ScreenShareRun.mayNavigate(id))
            // Even a current ticket cannot authorize navigation before claim.
            ScreenShareRun.markAttached(id)
            check(!ScreenShareRun.mayNavigate(id))
            val approval = requireNotNull(ScreenShareRun.claim(id))
            check(approval.reviewedDisplay == display && approval.password === secondSecret)
            check(ScreenShareRun.claim(id) == null)
            ScreenShareRun.markAttached(id)
            check(ScreenShareRun.mayNavigate(id))
            ScreenShareRun.cancelScreen(id)
            check(!ScreenShareRun.mayNavigate(id) && !ScreenShareRun.screenActive(id))
            check(ScreenShareRun.snapshot().phase == ScreenShareRun.Phase.STOPPING)
            // Kotlin service ownership remains exclusive through cleanup.
            // This fixture never claims the JNI worker: its canceled pending
            // native reservation may already be released, unlike a live lease.
            check(reserve(firstSecret, false) == 0L)
            // The claimed service owns and wipes the secret at cleanup.
            approval.password.fill(0)
            ScreenShareRun.finish(id, false)
            check(ScreenShareRun.snapshot().phase == ScreenShareRun.Phase.STOPPED)
            val next = NativeBridge.reserveProbe()
            check(next > id)
            NativeBridge.cancelProbe(next)

            result.putString("stream", "\nSCREEN_LIFECYCLE_PASSED reviewed_geometry=true cancel_before_claim=true stale_isolation=true navigation_after_attach=true cleanup_exclusive=true\n")
            code = Activity.RESULT_OK
        } catch (error: Exception) {
            result.putString("stream", "\nSCREEN_LIFECYCLE_FAILED: " + error.javaClass.simpleName + ": " + error.message + "\n")
        } finally {
            if (id != 0L) {
                ScreenShareRun.cancel(id)
                ScreenShareRun.finish(id, false)
            }
            firstSecret.fill(0)
            secondSecret.fill(0)
        }
        instrumentation.finish(code, result)
    }
}
