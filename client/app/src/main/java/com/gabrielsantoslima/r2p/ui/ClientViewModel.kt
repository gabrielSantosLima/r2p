package com.gabrielsantoslima.r2p.ui

import android.content.Context
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import com.gabrielsantoslima.r2p.R
import com.gabrielsantoslima.r2p.data.ClientConfig
import com.gabrielsantoslima.r2p.data.ConfigStore
import com.gabrielsantoslima.r2p.util.AppLog
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext

enum class ClientTab(
    val key: String,
    val label: String,
    val iconRes: Int,
    val stage: String,
    val description: String,
    val planned: List<String>,
) {
    Hosts(
        key = "hosts",
        label = "Hosts",
        iconRes = R.drawable.ic_host,
        stage = "M2",
        description = "Host discovery arrives in M2.",
        planned = listOf(
            "mDNS/DNS-SD host discovery with manual IP fallback",
            "Host-approved pairing with a six-digit PIN",
            "Trusted devices and per-client permissions",
        ),
    ),
    Session(
        key = "session",
        label = "Session",
        iconRes = R.drawable.ic_play,
        stage = "M3",
        description = "Remote desktop streaming and input arrive in M3.",
        planned = listOf(
            "Primary display video with H.264 and system audio with Opus",
            "Trackpad, mouse, keyboard, shortcuts and media keys",
            "Immersive portrait session layout",
        ),
    ),
    Game(
        key = "game",
        label = "Game",
        iconRes = R.drawable.ic_gamepad,
        stage = "M4",
        description = "Virtual XInput gamepad mode arrives in M4.",
        planned = listOf(
            "Touch gamepad with sticks, buttons, D-pad and triggers",
            "Per-client virtual XInput slot (P1–P4)",
            "Layout editor, per-game profiles and rumble",
        ),
    ),
    Settings(
        key = "settings",
        label = "Settings",
        iconRes = R.drawable.ic_settings,
        stage = "M1",
        description = "Client configuration is stored locally and persists across launches.",
        planned = emptyList(),
    ),
}

data class ClientUiState(
    val tab: ClientTab = ClientTab.Hosts,
    val displayName: String = ClientConfig.DEFAULT_DISPLAY_NAME,
    val configPath: String = "",
    val error: String? = null,
)

class ClientViewModel(private val store: ConfigStore) : ViewModel() {
    private val saveMutex = Mutex()
    private val _uiState = MutableStateFlow(ClientUiState(configPath = store.path))
    val uiState: StateFlow<ClientUiState> = _uiState.asStateFlow()

    init {
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) { store.load() }
            result.onSuccess { config ->
                val tab = ClientTab.entries.firstOrNull { it.key == config.lastTab } ?: ClientTab.Hosts
                _uiState.update {
                    it.copy(tab = tab, displayName = config.displayName, error = null)
                }
            }.onFailure { error ->
                _uiState.update {
                    it.copy(error = error.message ?: "Failed to load configuration")
                }
            }
        }
    }

    fun selectTab(tab: ClientTab) {
        _uiState.update { it.copy(tab = tab) }
        persist()
    }

    fun updateDisplayName(name: String) {
        _uiState.update { it.copy(displayName = name) }
        persist()
    }

    private fun persist() {
        val snapshot = _uiState.value
        viewModelScope.launch {
            val result = withContext(Dispatchers.IO) {
                saveMutex.withLock {
                    store.save(
                        ClientConfig(
                            displayName = snapshot.displayName,
                            lastTab = snapshot.tab.key,
                        ),
                    )
                }
            }
            result.onSuccess {
                _uiState.update { it.copy(error = null) }
            }.onFailure { error ->
                AppLog.error("config_persist_failed", "error" to error.message)
                _uiState.update {
                    it.copy(error = error.message ?: "Failed to save configuration")
                }
            }
        }
    }

    companion object {
        fun factory(context: Context): ViewModelProvider.Factory = object : ViewModelProvider.Factory {
            override fun <T : ViewModel> create(modelClass: Class<T>): T {
                val store = ConfigStore(File(context.filesDir, "client.properties"))
                @Suppress("UNCHECKED_CAST")
                return ClientViewModel(store) as T
            }
        }
    }
}
