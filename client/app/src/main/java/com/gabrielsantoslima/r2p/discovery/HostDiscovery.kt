package com.gabrielsantoslima.r2p.discovery

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import com.gabrielsantoslima.r2p.util.AppLog
import java.util.ArrayDeque

data class DiscoveredHost(
    val serviceName: String,
    val name: String,
    val hostId: String?,
    val address: String,
    val port: Int,
)

/** mDNS/DNS-SD discovery for hosts advertising `_r2p._tcp.`. */
class HostDiscovery(context: Context) {
    private val nsdManager =
        context.applicationContext.getSystemService(Context.NSD_SERVICE) as NsdManager
    private val found = HashMap<String, NsdServiceInfo>()
    private val resolved = LinkedHashMap<String, DiscoveredHost>()
    private val pending = ArrayDeque<String>()
    private var resolving = false
    private var active = false
    private var listener: NsdManager.DiscoveryListener? = null
    private var onUpdate: ((List<DiscoveredHost>) -> Unit)? = null

    fun start(onUpdate: (List<DiscoveredHost>) -> Unit) {
        if (active) {
            onUpdate(resolved.values.toList())
            return
        }
        this.onUpdate = onUpdate
        resolved.clear()
        found.clear()
        pending.clear()
        resolving = false

        val discoveryListener = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(regType: String?) {
                AppLog.info("discovery_started")
            }

            override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                if (!active) return
                found[serviceInfo.serviceName] = serviceInfo
                if (serviceInfo.serviceName !in pending) {
                    pending.addLast(serviceInfo.serviceName)
                }
                resolveNext()
            }

            override fun onServiceLost(serviceInfo: NsdServiceInfo) {
                if (!active) return
                resolved.remove(serviceInfo.serviceName)
                found.remove(serviceInfo.serviceName)
                notifyUpdate()
            }

            override fun onDiscoveryStopped(serviceType: String?) {
                AppLog.info("discovery_stopped")
            }

            override fun onStartDiscoveryFailed(serviceType: String?, errorCode: Int) {
                AppLog.error("discovery_start_failed", "error_code" to errorCode)
                active = false
            }

            override fun onStopDiscoveryFailed(serviceType: String?, errorCode: Int) {
                AppLog.error("discovery_stop_failed", "error_code" to errorCode)
            }
        }

        listener = discoveryListener
        active = true
        try {
            nsdManager.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, discoveryListener)
        } catch (error: Exception) {
            active = false
            listener = null
            AppLog.error("discovery_start_error", "error" to error.message)
        }
    }

    fun stop() {
        val current = listener ?: return
        listener = null
        active = false
        runCatching { nsdManager.stopServiceDiscovery(current) }
    }

    @Suppress("DEPRECATION")
    private fun resolveNext() {
        if (!active || resolving) return
        val next = pending.pollFirst() ?: return
        val serviceInfo = found[next]
        if (serviceInfo == null) {
            resolveNext()
            return
        }
        resolving = true
        try {
            nsdManager.resolveService(
                serviceInfo,
                object : NsdManager.ResolveListener {
                    override fun onResolveFailed(info: NsdServiceInfo, errorCode: Int) {
                        AppLog.error(
                            "resolve_failed",
                            "service" to info.serviceName,
                            "error_code" to errorCode,
                        )
                        resolving = false
                        resolveNext()
                    }

                    override fun onServiceResolved(info: NsdServiceInfo) {
                        resolving = false
                        if (!active) return
                        val address = info.host?.hostAddress
                        if (address != null && info.port > 0) {
                            val attributes = info.attributes ?: emptyMap()
                            val hostId = attributes["id"]?.let { String(it, Charsets.UTF_8) }
                            val displayName = attributes["name"]
                                ?.let { String(it, Charsets.UTF_8) }
                                ?.takeIf { it.isNotBlank() }
                                ?: info.serviceName
                            resolved[info.serviceName] = DiscoveredHost(
                                serviceName = info.serviceName,
                                name = displayName,
                                hostId = hostId,
                                address = address,
                                port = info.port,
                            )
                            notifyUpdate()
                        }
                        resolveNext()
                    }
                },
            )
        } catch (error: Exception) {
            resolving = false
            AppLog.error("resolve_error", "error" to error.message)
            resolveNext()
        }
    }

    private fun notifyUpdate() {
        onUpdate?.invoke(resolved.values.toList())
    }

    companion object {
        const val SERVICE_TYPE = "_r2p._tcp."
    }
}
