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
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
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
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.core.content.ContextCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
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
        Text(
            text = "r2p",
            style = MaterialTheme.typography.titleLarge,
            fontWeight = FontWeight.Bold,
            modifier = Modifier.weight(1f),
        )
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
    val scannerContext = context.findActivity() ?: context
    val qrScanner = remember(scannerContext) {
        val options = GmsBarcodeScannerOptions.Builder()
            .setBarcodeFormats(Barcode.FORMAT_QR_CODE)
            .enableAutoZoom()
            .build()
        GmsBarcodeScanning.getClient(scannerContext, options)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
    ) {
        Text("Hosts", style = MaterialTheme.typography.headlineLarge)
        Spacer(Modifier.height(12.dp))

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
                    Text(
                        text = if (state.scanning) "Scanning…" else "Local network",
                        style = MaterialTheme.typography.titleMedium,
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedButton(onClick = {
                        if (state.scanning) viewModel.stopScan() else viewModel.startScan()
                    }) {
                        Text(if (state.scanning) "Stop" else "Scan")
                    }
                }
            }
        }

        Spacer(Modifier.height(16.dp))
        NorteCard {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Connect with QR code", style = MaterialTheme.typography.titleMedium)
                    Spacer(Modifier.height(4.dp))
                    Text(
                        text = "Scan the QR code shown on the r2p host.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = NorteColors.TextMuted,
                    )
                }
                Spacer(Modifier.width(12.dp))
                OutlinedButton(onClick = {
                    qrScanner.startScan()
                        .addOnSuccessListener { barcode ->
                            val raw = barcode.rawValue
                            if (raw.isNullOrBlank()) {
                                viewModel.showNotice("QR code did not contain a host address")
                            } else {
                                viewModel.connectFromQr(raw)
                            }
                        }
                        .addOnFailureListener { error ->
                            viewModel.showNotice(error.message ?: "Could not scan QR code")
                        }
                }) {
                    Text("Scan QR")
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
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = state.manualHostInput,
                onValueChange = viewModel::updateManualHost,
                label = { Text("Host IP or IP:port") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
                colors = norteTextFieldColors(),
            )
            Spacer(Modifier.height(10.dp))
            OutlinedButton(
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
                    text = "No trusted hosts yet.",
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
        Spacer(Modifier.height(16.dp))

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
            is SessionUiState.Connected -> NorteCard {
                Text("Connected to ${session.hostName}", style = MaterialTheme.typography.titleMedium)
            }
        }
    }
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
        Spacer(Modifier.height(16.dp))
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
                Text(
                    text = tab.description,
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
        Spacer(Modifier.height(16.dp))

        NorteCard {
            Text("Device", style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = state.displayName,
                onValueChange = viewModel::updateDisplayName,
                label = { Text("Display name") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
                colors = norteTextFieldColors(),
            )
            Spacer(Modifier.height(12.dp))
            InfoRow("Device ID", viewModel.deviceId.take(8))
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
            Text("About", style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(12.dp))
            InfoRow("App version", BuildConfig.VERSION_NAME)
            InfoRow("Protocol version", "1.0.0")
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
    var showDisconnectConfirm by remember { mutableStateOf(false) }
    var showMetrics by remember { mutableStateOf(false) }
    var controlsLocked by remember { mutableStateOf(false) }
    var showUnlockButton by remember { mutableStateOf(false) }
    var unlockRevealTick by remember { mutableStateOf(0) }
    val imeVisible = WindowInsets.ime.getBottom(LocalDensity.current) > 0

    LaunchedEffect(showUnlockButton, unlockRevealTick) {
        if (showUnlockButton) {
            delay(5000)
            showUnlockButton = false
        }
    }

    fun lockControls() {
        controlsLocked = true
        showUnlockButton = false
        showQuickMenu = false
        showGamepadSettings = false
        showDisconnectConfirm = false
        showTrackpad = false
        showKeyboard = false
        showMetrics = false
    }

    BackHandler(
        enabled = controlsLocked ||
            state.gamepadEditingLayout ||
            showTrackpad ||
            showKeyboard ||
            (state.gamepadMode && !showQuickMenu && !showGamepadSettings),
    ) {
        when {
            controlsLocked -> {
                controlsLocked = false
                showUnlockButton = false
            }
            state.gamepadEditingLayout -> viewModel.setGamepadEditingLayout(false)
            showTrackpad -> showTrackpad = false
            showKeyboard -> showKeyboard = false
            state.gamepadMode -> viewModel.exitGamepadMode()
        }
    }

    DisposableEffect(Unit) {
        val activity = context.findActivity()
        val previous = activity?.requestedOrientation
        activity?.requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        val controller = activity?.window?.let { window ->
            WindowCompat.getInsetsController(window, window.decorView).also { controller ->
                controller.systemBarsBehavior =
                    WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                controller.hide(WindowInsetsCompat.Type.systemBars())
            }
        }
        onDispose {
            controller?.show(WindowInsetsCompat.Type.systemBars())
            activity?.requestedOrientation =
                previous ?: ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
    }

    Box(modifier = Modifier.fillMaxSize().background(Color.Black)) {
        BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
            val wide = maxWidth / maxHeight > 16f / 9f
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
                    .align(Alignment.Center)
                    .then(
                        if (wide) {
                            Modifier.fillMaxHeight().aspectRatio(16f / 9f)
                        } else {
                            Modifier.fillMaxWidth().aspectRatio(16f / 9f)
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

        if (!controlsLocked) {
            if (state.gamepadMode) {
                GamepadOverlay(
                    state = state,
                    session = session,
                    viewModel = viewModel,
                )
            } else if (showTrackpad) {
                TrackpadOverlay(
                    viewModel = viewModel,
                    onClose = { showTrackpad = false },
                )
            }
        }

        if (!controlsLocked && !(showKeyboard && imeVisible)) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .windowInsetsPadding(WindowInsets.safeDrawing)
                    .padding(horizontal = 12.dp, vertical = 8.dp),
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    if (state.gamepadMode) {
                        Spacer(Modifier.width(44.dp))
                        Spacer(Modifier.weight(1f))
                        OverlayIconButton(
                            iconRes = R.drawable.ic_menu,
                            contentDescription = "Quick menu",
                        ) {
                            showQuickMenu = true
                        }
                        Spacer(Modifier.width(8.dp))
                        GamepadSlotBadge(session.state.permissions.gamepad, session.state.permissions.gamepadSlot)
                        Spacer(Modifier.width(8.dp))
                        OverlayIconButton(
                            iconRes = R.drawable.ic_settings,
                            contentDescription = "Gamepad settings",
                        ) {
                            showGamepadSettings = true
                        }
                        Spacer(Modifier.weight(1f))
                        OverlayIconButton(
                            iconRes = R.drawable.ic_lock,
                            contentDescription = "Lock controls",
                        ) {
                            lockControls()
                        }
                    } else {
                        OverlayIconButton(
                            iconRes = R.drawable.ic_menu,
                            contentDescription = "Quick menu",
                        ) {
                            showQuickMenu = true
                        }
                        Spacer(Modifier.weight(1f))
                        MetricsToggle(
                            latencyMs = session.latencyMs,
                            media = media,
                            expanded = showMetrics,
                            onClick = { showMetrics = !showMetrics },
                        )
                        Spacer(Modifier.width(8.dp))
                        OverlayIconButton(
                            iconRes = R.drawable.ic_lock,
                            contentDescription = "Lock controls",
                        ) {
                            lockControls()
                        }
                    }
                }
                if (!state.gamepadMode && showMetrics) {
                    Spacer(Modifier.height(6.dp))
                    MetricsPanel(
                        latencyMs = session.latencyMs,
                        media = media,
                        modifier = Modifier.align(Alignment.End),
                    )
                }
            }
        }

        if (!controlsLocked && !state.gamepadMode) {
            Row(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .padding(bottom = 12.dp)
                    .clip(RoundedCornerShape(NorteRadius.Pill))
                    .background(NorteColors.Surface)
                    .border(1.dp, NorteColors.BorderStrong, RoundedCornerShape(NorteRadius.Pill))
                    .padding(horizontal = 8.dp, vertical = 6.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                DockButton(
                    iconRes = R.drawable.ic_mouse,
                    label = "Mouse",
                    active = showTrackpad,
                ) {
                    showKeyboard = false
                    showTrackpad = !showTrackpad
                }
                DockButton(
                    iconRes = R.drawable.ic_keyboard,
                    label = "Keyboard",
                    active = showKeyboard,
                ) {
                    showTrackpad = false
                    showKeyboard = !showKeyboard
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

        if (!controlsLocked && showKeyboard) {
            KeyboardPanel(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .navigationBarsPadding()
                    .imePadding()
                    .padding(
                        start = 12.dp,
                        end = 12.dp,
                        bottom = if (imeVisible) 8.dp else 76.dp,
                    ),
                viewModel = viewModel,
                imeVisible = imeVisible,
                onClose = { showKeyboard = false },
            )
        }

        if (controlsLocked) {
            Box(
                modifier = Modifier
                    .fillMaxSize()
                    .pointerInput(Unit) {
                        detectTapGestures(
                            onTap = {
                                showUnlockButton = true
                                unlockRevealTick += 1
                            },
                        )
                    },
            )
            if (showUnlockButton) {
                UnlockControlsButton(
                    modifier = Modifier.align(Alignment.Center),
                    onClick = {
                        controlsLocked = false
                        showUnlockButton = false
                    },
                )
            }
        }

        if (showQuickMenu) {
            QuickMenuDialog(
                session = session,
                media = media,
                gamepadMode = state.gamepadMode,
                onDismiss = { showQuickMenu = false },
                onEnterGamepadMode = {
                    showQuickMenu = false
                    showTrackpad = false
                    showKeyboard = false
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
                    showDisconnectConfirm = true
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

        if (showDisconnectConfirm) {
            AlertDialog(
                onDismissRequest = { showDisconnectConfirm = false },
                title = { Text("Disconnect?") },
                text = { Text("The session will end and the host will release all inputs.") },
                confirmButton = {
                    TextButton(
                        onClick = {
                            showDisconnectConfirm = false
                            viewModel.disconnectSession()
                        },
                    ) {
                        Text("Disconnect", color = NorteColors.Danger)
                    }
                },
                dismissButton = {
                    TextButton(onClick = { showDisconnectConfirm = false }) { Text("Cancel") }
                },
            )
        }
    }
}

@Composable
private fun UnlockControlsButton(
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(NorteRadius.Pill)
    Row(
        modifier = modifier
            .clip(shape)
            .background(NorteColors.Surface)
            .border(1.dp, NorteColors.Accent, shape)
            .clickable(onClick = onClick)
            .padding(horizontal = 20.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Icon(
            painter = painterResource(R.drawable.ic_lock),
            contentDescription = null,
            tint = NorteColors.Text,
            modifier = Modifier.size(20.dp),
        )
        Text(
            text = "Unlock",
            color = NorteColors.Text,
            style = MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.Bold,
        )
    }
}

@Composable
private fun GamepadSlotBadge(granted: Boolean, slot: Int) {
    val assigned = granted && slot in 1..4
    val label = when {
        !granted -> "No access"
        !assigned -> "No slot"
        else -> "P$slot"
    }
    val shape = RoundedCornerShape(NorteRadius.Md)
    Box(
        modifier = Modifier
            .clip(shape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.86f))
            .border(
                1.dp,
                if (assigned) NorteColors.Accent else NorteColors.Warning,
                shape,
            )
            .padding(horizontal = 10.dp, vertical = 6.dp),
    ) {
        Text(
            text = label,
            color = if (assigned) NorteColors.Text else NorteColors.Warning,
            style = MaterialTheme.typography.labelMedium,
            fontFamily = if (assigned) FontFamily.Monospace else FontFamily.Default,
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
private fun MetricsToggle(
    latencyMs: Long?,
    media: MediaStats,
    expanded: Boolean,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(NorteRadius.Md)
    val rtt = latencyMs?.let { "$it ms" } ?: "—"
    Row(
        modifier = Modifier
            .clip(shape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.86f))
            .border(1.dp, if (expanded) NorteColors.Accent else NorteColors.Border, shape)
            .clickable(onClick = onClick)
            .padding(start = 10.dp, end = 6.dp, top = 6.dp, bottom = 6.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(
            text = "RTT $rtt",
            color = NorteColors.Text,
            style = MaterialTheme.typography.labelSmall,
            fontFamily = FontFamily.Monospace,
        )
        Icon(
            painter = painterResource(R.drawable.ic_chevron_down),
            contentDescription = if (expanded) "Collapse metrics" else "Expand metrics",
            tint = NorteColors.TextMuted,
            modifier = Modifier.size(16.dp).then(
                if (expanded) Modifier.rotate(180f) else Modifier,
            ),
        )
    }
}

@Composable
private fun MetricsPanel(
    latencyMs: Long?,
    media: MediaStats,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(NorteRadius.Lg)
    val rtt = latencyMs?.let { "$it ms" } ?: "—"
    val fps = if (media.fps > 0) "${media.fps}" else "—"
    val p50 = media.e2eP50Ms?.let { String.format(Locale.US, "%.0f ms", it) } ?: "—"
    val p95 = media.e2eP95Ms?.let { String.format(Locale.US, "%.0f ms", it) } ?: "—"
    val bitrate = if (media.bitrateKbps > 0) {
        String.format(Locale.US, "%.1f Mbps", media.bitrateKbps / 1000.0)
    } else {
        "—"
    }
    val loss = if (media.active) "${media.lossPermille / 10.0}%" else "—"
    Column(
        modifier = modifier
            .width(220.dp)
            .clip(shape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.94f))
            .border(1.dp, NorteColors.Border, shape)
            .padding(horizontal = 12.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        MetricRow("RTT", rtt)
        MetricRow("FPS", fps)
        MetricRow("E2E p50", p50)
        MetricRow("E2E p95", p95)
        MetricRow("Bitrate", bitrate)
        MetricRow("Loss", loss)
    }
}

@Composable
private fun MetricRow(label: String, value: String) {
    Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelSmall,
            color = NorteColors.TextMuted,
            modifier = Modifier.weight(1f),
        )
        Text(
            text = value,
            style = MaterialTheme.typography.labelSmall,
            color = NorteColors.Text,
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
    Dialog(
        onDismissRequest = onDismiss,
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        BoxWithConstraints(
            modifier = Modifier
                .fillMaxSize()
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .padding(16.dp),
            contentAlignment = Alignment.Center,
        ) {
            val bodyMax = maxOf(120.dp, maxHeight - 100.dp)
            Surface(
                shape = RoundedCornerShape(NorteRadius.Lg),
                color = NorteColors.Surface,
                border = BorderStroke(1.dp, NorteColors.Border),
                modifier = Modifier.widthIn(max = 760.dp).fillMaxWidth(),
            ) {
                Column(modifier = Modifier.padding(20.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Session",
                            style = MaterialTheme.typography.titleLarge,
                            modifier = Modifier.weight(1f),
                        )
                        TextButton(onClick = onDismiss) { Text("Close") }
                    }
                    Spacer(Modifier.height(8.dp))
                    Row(modifier = Modifier.heightIn(max = bodyMax)) {
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .verticalScroll(rememberScrollState()),
                        ) {
                            Text(session.hostName, style = MaterialTheme.typography.titleMedium)
                            Text(
                                text = "Host ID ${session.hostId.take(8)}",
                                style = MaterialTheme.typography.bodyMedium,
                                color = NorteColors.TextMuted,
                                fontFamily = FontFamily.Monospace,
                            )
                            Spacer(Modifier.height(12.dp))
                            InfoRow("RTT", session.latencyMs?.let { "$it ms" } ?: "—")
                            InfoRow("Stream", "${media.width}×${media.height} @ ${media.fps} fps")
                            InfoRow(
                                "E2E p50",
                                media.e2eP50Ms?.let { String.format(Locale.US, "%.0f ms", it) } ?: "—",
                            )
                            InfoRow(
                                "E2E p95",
                                media.e2eP95Ms?.let { String.format(Locale.US, "%.0f ms", it) } ?: "—",
                            )
                            InfoRow(
                                "Bitrate",
                                if (media.bitrateKbps > 0) {
                                    String.format(Locale.US, "%.1f Mbps", media.bitrateKbps / 1000.0)
                                } else {
                                    "—"
                                },
                            )
                            InfoRow("Loss", "${media.lossPermille / 10.0}%")
                            InfoRow("Permissions", permissionsSummary(ownPermissions))
                            InfoRow("Clients", session.state.clientsList.size.toString())
                            if (session.state.inputsPaused) {
                                Spacer(Modifier.height(8.dp))
                                Text(
                                    text = "Remote inputs are paused by the host.",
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
                        }
                        Spacer(Modifier.width(20.dp))
                        Column(
                            modifier = Modifier.width(220.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            OutlinedButton(
                                onClick = if (gamepadMode) onExitGamepadMode else onEnterGamepadMode,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text(if (gamepadMode) "Exit game mode" else "Enter game mode")
                            }
                            OutlinedButton(
                                onClick = onOpenGamepadSettings,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text("Gamepad settings")
                            }
                            OutlinedButton(
                                onClick = onDisconnect,
                                modifier = Modifier.fillMaxWidth(),
                                colors = ButtonDefaults.outlinedButtonColors(
                                    contentColor = NorteColors.Danger,
                                ),
                            ) {
                                Text("Disconnect")
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun TrackpadOverlay(
    viewModel: ClientViewModel,
    onClose: () -> Unit,
) {
    var holdLeft by remember { mutableStateOf(false) }
    var leftDown by remember { mutableStateOf(false) }
    var rightDown by remember { mutableStateOf(false) }
    var showHint by remember { mutableStateOf(true) }
    val hintAlpha by animateFloatAsState(
        targetValue = if (showHint) 1f else 0f,
        animationSpec = tween(350),
        label = "trackpadHint",
    )
    LaunchedEffect(Unit) {
        delay(5000)
        showHint = false
    }
    fun releaseAll() {
        if (leftDown) {
            leftDown = false
            viewModel.sendMouseButton(1, false)
        }
        if (rightDown) {
            rightDown = false
            viewModel.sendMouseButton(2, false)
        }
        if (holdLeft) {
            holdLeft = false
            viewModel.sendMouseButton(1, false)
        }
    }
    DisposableEffect(Unit) {
        onDispose { releaseAll() }
    }
    Box(modifier = Modifier.fillMaxSize()) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .pointerInput(viewModel) {
                    awaitEachGesture {
                        val down = awaitFirstDown(requireUnconsumed = false)
                        showHint = false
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
        )
        if (hintAlpha > 0.01f) {
            Row(
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .navigationBarsPadding()
                    .padding(start = 16.dp, bottom = 84.dp)
                    .alpha(hintAlpha)
                    .clip(RoundedCornerShape(NorteRadius.Pill))
                    .background(NorteColors.SurfaceOverlay.copy(alpha = 0.72f))
                    .border(1.dp, NorteColors.Border, RoundedCornerShape(NorteRadius.Pill))
                    .padding(horizontal = 12.dp, vertical = 6.dp),
            ) {
                Text(
                    text = "Drag to move. Two fingers to scroll. Tap to click.",
                    color = NorteColors.TextMuted,
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
        Row(
            modifier = Modifier
                .align(Alignment.BottomEnd)
                .navigationBarsPadding()
                .padding(end = 16.dp, bottom = 84.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            TrackpadControlButton(
                label = "Left",
                active = leftDown || holdLeft,
                onPress = {
                    if (!holdLeft) {
                        leftDown = true
                        viewModel.sendMouseButton(1, true)
                    }
                },
                onRelease = {
                    if (leftDown) {
                        leftDown = false
                        viewModel.sendMouseButton(1, false)
                    }
                },
            )
            TrackpadControlButton(
                label = "Right",
                active = rightDown,
                onPress = {
                    rightDown = true
                    viewModel.sendMouseButton(2, true)
                },
                onRelease = {
                    if (rightDown) {
                        rightDown = false
                        viewModel.sendMouseButton(2, false)
                    }
                },
            )
            TrackpadControlButton(
                label = if (holdLeft) "Holding" else "Hold",
                active = holdLeft,
                onPress = {
                    holdLeft = !holdLeft
                    viewModel.sendMouseButton(1, holdLeft)
                },
                onRelease = {},
            )
            TrackpadCloseButton(
                onClick = {
                    releaseAll()
                    onClose()
                },
            )
        }
    }
}

@Composable
private fun TrackpadControlButton(
    label: String,
    active: Boolean,
    modifier: Modifier = Modifier,
    onPress: () -> Unit,
    onRelease: () -> Unit,
) {
    val shape = RoundedCornerShape(NorteRadius.Md)
    Box(
        modifier = modifier
            .height(48.dp)
            .clip(shape)
            .background(
                if (active) {
                    NorteColors.Accent
                } else {
                    NorteColors.SurfaceOverlay.copy(alpha = 0.80f)
                },
            )
            .border(1.dp, if (active) NorteColors.Accent else NorteColors.BorderStrong, shape)
            .pointerInput(Unit) {
                detectTapGestures(
                    onPress = {
                        onPress()
                        try {
                            tryAwaitRelease()
                        } finally {
                            onRelease()
                        }
                    },
                )
            }
            .padding(horizontal = 18.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = if (active) NorteColors.AccentContrast else NorteColors.Text,
            style = MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.Bold,
        )
    }
}

@Composable
private fun TrackpadCloseButton(onClick: () -> Unit) {
    val shape = CircleShape
    Box(
        modifier = Modifier
            .size(48.dp)
            .clip(shape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.80f))
            .border(1.dp, NorteColors.BorderStrong, shape)
            .clickable(onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painter = painterResource(R.drawable.ic_close),
            contentDescription = "Close trackpad",
            tint = NorteColors.Text,
            modifier = Modifier.size(22.dp),
        )
    }
}

@Composable
private fun SmallKeyButton(label: String, onClick: () -> Unit) {
    val shape = RoundedCornerShape(NorteRadius.Md)
    Box(
        modifier = Modifier
            .height(38.dp)
            .clip(shape)
            .background(NorteColors.SurfaceRaised)
            .border(1.dp, NorteColors.BorderStrong, shape)
            .clickable(onClick = onClick)
            .padding(horizontal = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = NorteColors.Text,
            style = MaterialTheme.typography.labelMedium,
            maxLines = 1,
        )
    }
}

@Composable
private fun ModifierChip(
    label: String,
    active: Boolean,
    modifier: Modifier = Modifier,
    onClick: () -> Unit,
) {
    val shape = RoundedCornerShape(NorteRadius.Md)
    Box(
        modifier = modifier
            .clip(shape)
            .background(
                if (active) NorteColors.Accent.copy(alpha = 0.2f) else NorteColors.SurfaceRaised,
            )
            .border(
                1.dp,
                if (active) NorteColors.Accent else NorteColors.BorderStrong,
                shape,
            )
            .clickable(onClick = onClick)
            .padding(horizontal = 12.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = if (active) NorteColors.Text else NorteColors.TextMuted,
            style = MaterialTheme.typography.labelMedium,
        )
    }
}

@Composable
private fun KeyboardPanel(
    modifier: Modifier,
    viewModel: ClientViewModel,
    imeVisible: Boolean,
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
    fun toggleModifier(code: String) {
        if (code in heldModifiers) {
            viewModel.sendKey(code, false)
            heldModifiers.remove(code)
        } else {
            viewModel.sendKey(code, true)
            heldModifiers.add(code)
        }
    }
    DisposableEffect(Unit) {
        onDispose { releaseModifiers() }
    }
    val shape = RoundedCornerShape(NorteRadius.Lg)
    val sendColors = ButtonDefaults.buttonColors(
        disabledContainerColor = NorteColors.Border,
        disabledContentColor = NorteColors.TextMuted,
    )
    val modifiers = listOf(
        "Ctrl" to "ControlLeft",
        "Alt" to "AltLeft",
        "Shift" to "ShiftLeft",
        "Win" to "MetaLeft",
    )
    val keys = listOf(
        "Tab" to "Tab",
        "Enter" to "Enter",
        "Esc" to "Escape",
        "Backspace" to "Backspace",
        "Space" to "Space",
        "Delete" to "Delete",
    )
    val extraKeys = listOf(
        "F4" to "F4",
        "A" to "KeyA",
        "C" to "KeyC",
        "V" to "KeyV",
        "Z" to "KeyZ",
    )
    val media = listOf(
        "Vol-" to "VolumeDown",
        "Vol+" to "VolumeUp",
        "Mute" to "VolumeMute",
        "Play/Pause" to "MediaPlayPause",
        "Next" to "MediaTrackNext",
        "Prev" to "MediaTrackPrevious",
    )
    Column(
        modifier = modifier
            .widthIn(max = 720.dp)
            .fillMaxWidth()
            .clip(shape)
            .background(NorteColors.Surface)
            .border(1.dp, NorteColors.BorderStrong, shape)
            .padding(if (imeVisible) 8.dp else 12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            OutlinedTextField(
                value = text,
                onValueChange = { text = it },
                placeholder = { Text("Text") },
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
                modifier = Modifier.height(56.dp),
                contentPadding = PaddingValues(horizontal = 14.dp),
                colors = sendColors,
            ) {
                Text("Send")
            }
            TextButton(
                onClick = {
                    releaseModifiers()
                    onClose()
                },
                contentPadding = PaddingValues(horizontal = 8.dp, vertical = 0.dp),
            ) {
                Text("Close")
            }
        }
        Spacer(Modifier.height(if (imeVisible) 6.dp else 4.dp))
        if (imeVisible) {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                for ((label, code) in modifiers) {
                    ModifierChip(
                        label = label,
                        active = code in heldModifiers,
                        modifier = Modifier.height(36.dp),
                    ) { toggleModifier(code) }
                }
                for ((label, code) in keys) {
                    SmallKeyButton(label) {
                        viewModel.sendKey(code, true)
                        viewModel.sendKey(code, false)
                    }
                }
            }
        } else {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .height(122.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight(),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        for ((label, code) in modifiers) {
                            ModifierChip(
                                label = label,
                                active = code in heldModifiers,
                                modifier = Modifier
                                    .weight(1f)
                                    .height(38.dp),
                            ) { toggleModifier(code) }
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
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
                    }
                }
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .fillMaxHeight(),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        for ((label, code) in keys) {
                            SmallKeyButton(label) {
                                viewModel.sendKey(code, true)
                                viewModel.sendKey(code, false)
                            }
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        for ((label, code) in extraKeys) {
                            SmallKeyButton(label) {
                                viewModel.sendKey(code, true)
                                viewModel.sendKey(code, false)
                            }
                        }
                    }
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        for ((label, code) in media) {
                            SmallKeyButton(label) { viewModel.sendMediaKey(code) }
                        }
                    }
                }
            }
        }
    }
}

private fun permissionsSummary(permissions: ClientPermissions): String {
    val parts = mutableListOf<String>()
    if (permissions.mouse) parts += "Mouse"
    if (permissions.keyboard) parts += "Keyboard"
    if (permissions.gamepad) {
        parts += if (permissions.gamepadSlot in 1..4) {
            "Gamepad P${permissions.gamepadSlot}"
        } else {
            "Gamepad"
        }
    }
    return if (parts.isEmpty()) "None" else parts.joinToString(", ")
}

private fun Context.findActivity(): Activity? {
    var context = this
    while (context is ContextWrapper) {
        if (context is Activity) return context
        context = context.baseContext
    }
    return null
}
