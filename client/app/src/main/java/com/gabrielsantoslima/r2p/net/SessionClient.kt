package com.gabrielsantoslima.r2p.net

import android.os.SystemClock
import com.gabrielsantoslima.r2p.data.TrustedHost
import com.gabrielsantoslima.r2p.protocol.v1.AuthResponse
import com.gabrielsantoslima.r2p.protocol.v1.Capabilities
import com.gabrielsantoslima.r2p.protocol.v1.ClientHello
import com.gabrielsantoslima.r2p.protocol.v1.ControlEnvelope
import com.gabrielsantoslima.r2p.protocol.v1.DeviceInfo
import com.gabrielsantoslima.r2p.protocol.v1.Heartbeat
import com.gabrielsantoslima.r2p.protocol.v1.SessionState
import com.gabrielsantoslima.r2p.security.Crypto
import com.gabrielsantoslima.r2p.security.DeviceIdentity
import com.google.protobuf.ByteString
import java.io.IOException
import java.net.SocketTimeoutException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

enum class SessionEnd {
    Manual,
    Revoked,
    Kicked,
    NotPaired,
    ConnectionLost,
    Timeout,
}

/** Live authenticated session on the TLS/TCP control channel. */
class SessionConnection private constructor(
    private val connection: TlsConnection,
    val initialState: SessionState,
    private val heartbeatIntervalMs: Long,
) {
    @Volatile
    private var cancelled = false

    fun cancel() {
        cancelled = true
        runCatching { connection.socket.close() }
    }

    fun runLoop(
        onState: (SessionState) -> Unit,
        onLatency: (Long) -> Unit,
    ): SessionEnd {
        val interval = heartbeatIntervalMs.coerceIn(500L, 5_000L)
        connection.socket.soTimeout = interval.toInt()
        var sequence = 0L
        val sentAt = HashMap<Long, Long>()
        var lastReceived = SystemClock.elapsedRealtime()

        try {
            while (!cancelled) {
                try {
                    val envelope = Framing.read(connection.input)
                        ?: return if (cancelled) SessionEnd.Manual else SessionEnd.ConnectionLost
                    lastReceived = SystemClock.elapsedRealtime()
                    when {
                        envelope.hasSessionState() -> onState(envelope.sessionState)
                        envelope.hasHeartbeatAck() -> {
                            val sent = sentAt.remove(envelope.heartbeatAck.sequence)
                            if (sent != null) {
                                onLatency((SystemClock.elapsedRealtime() - sent).coerceAtLeast(0L))
                            }
                        }
                        envelope.hasDisconnectNotice() -> return when (envelope.disconnectNotice.reason) {
                            "revoked" -> SessionEnd.Revoked
                            "kicked" -> SessionEnd.Kicked
                            "timeout" -> SessionEnd.Timeout
                            else -> SessionEnd.ConnectionLost
                        }
                        envelope.hasError() -> return if (envelope.error.code == "not_paired") {
                            SessionEnd.NotPaired
                        } else {
                            SessionEnd.ConnectionLost
                        }
                    }
                } catch (_: SocketTimeoutException) {
                    if (SystemClock.elapsedRealtime() - lastReceived > interval * 4) {
                        return SessionEnd.Timeout
                    }
                    sequence += 1
                    sentAt[sequence] = SystemClock.elapsedRealtime()
                    if (sentAt.size > 8) {
                        sentAt.keys.minOrNull()?.let(sentAt::remove)
                    }
                    val heartbeat = Heartbeat.newBuilder()
                        .setSequence(sequence)
                        .setClientTimeMs(System.currentTimeMillis())
                        .build()
                    Framing.write(
                        connection.output,
                        ControlEnvelope.newBuilder().setHeartbeat(heartbeat).build(),
                    )
                }
            }
            return SessionEnd.Manual
        } catch (_: IOException) {
            return if (cancelled) SessionEnd.Manual else SessionEnd.ConnectionLost
        } finally {
            runCatching { connection.socket.close() }
        }
    }

    companion object {
        suspend fun open(
            trusted: TrustedHost,
            deviceInfo: DeviceInfo,
            identity: DeviceIdentity,
        ): SessionConnection = withContext(Dispatchers.IO) {
            val connection = Tls.open(
                host = trusted.address,
                port = trusted.port,
                expectedFingerprintHex = trusted.certFingerprintHex,
            )
            try {
                val clientNonce = Crypto.randomBytes(32)
                val hello = ClientHello.newBuilder()
                    .setDevice(deviceInfo)
                    .setCapabilities(Capabilities.newBuilder().build())
                    .setClientNonce(ByteString.copyFrom(clientNonce))
                    .build()
                Framing.write(
                    connection.output,
                    ControlEnvelope.newBuilder().setClientHello(hello).build(),
                )

                val hostHello = readExpected(connection, "HostHello").hostHello
                if (hostHello.hostId != trusted.hostId) {
                    throw ProtocolException(
                        "host_mismatch",
                        "Host identity does not match the trusted host",
                    )
                }
                val challenge = readExpected(connection, "AuthChallenge").authChallenge
                val transcript = Crypto.authTranscript(
                    hostId = hostHello.hostId,
                    deviceId = deviceInfo.deviceId,
                    hostNonce = hostHello.hostNonce.toByteArray(),
                    clientNonce = clientNonce,
                    authNonce = challenge.nonce.toByteArray(),
                )
                val signature = identity.sign(transcript)
                val authResponse = AuthResponse.newBuilder()
                    .setSignature(ByteString.copyFrom(signature))
                    .build()
                Framing.write(
                    connection.output,
                    ControlEnvelope.newBuilder().setAuthResponse(authResponse).build(),
                )

                val initialState = readExpected(connection, "SessionState").sessionState
                SessionConnection(
                    connection = connection,
                    initialState = initialState,
                    heartbeatIntervalMs = hostHello.heartbeatIntervalMs.toLong(),
                )
            } catch (error: Exception) {
                runCatching { connection.socket.close() }
                throw error
            }
        }

        private fun readExpected(connection: TlsConnection, expected: String): ControlEnvelope {
            val envelope = Framing.read(connection.input)
                ?: throw IOException("Host closed the connection")
            if (envelope.hasError()) {
                throw ProtocolException(envelope.error.code, envelope.error.message)
            }
            val matches = when (expected) {
                "HostHello" -> envelope.hasHostHello()
                "AuthChallenge" -> envelope.hasAuthChallenge()
                "SessionState" -> envelope.hasSessionState()
                else -> false
            }
            if (!matches) {
                throw ProtocolException("unexpected_message", "Expected $expected")
            }
            return envelope
        }
    }
}
