package com.gabrielsantoslima.r2p.net

import com.gabrielsantoslima.r2p.protocol.v1.ControlEnvelope
import com.gabrielsantoslima.r2p.protocol.v1.DeviceInfo
import com.gabrielsantoslima.r2p.protocol.v1.PairingConfirm
import com.gabrielsantoslima.r2p.protocol.v1.PairingPending
import com.gabrielsantoslima.r2p.protocol.v1.PairingRequest
import com.gabrielsantoslima.r2p.protocol.v1.PairingResult
import com.gabrielsantoslima.r2p.security.Crypto
import com.gabrielsantoslima.r2p.security.DeviceIdentity
import com.gabrielsantoslima.r2p.security.PairingRole
import com.google.protobuf.ByteString
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

/** One pairing exchange bound to a live TLS connection. */
class PairingSession private constructor(
    private val connection: TlsConnection,
    val pending: PairingPending,
    val address: String,
    val port: Int,
    private val clientNonce: ByteArray,
    private val publicKeyDer: ByteArray,
    private val deviceId: String,
) {
    suspend fun confirm(pin: String): PairingResult = withContext(Dispatchers.IO) {
        try {
            val hostNonce = pending.hostNonce.toByteArray()
            val fingerprintBytes = Crypto.fromHex(connection.fingerprintHex)
            val key = Crypto.pairingKey(pin, pending.pairingId, clientNonce, hostNonce)
            val proof = Crypto.pairingProof(
                key = key,
                role = PairingRole.Client,
                clientNonce = clientNonce,
                hostNonce = hostNonce,
                clientPublicKey = publicKeyDer,
                hostCertFingerprint = fingerprintBytes,
                deviceId = deviceId,
            )
            val confirm = PairingConfirm.newBuilder()
                .setPairingId(pending.pairingId)
                .setProof(ByteString.copyFrom(proof))
                .build()
            Framing.write(
                connection.output,
                ControlEnvelope.newBuilder().setPairingConfirm(confirm).build(),
            )

            val envelope = Framing.read(connection.input)
                ?: throw IOException("Host closed the pairing connection")
            if (envelope.hasError()) {
                throw ProtocolException(envelope.error.code, envelope.error.message)
            }
            if (!envelope.hasPairingResult()) {
                throw ProtocolException("unexpected_message", "Expected pairing result")
            }

            val result = envelope.pairingResult
            if (result.approved) {
                if (!Crypto.constantTimeEquals(
                        result.hostCertFingerprint.toByteArray(),
                        fingerprintBytes,
                    )
                ) {
                    throw IOException("Host certificate fingerprint mismatch")
                }
                val expectedHostProof = Crypto.pairingProof(
                    key = key,
                    role = PairingRole.Host,
                    clientNonce = clientNonce,
                    hostNonce = hostNonce,
                    clientPublicKey = publicKeyDer,
                    hostCertFingerprint = fingerprintBytes,
                    deviceId = deviceId,
                )
                if (!Crypto.constantTimeEquals(
                        result.hostProof.toByteArray(),
                        expectedHostProof,
                    )
                ) {
                    throw IOException("Host pairing proof is invalid")
                }
                if (result.hostId.isBlank() || result.hostPublicKey.size() == 0) {
                    throw IOException("Host pairing result is incomplete")
                }
            }
            result
        } finally {
            close()
        }
    }

    fun close() {
        runCatching { connection.socket.close() }
    }

    companion object {
        suspend fun begin(
            address: String,
            port: Int,
            deviceInfo: DeviceInfo,
            identity: DeviceIdentity,
        ): PairingSession = withContext(Dispatchers.IO) {
            val connection = Tls.open(address, port, null)
            try {
                val clientNonce = Crypto.randomBytes(32)
                val publicKeyDer = identity.publicKeyDer
                val request = PairingRequest.newBuilder()
                    .setDevice(deviceInfo)
                    .setPublicKey(ByteString.copyFrom(publicKeyDer))
                    .setClientNonce(ByteString.copyFrom(clientNonce))
                    .build()
                Framing.write(
                    connection.output,
                    ControlEnvelope.newBuilder().setPairingRequest(request).build(),
                )

                val envelope = Framing.read(connection.input)
                    ?: throw IOException("Host closed the pairing connection")
                if (envelope.hasError()) {
                    throw ProtocolException(envelope.error.code, envelope.error.message)
                }
                if (!envelope.hasPairingPending()) {
                    throw ProtocolException("unexpected_message", "Expected pairing pending response")
                }
                PairingSession(
                    connection = connection,
                    pending = envelope.pairingPending,
                    address = address,
                    port = port,
                    clientNonce = clientNonce,
                    publicKeyDer = publicKeyDer,
                    deviceId = deviceInfo.deviceId,
                )
            } catch (error: Exception) {
                runCatching { connection.socket.close() }
                throw error
            }
        }
    }
}
