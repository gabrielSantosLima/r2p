package com.gabrielsantoslima.r2p.data

import com.gabrielsantoslima.r2p.util.AppLog
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.util.Properties

data class TrustedHost(
    val hostId: String,
    val hostName: String,
    val address: String,
    val port: Int,
    val certFingerprintHex: String,
    val hostPublicKeyBase64: String,
    val lastConnectedMs: Long,
)

/** Local persistence for hosts this device has paired with. */
class TrustedHostStore(private val file: File) {
    fun load(): List<TrustedHost> = runCatching {
        if (!file.exists()) return@runCatching emptyList()
        val properties = Properties()
        FileInputStream(file).use { properties.load(it) }
        val hostIds = properties.stringPropertyNames()
            .mapNotNull { key ->
                val match = HOST_KEY.matchEntire(key) ?: return@mapNotNull null
                match.groupValues[1]
            }
            .toSet()

        hostIds.mapNotNull { hostId ->
            val prefix = "host.$hostId."
            val name = properties.getProperty(prefix + "name") ?: return@mapNotNull null
            val address = properties.getProperty(prefix + "address") ?: return@mapNotNull null
            val port = properties.getProperty(prefix + "port")?.toIntOrNull() ?: return@mapNotNull null
            val fingerprint = properties.getProperty(prefix + "fingerprint") ?: return@mapNotNull null
            val publicKey = properties.getProperty(prefix + "publicKey") ?: return@mapNotNull null
            val lastConnected = properties.getProperty(prefix + "lastConnected")?.toLongOrNull() ?: 0L
            TrustedHost(
                hostId = hostId,
                hostName = name,
                address = address,
                port = port,
                certFingerprintHex = fingerprint,
                hostPublicKeyBase64 = publicKey,
                lastConnectedMs = lastConnected,
            )
        }.sortedByDescending { it.lastConnectedMs }
    }.onFailure { error ->
        AppLog.error("trusted_hosts_load_failed", "path" to file.absolutePath, "error" to error.message)
    }.getOrDefault(emptyList())

    fun save(hosts: List<TrustedHost>): Result<Unit> = runCatching {
        file.parentFile?.mkdirs()
        val properties = Properties()
        for (host in hosts) {
            val prefix = "host.${host.hostId}."
            properties.setProperty(prefix + "name", host.hostName)
            properties.setProperty(prefix + "address", host.address)
            properties.setProperty(prefix + "port", host.port.toString())
            properties.setProperty(prefix + "fingerprint", host.certFingerprintHex)
            properties.setProperty(prefix + "publicKey", host.hostPublicKeyBase64)
            properties.setProperty(prefix + "lastConnected", host.lastConnectedMs.toString())
        }
        FileOutputStream(file).use { properties.store(it, "r2p trusted hosts") }
    }.onFailure { error ->
        AppLog.error("trusted_hosts_save_failed", "path" to file.absolutePath, "error" to error.message)
    }

    fun upsert(host: TrustedHost): Result<List<TrustedHost>> {
        val updated = load().filterNot { it.hostId == host.hostId } + host
        val sorted = updated.sortedByDescending { it.lastConnectedMs }
        save(sorted)
        return Result.success(sorted)
    }

    fun remove(hostId: String): Result<List<TrustedHost>> {
        val updated = load().filterNot { it.hostId == hostId }
        save(updated)
        return Result.success(updated)
    }

    fun findByHostId(hostId: String): TrustedHost? = load().firstOrNull { it.hostId == hostId }

    fun findByAddress(address: String, port: Int): TrustedHost? =
        load().firstOrNull { it.address.equals(address, ignoreCase = true) && it.port == port }

    private companion object {
        val HOST_KEY = Regex("""host\.([^.]+)\.name""")
    }
}
