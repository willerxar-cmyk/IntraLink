package org.intralink.android

import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.View
import android.view.ViewGroup
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/** Explicit local generated-record test, with no vault or network access. */
internal object CanvasLifecycleFixture {
    private fun find(view: View): InputCanvas? {
        if (view is InputCanvas) return view
        if (view is ViewGroup) for (i in 0 until view.childCount) {
            find(view.getChildAt(i))?.let { return it }
        }
        return null
    }

    fun run(instrumentation: Instrumentation) {
        val result = Bundle()
        var activity: Activity? = null
        var code = Activity.RESULT_CANCELED
        try {
            val screen = instrumentation.startActivitySync(
                Intent(instrumentation.targetContext, InputPreviewActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    .putExtra(ScreenShareActivity.EXTRA_NAME, "canvas-fixture")
                    .putExtra(ScreenShareActivity.EXTRA_IDENTITY, "0123456789abcdef".repeat(4))
                    .putExtra(ScreenShareActivity.EXTRA_NATIVE, true)
            )
            activity = screen
            lateinit var canvas: InputCanvas
            instrumentation.runOnMainSync { canvas = requireNotNull(find(screen.window.decorView)) }
            val until = SystemClock.elapsedRealtime() + 5000
            var visible = false
            while (!visible && SystemClock.elapsedRealtime() < until) {
                instrumentation.runOnMainSync {
                    visible = canvas.isShown && canvas.hasWindowFocus() &&
                        canvas.width > 0 && canvas.height > 0
                }
                if (!visible) Thread.sleep(30)
            }
            check(visible) { "Canvas fixture requires a visible local window" }
            lateinit var old: InputCanvas.ApprovedTarget
            lateinit var next: InputCanvas.ApprovedTarget
            instrumentation.runOnMainSync { old = canvas.begin() }
            check(old.acceptRecord(1, 1, 0, 0, 0))
            check(old.acceptRecord(2, 7, 1, 1, 0))
            instrumentation.runOnMainSync {
                check(canvas.snapshot().held)
                canvas.stop()
                next = canvas.begin()
            }
            check(!old.acceptRecord(3, 5, 0, 300, 400))
            check(next.acceptRecord(1, 1, 0, 0, 0))
            check(next.acceptRecord(2, 8, 1, 65534, 0))
            check(next.acceptRecord(3, 7, 1, 1, 0))
            instrumentation.runOnMainSync {
                val current = canvas.snapshot()
                check(current.sequence == 3 && current.held &&
                    current.horizontalScroll == -2 && current.scroll == 0)
            }

            // Hold only this disposable fixture's main queue until the
            // worker's bounded local delivery deadline has returned.
            val entered = CountDownLatch(1)
            val release = CountDownLatch(1)
            val handler = Handler(Looper.getMainLooper())
            check(handler.post {
                entered.countDown()
                release.await(1, TimeUnit.SECONDS)
            })
            try {
                check(entered.await(1, TimeUnit.SECONDS))
                check(!next.acceptRecord(4, 5, 0, 222, 333))
            } finally { release.countDown() }

            lateinit var fresh: InputCanvas.ApprovedTarget
            instrumentation.runOnMainSync {
                val current = canvas.snapshot()
                check(current.sequence == 3 && current.x == 32768 &&
                    current.y == 32768 && !current.held && !current.active)
                fresh = canvas.begin()
            }
            check(!next.acceptRecord(4, 1, 0, 0, 0))
            check(fresh.acceptRecord(1, 1, 0, 0, 0))
            check(fresh.acceptRecord(2, 4, 0, 0, 0))
            check(!fresh.acceptRecord(3, 1, 0, 0, 0))
            instrumentation.runOnMainSync {
                check(canvas.snapshot().sequence == 2 && !canvas.snapshot().held &&
                    !canvas.snapshot().active)
            }
            result.putString("stream", "\nCANVAS_LIFECYCLE_PASSED stale_targets=true expired_delivery=true release=true horizontal_scroll=true\n")
            code = Activity.RESULT_OK
        } catch (error: Exception) {
            result.putString("stream", "\nCANVAS_LIFECYCLE_FAILED: " + error.javaClass.simpleName + ": " + error.message + "\n")
        } finally {
            activity?.let { screen -> instrumentation.runOnMainSync { screen.finish() } }
        }
        instrumentation.finish(code, result)
    }
}
