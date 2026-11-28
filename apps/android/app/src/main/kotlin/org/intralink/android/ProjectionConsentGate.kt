package org.intralink.android

import java.util.concurrent.atomic.AtomicInteger

/**
 * One Activity owns one outstanding OS screen-consent attempt. Process-wide
 * request codes are never recycled, including across Activity recreation.
 * The Activity still owns the password, OS token and final foreground checks.
 */
internal class ProjectionConsentGate {
    enum class Decision { IGNORE, DENY, ACCEPT }

    private var pending: Int? = null
    private var startedAt = 0L
    private var approved = false

    fun isAsking(): Boolean = pending != null

    fun begin(now: Long): Int? {
        if (now < 0L || pending != null || approved) return null
        val code = next.getAndUpdate { value -> if (value <= LAST) value + 1 else value }
        if (code > LAST) return null
        pending = code
        startedAt = now
        return code
    }

    private fun fresh(now: Long): Boolean =
        now >= startedAt && now - startedAt < TIMEOUT_MS

    fun resolve(code: Int, success: Boolean, now: Long): Decision {
        if (pending != code) return Decision.IGNORE
        pending = null
        if (!success || !fresh(now)) {
            clear()
            return Decision.DENY
        }
        approved = true
        return Decision.ACCEPT
    }

    fun permitsStart(now: Long): Boolean = approved && fresh(now)

    fun clear() {
        pending = null
        approved = false
        startedAt = 0L
    }

    companion object {
        const val TIMEOUT_MS = 60_000L
        // Separate from the notification request code; stay within 16 bits.
        private const val FIRST = 0x4000
        private const val LAST = 0x7fff
        private val next = AtomicInteger(FIRST)
    }
}
