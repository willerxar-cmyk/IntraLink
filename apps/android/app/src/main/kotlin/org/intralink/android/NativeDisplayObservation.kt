package org.intralink.android

import android.content.Context
import android.hardware.display.DisplayManager
import android.util.DisplayMetrics
import android.view.Display
import android.view.Surface
import org.json.JSONObject

/** Current full default display, not the letterboxed 16:9 encoder surface.
 * Read-only capture metadata; never a grant to control this display. */
internal data class NativeDisplayObservation(
    val monitor: Int, val width: Int, val height: Int, val density: Int,
    val scale: Int, val rotation: Int
) {
    fun valid(): Boolean = monitor == Display.DEFAULT_DISPLAY &&
        width in 2..16384 && height in 2..16384 && density > 0 &&
        scale in 50..400 && scale.toLong() == (density.toLong() * 100 + 80) / 160 &&
        rotation in listOf(0, 90, 180, 270)

    fun matchesWindow(displayId: Int?, windowWidth: Int, windowHeight: Int,
                      windowDensity: Int): Boolean =
        valid() && displayId == monitor && windowWidth == width && windowHeight == height &&
            windowDensity == density

    fun json(): JSONObject = JSONObject().put("monitor", monitor)
        .put("width", width).put("height", height).put("scale", scale).put("rotation", rotation)

    companion object {
        // Full-display metrics rather than application-window bounds or
        // nominal physical DPI. Reject unsupported dimensions/scale.
        @Suppress("DEPRECATION")
        fun read(context: Context): NativeDisplayObservation {
            val manager = context.getSystemService(DisplayManager::class.java)
            val display = requireNotNull(manager.getDisplay(Display.DEFAULT_DISPLAY))
            check(display.isValid && display.displayId == Display.DEFAULT_DISPLAY)
            val metrics = DisplayMetrics()
            display.getRealMetrics(metrics)
            val density = metrics.densityDpi
            val scale = ((density.toLong() * 100 + 80) / 160).toInt()
            val rotation = when (display.rotation) {
                Surface.ROTATION_0 -> 0
                Surface.ROTATION_90 -> 90
                Surface.ROTATION_180 -> 180
                Surface.ROTATION_270 -> 270
                else -> error("Unsupported display rotation")
            }
            return NativeDisplayObservation(display.displayId, metrics.widthPixels,
                metrics.heightPixels, density, scale, rotation).also { check(it.valid()) }
        }
    }
}
