package org.intralink.android

import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.KeyCharacterMap
import android.view.KeyEvent
import android.view.View
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/** Actual local application input target. No OS injection, IME or other-app access. */
internal class InputCanvas(context: Context) : View(context) {
    private val main = Handler(Looper.getMainLooper())
    private val approval = CanvasDeliveryGate()
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val arrow = Path()
    private val keyboard = KeyCharacterMap.load(KeyCharacterMap.VIRTUAL_KEYBOARD)
    private val state = CanvasInputState()
    private val character: (Int, Boolean) -> Int = ::resolveCharacter

    /** The JNI callback object belongs to exactly one local approval. */
    inner class ApprovedTarget internal constructor(
        private val ticket: CanvasDeliveryGate.Ticket,
        private val onListening: () -> Unit,
        private val onSharedFinished: (Boolean) -> Unit
    ) {
        private val listening = AtomicBoolean(false)

        /** Called by JNI only after the exact locally approved endpoint binds. */
        fun markListening(): Boolean {
            if (!approval.active(ticket) || !listening.compareAndSet(false, true)) return false
            if (!main.post {
                if (approval.active(ticket)) onListening()
            }) {
                approval.revoke(ticket)
                return false
            }
            return approval.active(ticket)
        }

        fun isListening(): Boolean = listening.get() && approval.active(ticket)

        /** Safe from the independent JNI worker or the local owner. */
        fun revokeSharedCanvas() {
            approval.revoke(ticket)
            main.post { releaseIfCurrent(ticket) }
        }

        fun finishSharedCanvas(success: Boolean) {
            revokeSharedCanvas()
            onSharedFinished(success)
        }

        fun acceptRecord(seq: Int, tag: Int, flag: Int, a: Int, b: Int): Boolean =
            deliver(ticket, seq, tag, flag, a, b)
    }

    /** Called on the Activity main thread after separate local approval. */
    fun begin(onSharedFinished: (Boolean) -> Unit = {},
              onListening: () -> Unit = {}): ApprovedTarget {
        val ticket = approval.begin()
        state.reset()
        invalidate()
        return ApprovedTarget(ticket, onListening, onSharedFinished)
    }

    fun stop() {
        approval.stop()
        state.release()
        invalidate()
    }

    override fun onWindowFocusChanged(hasWindowFocus: Boolean) {
        super.onWindowFocusChanged(hasWindowFocus)
        if (!hasWindowFocus) stop()
    }

    override fun onDetachedFromWindow() {
        stop()
        super.onDetachedFromWindow()
    }

    private fun releaseIfCurrent(ticket: CanvasDeliveryGate.Ticket) {
        if (approval.isCurrent(ticket)) {
            state.release()
            invalidate()
        }
    }

    /** No expired or stale queued event can start applying to a later lease. */
    private fun deliver(ticket: CanvasDeliveryGate.Ticket,
                        seq: Int, tag: Int, flag: Int, a: Int, b: Int): Boolean {
        if (!approval.active(ticket) || Looper.myLooper() == Looper.getMainLooper()) return false
        val deadline = SystemClock.elapsedRealtime() + 220
        val completed = CountDownLatch(1)
        val result = AtomicBoolean(false)
        if (!main.post {
            try {
                val accepted = approval.permits(ticket, SystemClock.elapsedRealtime(), deadline) &&
                    isAttachedToWindow && isShown && hasWindowFocus() &&
                    state.apply(seq, tag, flag, a, b, character)
                if (accepted && approval.permits(ticket, SystemClock.elapsedRealtime(), deadline)) {
                    if (tag == 4) approval.revoke(ticket)
                    if (tag != 3) invalidate() // Heartbeat has no visible effect.
                    result.set(true)
                } else {
                    approval.revoke(ticket)
                    releaseIfCurrent(ticket)
                }
            } catch (_: Exception) {
                approval.revoke(ticket)
                releaseIfCurrent(ticket)
            } finally { completed.countDown() }
        }) {
            approval.revoke(ticket)
            return false
        }
        val done = try { completed.await(250, TimeUnit.MILLISECONDS) }
        catch (_: InterruptedException) { Thread.currentThread().interrupt(); false }
        val accepted = done && result.get() && approval.isCurrent(ticket) &&
            (tag == 4 || approval.active(ticket))
        if (!accepted) {
            approval.revoke(ticket)
            main.post { releaseIfCurrent(ticket) }
        }
        return accepted
    }

