package com.gabrielsantoslima.r2p.ui

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.os.Build
import android.os.SystemClock
import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import com.gabrielsantoslima.r2p.BuildConfig
import com.gabrielsantoslima.r2p.R
import com.gabrielsantoslima.r2p.data.TrustedHost
import com.gabrielsantoslima.r2p.discovery.DiscoveredHost
import com.gabrielsantoslima.r2p.net.MediaStats
import com.gabrielsantoslima.r2p.protocol.v1.ClientPermissions
import com.gabrielsantoslima.r2p.ui.theme.NorteColors
import com.gabrielsantoslima.r2p.ui.theme.NorteRadius
import java.util.Locale
import kotlin.math.abs
import kotlinx.coroutines.delay

@Composable
fun R2pApp(viewModel: ClientViewModel) {
    val state by viewModel.uiState.collectAsState()

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = NorteColors.Bg,
        contentColor = NorteColors.Text,
    ) {
        if (state.session is SessionUiState.Connected) {
            ImmersiveSessionScreen(state, viewModel)
        } else {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .windowInsetsPadding(WindowInsets.safeDrawing),
            ) {
                AppHeader(state.tab)
                Box(modifier = Modifier.weight(1f).fillMaxWidth()) {
                    when (state.tab) {
                        ClientTab.Hosts -> HostsScreen(state, viewModel)
                        ClientTab.Session -> SessionScreen(state, viewModel)
                        ClientTab.Game -> PlaceholderScreen(ClientTab.Game)
                        ClientTab.Settings -> SettingsScreen(state, viewModel)
                    }
                }
                BottomBar(selected = state.tab, onSelect = viewModel::selectTab)
            }
        }
        PairingDialogs(state.pairing, viewModel)
    }
}

@Composable
private fun AppHeader(tab: ClientTab) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 20.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BrandMark(size = 30.dp)
        Spacer(Modifier.width(10.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = "r2p",
                style = MaterialTheme.typography.titleLarge,
                fontWeight = FontWeight.Bold,
            )
            Text(
                text = "client · ${tab.label}",
                style = MaterialTheme.typography.bodyMedium,
                color = NorteColors.TextMuted,
            )
        }
        StageBadge("M2 · FOUNDATION", NorteColors.Accent)
    }
}

@Composable
private fun NorteCard(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shape = RoundedCornerShape(NorteRadius.Lg)
    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(shape)
            .background(NorteColors.Surface)
            .border(1.dp, NorteColors.Border, shape)
            .padding(20.dp),
        content = content,
    )
}

@Composable
internal fun norteTextFieldColors() = OutlinedTextFieldDefaults.colors(
    focusedTextColor = NorteColors.Text,
    unfocusedTextColor = NorteColors.Text,
    focusedContainerColor = NorteColors.SurfaceOverlay,
    unfocusedContainerColor = NorteColors.SurfaceOverlay,
    cursorColor = NorteColors.Accent,
    focusedBorderColor = NorteColors.Accent,
    unfocusedBorderColor = NorteColors.BorderStrong,
    focusedLabelColor = NorteColors.Accent,
    unfocusedLabelColor = NorteColors.TextMuted,
)

private fun hasLocalNetworkPermission(context: Context): Boolean {
    if (Build.VERSION.SDK_INT < 37) return true
    return ContextCompat.checkSelfPermission(
        context,
        Manifest.permission.ACCESS_LOCAL_NETWORK,
    ) == PackageManager.PERMISSION_GRANTED
}

@Composable
private fun HostsScreen(state: ClientUiState, viewModel: ClientViewModel) {
    val context = LocalContext.current
    var hasPermission by remember { mutableStateOf(hasLocalNetworkPermission(context)) }
    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        hasPermission = granted || hasLocalNetworkPermission(context)
        if (granted) viewModel.startScan()
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
    ) {
        Text("Hosts", style = MaterialTheme.typography.headlineLarge)
        Spacer(Modifier.height(6.dp))
        Text(
            text = "Find r2p hosts on the local network or connect by IP.",
            style = MaterialTheme.typography.bodyMedium,
            color = NorteColors.TextMuted,
        )

        if (state.notice != null) {
            Spacer(Modifier.height(12.dp))
            NorteCard {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = state.notice,
                        style = MaterialTheme.typography.bodyMedium,
                        modifier = Modifier.weight(1f),
                    )
                    TextButton(onClick = viewModel::clearNotice) { Text("Dismiss") }
                }
            }
        }

        Spacer(Modifier.height(16.dp))
        if (!hasPermission) {
            NorteCard {
                Text("Local network access", style = MaterialTheme.typography.titleMedium)
                Spacer(Modifier.height(4.dp))
                Text(
                    text = "Android 17 requires local network permission to discover hosts and open connections.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = NorteColors.TextMuted,
                )
                Spacer(Modifier.height(12.dp))
                Button(onClick = {
                    permissionLauncher.launch(Manifest.permission.ACCESS_LOCAL_NETWORK)
                }) {
                    Text("Allow local network")
                }
            }
        } else {
            NorteCard {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("Local network discovery", style = MaterialTheme.typography.titleMedium)
                        Spacer(Modifier.height(4.dp))
                        Text(
                            text = if (state.scanning) {
                                "Scanning for _r2p._tcp. hosts…"
                            } else {
                                "mDNS/DNS-SD discovery"
                            },
                            style = MaterialTheme.typography.bodyMedium,
                            color = NorteColors.TextMuted,
                        )
                    }
                    Button(onClick = {
                        if (state.scanning) viewModel.stopScan() else viewModel.startScan()
                    }) {
                        Text(if (state.scanning) "Stop" else "Scan")
                    }
                }
            }
        }

        if (state.discoveredHosts.isNotEmpty()) {
            Spacer(Modifier.height(18.dp))
            Text("Discovered", style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(8.dp))
            for (host in state.discoveredHosts) {
                DiscoveredHostRow(host, state.trustedHosts) {
                    viewModel.connectToDiscovered(host)
                }
                Spacer(Modifier.height(8.dp))
            }
        }

        Spacer(Modifier.height(18.dp))
        NorteCard {
            Text("Add by IP", style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(4.dp))
            Text(
                text = "Use this when mDNS is unavailable or blocked.",
                style = MaterialTheme.typography.bodyMedium,
                color = NorteColors.TextMuted,
            )
            Spacer(Modifier.height(12.dp))
            OutlinedTextField(
                value = state.manualHostInput,
                onValueChange = viewModel::updateManualHost,
                label = { Text("Host IP or IP:port") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
                colors = norteTextFieldColors(),
            )
            Spacer(Modifier.height(10.dp))
            Button(
                onClick = viewModel::connectManual,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text("Connect")
            }
        }

        Spacer(Modifier.height(18.dp))
        Text("Trusted hosts", style = MaterialTheme.typography.titleMedium)
        Spacer(Modifier.height(8.dp))
        if (state.trustedHosts.isEmpty()) {
            NorteCard {
                Text(
                    text = "No trusted hosts yet. Pair with a host using the six-digit PIN shown on the PC.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = NorteColors.TextMuted,
                )
            }
        } else {
            for (host in state.trustedHosts) {
                TrustedHostRow(
                    host = host,
                    onConnect = { viewModel.connectTrusted(host) },
                    onForget = { viewModel.forgetHost(host.hostId) },
                )
                Spacer(Modifier.height(8.dp))
            }
        }
    }
}

