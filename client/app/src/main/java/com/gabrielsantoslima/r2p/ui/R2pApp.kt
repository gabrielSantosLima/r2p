package com.gabrielsantoslima.r2p.ui

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.gabrielsantoslima.r2p.BuildConfig
import com.gabrielsantoslima.r2p.data.TrustedHost
import com.gabrielsantoslima.r2p.discovery.DiscoveredHost
import com.gabrielsantoslima.r2p.protocol.v1.ClientPermissions
import com.gabrielsantoslima.r2p.ui.theme.NorteColors
import com.gabrielsantoslima.r2p.ui.theme.NorteRadius

@Composable
fun R2pApp(viewModel: ClientViewModel) {
    val state by viewModel.uiState.collectAsState()

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = NorteColors.Bg,
        contentColor = NorteColors.Text,
    ) {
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
private fun norteTextFieldColors() = OutlinedTextFieldDefaults.colors(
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

private fun Color.toHex(): String =
    Integer.toHexString(toArgb() and 0xFFFFFF).uppercase().padStart(6, '0')