    /** Explicit physical-key subset translated to local app text only. */
    private fun resolveCharacter(usage: Int, shifted: Boolean): Int {
        val code = when (usage) {
            in 4..29 -> KeyEvent.KEYCODE_A + usage - 4
            in 30..38 -> KeyEvent.KEYCODE_1 + usage - 30
            39 -> KeyEvent.KEYCODE_0
            44 -> KeyEvent.KEYCODE_SPACE
            45 -> KeyEvent.KEYCODE_MINUS
            46 -> KeyEvent.KEYCODE_EQUALS
            47 -> KeyEvent.KEYCODE_LEFT_BRACKET
            48 -> KeyEvent.KEYCODE_RIGHT_BRACKET
            49 -> KeyEvent.KEYCODE_BACKSLASH
            51 -> KeyEvent.KEYCODE_SEMICOLON
            52 -> KeyEvent.KEYCODE_APOSTROPHE
            53 -> KeyEvent.KEYCODE_GRAVE
            54 -> KeyEvent.KEYCODE_COMMA
            55 -> KeyEvent.KEYCODE_PERIOD
            56 -> KeyEvent.KEYCODE_SLASH
            else -> return 0
        }
        val meta = if (shifted) KeyEvent.META_SHIFT_ON else 0
        return keyboard.get(code, meta)
    }

    /** Instrumentation can inspect only the generated local canvas state. */
    fun snapshot() = state.snapshot()

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        canvas.drawColor(Color.rgb(18, 32, 48))
        val unit = resources.displayMetrics.density
        paint.style = Paint.Style.FILL
        paint.color = if (state.selected) Color.rgb(38, 143, 121) else Color.rgb(49, 76, 101)
        val margin = 24 * unit
        canvas.drawRoundRect(margin, margin, (width-margin).coerceAtLeast(margin),
            (height-margin).coerceAtLeast(margin), 16*unit,16*unit,paint)
        paint.color = Color.WHITE
        paint.textSize = 18*unit
        canvas.drawText(context.getString(if (state.active) R.string.input_active else R.string.input_inactive), margin*2, margin*2, paint)
        paint.textSize = 16*unit
        canvas.drawText(context.getString(R.string.input_counts, state.moves, state.clicks, state.scroll, state.horizontalScroll), margin*2, margin*3.5f, paint)
        canvas.drawText(context.getString(R.string.input_text), margin*2, margin*5, paint)
        canvas.drawText(state.textTail(), margin*2, margin*6.5f, paint)
        if (!state.active) return
        // Cursor lives on the CLIENT's actual input canvas. Hotspot is exact;
        // scale only visual size, not normalized coordinates.
        val px = state.x.toFloat() / 65535f * (width-1).coerceAtLeast(0)
        val py = state.y.toFloat() / 65535f * (height-1).coerceAtLeast(0)
        val s = 1.2f * unit
        // Keep the hotspot at the true edge coordinate, but turn the glyph
        // inward at edges so the local owner never loses sight of the cursor.
        val sx = if (px+24*s >= width) -s else s
        val sy = if (py+30*s >= height) -s else s
        arrow.reset()
        arrow.moveTo(px, py)
        arrow.lineTo(px, py+24*sy)
        arrow.lineTo(px+6*sx, py+18*sy)
        arrow.lineTo(px+11*sx, py+28*sy)
        arrow.lineTo(px+16*sx, py+26*sy)
        arrow.lineTo(px+11*sx, py+16*sy)
        arrow.lineTo(px+22*sx, py+16*sy)
        arrow.close()
        paint.color = Color.BLACK
        paint.style = Paint.Style.STROKE
        paint.strokeWidth = 3*unit
        canvas.drawPath(arrow,paint)
        paint.style = Paint.Style.FILL
        paint.color = if (state.anyButton()) Color.rgb(104,216,191) else Color.WHITE
        canvas.drawPath(arrow,paint)
    }
}