@Composable
private fun DiscoveredHostRow(
    host: DiscoveredHost,
    trustedHosts: List<TrustedHost>,
    onConnect: () -> Unit,
) {
    val trusted = trustedHosts.any {
        (host.hostId != null && it.hostId == host.hostId) ||
            (it.address.equals(host.address, ignoreCase = true) && it.port == host.port)
    }
    val shape = RoundedCornerShape(NorteRadius.Lg)
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(NorteColors.Surface)
            .border(1.dp, NorteColors.Border, shape)
            .padding(14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(host.name, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
            Text(
                text = "${host.address}:${host.port}",
                style = MaterialTheme.typography.bodyMedium,
                color = NorteColors.TextMuted,
                fontFamily = FontFamily.Monospace,
            )
        }
        Button(onClick = onConnect) {
            Text(if (trusted) "Connect" else "Pair")
        }
    }
}

@Composable
private fun TrustedHostRow(
    host: TrustedHost,
    onConnect: () -> Unit,
    onForget: () -> Unit,
) {
    val shape = RoundedCornerShape(NorteRadius.Lg)
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(NorteColors.Surface)
            .border(1.dp, NorteColors.Border, shape)
            .padding(14.dp),
    ) {
        Text(host.hostName, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
        Text(
            text = "${host.address}:${host.port}",
            style = MaterialTheme.typography.bodyMedium,
            color = NorteColors.TextMuted,
            fontFamily = FontFamily.Monospace,
        )
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = onConnect, modifier = Modifier.weight(1f)) { Text("Connect") }
            OutlinedButton(onClick = onForget, modifier = Modifier.weight(1f)) { Text("Forget") }
        }
    }
}

@Composable
private fun PairingDialogs(pairing: PairingUiState, viewModel: ClientViewModel) {
    when (pairing) {
        PairingUiState.Idle -> Unit
        is PairingUiState.Connecting -> AlertDialog(
            onDismissRequest = viewModel::cancelPairing,
            title = { Text("Pairing") },
            text = {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    CircularProgressIndicator(modifier = Modifier.size(22.dp), strokeWidth = 2.dp)
                    Spacer(Modifier.width(12.dp))
                    Text("Connecting to ${pairing.hostName}…")
                }
            },
            confirmButton = {
                TextButton(onClick = viewModel::cancelPairing) { Text("Cancel") }
            },
        )
        is PairingUiState.AwaitingPin -> {
            var pin by remember(pairing.pending.pairingId) { mutableStateOf("") }
            AlertDialog(
                onDismissRequest = viewModel::cancelPairing,
                title = { Text("Pair with ${pairing.hostName}") },
                text = {
                    Column {
                        Text(
                            text = "Enter the six-digit PIN shown on the host.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = NorteColors.TextMuted,
                        )
                        Spacer(Modifier.height(12.dp))
                        OutlinedTextField(
                            value = pin,
                            onValueChange = { value ->
                                if (value.length <= 6 && value.all { it.isDigit() }) {
                                    pin = value
                                }
                            },
                            label = { Text("6-digit PIN") },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword),
                            modifier = Modifier.fillMaxWidth(),
                            colors = norteTextFieldColors(),
                        )
                        if (pairing.error != null) {
                            Spacer(Modifier.height(6.dp))
                            Text(
                                text = pairing.error,
                                style = MaterialTheme.typography.bodyMedium,
                                color = NorteColors.Danger,
                            )
                        }
                        Spacer(Modifier.height(8.dp))
                        Text(
                            text = "Expires in ${pairing.pending.expiresInSeconds}s",
                            style = MaterialTheme.typography.bodyMedium,
                            color = NorteColors.TextMuted,
                        )
                    }
                },
                confirmButton = {
                    Button(
                        onClick = { viewModel.submitPin(pin) },
                        enabled = pin.length == 6,
                    ) {
                        Text("Pair")
                    }
                },
                dismissButton = {
                    TextButton(onClick = viewModel::cancelPairing) { Text("Cancel") }
                },
            )
        }
        is PairingUiState.Submitting -> AlertDialog(
            onDismissRequest = {},
            title = { Text("Pairing") },
            text = {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    CircularProgressIndicator(modifier = Modifier.size(22.dp), strokeWidth = 2.dp)
                    Spacer(Modifier.width(12.dp))
                    Text("Verifying PIN with ${pairing.hostName}…")
                }
            },
            confirmButton = {},
        )
        is PairingUiState.Failed -> AlertDialog(
            onDismissRequest = viewModel::dismissPairing,
            title = { Text("Pairing failed") },
            text = {
                Text(
                    text = pairing.message,
                    style = MaterialTheme.typography.bodyMedium,
                    color = NorteColors.TextMuted,
                )
            },
            confirmButton = {
                Button(onClick = viewModel::retryPairing) { Text("Try again") }
            },
            dismissButton = {
                TextButton(onClick = viewModel::dismissPairing) { Text("Close") }
            },
        )
    }
}

