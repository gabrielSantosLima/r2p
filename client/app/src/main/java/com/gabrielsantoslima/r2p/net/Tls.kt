package com.gabrielsantoslima.r2p.net

import com.gabrielsantoslima.r2p.security.Crypto
import java.io.BufferedInputStream
import java.io.BufferedOutputStream
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException
import java.net.InetSocketAddress
import java.security.SecureRandom
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import javax.net.ssl.TrustManager
import javax.net.ssl.X509TrustManager

class FingerprintMismatchException(message: String) : IOException(message)

class ProtocolException(val code: String, message: String) : IOException(message)

data class TlsConnection(
    val socket: SSLSocket,
    val input: DataInputStream,
    val output: DataOutputStream,
    val fingerprintHex: String,
)

/** TLS/TCP connection with SHA-256 certificate fingerprint pinning. */
object Tls {
    fun open(host: String, port: Int, expectedFingerprintHex: String?): TlsConnection {
        var recordedFingerprint: String? = null
        var fingerprintMismatch = false

        val trustManager = object : X509TrustManager {
            override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) = Unit

            override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
                val certificate = chain?.firstOrNull()
                    ?: throw CertificateException("Missing host certificate")
                val fingerprint = Crypto.sha256Hex(certificate.encoded)
                if (expectedFingerprintHex != null &&
                    !fingerprint.equals(expectedFingerprintHex, ignoreCase = true)
                ) {
                    fingerprintMismatch = true
                    throw CertificateException("Host certificate fingerprint mismatch")
                }
                recordedFingerprint = fingerprint
            }

            override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
        }

        val socket = try {
            val context = SSLContext.getInstance("TLS")
            context.init(null, arrayOf<TrustManager>(trustManager), SecureRandom())
            val created = context.socketFactory.createSocket() as SSLSocket
            created.connect(InetSocketAddress(host, port), CONNECT_TIMEOUT_MS)
            created.soTimeout = HANDSHAKE_TIMEOUT_MS
            created.startHandshake()
            created
        } catch (error: Exception) {
            if (fingerprintMismatch) {
                throw FingerprintMismatchException("Host certificate fingerprint mismatch")
            }
            throw IOException("TLS connection failed: ${error.message ?: error.javaClass.simpleName}", error)
        }

        val fingerprint = recordedFingerprint
        if (fingerprint == null) {
            runCatching { socket.close() }
            throw IOException("Host did not present a certificate")
        }

        val input = DataInputStream(BufferedInputStream(socket.inputStream))
        val output = DataOutputStream(BufferedOutputStream(socket.outputStream))
        return TlsConnection(
            socket = socket,
            input = input,
            output = output,
            fingerprintHex = fingerprint,
        )
    }

    private const val CONNECT_TIMEOUT_MS = 8_000
    private const val HANDSHAKE_TIMEOUT_MS = 10_000
}
