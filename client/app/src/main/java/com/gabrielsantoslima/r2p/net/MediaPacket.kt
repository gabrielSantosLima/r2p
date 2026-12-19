package com.gabrielsantoslima.r2p.net

import com.gabrielsantoslima.r2p.security.Crypto
import java.nio.ByteBuffer
import java.nio.ByteOrder
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

data class MediaHeader(
    val kind: Int,
    val flags: Int,
    val sequence: Long,
    val timestampUs: Long,
    val frameId: Int,
    val fragmentIndex: Int,
    val fragmentCount: Int,
    val payloadLen: Int,
) {
    val isKeyframe: Boolean get() = (flags and MediaPacket.FLAG_KEYFRAME) != 0
    val isAudioConfig: Boolean get() = (flags and MediaPacket.FLAG_AUDIO_CONFIG) != 0
}

/** UDP media packet parsing, AES-256-GCM decryption and key derivation. */
object MediaPacket {
    const val HEADER_LEN = 28
    const val KIND_VIDEO = 1
    const val KIND_AUDIO = 2
    const val FLAG_KEYFRAME = 1
    const val FLAG_AUDIO_CONFIG = 2
    private const val MAGIC = 0x5232
    private const val VERSION = 1

    fun deriveKeys(mediaKey: ByteArray): Pair<ByteArray, ByteArray> {
        val video = Crypto.hmacSha256(mediaKey, "r2p-media-video-v1".toByteArray(Charsets.UTF_8))
        val audio = Crypto.hmacSha256(mediaKey, "r2p-media-audio-v1".toByteArray(Charsets.UTF_8))
        return video to audio
    }

    fun parseHeader(data: ByteArray, length: Int = data.size): MediaHeader? {
        if (length < HEADER_LEN) return null
        val buffer = ByteBuffer.wrap(data, 0, length).order(ByteOrder.BIG_ENDIAN)
        val magic = buffer.short.toInt() and 0xFFFF
        if (magic != MAGIC) return null
        val version = buffer.get().toInt() and 0xFF
        if (version != VERSION) return null
        val kind = buffer.get().toInt() and 0xFF
        val flags = buffer.get().toInt() and 0xFF
        buffer.get() // reserved
        val sequence = buffer.int.toLong() and 0xFFFFFFFFL
        val timestampUs = buffer.long
        val frameId = buffer.int
        val fragmentIndex = buffer.short.toInt() and 0xFFFF
        val fragmentCount = buffer.short.toInt() and 0xFFFF
        val payloadLen = buffer.short.toInt() and 0xFFFF
        return MediaHeader(
            kind = kind,
            flags = flags,
            sequence = sequence,
            timestampUs = timestampUs,
            frameId = frameId,
            fragmentIndex = fragmentIndex,
            fragmentCount = fragmentCount,
            payloadLen = payloadLen,
        )
    }

    fun decrypt(
        key: ByteArray,
        packet: ByteArray,
        length: Int = packet.size,
    ): Pair<MediaHeader, ByteArray>? {
        val header = parseHeader(packet, length) ?: return null
        if (header.payloadLen < 16 || HEADER_LEN + header.payloadLen > length) return null
        val nonce = ByteArray(12)
        nonce[4] = ((header.sequence ushr 24) and 0xFF).toByte()
        nonce[5] = ((header.sequence ushr 16) and 0xFF).toByte()
        nonce[6] = ((header.sequence ushr 8) and 0xFF).toByte()
        nonce[7] = (header.sequence and 0xFF).toByte()
        return try {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(
                Cipher.DECRYPT_MODE,
                SecretKeySpec(key, "AES"),
                GCMParameterSpec(128, nonce),
            )
            cipher.updateAAD(packet, 0, HEADER_LEN)
            val plaintext = cipher.doFinal(packet, HEADER_LEN, header.payloadLen)
            header to plaintext
        } catch (_: Exception) {
            null
        }
    }
}