@Composable
private fun SessionScreen(state: ClientUiState, viewModel: ClientViewModel) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
    ) {
        Text("Session", style = MaterialTheme.typography.headlineLarge)
        Spacer(Modifier.height(6.dp))
        Text(
            text = "Connection status, permissions and connected clients.",
            style = MaterialTheme.typography.bodyMedium,
            color = NorteColors.TextMuted,
        )
        Spacer(Modifier.height(20.dp))

        when (val session = state.session) {
            SessionUiState.Disconnected -> NorteCard {
                Text("Not connected", style = MaterialTheme.typography.titleMedium)
                Spacer(Modifier.height(6.dp))
                Text(
                    text = "Open Hosts to scan the local network, connect by IP or pair a new host.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = NorteColors.TextMuted,
                )
                Spacer(Modifier.height(12.dp))
                Button(onClick = { viewModel.selectTab(ClientTab.Hosts) }) {
                    Text("Go to Hosts")
                }
            }
            is SessionUiState.Connecting -> NorteCard {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    CircularProgressIndicator(modifier = Modifier.size(22.dp), strokeWidth = 2.dp)
                    Spacer(Modifier.width(12.dp))
                    Text("Connecting to ${session.hostName}…", style = MaterialTheme.typography.bodyLarge)
                }
            }
            is SessionUiState.Reconnecting -> NorteCard {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    CircularProgressIndicator(modifier = Modifier.size(22.dp), strokeWidth = 2.dp)
                    Spacer(Modifier.width(12.dp))
                    Column {
                        Text(
                            text = "Reconnecting to ${session.hostName}…",
                            style = MaterialTheme.typography.bodyLarge,
                        )
                        Text(
                            text = "Attempt ${session.attempt}. The client reconnects automatically.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = NorteColors.TextMuted,
                        )
                    }
                }
                Spacer(Modifier.height(12.dp))
                OutlinedButton(onClick = viewModel::disconnectSession) {
                    Text("Stop reconnecting")
                }
            }
            is SessionUiState.Failed -> NorteCard {
                Text("Connection failed", style = MaterialTheme.typography.titleMedium)
                Spacer(Modifier.height(6.dp))
                Text(
                    text = session.message,
                    style = MaterialTheme.typography.bodyMedium,
                    color = NorteColors.Danger,
                )
                Spacer(Modifier.height(12.dp))
                Button(onClick = { viewModel.selectTab(ClientTab.Hosts) }) {
                    Text("Go to Hosts")
                }
            }
            is SessionUiState.Connected -> ConnectedSessionContent(session, viewModel)
        }
    }
}

@Composable
private fun ConnectedSessionContent(
    session: SessionUiState.Connected,
    viewModel: ClientViewModel,
) {
    val ownId = session.state.sessionId
    val ownPermissions = session.state.permissions
    val ownSummary = session.state.clientsList.firstOrNull { it.clientId == ownId }

    NorteCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f)) {
                Text(session.hostName, style = MaterialTheme.typography.titleMedium)
                Text(
                    text = "Connected · ${session.hostId.take(8)}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = NorteColors.TextMuted,
                )
            }
            StageBadge("CONNECTED", NorteColors.Success)
        }
        Spacer(Modifier.height(14.dp))
        InfoRow("Latency", session.latencyMs?.let { "$it ms" } ?: "measuring…")
        InfoRow("Heartbeat", "every 2 s")
        InfoRow("Your session", ownId.take(8))
        if (session.state.inputsPaused) {
            Spacer(Modifier.height(10.dp))
            WarningCard("All remote inputs are paused by the host.")
        }
        if (ownSummary?.muted == true) {
            Spacer(Modifier.height(10.dp))
            WarningCard("Your inputs are muted by the host.")
        }
    }

    Spacer(Modifier.height(16.dp))
    NorteCard {
        Text("Your permissions", style = MaterialTheme.typography.titleMedium)
        Spacer(Modifier.height(4.dp))
        Text(
            text = "Controlled by the host. Input injection arrives in M3.",
            style = MaterialTheme.typography.bodyMedium,
            color = NorteColors.TextMuted,
        )
        Spacer(Modifier.height(12.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            PermissionChip("G Gamepad", ownPermissions?.gamepad == true)
            PermissionChip("M Mouse", ownPermissions?.mouse == true)
            PermissionChip("K Keyboard", ownPermissions?.keyboard == true)
        }
    }

    Spacer(Modifier.height(16.dp))
    NorteCard {
        Text("Connected clients", style = MaterialTheme.typography.titleMedium)
        Spacer(Modifier.height(10.dp))
        for (client in session.state.clientsList) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = client.device.displayName.ifBlank { "Device" },
                            style = MaterialTheme.typography.bodyLarge,
                            fontWeight = FontWeight.SemiBold,
                        )
                        if (client.clientId == ownId) {
                            Spacer(Modifier.width(6.dp))
                            StageBadge("THIS DEVICE", NorteColors.Accent)
                        }
                        if (client.muted) {
                            Spacer(Modifier.width(6.dp))
                            StageBadge("MUTED", NorteColors.Warning)
                        }
                    }
                    Text(
                        text = "${client.device.platform.ifBlank { "unknown" }} · " +
                            "${client.device.deviceId.take(12)} · " +
                            permissionsSummary(client.permissions),
                        style = MaterialTheme.typography.bodyMedium,
                        color = NorteColors.TextMuted,
                    )
                }
            }
        }
    }

    Spacer(Modifier.height(16.dp))
    Button(
        onClick = viewModel::disconnectSession,
        colors = ButtonDefaults.buttonColors(
            containerColor = NorteColors.SurfaceRaised,
            contentColor = NorteColors.Danger,
        ),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Text("Disconnect")
    }
}

@Composable
private fun WarningCard(text: String) {
    val shape = RoundedCornerShape(NorteRadius.Md)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(NorteColors.Warning.copy(alpha = 0.14f))
            .border(1.dp, NorteColors.Warning, shape)
            .padding(10.dp),
    ) {
        Text(
            text = text,
            style = MaterialTheme.typography.bodyMedium,
            color = NorteColors.Warning,
        )
    }
}

