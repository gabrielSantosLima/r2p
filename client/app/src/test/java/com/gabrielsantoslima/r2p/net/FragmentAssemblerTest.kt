package com.gabrielsantoslima.r2p.net

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertNull
import org.junit.Test

class FragmentAssemblerTest {
    private fun header(index: Int, count: Int, frameId: Int = 7) = MediaHeader(
        kind = MediaPacket.KIND_VIDEO,
        flags = MediaPacket.FLAG_KEYFRAME,
        sequence = index.toLong() + 1,
        timestampUs = 100,
        frameId = frameId,
        fragmentIndex = index,
        fragmentCount = count,
        payloadLen = 4,
    )

    @Test
    fun reassemblesOutOfOrderFragments() {
        val assembler = FragmentAssembler()
        assertNull(assembler.add(header(2, 3), "ccc".toByteArray(), 1000))
        assertNull(assembler.add(header(0, 3), "aaa".toByteArray(), 1000))
        assertNull(assembler.add(header(2, 3), "ccc".toByteArray(), 1001))
        val frame = assembler.add(header(1, 3), "bbb".toByteArray(), 1001)

        assertArrayEquals("aaabbbccc".toByteArray(), frame)
    }

    @Test
    fun singleFragmentReturnsImmediately() {
        val assembler = FragmentAssembler()
        assertArrayEquals("single".toByteArray(), assembler.add(header(0, 1), "single".toByteArray(), 1000))
    }

    @Test
    fun stalePartialFrameIsDropped() {
        val assembler = FragmentAssembler(maxAgeMs = 500)
        assertNull(assembler.add(header(0, 2), "aa".toByteArray(), 1000))
        assertNull(assembler.add(header(1, 2), "bb".toByteArray(), 1600))
        assertNull(assembler.add(header(0, 2, frameId = 8), "cc".toByteArray(), 1600))
        assertArrayEquals(
            "ccdd".toByteArray(),
            assembler.add(header(1, 2, frameId = 8), "dd".toByteArray(), 1600),
        )
    }
}
