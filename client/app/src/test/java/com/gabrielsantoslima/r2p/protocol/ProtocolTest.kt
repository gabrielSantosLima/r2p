package com.gabrielsantoslima.r2p.protocol

import com.gabrielsantoslima.r2p.protocol.v1.Capabilities
import com.gabrielsantoslima.r2p.protocol.v1.ClientHello
import com.gabrielsantoslima.r2p.protocol.v1.DeviceInfo
import com.gabrielsantoslima.r2p.protocol.v1.InputMessage
import com.gabrielsantoslima.r2p.protocol.v1.MouseMove
import com.gabrielsantoslima.r2p.protocol.v1.ProtocolVersion
import com.google.protobuf.ByteString
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ProtocolTest {
    @Test
    fun clientHelloRoundTrips() {
        val hello = ClientHello.newBuilder()
            .setDevice(
                DeviceInfo.newBuilder()
                    .setDeviceId("client-1")
                    .setDisplayName("Phone")
                    .setPlatform("android")
                    .setAppVersion("0.1.0")
                    .setProtocolVersion(
                        ProtocolVersion.newBuilder().setMajor(1).setMinor(0).setPatch(0),
                    ),
            )
            .setCapabilities(
                Capabilities.newBuilder()
                    .setScreenStream(true)
                    .setAudioStream(true)
                    .setGamepad(true)
                    .setMaxGamepadSlots(4)
                    .addVideoCodecs("h264")
                    .addAudioCodecs("opus"),
            )
            .setClientNonce(ByteString.copyFromUtf8("nonce"))
            .build()

        val decoded = ClientHello.parseFrom(hello.toByteArray())

        assertEquals(hello, decoded)
    }

    @Test
    fun inputMessageRoundTrips() {
        val message = InputMessage.newBuilder()
            .setSequence(7)
            .setMouseMove(MouseMove.newBuilder().setDeltaX(12.5f).setDeltaY(-3.25f))
            .build()

        val bytes = message.toByteArray()
        val decoded = InputMessage.parseFrom(bytes)

        assertEquals(message, decoded)
        assertTrue(decoded.hasMouseMove())
        assertEquals(7, decoded.sequence)
    }
}