@Composable
private fun PermissionChip(label: String, active: Boolean) {
    val shape = RoundedCornerShape(NorteRadius.Md)
    val borderColor = if (active) NorteColors.Success else NorteColors.BorderStrong
    val textColor = if (active) NorteColors.Success else NorteColors.TextMuted
    Box(
        modifier = Modifier
            .clip(shape)
            .background(if (active) NorteColors.Success.copy(alpha = 0.14f) else NorteColors.SurfaceRaised)
            .border(1.dp, borderColor, shape)
            .padding(horizontal = 10.dp, vertical = 7.dp),
    ) {
        Text(text = label, style = MaterialTheme.typography.labelMedium, color = textColor)
    }
}

private fun permissionsSummary(permissions: ClientPermissions?): String {
    if (permissions == null) return "No input permissions"
    val parts = buildList {
        if (permissions.mouse) add("Mouse")
        if (permissions.keyboard) add("Keyboard")
        if (permissions.gamepad) add("Gamepad")
    }
    return if (parts.isEmpty()) "No input permissions" else parts.joinToString(", ")
}

@Composable
private fun PlaceholderScreen(tab: ClientTab) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
    ) {
        Text(tab.label, style = MaterialTheme.typography.headlineLarge)
        Spacer(Modifier.height(6.dp))
        Text(
            text = tab.description,
            style = MaterialTheme.typography.bodyMedium,
            color = NorteColors.TextMuted,
        )
        Spacer(Modifier.height(20.dp))

        NorteCard {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    modifier = Modifier
                        .size(56.dp)
                        .clip(RoundedCornerShape(NorteRadius.Lg))
                        .background(NorteColors.Accent.copy(alpha = 0.14f)),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        painter = painterResource(tab.iconRes),
                        contentDescription = null,
                        tint = NorteColors.Accent,
                        modifier = Modifier.size(28.dp),
                    )
                }
                Spacer(Modifier.width(14.dp))
                Column {
                    Text(tab.label, style = MaterialTheme.typography.titleMedium)
                    Text(
                        text = tab.description,
                        style = MaterialTheme.typography.bodyMedium,
                        color = NorteColors.TextMuted,
                    )
                }
            }

            Spacer(Modifier.height(18.dp))
            if (tab.planned.isEmpty()) {
                Text(
                    text = "Available from the session dock while connected to a host.",
                    style = MaterialTheme.typography.bodyLarge,
                    color = NorteColors.TextMuted,
                )
            } else {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(
                        text = "PLANNED SCOPE",
                        style = MaterialTheme.typography.labelSmall,
                        color = NorteColors.TextMuted,
                    )
                    Spacer(Modifier.width(10.dp))
                    StageBadge("ARRIVES IN ${tab.stage}", NorteColors.Info)
                }
                Spacer(Modifier.height(10.dp))

                for (item in tab.planned) {
                    Row(modifier = Modifier.padding(vertical = 3.dp)) {
                        Text(
                            text = "•",
                            color = NorteColors.Accent,
                            modifier = Modifier.width(16.dp),
                        )
                        Text(text = item, style = MaterialTheme.typography.bodyLarge)
                    }
                }

                Spacer(Modifier.height(14.dp))
                Text(
                    text = "This screen is a placeholder; the feature is planned for a later milestone.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = NorteColors.TextMuted,
                )
            }
        }
    }
}

@Composable
private fun SettingsScreen(state: ClientUiState, viewModel: ClientViewModel) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
    ) {
        Text("Settings", style = MaterialTheme.typography.headlineLarge)
        Spacer(Modifier.height(6.dp))
        Text(
            text = "Client configuration, device identity and trusted hosts.",
            style = MaterialTheme.typography.bodyMedium,
            color = NorteColors.TextMuted,
        )
        Spacer(Modifier.height(20.dp))

        NorteCard {
            Text("Device", style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(4.dp))
            Text(
                text = "The display name is shown to the host when pairing or connecting.",
                style = MaterialTheme.typography.bodyMedium,
                color = NorteColors.TextMuted,
            )
            Spacer(Modifier.height(14.dp))
            OutlinedTextField(
                value = state.displayName,
                onValueChange = viewModel::updateDisplayName,
                label = { Text("Display name") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
                colors = norteTextFieldColors(),
            )
            Spacer(Modifier.height(12.dp))
            InfoRow("Device ID", viewModel.deviceId)
            InfoRow("Device key", "EC P-256 in Android Keystore")
            if (state.configError != null) {
                Spacer(Modifier.height(8.dp))
                Text(
                    text = state.configError,
                    style = MaterialTheme.typography.bodyMedium,
                    color = NorteColors.Danger,
                )
            }
        }

        Spacer(Modifier.height(16.dp))
        NorteCard {
            Text("Trusted hosts", style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(4.dp))
            Text(
                text = "Hosts whose certificate fingerprint is pinned on this device.",
                style = MaterialTheme.typography.bodyMedium,
                color = NorteColors.TextMuted,
            )
            Spacer(Modifier.height(10.dp))
            if (state.trustedHosts.isEmpty()) {
                Text(
                    text = "No trusted hosts yet.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = NorteColors.TextMuted,
                )
            } else {
                for (host in state.trustedHosts) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(vertical = 4.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(host.hostName, style = MaterialTheme.typography.bodyLarge)
                            Text(
                                text = "${host.address}:${host.port}",
                                style = MaterialTheme.typography.bodyMedium,
                                color = NorteColors.TextMuted,
                                fontFamily = FontFamily.Monospace,
                            )
                        }
                        TextButton(onClick = { viewModel.forgetHost(host.hostId) }) {
                            Text("Forget", color = NorteColors.Danger)
                        }
                    }
                }
            }
        }

        Spacer(Modifier.height(16.dp))
        NorteCard {
            Text("Appearance", style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(4.dp))
            Text(
                text = "Norte dark theme tokens applied to Compose.",
                style = MaterialTheme.typography.bodyMedium,
                color = NorteColors.TextMuted,
            )
            Spacer(Modifier.height(14.dp))
            val swatches = listOf(
                "bg" to NorteColors.Bg,
                "surface" to NorteColors.Surface,
                "surface-raised" to NorteColors.SurfaceRaised,
                "border" to NorteColors.Border,
                "text" to NorteColors.Text,
                "text-muted" to NorteColors.TextMuted,
                "accent" to NorteColors.Accent,
                "accent-strong" to NorteColors.AccentStrong,
                "success" to NorteColors.Success,
                "warning" to NorteColors.Warning,
                "danger" to NorteColors.Danger,
                "info" to NorteColors.Info,
            )
            for ((name, color) in swatches) {
                Row(
                    modifier = Modifier.padding(vertical = 3.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Box(
                        modifier = Modifier
                            .size(18.dp)
                            .clip(RoundedCornerShape(NorteRadius.Sm))
                            .background(color)
                            .border(1.dp, NorteColors.BorderStrong, RoundedCornerShape(NorteRadius.Sm)),
                    )
                    Spacer(Modifier.width(10.dp))
                    Text(
                        text = "$name  #${color.toHex()}",
                        style = MaterialTheme.typography.bodyMedium,
                        color = NorteColors.TextMuted,
                    )
                }
            }
        }

        Spacer(Modifier.height(16.dp))
        NorteCard {
            Text("About", style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(12.dp))
            InfoRow("App version", BuildConfig.VERSION_NAME)
            InfoRow("Protocol version", "1.0.0 (Protobuf v1)")
            InfoRow("Config file", state.configPath)
            InfoRow("Theme", "Norte · dark only")
            InfoRow("Icons", "Vector assets equivalent to Fluent set")
        }
    }
}

