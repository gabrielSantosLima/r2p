package com.gabrielsantoslima.r2p.ui

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class QrPayloadTest {
    @Test
    fun parsesConnectUriWithEncodedName() {
        val payload = parseQrPayload(
            "r2p://connect?host=192.0.2.10&port=47820&id=host-1&name=r2p%20Host",
        )
        assertEquals("192.0.2.10", payload?.address)
        assertEquals(47820, payload?.port)
        assertEquals("host-1", payload?.hostId)
        assertEquals("r2p Host", payload?.name)
    }

    @Test
    fun parsesPlainAddressAndPort() {
        val payload = parseQrPayload("198.51.100.20:47820")
        assertEquals("198.51.100.20", payload?.address)
        assertEquals(47820, payload?.port)
    }

    @Test
    fun usesDefaultPortWhenMissing() {
        val payload = parseQrPayload("r2p://connect?host=192.0.2.10")
        assertEquals("192.0.2.10", payload?.address)
        assertEquals(47820, payload?.port)
    }

    @Test
    fun rejectsInvalidPayload() {
        assertNull(parseQrPayload(""))
        assertNull(parseQrPayload("not a host"))
        assertNull(parseQrPayload("r2p://connect?port=47820"))
    }
}
