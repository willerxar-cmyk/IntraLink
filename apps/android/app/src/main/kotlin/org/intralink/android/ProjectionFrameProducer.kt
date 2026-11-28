package org.intralink.android

import android.content.Context
import android.content.Intent
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Handler
import android.os.Looper
import android.view.Surface

/** OS-approved projection, owned and released by the single screen worker. */
internal class ProjectionFrameProducer(
    private val context: Context,
    resultCode: Int,
    consent: Intent,
    private val approval: ScreenShareRun.Approval
) : PortableFrameSource.Producer {
    private val manager = context.getSystemService(MediaProjectionManager::class.java)
    private val displayManager = context.getSystemService(DisplayManager::class.java)
    private var displayListenerRegistered = false
    private val displayListener = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(displayId: Int) = Unit
        override fun onDisplayRemoved(displayId: Int) {
            if (displayId == approval.reviewedDisplay.monitor) ScreenShareRun.cancelScreen(approval.id)
        }
        override fun onDisplayChanged(displayId: Int) {
            if (displayId == approval.reviewedDisplay.monitor) approvalCurrent()
        }
    }

    // A delayed display event is not sufficient proof that the reviewed
    // geometry is still current. Recheck at the JNI capture boundaries.
    override fun approvalCurrent(): Boolean {
        if (!ScreenShareRun.screenActive(approval.id)) return false
        val reviewed = approval.reviewedDisplay
        val unchanged = try {
            NativeDisplayObservation.read(context) == reviewed
        } catch (_: Exception) { false }
        if (!unchanged) ScreenShareRun.cancelScreen(approval.id)
        return unchanged && ScreenShareRun.screenActive(approval.id)
    }

    private fun verifyDisplay() {
        check(approvalCurrent()) { "Approved display geometry changed" }
    }
    private var projection: MediaProjection? = null
    private var display: VirtualDisplay? = null
    private val callback = object : MediaProjection.Callback() {
        override fun onStop() = ScreenShareRun.cancelScreen(approval.id)
        override fun onCapturedContentResize(width: Int, height: Int) {
            if (width != approval.width || height != approval.height) {
                ScreenShareRun.cancelScreen(approval.id)
            }
        }
        override fun onCapturedContentVisibilityChanged(isVisible: Boolean) {
            if (!isVisible) ScreenShareRun.cancelScreen(approval.id)
        }
    }

    init {
        check(ScreenShareRun.screenActive(approval.id))
        verifyDisplay()
        val token = requireNotNull(manager.getMediaProjection(resultCode, consent))
        projection = token
        try {
            token.registerCallback(callback, Handler(Looper.getMainLooper()))
            displayManager.registerDisplayListener(displayListener, Handler(Looper.getMainLooper()))
            displayListenerRegistered = true
            verifyDisplay()
        } catch (error: Exception) {
            try {
                unregisterDisplayListener()
            } finally {
                projection = null
                try { token.unregisterCallback(callback) } finally { token.stop() }
            }
            throw error
        }
    }

    override fun attach(surface: Surface, width: Int, height: Int) {
        check(ScreenShareRun.screenActive(approval.id) && display == null)
        verifyDisplay()
        // Android 12L+ uniformly scales and centers the approved display
        // into the destination Surface. No stretching or orientation guess.
        display = requireNotNull(projection).createVirtualDisplay(
            "IntraLink approved screen preview", width, height, approval.density,
            DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, surface, null, null
        ) ?: error("Cannot create approved virtual display")
        verifyDisplay()
        ScreenShareRun.markAttached(approval.id)
    }

    // JNI checks full geometry before and after each capture. Avoid a third
    // display query for every demand on the same synchronous owner.
    override fun demand() { check(ScreenShareRun.screenActive(approval.id)) }
    override fun complete(): Boolean = false

    private fun unregisterDisplayListener() {
        if (displayListenerRegistered) {
            displayListenerRegistered = false
            displayManager.unregisterDisplayListener(displayListener)
        }
    }

    override fun close() {
        try { unregisterDisplayListener() } finally {
            try { display?.release() } finally {
                display = null
                val token = projection
                projection = null
                if (token != null) {
                    try { token.unregisterCallback(callback) } finally { token.stop() }
                }
            }
        }
    }
}