@Composable
private fun InfoRow(label: String, value: String) {
    Row(modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp)) {
        Text(
            text = "$label:",
            style = MaterialTheme.typography.bodyMedium,
            color = NorteColors.TextMuted,
            modifier = Modifier.width(112.dp),
        )
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium,
            fontFamily = FontFamily.Monospace,
            modifier = Modifier.weight(1f),
        )
    }
}

@Composable
private fun BottomBar(selected: ClientTab, onSelect: (ClientTab) -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(NorteColors.Surface),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(1.dp)
                .background(NorteColors.Border),
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 8.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            for (tab in ClientTab.entries) {
                val active = tab == selected
                val shape = RoundedCornerShape(NorteRadius.Md)
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clip(shape)
                        .background(
                            if (active) NorteColors.Accent.copy(alpha = 0.14f) else Color.Transparent,
                        )
                        .then(
                            if (active) Modifier.border(1.dp, NorteColors.Accent, shape) else Modifier,
                        )
                        .clickable { onSelect(tab) }
                        .padding(vertical = 8.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Icon(
                        painter = painterResource(tab.iconRes),
                        contentDescription = tab.label,
                        tint = if (active) NorteColors.Accent else NorteColors.TextMuted,
                        modifier = Modifier.size(24.dp),
                    )
                    Spacer(Modifier.height(3.dp))
                    Text(
                        text = tab.label,
                        style = MaterialTheme.typography.labelMedium,
                        color = if (active) NorteColors.Text else NorteColors.TextMuted,
                    )
                }
            }
        }
    }
}

