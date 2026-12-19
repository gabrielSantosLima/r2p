package com.gabrielsantoslima.r2p.security

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CryptoTest {
    private val clientNonce = Crypto.fromHex(
        "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
    )
    private val hostNonce = Crypto.fromHex(
        "202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f",
    )
    private val authNonce = Crypto.fromHex(
        "404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f",
    )
    private val fingerprint = Crypto.fromHex(
        "a0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebf",
    )
    private val clientPublicKey = "r2p-client-public-key".toByteArray(Charsets.UTF_8)

    @Test
    fun pairingKeyMatchesRustVector() {
        val key = Crypto.pairingKey("482913", "pair-1", clientNonce, hostNonce)
        assertEquals(
            "441517ec509902e44a763bef64bf47cd2276b1260be5c7ce34365f5f4adf2482",
            Crypto.toHex(key),
        )
    }

    @Test
    fun clientProofMatchesRustVector() {
        val key = Crypto.pairingKey("482913", "pair-1", clientNonce, hostNonce)
        val proof = Crypto.pairingProof(
            key = key,
            role = PairingRole.Client,
            clientNonce = clientNonce,
            hostNonce = hostNonce,
            clientPublicKey = clientPublicKey,
            hostCertFingerprint = fingerprint,
            deviceId = "device-1",
        )
        assertEquals(
            "08daeb6fe11cfd7c4cf295ef84dd4d5c53b59ca9fe8e4b68c4161c6fcbc8fa14",
            Crypto.toHex(proof),
        )
    }

    @Test
    fun hostProofMatchesRustVector() {
        val key = Crypto.pairingKey("482913", "pair-1", clientNonce, hostNonce)
        val proof = Crypto.pairingProof(
            key = key,
            role = PairingRole.Host,
            clientNonce = clientNonce,
            hostNonce = hostNonce,
            clientPublicKey = clientPublicKey,
            hostCertFingerprint = fingerprint,
            deviceId = "device-1",
        )
        assertEquals(
            "91563b1d7ca66d2c7b79590068df070288d8a8a6578acb5af361f2193d644739",
            Crypto.toHex(proof),
        )
    }

    @Test
    fun authTranscriptMatchesRustVector() {
        val transcript = Crypto.authTranscript(
            hostId = "host-1",
            deviceId = "device-1",
            hostNonce = hostNonce,
            clientNonce = clientNonce,
            authNonce = authNonce,
        )
        assertEquals(
            "362835cecd8eaa22c1a9c52000640242949967e94d95e19497e3ca89c18dab1c",
            Crypto.sha256Hex(transcript),
        )
    }

    @Test
    fun wrongPinChangesProof() {
        val goodKey = Crypto.pairingKey("482913", "pair-1", clientNonce, hostNonce)
        val badKey = Crypto.pairingKey("482914", "pair-1", clientNonce, hostNonce)
        val good = Crypto.pairingProof(
            goodKey,
            PairingRole.Client,
            clientNonce,
            hostNonce,
            clientPublicKey,
            fingerprint,
            "device-1",
        )
        val bad = Crypto.pairingProof(
            badKey,
            PairingRole.Client,
            clientNonce,
            hostNonce,
            clientPublicKey,
            fingerprint,
            "device-1",
        )
        assertFalse(Crypto.constantTimeEquals(good, bad))
    }

    @Test
    fun hexAndBase64RoundTrip() {
        val bytes = ByteArray(32) { it.toByte() }
        assertArrayEquals(bytes, Crypto.fromHex(Crypto.toHex(bytes)))
        assertArrayEquals(bytes, Crypto.decodeBase64(Crypto.encodeBase64(bytes)))
        assertTrue(Crypto.constantTimeEquals(bytes, bytes.copyOf()))
    }
}
