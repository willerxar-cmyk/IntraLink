package org.intralink.android

import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

/** One local approval. Stale callbacks may revoke only their own ticket. */
internal class CanvasDeliveryGate {
    class Ticket internal constructor() {
        internal val valid = AtomicBoolean(true)
    }

    private val current = AtomicReference<Ticket?>()

    fun begin(): Ticket = Ticket().also { current.getAndSet(it)?.valid?.set(false) }
    fun isCurrent(ticket: Ticket): Boolean = current.get() === ticket
    fun active(ticket: Ticket): Boolean = isCurrent(ticket) && ticket.valid.get() && isCurrent(ticket)
    fun permits(ticket: Ticket, now: Long, deadline: Long): Boolean =
        now < deadline && active(ticket)

    fun revoke(ticket: Ticket) { ticket.valid.set(false) }
    fun stop() { current.get()?.valid?.set(false) }
}

/** Main-thread-owned, app-local input reducer. No Android system input APIs. */
internal class CanvasInputState {
    private val keys = BooleanArray(256)
    private val buttons = BooleanArray(3)
    private val text = StringBuilder()
    private var ended = false
    var sequence = 0
        private set
    var active = false
        private set
    var x = 32768
        private set
    var y = 32768
        private set
    var clicks = 0
        private set
    var moves = 0
        private set
    var scroll = 0
        private set
    var horizontalScroll = 0
        private set
    var selected = false
        private set

    fun reset() {
        release()
        ended = false
        sequence = 0
        x = 32768
        y = 32768
        text.clear()
        clicks = 0
        moves = 0
        scroll = 0
        horizontalScroll = 0
        selected = false
    }

    fun release() {
        active = false
        keys.fill(false)
        buttons.fill(false)
    }

    fun anyButton(): Boolean = buttons.any { it }
    fun textTail(): String = text.takeLast(40).toString()

    private fun validKey(usage: Int): Boolean =
        usage in 4..49 || usage in 51..69 || usage == 71 ||
            usage in 73..99 || usage in 224..231

    // Mirrors the Rust canonical record shape at the local UI boundary.
    // Character resolution is invoked only for supported app-local keys.
    fun apply(seq: Int, tag: Int, flag: Int, a: Int, b: Int,
              character: (Int, Boolean) -> Int): Boolean {
        if (ended || seq != sequence + 1 || seq <= 0 || flag !in 0..1 ||
            a !in 0..65535 || b !in 0..65535) return false
        if (tag in 1..4 && (flag != 0 || a != 0 || b != 0)) return false
        if (tag in 5..8 && !active) return false
        if ((tag == 5 && flag != 0) || (tag in 6..8 && b != 0)) return false
        when (tag) {
            1 -> { if (active) return false; active = true }
            2 -> { if (!active) return false; release() }
            3 -> Unit
            4 -> { release(); ended = true }
            5 -> { x = a; y = b; moves++ }
            6 -> {
                if (!validKey(a) || keys[a] == (flag == 1)) return false
                keys[a] = flag == 1
                if (flag == 1) type(a, character)
            }
            7 -> {
                if (a !in 1..3 || buttons[a-1] == (flag == 1)) return false
                buttons[a-1] = flag == 1
                if (flag == 1) {
                    clicks++
                    if (a == 1) selected = !selected
                }
            }
            8 -> {
                val steps = a.toShort().toInt()
                if (steps == 0 || steps !in -8..8) return false
                if (flag == 0) scroll = (scroll + steps).coerceIn(-1000, 1000)
                else horizontalScroll = (horizontalScroll + steps).coerceIn(-1000, 1000)
            }
            else -> return false
        }
        sequence = seq
        return true
    }

    private fun type(usage: Int, character: (Int, Boolean) -> Int) {
        if (keys[224] || keys[226] || keys[227] || keys[228] || keys[230] || keys[231]) return
        if (usage == 42) {
            if (text.isNotEmpty()) text.deleteCharAt(text.length - 1)
            return
        }
        val char = character(usage, keys[225] || keys[229])
        if (char in 32..126 && text.length < 128) text.append(char.toChar())
    }

    data class Snapshot(val sequence: Int, val active: Boolean, val x: Int, val y: Int,
        val moves: Int, val clicks: Int, val scroll: Int, val horizontalScroll: Int,
        val text: String, val held: Boolean)

    fun snapshot() = Snapshot(sequence, active, x, y, moves, clicks, scroll,
        horizontalScroll, text.toString(), keys.any { it } || anyButton())
}
