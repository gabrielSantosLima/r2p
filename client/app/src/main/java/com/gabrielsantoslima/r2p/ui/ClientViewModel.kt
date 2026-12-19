package com.gabrielsantoslima.r2p.ui

import android.app.Application
import android.view.Surface
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.gabrielsantoslima.r2p.BuildConfig
import com.gabrielsantoslima.r2p.R
import com.gabrielsantoslima.r2p.data.ClientConfig
import com.gabrielsantoslima.r2p.data.ConfigStore
import com.gabrielsantoslima.r2p.data.TrustedHost
import com.gabrielsantoslima.r2p.data.TrustedHostStore
import com.gabrielsantoslima.r2p.discovery.DiscoveredHost
import com.gabrielsantoslima.r2p.discovery.HostDiscovery
import com.gabrielsantoslima.r2p.net.FingerprintMismatchException
import com.gabrielsantoslima.r2p.net.MediaClock
import com.gabrielsantoslima.r2p.net.MediaReceiver
import com.gabrielsantoslima.r2p.net.MediaStats
import com.gabrielsantoslima.r2p.net.PairingSession
import com.gabrielsantoslima.r2p.net.ProtocolException
import com.gabrielsantoslima.r2p.net.SessionConnection
import com.gabrielsantoslima.r2p.net.SessionEnd
import com.gabrielsantoslima.r2p.protocol.v1.ControlEnvelope
import com.gabrielsantoslima.r2p.protocol.v1.DeviceInfo
import com.gabrielsantoslima.r2p.protocol.v1.InputMessage
import com.gabrielsantoslima.r2p.protocol.v1.KeyEvent
import com.gabrielsantoslima.r2p.protocol.v1.MediaOffer
import com.gabrielsantoslima.r2p.protocol.v1.MouseButton
import com.gabrielsantoslima.r2p.protocol.v1.MouseMove
import com.gabrielsantoslima.r2p.protocol.v1.MouseWheel
import com.gabrielsantoslima.r2p.protocol.v1.PairingPending
import com.gabrielsantoslima.r2p.protocol.v1.ProtocolVersion
import com.gabrielsantoslima.r2p.protocol.v1.SessionState
import com.gabrielsantoslima.r2p.protocol.v1.TextInput
import com.gabrielsantoslima.r2p.security.AndroidDeviceIdentity
import com.gabrielsantoslima.r2p.security.Crypto
import com.gabrielsantoslima.r2p.security.DeviceIdentity
import com.gabrielsantoslima.r2p.util.AppLog
import java.io.File
import java.net.ConnectException
import java.net.SocketTimeoutException
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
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
        description = "Discover hosts on the local network, connect by IP or pair a new device.",
        planned = emptyList(),
    ),
    Session(
        key = "session",
        label = "Session",
        iconRes = R.drawable.ic_play,
        stage = "M2",
        description = "Connect to a trusted host and inspect permissions and connected clients.",
        planned = emptyList(),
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
        stage = "M2",
        description = "Client configuration, device identity and trusted hosts.",
        planned = emptyList(),
    ),
}

sealed interface PairingUiState {
    data object Idle : PairingUiState
    data class Connecting(
        val hostName: String,
        val address: String,
        val port: Int,
    ) : PairingUiState

    data class AwaitingPin(
        val hostName: String,
        val address: String,
        val port: Int,
        val pending: PairingPending,
        val error: String? = null,
    ) : PairingUiState

    data class Submitting(
        val hostName: String,
        val address: String,
        val port: Int,
    ) : PairingUiState

    data class Failed(
        val hostName: String,
        val address: String,
        val port: Int,
        val message: String,
    ) : PairingUiState
}

sealed interface SessionUiState {
    data object Disconnected : SessionUiState
    data class Connecting(val hostName: String) : SessionUiState
    data class Reconnecting(val hostName: String, val attempt: Int) : SessionUiState
    data class Connected(
        val hostName: String,
        val hostId: String,
        val state: SessionState,
        val latencyMs: Long?,
    ) : SessionUiState

    data class Failed(val hostName: String, val message: String) : SessionUiState
}

data class ClientUiState(
    val tab: ClientTab = ClientTab.Hosts,
    val displayName: String = ClientConfig.DEFAULT_DISPLAY_NAME,
    val configPath: String = "",
    val configError: String? = null,
    val discoveredHosts: List<DiscoveredHost> = emptyList(),
    val trustedHosts: List<TrustedHost> = emptyList(),
    val scanning: Boolean = false,
    val manualHostInput: String = "",
    val pairing: PairingUiState = PairingUiState.Idle,
    val session: SessionUiState = SessionUiState.Disconnected,
    val media: MediaStats = MediaStats(),
    val notice: String? = null,
)

