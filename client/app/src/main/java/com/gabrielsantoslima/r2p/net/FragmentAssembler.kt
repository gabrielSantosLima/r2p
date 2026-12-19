package com.gabrielsantoslima.r2p.net

import java.io.ByteArrayOutputStream

/** Reassembles plaintext fragments of one media frame by frame id. */
class FragmentAssembler(
    private val maxPending: Int = 32,
    private val maxAgeMs: Long = 750L,
) {
    private class Pending(
        val fragments: Array<ByteArray?>,
        var received: Int,
        val createdAtMs: Long,
    )

    private val pending = HashMap<Int, Pending>()

    fun add(
        header: MediaHeader,
        plaintext: ByteArray,
        nowMs: Long = System.currentTimeMillis(),
    ): ByteArray? {
        if (header.fragmentCount <= 0 || header.fragmentIndex >= header.fragmentCount) return null
        if (header.fragmentCount == 1) return plaintext

        cleanup(nowMs)
        var entry = pending[header.frameId]
        if (entry == null || entry.fragments.size != header.fragmentCount) {
            entry = Pending(
                fragments = arrayOfNulls(header.fragmentCount),
                received = 0,
                createdAtMs = nowMs,
            )
            pending[header.frameId] = entry
        }
        if (entry.fragments[header.fragmentIndex] == null) {
            entry.fragments[header.fragmentIndex] = plaintext
            entry.received += 1
        }
        if (entry.received == header.fragmentCount) {
            pending.remove(header.frameId)
            val output = ByteArrayOutputStream()
            for (fragment in entry.fragments) {
                output.write(fragment ?: return null)
            }
            return output.toByteArray()
        }
        return null
    }

    fun clear() {
        pending.clear()
    }

    private fun cleanup(nowMs: Long) {
        val iterator = pending.entries.iterator()
        while (iterator.hasNext()) {
            if (nowMs - iterator.next().value.createdAtMs > maxAgeMs) {
                iterator.remove()
            }
        }
        while (pending.size > maxPending) {
            val oldest = pending.entries.minByOrNull { it.value.createdAtMs }?.key ?: break
            pending.remove(oldest)
        }
    }
}