@Composable
private fun ImmersiveSessionScreen(state: ClientUiState, viewModel: ClientViewModel) {
    val session = state.session as? SessionUiState.Connected ?: return
    val context = LocalContext.current
    var showQuickMenu by remember { mutableStateOf(false) }
    var showTrackpad by remember { mutableStateOf(false) }
    var showKeyboard by remember { mutableStateOf(false) }
    var showGamepadSettings by remember { mutableStateOf(false) }
    var notice by remember { mutableStateOf<String?>(null) }

    BackHandler(
        enabled = state.gamepadMode &&
            !showQuickMenu &&
            !showGamepadSettings &&
            !showTrackpad &&
            !showKeyboard,
    ) {
        viewModel.exitGamepadMode()
    }

    DisposableEffect(Unit) {
        val activity = context.findActivity()
        val previous = activity?.requestedOrientation
        activity?.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
        onDispose {
            activity?.requestedOrientation =
                previous ?: ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
    }

    LaunchedEffect(notice) {
        if (notice != null) {
            delay(2_200)
            notice = null
        }
    }

    Box(modifier = Modifier.fillMaxSize().background(Color.Black)) {
        Box(modifier = Modifier.fillMaxSize()) {
            AndroidView(
                factory = { ctx ->
                    SurfaceView(ctx).apply {
                        holder.addCallback(
                            object : SurfaceHolder.Callback {
                                override fun surfaceCreated(holder: SurfaceHolder) {
                                    viewModel.attachSurface(holder.surface)
                                }

                                override fun surfaceChanged(
                                    holder: SurfaceHolder,
                                    format: Int,
                                    width: Int,
                                    height: Int,
                                ) = Unit

                                override fun surfaceDestroyed(holder: SurfaceHolder) {
                                    viewModel.detachSurface()
                                }
                            },
                        )
                    }
                },
                modifier = Modifier
                    .align(if (state.gamepadMode) Alignment.TopCenter else Alignment.Center)
                    .fillMaxWidth()
                    .aspectRatio(16f / 9f)
                    .then(
                        if (state.gamepadMode) {
                            Modifier.statusBarsPadding().padding(top = 48.dp)
                        } else {
                            Modifier
                        },
                    ),
            )
        }

        val media = state.media
        if (media.error != null) {
            val shape = RoundedCornerShape(NorteRadius.Lg)
            Box(
                modifier = Modifier
                    .align(Alignment.Center)
                    .padding(24.dp)
                    .clip(shape)
                    .background(NorteColors.Surface.copy(alpha = 0.92f))
                    .border(1.dp, NorteColors.Danger, shape)
                    .padding(16.dp),
            ) {
                Text(
                    text = "Stream error: ${media.error}",
                    color = NorteColors.Danger,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        } else if (!media.active) {
            Column(
                modifier = Modifier.align(Alignment.Center),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                CircularProgressIndicator(modifier = Modifier.size(28.dp), strokeWidth = 2.dp)
                Spacer(Modifier.height(8.dp))
                Text(
                    text = "Starting stream…",
                    color = NorteColors.Text,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }

        if (state.gamepadMode) {
            GamepadOverlay(
                state = state,
                session = session,
                viewModel = viewModel,
            )
        }

        Row(
            modifier = Modifier
                .fillMaxWidth()
                .statusBarsPadding()
                .padding(horizontal = 12.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OverlayIconButton(
                iconRes = R.drawable.ic_menu,
                contentDescription = "Quick menu",
            ) {
                showQuickMenu = true
            }
            if (state.gamepadMode) {
                Spacer(Modifier.width(8.dp))
                GamepadSlotBadge(session.state.permissions.gamepad, session.state.permissions.gamepadSlot)
                Spacer(Modifier.width(8.dp))
                OverlayIconButton(
                    iconRes = R.drawable.ic_settings,
                    contentDescription = "Gamepad layout",
                ) {
                    showGamepadSettings = true
                }
            }
            Spacer(Modifier.weight(1f))
            TelemetryPill(session.latencyMs, media)
        }

        if (notice != null) {
            val shape = RoundedCornerShape(NorteRadius.Pill)
            Box(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(bottom = 108.dp)
                    .clip(shape)
                    .background(NorteColors.SurfaceOverlay.copy(alpha = 0.92f))
                    .border(1.dp, NorteColors.Border, shape)
                    .padding(horizontal = 14.dp, vertical = 8.dp),
            ) {
                Text(
                    text = notice.orEmpty(),
                    color = NorteColors.Text,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }

        if (!state.gamepadMode && !showTrackpad && !showKeyboard) {
            Row(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(bottom = 12.dp)
                    .clip(RoundedCornerShape(NorteRadius.Pill))
                    .background(NorteColors.SurfaceOverlay.copy(alpha = 0.88f))
                    .border(1.dp, NorteColors.Border, RoundedCornerShape(NorteRadius.Pill))
                    .padding(horizontal = 8.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                DockButton(
                    iconRes = R.drawable.ic_mouse,
                    label = "Mouse",
                    active = false,
                ) {
                    showKeyboard = false
                    showTrackpad = true
                }
                DockButton(
                    iconRes = R.drawable.ic_keyboard,
                    label = "Keyboard",
                    active = false,
                ) {
                    showTrackpad = false
                    showKeyboard = true
                }
                DockButton(
                    iconRes = R.drawable.ic_gamepad,
                    label = "Game",
                    active = state.gamepadMode,
                ) {
                    showTrackpad = false
                    showKeyboard = false
                    viewModel.enterGamepadMode()
                }
            }
        }

        if (showTrackpad) {
            TrackpadPanel(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(8.dp),
                viewModel = viewModel,
                onClose = { showTrackpad = false },
            )
        }

        if (showKeyboard) {
            KeyboardPanel(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .imePadding()
                    .padding(8.dp),
                viewModel = viewModel,
                onClose = { showKeyboard = false },
            )
        }

        if (showQuickMenu) {
            QuickMenuDialog(
                session = session,
                media = media,
                gamepadMode = state.gamepadMode,
                onDismiss = { showQuickMenu = false },
                onEnterGamepadMode = {
                    showQuickMenu = false
                    viewModel.enterGamepadMode()
                },
                onExitGamepadMode = {
                    showQuickMenu = false
                    viewModel.exitGamepadMode()
                },
                onOpenGamepadSettings = {
                    showQuickMenu = false
                    showGamepadSettings = true
                },
                onDisconnect = {
                    showQuickMenu = false
                    viewModel.disconnectSession()
                },
            )
        }

        if (showGamepadSettings) {
            GamepadSettingsDialog(
                state = state,
                viewModel = viewModel,
                onDismiss = { showGamepadSettings = false },
            )
        }
    }
}

@Composable
private fun GamepadSlotBadge(granted: Boolean, slot: Int) {
    val assigned = granted && slot in 1..4
    val shape = RoundedCornerShape(NorteRadius.Pill)
    Box(
        modifier = Modifier
            .clip(shape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.86f))
            .border(
                1.dp,
                if (assigned) NorteColors.Accent else NorteColors.Warning,
                shape,
            )
            .padding(horizontal = 12.dp, vertical = 8.dp),
    ) {
        Text(
            text = if (assigned) "P$slot" else "NO SLOT",
            color = if (assigned) NorteColors.Text else NorteColors.Warning,
            style = MaterialTheme.typography.labelMedium,
            fontFamily = FontFamily.Monospace,
            fontWeight = FontWeight.Bold,
        )
    }
}

@Composable
private fun OverlayIconButton(
    iconRes: Int,
    contentDescription: String,
    onClick: () -> Unit,
) {
    Box(
        modifier = Modifier
            .size(44.dp)
            .clip(CircleShape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.86f))
            .border(1.dp, NorteColors.Border, CircleShape)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painter = painterResource(iconRes),
            contentDescription = contentDescription,
            tint = NorteColors.Text,
            modifier = Modifier.size(22.dp),
        )
    }
}

@Composable
private fun TelemetryPill(latencyMs: Long?, media: MediaStats) {
    val shape = RoundedCornerShape(NorteRadius.Pill)
    val e2e = media.e2eP50Ms?.let { String.format(Locale.US, "%.0f ms", it) } ?: "—"
    val rtt = latencyMs?.let { "$it ms" } ?: "—"
    val text = "$rtt · ${media.fps} fps · $e2e"
    Box(
        modifier = Modifier
            .clip(shape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.86f))
            .border(1.dp, NorteColors.Border, shape)
            .padding(horizontal = 12.dp, vertical = 8.dp),
    ) {
        Text(
            text = text,
            color = NorteColors.Text,
            style = MaterialTheme.typography.labelMedium,
            fontFamily = FontFamily.Monospace,
        )
    }
}

@Composable
private fun DockButton(
    iconRes: Int,
    label: String,
    active: Boolean,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(NorteRadius.Md)
    Column(
        modifier = Modifier
            .clip(shape)
            .background(
                if (active) NorteColors.Accent.copy(alpha = 0.18f) else Color.Transparent,
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 6.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(
            painter = painterResource(iconRes),
            contentDescription = label,
            tint = if (active) NorteColors.Accent else NorteColors.Text,
            modifier = Modifier.size(24.dp),
        )
        Spacer(Modifier.height(2.dp))
        Text(
            text = label,
            color = if (active) NorteColors.Accent else NorteColors.TextMuted,
            style = MaterialTheme.typography.labelSmall,
        )
    }
}

@Composable
private fun QuickMenuDialog(
    session: SessionUiState.Connected,
    media: MediaStats,
    gamepadMode: Boolean,
    onDismiss: () -> Unit,
    onEnterGamepadMode: () -> Unit,
    onExitGamepadMode: () -> Unit,
    onOpenGamepadSettings: () -> Unit,
    onDisconnect: () -> Unit,
) {
    val ownId = session.state.sessionId
    val ownPermissions = session.state.permissions
    val ownSummary = session.state.clientsList.firstOrNull { it.clientId == ownId }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Session") },
        text = {
            Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
                Text(session.hostName, style = MaterialTheme.typography.titleMedium)
                Text(
                    text = "Host ${session.hostId.take(8)}",
                    style = MaterialTheme.typography.bodyMedium,
                    color = NorteColors.TextMuted,
                    fontFamily = FontFamily.Monospace,
                )
                Spacer(Modifier.height(12.dp))
                InfoRow("Latency", session.latencyMs?.let { "$it ms" } ?: "measuring…")
                InfoRow("Stream", "${media.width}×${media.height} @ ${media.fps} fps")
                InfoRow(
                    "End-to-end",
                    media.e2eP50Ms?.let {
                        String.format(Locale.US, "p50 %.0f ms · p95 %.0f ms", it, media.e2eP95Ms ?: it)
                    } ?: "measuring…",
                )
                InfoRow("Bitrate", "${media.bitrateKbps} kbps")
                InfoRow("Loss", "${media.lossPermille / 10.0}%")
                InfoRow(
                    "Permissions",
                    permissionsSummary(ownPermissions),
                )
                InfoRow(
                    "Clients",
                    session.state.clientsList.size.toString(),
                )
                if (session.state.inputsPaused) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = "All remote inputs are paused by the host.",
                        color = NorteColors.Warning,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                if (ownSummary?.muted == true) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        text = "Your inputs are muted by the host.",
                        color = NorteColors.Warning,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                Spacer(Modifier.height(10.dp))
                OutlinedButton(
                    onClick = if (gamepadMode) onExitGamepadMode else onEnterGamepadMode,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(if (gamepadMode) "Desktop controls" else "Game mode")
                }
                Spacer(Modifier.height(6.dp))
                OutlinedButton(
                    onClick = onOpenGamepadSettings,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text("Gamepad layout & profiles")
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDisconnect) {
                Text("Disconnect", color = NorteColors.Danger)
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Close") }
        },
    )
}

@Composable
private fun TrackpadPanel(
    modifier: Modifier,
    viewModel: ClientViewModel,
    onClose: () -> Unit,
) {
    var holdLeft by remember { mutableStateOf(false) }
    DisposableEffect(Unit) {
        onDispose {
            if (holdLeft) viewModel.sendMouseButton(1, false)
        }
    }
    val shape = RoundedCornerShape(NorteRadius.Lg)
    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(shape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.96f))
            .border(1.dp, NorteColors.Border, shape)
            .padding(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "Trackpad",
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = {
                if (holdLeft) {
                    viewModel.sendMouseButton(1, false)
                    holdLeft = false
                }
                onClose()
            }) {
                Text("Close")
            }
        }
        Spacer(Modifier.height(8.dp))
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(240.dp)
                .clip(RoundedCornerShape(NorteRadius.Md))
                .background(NorteColors.Surface)
                .border(1.dp, NorteColors.BorderStrong, RoundedCornerShape(NorteRadius.Md))
                .pointerInput(viewModel) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        var lastCentroid = down.position
                        var lastTwoFingerY: Float? = null
                        var pointerCount = 1
                        var moved = 0f
                        val downTime = SystemClock.uptimeMillis()
                        while (true) {
                            val event = awaitPointerEvent()
                            val pressed = event.changes.filter { it.pressed }
                            if (pressed.isEmpty()) break
                            val centroid = pressed.fold(Offset.Zero) { acc, change ->
                                acc + change.position
                            } / pressed.size.toFloat()
                            if (pressed.size >= 2) {
                                val previous = lastTwoFingerY
                                if (previous != null) {
                                    val deltaY = centroid.y - previous
                                    if (abs(deltaY) > 0.5f) {
                                        viewModel.sendMouseWheel(0f, -deltaY * 0.02f)
                                    }
                                }
                                lastTwoFingerY = centroid.y
                            } else {
                                val delta = centroid - lastCentroid
                                val distance = delta.getDistance()
                                if (distance > 0.5f) {
                                    viewModel.sendMouseMove(delta.x * 1.6f, delta.y * 1.6f)
                                    moved += distance
                                }
                                lastTwoFingerY = null
                            }
                            lastCentroid = centroid
                            pointerCount = pressed.size
                            event.changes.forEach { it.consume() }
                        }
                        if (pointerCount == 1 &&
                            moved < 14f &&
                            SystemClock.uptimeMillis() - downTime < 400
                        ) {
                            viewModel.sendMouseButton(1, true)
                            viewModel.sendMouseButton(1, false)
                        }
                    }
                },
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = "Drag to move · two fingers to scroll · tap to click",
                color = NorteColors.TextMuted,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(
                onClick = {
                    viewModel.sendMouseButton(1, true)
                    viewModel.sendMouseButton(1, false)
                },
                modifier = Modifier.weight(1f),
            ) {
                Text("Left")
            }
            OutlinedButton(
                onClick = {
                    viewModel.sendMouseButton(2, true)
                    viewModel.sendMouseButton(2, false)
                },
                modifier = Modifier.weight(1f),
            ) {
                Text("Right")
            }
            OutlinedButton(
                onClick = {
                    holdLeft = !holdLeft
                    viewModel.sendMouseButton(1, holdLeft)
                },
                modifier = Modifier.weight(1f),
                colors = if (holdLeft) {
                    ButtonDefaults.outlinedButtonColors(contentColor = NorteColors.Accent)
                } else {
                    ButtonDefaults.outlinedButtonColors()
                },
            ) {
                Text(if (holdLeft) "Holding" else "Hold")
            }
        }
    }
}

