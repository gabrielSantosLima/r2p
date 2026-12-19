package com.gabrielsantoslima.r2p.ui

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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.gabrielsantoslima.r2p.BuildConfig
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
                    ClientTab.Settings -> SettingsScreen(
                        state = state,
                        onDisplayNameChange = viewModel::updateDisplayName,
                    )
                    else -> PlaceholderScreen(state.tab)
                }
            }
            BottomBar(selected = state.tab, onSelect = viewModel::selectTab)
        }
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
        StageBadge("M1 · FOUNDATION", NorteColors.Accent)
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
                text = "This screen is a placeholder in M1; no product feature is implemented yet.",
                style = MaterialTheme.typography.bodyMedium,
                color = NorteColors.TextMuted,
            )
        }
    }
}

@Composable
private fun SettingsScreen(
    state: ClientUiState,
    onDisplayNameChange: (String) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
    ) {
        Text("Settings", style = MaterialTheme.typography.headlineLarge)
        Spacer(Modifier.height(6.dp))
        Text(
            text = "Client configuration is stored locally and persists across launches.",
            style = MaterialTheme.typography.bodyMedium,
            color = NorteColors.TextMuted,
        )
        Spacer(Modifier.height(20.dp))

        NorteCard {
            Text("Device", style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.height(4.dp))
            Text(
                text = "The display name will be shown to the host when pairing arrives in M2.",
                style = MaterialTheme.typography.bodyMedium,
                color = NorteColors.TextMuted,
            )
            Spacer(Modifier.height(14.dp))
            OutlinedTextField(
                value = state.displayName,
                onValueChange = onDisplayNameChange,
                label = { Text("Display name") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
                colors = OutlinedTextFieldDefaults.colors(
                    focusedTextColor = NorteColors.Text,
                    unfocusedTextColor = NorteColors.Text,
                    focusedContainerColor = NorteColors.SurfaceOverlay,
                    unfocusedContainerColor = NorteColors.SurfaceOverlay,
                    cursorColor = NorteColors.Accent,
                    focusedBorderColor = NorteColors.Accent,
                    unfocusedBorderColor = NorteColors.BorderStrong,
                    focusedLabelColor = NorteColors.Accent,
                    unfocusedLabelColor = NorteColors.TextMuted,
                ),
            )
            if (state.error != null) {
                Spacer(Modifier.height(8.dp))
                Text(
                    text = state.error,
                    style = MaterialTheme.typography.bodyMedium,
                    color = NorteColors.Danger,
                )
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
