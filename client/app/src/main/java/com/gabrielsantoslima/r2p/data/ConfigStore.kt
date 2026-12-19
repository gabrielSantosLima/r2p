package com.gabrielsantoslima.r2p.data

import com.gabrielsantoslima.r2p.util.AppLog
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.util.Properties

data class ClientConfig(
    val displayName: String = DEFAULT_DISPLAY_NAME,
    val lastTab: String = DEFAULT_TAB,
) {
    companion object {
        const val DEFAULT_DISPLAY_NAME = "Android device"
        const val DEFAULT_TAB = "hosts"
    }
}

/** Local key-value persistence for the client shell. */
class ConfigStore(private val file: File) {
    val path: String
        get() = file.absolutePath

    fun load(): Result<ClientConfig> = runCatching {
        if (!file.exists()) {
            return@runCatching ClientConfig()
        }
        val properties = Properties()
        FileInputStream(file).use { properties.load(it) }
        ClientConfig(
            displayName = properties
                .getProperty(KEY_DISPLAY_NAME, ClientConfig.DEFAULT_DISPLAY_NAME)
                .ifBlank { ClientConfig.DEFAULT_DISPLAY_NAME },
            lastTab = properties.getProperty(KEY_LAST_TAB, ClientConfig.DEFAULT_TAB),
        )
    }.onFailure { error ->
        AppLog.error("config_load_failed", "path" to path, "error" to error.message)
    }

    fun save(config: ClientConfig): Result<Unit> = runCatching {
        file.parentFile?.mkdirs()
        val properties = Properties()
        properties.setProperty(KEY_DISPLAY_NAME, config.displayName)
        properties.setProperty(KEY_LAST_TAB, config.lastTab)
        FileOutputStream(file).use { properties.store(it, "r2p client configuration") }
    }.onFailure { error ->
        AppLog.error("config_save_failed", "path" to path, "error" to error.message)
    }

    private companion object {
        const val KEY_DISPLAY_NAME = "display_name"
        const val KEY_LAST_TAB = "last_tab"
    }
}
