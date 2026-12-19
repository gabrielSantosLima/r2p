package com.gabrielsantoslima.r2p.net

import com.gabrielsantoslima.r2p.protocol.v1.ControlEnvelope
import com.gabrielsantoslima.r2p.protocol.v1.Heartbeat
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.DataOutputStream
import java.io.IOException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

class FramingTest {
    @Test
    fun roundTripsEnvelope() {
        val envelope = ControlEnvelope.newBuilder()
            .setHeartbeat(
                Heartbeat.newBuilder().setSequence(42).setClientTimeMs(1234),
            )
            .build()
        val output = ByteArrayOutputStream()

        Framing.write(output, envelope)
        val decoded = Framing.read(ByteArrayInputStream(output.toByteArray()))

        assertEquals(envelope, decoded)
    }

    @Test
    fun emptyStreamReturnsNull() {
        assertNull(Framing.read(ByteArrayInputStream(ByteArray(0))))
    }

    @Test
    fun oversizedFrameIsRejected() {
        val output = ByteArrayOutputStream()
        DataOutputStream(output).writeInt(Framing.MAX_FRAME_LEN + 1)

        assertThrows(IOException::class.java) {
            Framing.read(ByteArrayInputStream(output.toByteArray()))
        }
    }
}