class ClientViewModel(application: Application) : AndroidViewModel(application) {
    private val store = ConfigStore(File(application.filesDir, "client.properties"))
    private val trustStore = TrustedHostStore(File(application.filesDir, "trusted_hosts.properties"))
    private val identity: DeviceIdentity = AndroidDeviceIdentity(application)
    private val discovery = HostDiscovery(application)
    private val saveMutex = Mutex()
    private val _uiState = MutableStateFlow(ClientUiState(configPath = store.path))
    val uiState: StateFlow<ClientUiState> = _uiState.asStateFlow()

    private var activePairing: PairingSession? = null
    private var pairingJob: Job? = null
    private var sessionJob: Job? = null
    private var currentConnection: SessionConnection? = null
    private var currentOffer: MediaOffer? = null
    private var currentSurface: Surface? = null
    private var mediaReceiver: MediaReceiver? = null
    private var mediaJob: Job? = null
    private var inputChannel: Channel<InputMessage>? = null
    private var inputJob: Job? = null
    private val inputSequence = AtomicLong(0)
    @Volatile
    private var shouldReconnect = false
    @Volatile
    private var activeHostId: String? = null

    val deviceId: String
        get() = identity.deviceId

    init {
        viewModelScope.launch {
            val loaded = withContext(Dispatchers.IO) {
                store.load().map { it to trustStore.load() }
            }
            loaded.onSuccess { (config, trustedHosts) ->
                val tab = ClientTab.entries.firstOrNull { it.key == config.lastTab } ?: ClientTab.Hosts
                _uiState.update {
                    it.copy(
                        tab = tab,
                        displayName = config.displayName,
                        trustedHosts = trustedHosts,
                        configError = null,
                    )
                }
            }.onFailure { error ->
                _uiState.update {
                    it.copy(
                        configError = error.message ?: "Failed to load configuration",
                        trustedHosts = trustStore.load(),
                    )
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

    fun updateManualHost(text: String) {
        _uiState.update { it.copy(manualHostInput = text) }
    }

    fun clearNotice() {
        _uiState.update { it.copy(notice = null) }
    }

    fun startScan() {
        if (_uiState.value.scanning) return
        _uiState.update { it.copy(scanning = true, notice = null) }
        AppLog.info("discovery_scan_started")
        discovery.start { hosts ->
            _uiState.update { it.copy(discoveredHosts = hosts) }
        }
    }

    fun stopScan() {
        if (!_uiState.value.scanning) return
        discovery.stop()
        _uiState.update { it.copy(scanning = false) }
        AppLog.info("discovery_scan_stopped")
    }

    fun connectToDiscovered(host: DiscoveredHost) {
        val trusted = host.hostId?.let { trustStore.findByHostId(it) }
            ?: trustStore.findByAddress(host.address, host.port)
        if (trusted != null) {
            val updated = if (trusted.address != host.address || trusted.port != host.port) {
                trusted.copy(
                    hostName = host.name.ifBlank { trusted.hostName },
                    address = host.address,
                    port = host.port,
                    lastConnectedMs = System.currentTimeMillis(),
                ).also { candidate ->
                    trustStore.upsert(candidate)
                    _uiState.update { it.copy(trustedHosts = trustStore.load()) }
                }
            } else {
                trusted
            }
            connectSession(updated)
        } else {
            startPairing(host.address, host.port, host.name)
        }
    }

    fun connectManual() {
        val input = _uiState.value.manualHostInput.trim()
        if (input.isEmpty()) {
            _uiState.update { it.copy(notice = "Enter a host IP address or IP:port") }
            return
        }
        val parsed = parseHostInput(input)
        if (parsed == null) {
            _uiState.update { it.copy(notice = "Invalid address. Use an IP address or IP:port") }
            return
        }
        val (address, port) = parsed
        val trusted = trustStore.findByAddress(address, port)
        if (trusted != null) {
            connectSession(trusted)
        } else {
            startPairing(address, port, address)
        }
    }

    fun connectTrusted(host: TrustedHost) {
        connectSession(host)
    }

    fun forgetHost(hostId: String) {
        val result = trustStore.remove(hostId)
        result.onSuccess { hosts ->
            _uiState.update { it.copy(trustedHosts = hosts, notice = "Removed trusted host") }
            if (activeHostId == hostId) {
                disconnectSession()
            }
        }.onFailure { error ->
            _uiState.update { it.copy(notice = error.message ?: "Failed to forget host") }
        }
    }

    fun startPairing(address: String, port: Int, hostNameHint: String?) {
        cancelPairingInternal()
        stopSessionInternal()
        val name = hostNameHint?.takeIf { it.isNotBlank() } ?: address
        _uiState.update {
            it.copy(
                pairing = PairingUiState.Connecting(name, address, port),
                session = SessionUiState.Disconnected,
                notice = null,
            )
        }
        pairingJob = viewModelScope.launch {
            try {
                val session = PairingSession.begin(address, port, deviceInfo(), identity)
                activePairing = session
                val resolvedName = session.pending.hostName.ifBlank { name }
                _uiState.update {
                    it.copy(
                        pairing = PairingUiState.AwaitingPin(
                            hostName = resolvedName,
                            address = address,
                            port = port,
                            pending = session.pending,
                        ),
                    )
                }
                AppLog.info("pairing_started", "host_id" to session.pending.hostId)
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                activePairing = null
                AppLog.error("pairing_begin_failed", "address" to address, "error" to error.message)
                _uiState.update {
                    it.copy(
                        pairing = PairingUiState.Failed(name, address, port, friendlyError(error)),
                    )
                }
            }
        }
    }

    fun submitPin(pin: String) {
        val current = _uiState.value.pairing as? PairingUiState.AwaitingPin ?: return
        if (!Regex("\\d{6}").matches(pin)) {
            _uiState.update {
                it.copy(pairing = current.copy(error = "Enter the 6-digit PIN"))
            }
            return
        }
        val session = activePairing
        if (session == null) {
            _uiState.update {
                it.copy(
                    pairing = PairingUiState.Failed(
                        current.hostName,
                        current.address,
                        current.port,
                        "Pairing session is no longer active",
                    ),
                )
            }
            return
        }
        _uiState.update {
            it.copy(
                pairing = PairingUiState.Submitting(
                    current.hostName,
                    current.address,
                    current.port,
                ),
            )
        }
        pairingJob = viewModelScope.launch {
            try {
                val result = session.confirm(pin)
                activePairing = null
                if (result.approved) {
                    val trusted = TrustedHost(
                        hostId = result.hostId,
                        hostName = result.hostName.ifBlank { current.hostName },
                        address = current.address,
                        port = current.port,
                        certFingerprintHex = Crypto.toHex(result.hostCertFingerprint.toByteArray()),
                        hostPublicKeyBase64 = Crypto.encodeBase64(result.hostPublicKey.toByteArray()),
                        lastConnectedMs = System.currentTimeMillis(),
                    )
                    trustStore.upsert(trusted)
                    _uiState.update {
                        it.copy(
                            pairing = PairingUiState.Idle,
                            trustedHosts = trustStore.load(),
                            notice = "Paired with ${trusted.hostName}",
                        )
                    }
                    AppLog.info("pairing_approved", "host_id" to trusted.hostId)
                    pairingJob = null
                    connectSession(trusted)
                } else {
                    val message = when (result.reason) {
                        "invalid_pin" -> "Incorrect PIN. Start pairing again."
                        "expired" -> "Pairing request expired. Start again."
                        "rejected" -> "Pairing rejected on the host."
                        else -> "Pairing failed (${result.reason.ifBlank { "unknown" }})"
                    }
                    AppLog.info("pairing_rejected", "reason" to result.reason)
                    _uiState.update {
                        it.copy(
                            pairing = PairingUiState.Failed(
                                current.hostName,
                                current.address,
                                current.port,
                                message,
                            ),
                        )
                    }
                }
            } catch (error: CancellationException) {
                throw error
            } catch (error: Exception) {
                activePairing = null
                AppLog.error("pairing_confirm_failed", "error" to error.message)
                _uiState.update {
                    it.copy(
                        pairing = PairingUiState.Failed(
                            current.hostName,
                            current.address,
                            current.port,
                            friendlyError(error),
                        ),
                    )
                }
            }
        }
    }

    fun retryPairing() {
        val failed = _uiState.value.pairing as? PairingUiState.Failed ?: return
        startPairing(failed.address, failed.port, failed.hostName)
    }

    fun cancelPairing() {
        cancelPairingInternal()
        _uiState.update { it.copy(pairing = PairingUiState.Idle) }
    }

    fun dismissPairing() {
        cancelPairing()
    }

    fun connectSession(trusted: TrustedHost) {
        stopSessionInternal()
        cancelPairingInternal()
        if (_uiState.value.scanning) {
            discovery.stop()
            _uiState.update { it.copy(scanning = false) }
        }
        activeHostId = trusted.hostId
        shouldReconnect = true
        val channel = Channel<InputMessage>(Channel.UNLIMITED)
        inputChannel = channel
        inputJob = viewModelScope.launch(Dispatchers.IO) {
            for (message in channel) {
                val connection = currentConnection ?: continue
                connection.sendEnvelope(ControlEnvelope.newBuilder().setInput(message).build())
            }
        }
        _uiState.update {
            it.copy(
                tab = ClientTab.Session,
                pairing = PairingUiState.Idle,
                media = MediaStats(),
                notice = null,
            )
        }
        persist()
        sessionJob = viewModelScope.launch { runSessionLoop(trusted) }
    }

    fun disconnectSession() {
        stopSessionInternal()
        _uiState.update { it.copy(session = SessionUiState.Disconnected) }
    }

    private fun runSessionLoop(trusted: TrustedHost) {
        viewModelScope.launch {
            var attempt = 0
            while (currentCoroutineContext().isActive &&
                shouldReconnect &&
                activeHostId == trusted.hostId
            ) {
                _uiState.update {
                    it.copy(
                        session = if (attempt == 0) {
                            SessionUiState.Connecting(trusted.hostName)
                        } else {
                            SessionUiState.Reconnecting(trusted.hostName, attempt)
                        },
                    )
                }
                try {
                    val connection = withContext(Dispatchers.IO) {
                        SessionConnection.open(trusted, deviceInfo(), identity)
                    }
                    currentConnection = connection
                    _uiState.update {
                        it.copy(
                            session = SessionUiState.Connected(
                                hostName = trusted.hostName,
                                hostId = trusted.hostId,
                                state = connection.initialState,
                                latencyMs = null,
                            ),
                        )
                    }
                    attempt = 0
                    AppLog.info("session_connected", "host_id" to trusted.hostId)

                    val end = withContext(Dispatchers.IO) {
                        connection.runLoop(
                            onState = { state ->
                                updateConnectedState { it.copy(state = state) }
                            },
                            onLatency = { latencyMs ->
                                updateConnectedState { it.copy(latencyMs = latencyMs) }
                            },
                            onMediaOffer = { offer -> handleMediaOffer(offer) },
                        )
                    }
                    currentConnection = null
                    stopMediaInternal()
                    currentOffer = null
                    _uiState.update { it.copy(media = MediaStats()) }
                    AppLog.info("session_ended", "host_id" to trusted.hostId, "reason" to end.name.lowercase())

                    if (!shouldReconnect) {
                        _uiState.update { it.copy(session = SessionUiState.Disconnected) }
                        break
                    }

                    when (end) {
                        SessionEnd.Revoked -> {
                            trustStore.remove(trusted.hostId)
                            shouldReconnect = false
                            activeHostId = null
                            _uiState.update {
                                it.copy(
                                    trustedHosts = trustStore.load(),
                                    session = SessionUiState.Failed(
                                        trusted.hostName,
                                        "This device was revoked by the host.",
                                    ),
                                )
                            }
                            break
                        }
                        SessionEnd.NotPaired -> {
                            trustStore.remove(trusted.hostId)
                            shouldReconnect = false
                            activeHostId = null
                            _uiState.update {
                                it.copy(
                                    trustedHosts = trustStore.load(),
                                    session = SessionUiState.Failed(
                                        trusted.hostName,
                                        "The host no longer trusts this device. Pair again.",
                                    ),
                                )
                            }
                            break
                        }
                        SessionEnd.Kicked -> {
                            attempt += 1
                            _uiState.update {
                                it.copy(
                                    session = SessionUiState.Reconnecting(
                                        trusted.hostName,
                                        attempt,
                                    ),
                                )
                            }
                            delay(1_000)
                        }
                        SessionEnd.Manual -> {
                            _uiState.update { it.copy(session = SessionUiState.Disconnected) }
                            break
                        }
                        SessionEnd.ConnectionLost, SessionEnd.Timeout -> {
                            attempt += 1
                            _uiState.update {
                                it.copy(
                                    session = SessionUiState.Reconnecting(
                                        trusted.hostName,
                                        attempt,
                                    ),
                                )
                            }
                            delay((1_000L * attempt).coerceAtMost(5_000L))
                        }
                    }
                } catch (error: CancellationException) {
                    throw error
                } catch (error: FingerprintMismatchException) {
                    shouldReconnect = false
                    activeHostId = null
                    AppLog.error("session_fingerprint_mismatch", "host_id" to trusted.hostId)
                    _uiState.update {
                        it.copy(
                            session = SessionUiState.Failed(
                                trusted.hostName,
                                "Host certificate does not match the trusted host.",
                            ),
                        )
                    }
                    break
                } catch (error: ProtocolException) {
                    if (error.code == "not_paired" || error.code == "auth_failed" || error.code == "host_mismatch") {
                        trustStore.remove(trusted.hostId)
                        shouldReconnect = false
                        activeHostId = null
                        _uiState.update {
                            it.copy(
                                trustedHosts = trustStore.load(),
                                session = SessionUiState.Failed(
                                    trusted.hostName,
                                    "The host rejected this device. Pair again.",
                                ),
                            )
                        }
                        break
                    }
                    attempt += 1
                    _uiState.update {
                        it.copy(session = SessionUiState.Reconnecting(trusted.hostName, attempt))
                    }
                    delay((1_000L * attempt).coerceAtMost(5_000L))
                } catch (error: Exception) {
                    AppLog.error(
                        "session_error",
                        "host_id" to trusted.hostId,
                        "error" to error.message,
                    )
                    if (!shouldReconnect) break
                    attempt += 1
                    _uiState.update {
                        it.copy(session = SessionUiState.Reconnecting(trusted.hostName, attempt))
                    }
                    delay((1_000L * attempt).coerceAtMost(5_000L))
                }
            }
        }
    }

    private fun updateConnectedState(
        transform: (SessionUiState.Connected) -> SessionUiState.Connected,
    ) {
        _uiState.update { current ->
            val session = current.session
            if (session is SessionUiState.Connected) {
                current.copy(session = transform(session))
            } else {
                current
            }
        }
    }

    fun attachSurface(surface: Surface) {
        if (currentSurface === surface) return
        stopMediaInternal()
        currentSurface = surface
        maybeStartMedia()
    }

    fun detachSurface() {
        currentSurface = null
        stopMediaInternal()
        _uiState.update {
            it.copy(
                media = it.media.copy(
                    active = false,
                    fps = 0,
                    bitrateKbps = 0,
                    e2eP50Ms = null,
                    e2eP95Ms = null,
                    lossPermille = 0,
                ),
            )
        }
    }

    private fun handleMediaOffer(offer: MediaOffer) {
        currentOffer = offer
        _uiState.update {
            it.copy(
                media = MediaStats(
                    active = false,
                    width = offer.videoWidth,
                    height = offer.videoHeight,
                ),
            )
        }
        maybeStartMedia()
    }

    private fun maybeStartMedia() {
        val offer = currentOffer ?: return
        val surface = currentSurface ?: return
        if (_uiState.value.session !is SessionUiState.Connected) return
        if (mediaJob != null) return
        val receiver = MediaReceiver(
            offer = offer,
            surface = surface,
            sendEnvelope = { envelope -> currentConnection?.sendEnvelope(envelope) ?: false },
            clock = {
                val connection = currentConnection
                if (connection == null) {
                    MediaClock()
                } else {
                    MediaClock(
                        rttMs = connection.lastRttMs,
                        offsetMs = connection.clockOffsetMs,
                        synced = connection.clockSynced,
                    )
                }
            },
            onStats = { stats -> _uiState.update { it.copy(media = stats) } },
            onError = { message ->
                _uiState.update { it.copy(media = it.media.copy(error = message)) }
            },
        )
        mediaReceiver = receiver
        mediaJob = viewModelScope.launch(Dispatchers.IO) { receiver.run() }
        AppLog.info("media_receiver_starting")
    }

    private fun stopMediaInternal() {
        mediaReceiver?.stop()
        mediaReceiver = null
        mediaJob?.cancel()
        mediaJob = null
    }

    private fun nextInputSequence(): Long = inputSequence.incrementAndGet()

    private fun sendInputMessage(message: InputMessage) {
        inputChannel?.trySend(message)
    }

    fun sendMouseMove(dx: Float, dy: Float) {
        sendInputMessage(
            InputMessage.newBuilder()
                .setSequence(nextInputSequence())
                .setMouseMove(MouseMove.newBuilder().setDeltaX(dx).setDeltaY(dy))
                .build(),
        )
    }

    fun sendMouseButton(button: Int, pressed: Boolean) {
        val value = MouseButton.Button.forNumber(button) ?: return
        sendInputMessage(
            InputMessage.newBuilder()
                .setSequence(nextInputSequence())
                .setMouseButton(
                    MouseButton.newBuilder().setButton(value).setPressed(pressed),
                )
                .build(),
        )
    }

    fun sendMouseWheel(deltaX: Float, deltaY: Float) {
        sendInputMessage(
            InputMessage.newBuilder()
                .setSequence(nextInputSequence())
                .setMouseWheel(
                    MouseWheel.newBuilder().setDeltaX(deltaX).setDeltaY(deltaY),
                )
                .build(),
        )
    }

    fun sendKey(code: String, pressed: Boolean) {
        sendInputMessage(
            InputMessage.newBuilder()
                .setSequence(nextInputSequence())
                .setKey(KeyEvent.newBuilder().setCode(code).setPressed(pressed))
                .build(),
        )
    }

    fun sendText(text: String) {
        if (text.isEmpty()) return
        sendInputMessage(
            InputMessage.newBuilder()
                .setSequence(nextInputSequence())
                .setText(TextInput.newBuilder().setText(text))
                .build(),
        )
    }

    fun sendShortcut(modifiers: List<String>, key: String) {
        for (modifier in modifiers) sendKey(modifier, true)
        sendKey(key, true)
        sendKey(key, false)
        for (modifier in modifiers.reversed()) sendKey(modifier, false)
    }

    fun sendMediaKey(code: String) {
        sendKey(code, true)
        sendKey(code, false)
    }

    private fun deviceInfo(): DeviceInfo = DeviceInfo.newBuilder()
        .setDeviceId(identity.deviceId)
        .setDisplayName(_uiState.value.displayName.ifBlank { ClientConfig.DEFAULT_DISPLAY_NAME })
        .setPlatform("android")
        .setAppVersion(BuildConfig.VERSION_NAME)
        .setProtocolVersion(
            ProtocolVersion.newBuilder().setMajor(1).setMinor(0).setPatch(0),
        )
        .build()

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
                _uiState.update { it.copy(configError = null) }
            }.onFailure { error ->
                AppLog.error("config_persist_failed", "error" to error.message)
                _uiState.update {
                    it.copy(configError = error.message ?: "Failed to save configuration")
                }
            }
        }
    }

    private fun cancelPairingInternal() {
        pairingJob?.cancel()
        pairingJob = null
        activePairing?.close()
        activePairing = null
    }

    private fun stopSessionInternal() {
        shouldReconnect = false
        activeHostId = null
        currentConnection?.cancel()
        currentConnection = null
        sessionJob?.cancel()
        sessionJob = null
        stopMediaInternal()
        currentOffer = null
        inputChannel?.close()
        inputChannel = null
        inputJob?.cancel()
        inputJob = null
    }

    private fun parseHostInput(input: String): Pair<String, Int>? {
        val trimmed = input.removePrefix("r2p://").trim().trimEnd('/')
        val parts = trimmed.split(':')
        return when (parts.size) {
            1 -> if (parts[0].isNotBlank()) parts[0] to DEFAULT_PORT else null
            2 -> {
                val port = parts[1].toIntOrNull()
                if (parts[0].isNotBlank() && port != null && port in 1..65535) {
                    parts[0] to port
                } else {
                    null
                }
            }
            else -> null
        }
    }

    private fun friendlyError(error: Throwable): String = when (error) {
        is FingerprintMismatchException -> "Host certificate does not match the trusted host."
        is ProtocolException -> when (error.code) {
            "pairing_busy" -> "Another pairing request is pending on the host."
            "rate_limited" -> "Too many failed attempts. Wait a minute and try again."
            "not_paired" -> "The host does not trust this device. Pair again."
            "auth_failed" -> "The host rejected this device. Pair again."
            "host_mismatch" -> "The host identity does not match the trusted host."
            else -> error.message ?: "Protocol error (${error.code})"
        }
        is SocketTimeoutException -> "Connection timed out."
        is ConnectException -> "Could not reach the host."
        else -> error.message ?: "Unexpected error."
    }

    override fun onCleared() {
        discovery.stop()
        cancelPairingInternal()
        stopSessionInternal()
        super.onCleared()
    }

    companion object {
        const val DEFAULT_PORT = 47_820
    }
}
