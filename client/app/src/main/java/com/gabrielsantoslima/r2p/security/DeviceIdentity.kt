package com.gabrielsantoslima.r2p.security

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.Signature
import java.security.spec.ECGenParameterSpec
import java.util.UUID

interface DeviceIdentity {
    val deviceId: String
    val publicKeyDer: ByteArray
    fun sign(data: ByteArray): ByteArray
}

/** Persistent EC P-256 device identity backed by the Android Keystore. */
class AndroidDeviceIdentity(context: Context) : DeviceIdentity {
    private val appContext = context.applicationContext
    private val keyStore: KeyStore = KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }
    private val prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    override val deviceId: String by lazy {
        val existing = prefs.getString(KEY_DEVICE_ID, null)
        if (!existing.isNullOrBlank()) {
            existing
        } else {
            UUID.randomUUID().toString().also { generated ->
                prefs.edit().putString(KEY_DEVICE_ID, generated).apply()
            }
        }
    }

    override val publicKeyDer: ByteArray by lazy {
        ensureKey()
        keyStore.getCertificate(KEY_ALIAS).publicKey.encoded
    }

    override fun sign(data: ByteArray): ByteArray {
        ensureKey()
        val privateKey = keyStore.getKey(KEY_ALIAS, null) as PrivateKey
        val signature = Signature.getInstance("SHA256withECDSA")
        signature.initSign(privateKey)
        signature.update(data)
        return signature.sign()
    }

    @Synchronized
    private fun ensureKey() {
        if (keyStore.containsAlias(KEY_ALIAS)) return
        val generator = KeyPairGenerator.getInstance(
            KeyProperties.KEY_ALGORITHM_EC,
            ANDROID_KEYSTORE,
        )
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_SIGN,
        )
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            .setDigests(KeyProperties.DIGEST_SHA256)
            .build()
        generator.initialize(spec)
        generator.generateKeyPair()
    }

    private companion object {
        const val ANDROID_KEYSTORE = "AndroidKeyStore"
        const val KEY_ALIAS = "r2p-device-key"
        const val PREFS_NAME = "r2p_identity"
        const val KEY_DEVICE_ID = "device_id"
    }
}
