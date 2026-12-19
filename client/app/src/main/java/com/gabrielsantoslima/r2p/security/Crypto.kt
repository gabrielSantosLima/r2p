package com.gabrielsantoslima.r2p.security

import java.security.MessageDigest
import java.security.SecureRandom
import java.util.Base64
import java.util.Locale
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

enum class PairingRole {
    Client,
    Host,
}

/** Protocol cryptography shared by pairing and session authentication. */
object Crypto {
    const val PAIRING_PBKDF2_ROUNDS = 100_000

    private const val LABEL_CLIENT_PROOF = "r2p-pair-client-v1"
    private const val LABEL_HOST_PROOF = "r2p-pair-host-v1"
    private const val LABEL_AUTH = "r2p-auth-v1"
    private const val HMAC_ALGORITHM = "HmacSHA256"

    fun sha256(data: ByteArray): ByteArray =
        MessageDigest.getInstance("SHA-256").digest(data)

    fun sha256Hex(data: ByteArray): String = toHex(sha256(data))

    fun hmacSha256(key: ByteArray, data: ByteArray): ByteArray {
        val mac = Mac.getInstance(HMAC_ALGORITHM)
        mac.init(SecretKeySpec(key, HMAC_ALGORITHM))
        return mac.doFinal(data)
    }

    fun pbkdf2HmacSha256(
        password: ByteArray,
        salt: ByteArray,
        iterations: Int,
        keyLength: Int,
    ): ByteArray {
        val mac = Mac.getInstance(HMAC_ALGORITHM)
        mac.init(SecretKeySpec(password, HMAC_ALGORITHM))
        val hashLength = 32
        val blocks = (keyLength + hashLength - 1) / hashLength
        val output = ByteArray(blocks * hashLength)

        for (block in 1..blocks) {
            mac.reset()
            mac.update(salt)
            mac.update(
                byteArrayOf(
                    (block ushr 24).toByte(),
                    (block ushr 16).toByte(),
                    (block ushr 8).toByte(),
                    block.toByte(),
                ),
            )
            var u = mac.doFinal()
            val t = u.copyOf()
            for (iteration in 1 until iterations) {
                u = mac.doFinal(u)
                for (index in t.indices) {
                    t[index] = (t[index].toInt() xor u[index].toInt()).toByte()
                }
            }
            System.arraycopy(t, 0, output, (block - 1) * hashLength, hashLength)
        }
        return output.copyOf(keyLength)
    }

    fun pairingKey(
        pin: String,
        pairingId: String,
        clientNonce: ByteArray,
        hostNonce: ByteArray,
    ): ByteArray {
        val salt = pairingId.toByteArray(Charsets.UTF_8) + clientNonce + hostNonce
        return pbkdf2HmacSha256(
            password = pin.toByteArray(Charsets.UTF_8),
            salt = salt,
            iterations = PAIRING_PBKDF2_ROUNDS,
            keyLength = 32,
        )
    }

    fun pairingProof(
        key: ByteArray,
        role: PairingRole,
        clientNonce: ByteArray,
        hostNonce: ByteArray,
        clientPublicKey: ByteArray,
        hostCertFingerprint: ByteArray,
        deviceId: String,
    ): ByteArray {
        val label = when (role) {
            PairingRole.Client -> LABEL_CLIENT_PROOF
            PairingRole.Host -> LABEL_HOST_PROOF
        }
        val data = label.toByteArray(Charsets.UTF_8) +
            clientNonce +
            hostNonce +
            clientPublicKey +
            hostCertFingerprint +
            deviceId.toByteArray(Charsets.UTF_8)
        return hmacSha256(key, data)
    }

    fun authTranscript(
        hostId: String,
        deviceId: String,
        hostNonce: ByteArray,
        clientNonce: ByteArray,
        authNonce: ByteArray,
    ): ByteArray =
        LABEL_AUTH.toByteArray(Charsets.UTF_8) +
            hostId.toByteArray(Charsets.UTF_8) +
            deviceId.toByteArray(Charsets.UTF_8) +
            hostNonce +
            clientNonce +
            authNonce

    fun constantTimeEquals(left: ByteArray, right: ByteArray): Boolean {
        if (left.size != right.size) return false
        var diff = 0
        for (index in left.indices) {
            diff = diff or (left[index].toInt() xor right[index].toInt())
        }
        return diff == 0
    }

    fun randomBytes(length: Int): ByteArray {
        val bytes = ByteArray(length)
        SecureRandom().nextBytes(bytes)
        return bytes
    }

    fun toHex(bytes: ByteArray): String =
        bytes.joinToString("") { String.format(Locale.ROOT, "%02x", it.toInt() and 0xFF) }

    fun fromHex(hex: String): ByteArray {
        require(hex.length % 2 == 0) { "Hex string must have an even length" }
        return ByteArray(hex.length / 2) { index ->
            hex.substring(index * 2, index * 2 + 2).toInt(16).toByte()
        }
    }

    fun encodeBase64(bytes: ByteArray): String = Base64.getEncoder().encodeToString(bytes)

    fun decodeBase64(text: String): ByteArray = Base64.getDecoder().decode(text)
}