@Composable
private fun SmallKeyButton(label: String, onClick: () -> Unit) {
    OutlinedButton(
        onClick = onClick,
        contentPadding = PaddingValues(horizontal = 10.dp, vertical = 6.dp),
    ) {
        Text(label, style = MaterialTheme.typography.labelMedium)
    }
}

@Composable
private fun KeyboardPanel(
    modifier: Modifier,
    viewModel: ClientViewModel,
    onClose: () -> Unit,
) {
    var text by remember { mutableStateOf("") }
    val heldModifiers = remember { mutableStateListOf<String>() }
    fun releaseModifiers() {
        for (code in heldModifiers.toList()) {
            viewModel.sendKey(code, false)
        }
        heldModifiers.clear()
    }
    DisposableEffect(Unit) {
        onDispose { releaseModifiers() }
    }
    val shape = RoundedCornerShape(NorteRadius.Lg)
    Column(
        modifier = modifier
            .fillMaxWidth()
            .clip(shape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.96f))
            .border(1.dp, NorteColors.Border, shape)
            .padding(12.dp)
            .verticalScroll(rememberScrollState()),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                text = "Keyboard",
                style = MaterialTheme.typography.titleMedium,
                modifier = Modifier.weight(1f),
            )
            TextButton(onClick = {
                releaseModifiers()
                onClose()
            }) {
                Text("Close")
            }
        }
        Spacer(Modifier.height(8.dp))
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OutlinedTextField(
                value = text,
                onValueChange = { text = it },
                label = { Text("Text") },
                singleLine = true,
                modifier = Modifier.weight(1f),
                colors = norteTextFieldColors(),
            )
            Button(
                onClick = {
                    viewModel.sendText(text)
                    text = ""
                },
                enabled = text.isNotEmpty(),
            ) {
                Text("Send")
            }
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = "MODIFIERS",
            style = MaterialTheme.typography.labelSmall,
            color = NorteColors.TextMuted,
        )
        Spacer(Modifier.height(4.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            for ((label, code) in listOf(
                "Ctrl" to "ControlLeft",
                "Alt" to "AltLeft",
                "Shift" to "ShiftLeft",
                "Win" to "MetaLeft",
            )) {
                val active = code in heldModifiers
                val buttonShape = RoundedCornerShape(NorteRadius.Md)
                Box(
                    modifier = Modifier
                        .weight(1f)
                        .clip(buttonShape)
                        .background(
                            if (active) NorteColors.Accent.copy(alpha = 0.2f) else NorteColors.SurfaceRaised,
                        )
                        .border(
                            1.dp,
                            if (active) NorteColors.Accent else NorteColors.BorderStrong,
                            buttonShape,
                        )
                        .clickable {
                            if (active) {
                                viewModel.sendKey(code, false)
                                heldModifiers.remove(code)
                            } else {
                                viewModel.sendKey(code, true)
                                heldModifiers.add(code)
                            }
                        }
                        .padding(vertical = 8.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    Text(
                        text = label,
                        color = if (active) NorteColors.Text else NorteColors.TextMuted,
                        style = MaterialTheme.typography.labelMedium,
                    )
                }
            }
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = "KEYS & SHORTCUTS",
            style = MaterialTheme.typography.labelSmall,
            color = NorteColors.TextMuted,
        )
        Spacer(Modifier.height(4.dp))
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            for ((label, code) in listOf(
                "Tab" to "Tab",
                "Enter" to "Enter",
                "Esc" to "Escape",
                "Backspace" to "Backspace",
                "Space" to "Space",
                "Delete" to "Delete",
                "F4" to "F4",
                "A" to "KeyA",
                "C" to "KeyC",
                "V" to "KeyV",
                "Z" to "KeyZ",
            )) {
                SmallKeyButton(label) {
                    viewModel.sendKey(code, true)
                    viewModel.sendKey(code, false)
                }
            }
        }
        Spacer(Modifier.height(6.dp))
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            SmallKeyButton("Alt+Tab") {
                viewModel.sendShortcut(listOf("AltLeft"), "Tab")
            }
            SmallKeyButton("Alt+F4") {
                viewModel.sendShortcut(listOf("AltLeft"), "F4")
            }
            SmallKeyButton("Ctrl+C") {
                viewModel.sendShortcut(listOf("ControlLeft"), "KeyC")
            }
            SmallKeyButton("Ctrl+V") {
                viewModel.sendShortcut(listOf("ControlLeft"), "KeyV")
            }
            SmallKeyButton("Win") {
                viewModel.sendMediaKey("MetaLeft")
            }
        }
        Spacer(Modifier.height(10.dp))
        Text(
            text = "MEDIA & SYSTEM",
            style = MaterialTheme.typography.labelSmall,
            color = NorteColors.TextMuted,
        )
        Spacer(Modifier.height(4.dp))
        Row(
            modifier = Modifier.horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            for ((label, code) in listOf(
                "Vol-" to "VolumeDown",
                "Vol+" to "VolumeUp",
                "Mute" to "VolumeMute",
                "Play/Pause" to "MediaPlayPause",
                "Next" to "MediaTrackNext",
                "Prev" to "MediaTrackPrevious",
            )) {
                SmallKeyButton(label) { viewModel.sendMediaKey(code) }
            }
        }
    }
}

private fun Context.findActivity(): Activity? {
    var context = this
    while (context is ContextWrapper) {
        if (context is Activity) return context
        context = context.baseContext
    }
    return null
}

private fun Color.toHex(): String =
    Integer.toHexString(toArgb() and 0xFFFFFF).uppercase().padStart(6, '0')
