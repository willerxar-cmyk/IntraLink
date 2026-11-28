package org.intralink.android

/**
 * One process-wide session owner. The explicit combined mode has two
 * independent lane stops, but does not open a second vault or registration.
 * No secret or callback is placed in Intent extras or saved instance state.
 */
internal object ScreenShareRun {
    enum class Phase { WAITING, STOPPING, COMPLETE, STOPPED, ERROR }
    data class Combined(val target: InputCanvas.ApprovedTarget)
    data class Approval(
        val id: Long,
        val path: String,
        val request: String,
        val password: ByteArray,
        val width: Int,
        val height: Int,
        val density: Int,
        val navigation: Boolean,
        val reviewedDisplay: NativeDisplayObservation,
        val combined: Combined?
    )
    data class Snapshot(val id: Long, val phase: Phase, val result: String? = null)

    private var pending: Approval? = null
    private var state = Snapshot(0, Phase.STOPPED)
    private var screen = Snapshot(0, Phase.STOPPED)
    private var canvas = Snapshot(0, Phase.STOPPED)
    private var target: InputCanvas.ApprovedTarget? = null
    private var shared = false
    private var claimed = false
    private var navigation = false
    private var attached = false

    @Synchronized
    fun reserve(path: String, request: String, password: ByteArray,
                width: Int, height: Int, density: Int, navigation: Boolean = false,
                reviewedDisplay: NativeDisplayObservation,
                combined: Combined? = null): Long {
        if (busy()) return 0
        if (combined != null && navigation) return 0
        if (!reviewedDisplay.matchesWindow(reviewedDisplay.monitor, width, height, density)) return 0
        if (CaptureRun.snapshot().phase in setOf(CaptureRun.Phase.STARTING,
                CaptureRun.Phase.RUNNING, CaptureRun.Phase.STOPPING)) return 0
        val id = if (combined != null) NativeBridge.reserveSharedApp() else NativeBridge.reserveProbe()
        if (id == 0L) return 0
        pending = Approval(id, path, request, password, width, height, density, navigation, reviewedDisplay, combined)
        state = Snapshot(id, Phase.WAITING)
        screen = Snapshot(id, Phase.WAITING)
        canvas = Snapshot(id, if (combined != null) Phase.WAITING else Phase.STOPPED)
        target = combined?.target
        shared = combined != null
        claimed = false
        this.navigation = navigation
        attached = false
        return id
    }

    private fun busy(): Boolean = state.phase == Phase.WAITING || state.phase == Phase.STOPPING

    @Synchronized
    fun claim(id: Long): Approval? {
        if (!screenActive(id) || claimed) return null
        val approval = pending ?: return null
        if (approval.id != id) return null
        claimed = true
        pending = null
        return approval
    }

    @Synchronized
    fun active(id: Long): Boolean = state.id == id && state.phase == Phase.WAITING

    @Synchronized
    fun screenActive(id: Long): Boolean =
        active(id) && (!shared || screen.phase == Phase.WAITING)

    @Synchronized
    fun markAttached(id: Long) {
        if (screenActive(id) && claimed) attached = true
    }

    @Synchronized
    fun mayNavigate(id: Long): Boolean = screenActive(id) && !shared && navigation && attached

    @Synchronized
    fun cancelScreen(id: Long) {
        if (!screenActive(id)) return
        // Before the service claims the projection, there is no independent
        // native owner to preserve. A fresh dual consent is required.
        if (!shared || !claimed) { cancel(id); return }
        screen = Snapshot(id, Phase.STOPPING)
        NativeBridge.cancelSharedLane(id, 1)
    }

    @Synchronized
    fun cancelCanvas(id: Long) {
        if (!active(id) || !shared || canvas.phase != Phase.WAITING) return
        target?.revokeSharedCanvas()
        canvas = Snapshot(id, Phase.STOPPING)
        NativeBridge.cancelSharedLane(id, 2)
    }

    @Synchronized
    fun cancel(id: Long) {
        if (!active(id)) return
        pending?.password?.fill(0)
        pending = null
        target?.revokeSharedCanvas()
        NativeBridge.cancelProbe(id)
        state = Snapshot(id, if (claimed) Phase.STOPPING else Phase.STOPPED)
        if (shared) {
            if (screen.phase == Phase.WAITING) screen = Snapshot(id, state.phase)
            if (canvas.phase == Phase.WAITING) canvas = Snapshot(id, state.phase)
        }
        if (!claimed) target = null
    }

    private fun completed(old: Snapshot, success: Boolean, result: String? = null) =
        Snapshot(old.id, when {
            old.phase == Phase.STOPPING -> Phase.STOPPED
            success -> Phase.COMPLETE
            else -> Phase.ERROR
        }, result)

    @Synchronized
    fun finishScreen(id: Long, success: Boolean, result: String?) {
        if (!shared || state.id != id || screen.phase !in setOf(Phase.WAITING, Phase.STOPPING)) return
        screen = completed(screen, success, result)
        attached = false
    }

    @Synchronized
    fun finishCanvas(id: Long, success: Boolean) {
        if (!shared || state.id != id || canvas.phase !in setOf(Phase.WAITING, Phase.STOPPING)) return
        canvas = completed(canvas, success)
        target?.revokeSharedCanvas()
    }

    @Synchronized
    fun finish(id: Long, success: Boolean, result: String? = null) {
        if (state.id != id || !busy()) return
        pending?.password?.fill(0)
        pending = null
        target?.revokeSharedCanvas()
        target = null
        NativeBridge.cancelProbe(id)
        if (shared) {
            // Early startup/adapter failure before one worker reports.
            if (screen.phase in setOf(Phase.WAITING, Phase.STOPPING)) screen = completed(screen, false)
            if (canvas.phase in setOf(Phase.WAITING, Phase.STOPPING)) canvas = completed(canvas, false)
        }
        state = completed(state, success, result)
        claimed = false
        navigation = false
        attached = false
    }

    @Synchronized
    fun snapshot(): Snapshot = state

    @Synchronized
    fun screenSnapshot(): Snapshot = if (shared) screen else state

    @Synchronized
    fun canvasSnapshot(): Snapshot = canvas
}
