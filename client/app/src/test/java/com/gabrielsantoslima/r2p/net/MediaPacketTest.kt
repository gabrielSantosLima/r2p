package com.gabrielsantoslima.r2p.net

import com.gabrielsantoslima.r2p.security.Crypto
import java.nio.ByteBuffer
import java.nio.ByteOrder
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class MediaPacketTest {
    private fun encodeTestPacket(
        key: ByteArray,
        kind: Int,
        flags: Int,
        sequence: Long,
        timestampUs: Long,
        frameId: Int,
        fragmentIndex: Int,
        fragmentCount: Int,
        plaintext: ByteArray,
    ): ByteArray {
        val ciphertextLength = plaintext.size + 16
        val header = ByteBuffer.allocate(MediaPacket.HEADER_LEN).order(ByteOrder.BIG_ENDIAN)
            .putShort(0x5232)
            .put(1)
            .put(kind.toByte())
            .put(flags.toByte())
            .put(0)
            .putInt(sequence.toInt())
            .putLong(timestampUs)
            .putInt(frameId)
            .putShort(fragmentIndex.toShort())
            .putShort(fragmentCount.toShort())
            .putShort(ciphertextLength.toShort())
            .array()
        val nonce = ByteArray(12)
        nonce[4] = ((sequence ushr 24) and 0xFF).toByte()
        nonce[5] = ((sequence ushr 16) and 0xFF).toByte()
        nonce[6] = ((sequence ushr 8) and 0xFF).toByte()
        nonce[7] = (sequence and 0xFF).toByte()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, nonce))
        cipher.updateAAD(header)
        val ciphertext = cipher.doFinal(plaintext)
        return header + ciphertext
    }

    @Test
    fun keyDerivationMatchesRustVector() {
        val mediaKey = ByteArray(32) { it.toByte() }
        val (videoKey, audioKey) = MediaPacket.deriveKeys(mediaKey)
        assertEquals(
            "062fadfee4819f788cf1a0a441a8ea94cd83a528aca2fdf619d8cd6bb27101e0",
            Crypto.toHex(videoKey),
        )
        assertEquals(
            "24c0e8cc206477cbe8145f51c050578dd58ca34abbfab00fcd9c2f33e3184220",
            Crypto.toHex(audioKey),
        )
    }

    @Test
    fun decryptsValidPacketAndRejectsTampering() {
        val key = ByteArray(32) { (it * 3).toByte() }
        val plaintext = "hello media".toByteArray()
        val packet = encodeTestPacket(
            key = key,
            kind = MediaPacket.KIND_VIDEO,
            flags = MediaPacket.FLAG_KEYFRAME,
            sequence = 7,
            timestampUs = 123_456_789,
            frameId = 42,
            fragmentIndex = 1,
            fragmentCount = 3,
            plaintext = plaintext,
        )

        val decoded = MediaPacket.decrypt(key, packet)
        assertNotNull(decoded)
        val (header, data) = decoded!!
        assertEquals(MediaPacket.KIND_VIDEO, header.kind)
        assertEquals(MediaPacket.FLAG_KEYFRAME, header.flags)
        assertEquals(7L, header.sequence)
        assertEquals(123_456_789L, header.timestampUs)
        assertEquals(42, header.frameId)
        assertEquals(1, header.fragmentIndex)
        assertEquals(3, header.fragmentCount)
        assertArrayEquals(plaintext, data)

        val tampered = packet.copyOf()
        tampered[10] = (tampered[10].toInt() xor 0xFF).toByte()
        assertNull(MediaPacket.decrypt(key, tampered))
        assertNull(MediaPacket.decrypt(ByteArray(32) { 9 }, packet))
    }
}
