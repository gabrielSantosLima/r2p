package com.gabrielsantoslima.r2p.net

import com.gabrielsantoslima.r2p.protocol.v1.ControlEnvelope
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.EOFException
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream

/** 4-byte big-endian length-prefixed ControlEnvelope framing. */
object Framing {
    const val MAX_FRAME_LEN = 1024 * 1024

    fun write(output: OutputStream, envelope: ControlEnvelope) {
        val payload = envelope.toByteArray()
        if (payload.isEmpty() || payload.size > MAX_FRAME_LEN) {
            throw IOException("Invalid frame size ${payload.size}")
        }
        val data = DataOutputStream(output)
        data.writeInt(payload.size)
        data.write(payload)
        data.flush()
    }

    fun read(input: InputStream): ControlEnvelope? {
        val data = DataInputStream(input)
        val length = try {
            data.readInt()
        } catch (_: EOFException) {
            return null
        }
        if (length <= 0 || length > MAX_FRAME_LEN) {
            throw IOException("Invalid frame length $length")
        }
        val payload = ByteArray(length)
        data.readFully(payload)
        return ControlEnvelope.parseFrom(payload)
    }
}
