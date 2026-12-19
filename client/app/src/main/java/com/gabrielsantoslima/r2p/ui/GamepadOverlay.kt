package com.gabrielsantoslima.r2p.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.gabrielsantoslima.r2p.data.GamepadProfile
import com.gabrielsantoslima.r2p.ui.theme.NorteColors
import com.gabrielsantoslima.r2p.ui.theme.NorteRadius
import kotlin.math.sqrt

object GamepadButtons {
    const val A = 1
    const val B = 2
    const val X = 4
    const val Y = 8
    const val LEFT_BUMPER = 16
    const val RIGHT_BUMPER = 32
    const val BACK = 64
    const val START = 128
    const val LEFT_STICK = 256
    const val RIGHT_STICK = 512
    const val GUIDE = 1024

    const val DPAD_UP = 1
    const val DPAD_DOWN = 2
    const val DPAD_LEFT = 4
    const val DPAD_RIGHT = 8
}

class GamepadInputState {
    var buttons by mutableStateOf(0)
    var dpad by mutableStateOf(0)
    var leftX by mutableStateOf(0f)
    var leftY by mutableStateOf(0f)
    var rightX by mutableStateOf(0f)
    var rightY by mutableStateOf(0f)
    var leftTrigger by mutableStateOf(0f)
    var rightTrigger by mutableStateOf(0f)

    fun snapshot(profile: GamepadProfile): GamepadSample {
        val left = applyStick(leftX, leftY, profile.deadzone, profile.sensitivity)
        val right = applyStick(rightX, rightY, profile.deadzone, profile.sensitivity)
        return GamepadSample(
            buttons = buttons,
            dpad = dpad,
            leftX = left.first,
            leftY = left.second,
            rightX = right.first,
            rightY = right.second,
            leftTrigger = leftTrigger,
            rightTrigger = rightTrigger,
        )
    }

    fun setButton(mask: Int, pressed: Boolean) {
        buttons = if (pressed) buttons or mask else buttons and mask.inv()
    }

    fun setDpad(mask: Int, pressed: Boolean) {
        dpad = if (pressed) dpad or mask else dpad and mask.inv()
    }

    fun neutral() {
        buttons = 0
        dpad = 0
        leftX = 0f
        leftY = 0f
        rightX = 0f
        rightY = 0f
        leftTrigger = 0f
        rightTrigger = 0f
    }
}

private fun applyStick(x: Float, y: Float, deadzone: Float, sensitivity: Float): Pair<Float, Float> {
    val magnitude = sqrt(x * x + y * y)
    if (magnitude <= deadzone || magnitude == 0f) return 0f to 0f
    val scaled = (((magnitude - deadzone) / (1f - deadzone)).coerceIn(0f, 1f) * sensitivity)
        .coerceAtMost(1f)
    val factor = scaled / magnitude
    return (x * factor) to (y * factor)
}

@Composable
fun GamepadOverlay(
    state: ClientUiState,
    session: SessionUiState.Connected,
    viewModel: ClientViewModel,
) {
    val profile = state.activeGamepadProfile
    val editing = state.gamepadEditingLayout
    val input = remember { GamepadInputState() }
    val layoutState = remember(profile.id) { mutableStateOf(profile.layout) }
    LaunchedEffect(profile.layout) {
        layoutState.value = profile.layout
    }
    val currentProfile by rememberUpdatedState(profile)
    val send = {
        viewModel.sendGamepadSample(input.snapshot(currentProfile))
    }
    DisposableEffect(Unit) {
        onDispose {
            input.neutral()
            viewModel.sendGamepadSample(input.snapshot(currentProfile))
        }
    }

    val ownPermissions = session.state.permissions
    val ownSummary = session.state.clientsList.firstOrNull { it.clientId == session.state.sessionId }
    val slot = ownPermissions.gamepadSlot
    val hasGamepad = ownPermissions.gamepad && slot in 1..4
    val lockedReason = when {
        !hasGamepad -> "Gamepad permission not granted by host"
        ownSummary?.muted == true -> "Inputs muted by host"
        session.state.inputsPaused -> "All remote inputs are paused by host"
        else -> null
    }

    var lastInput by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(lastInput) {
        if (lastInput != null) {
            kotlinx.coroutines.delay(1_500)
            lastInput = null
        }
    }

    fun markInput(label: String) {
        lastInput = label
    }

    Box(modifier = Modifier.fillMaxSize()) {
        BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
            val layout = layoutState.value
            val scale = layout.scale
            val widthPx = constraints.maxWidth.toFloat().coerceAtLeast(1f)
            val heightPx = constraints.maxHeight.toFloat().coerceAtLeast(1f)

            fun Modifier.draggableGroup(
                x: Float,
                y: Float,
                onMove: (Float, Float) -> Unit,
            ): Modifier = if (editing) {
                this.pointerInput(profile.id, editing) {
                    detectDragGestures(
                        onDragEnd = { viewModel.updateGamepadLayout(layoutState.value) },
                        onDragCancel = { viewModel.updateGamepadLayout(layoutState.value) },
                    ) { change, dragAmount ->
                        change.consume()
                        onMove(dragAmount.x / widthPx, dragAmount.y / heightPx)
                    }
                }.alpha(0.72f)
            } else {
                this
            }

            // Analog triggers (top corners).
            GamepadTriggerControl(
                label = "L2",
                value = input.leftTrigger,
                modifier = Modifier
                    .offset(x = maxWidth * 0.15f - 60.dp * scale, y = maxHeight * 0.40f - 32.dp)
                    .size(width = 120.dp * scale, height = 64.dp),
                onValueChange = { value ->
                    input.leftTrigger = value
                    send()
                },
                onRelease = {
                    input.leftTrigger = 0f
                    send()
                },
            )
            GamepadTriggerControl(
                label = "R2",
                value = input.rightTrigger,
                modifier = Modifier
                    .offset(x = maxWidth * 0.85f - 60.dp * scale, y = maxHeight * 0.40f - 32.dp)
                    .size(width = 120.dp * scale, height = 64.dp),
                onValueChange = { value ->
                    input.rightTrigger = value
                    send()
                },
                onRelease = {
                    input.rightTrigger = 0f
                    send()
                },
            )

            // Bumpers.
            GamepadHoldButton(
                label = "LB",
                modifier = Modifier
                    .offset(x = maxWidth * 0.15f - 50.dp * scale, y = maxHeight * 0.47f - 22.dp)
                    .size(width = 100.dp * scale, height = 44.dp),
                onPressedChange = { pressed ->
                    input.setButton(GamepadButtons.LEFT_BUMPER, pressed)
                    if (pressed) markInput("LB")
                    send()
                },
            )
            GamepadHoldButton(
                label = "RB",
                modifier = Modifier
                    .offset(x = maxWidth * 0.85f - 50.dp * scale, y = maxHeight * 0.47f - 22.dp)
                    .size(width = 100.dp * scale, height = 44.dp),
                onPressedChange = { pressed ->
                    input.setButton(GamepadButtons.RIGHT_BUMPER, pressed)
                    if (pressed) markInput("RB")
                    send()
                },
            )

            // Left stick.
            val stickSize = 148.dp * scale
            GamepadStick(
                label = "L",
                modifier = Modifier
                    .offset(
                        x = maxWidth * layout.leftStickX - stickSize / 2,
                        y = maxHeight * layout.leftStickY - stickSize / 2,
                    )
                    .size(stickSize)
                    .draggableGroup(layout.leftStickX, layout.leftStickY) { dx, dy ->
                        layoutState.value = layoutState.value.copy(
                            leftStickX = (layoutState.value.leftStickX + dx).coerceIn(0.10f, 0.90f),
                            leftStickY = (layoutState.value.leftStickY + dy).coerceIn(0.30f, 0.94f),
                        )
                    },
                enabled = !editing,
                value = Offset(input.leftX, input.leftY),
                scale = scale,
                onChange = { value ->
                    input.leftX = value.x
                    input.leftY = value.y
                    if (value != Offset.Zero) markInput("Left stick")
                    send()
                },
            )

            // Right stick.
            GamepadStick(
                label = "R",
                modifier = Modifier
                    .offset(
                        x = maxWidth * layout.rightStickX - stickSize / 2,
                        y = maxHeight * layout.rightStickY - stickSize / 2,
                    )
                    .size(stickSize)
                    .draggableGroup(layout.rightStickX, layout.rightStickY) { dx, dy ->
                        layoutState.value = layoutState.value.copy(
                            rightStickX = (layoutState.value.rightStickX + dx).coerceIn(0.10f, 0.90f),
                            rightStickY = (layoutState.value.rightStickY + dy).coerceIn(0.30f, 0.94f),
                        )
                    },
                enabled = !editing,
                value = Offset(input.rightX, input.rightY),
                scale = scale,
                onChange = { value ->
                    input.rightX = value.x
                    input.rightY = value.y
                    if (value != Offset.Zero) markInput("Right stick")
                    send()
                },
            )

            // D-pad.
            val dpadSize = 146.dp * scale
            GamepadDpad(
                modifier = Modifier
                    .offset(
                        x = maxWidth * layout.dpadX - dpadSize / 2,
                        y = maxHeight * layout.dpadY - dpadSize / 2,
                    )
                    .size(dpadSize)
                    .draggableGroup(layout.dpadX, layout.dpadY) { dx, dy ->
                        layoutState.value = layoutState.value.copy(
                            dpadX = (layoutState.value.dpadX + dx).coerceIn(0.10f, 0.90f),
                            dpadY = (layoutState.value.dpadY + dy).coerceIn(0.30f, 0.94f),
                        )
                    },
                enabled = !editing,
                scale = scale,
                onDirection = { mask, pressed, label ->
                    input.setDpad(mask, pressed)
                    if (pressed) markInput(label)
                    send()
                },
            )

            // Face buttons.
            val faceSize = 164.dp * scale
            GamepadFaceButtons(
                modifier = Modifier
                    .offset(
                        x = maxWidth * layout.faceX - faceSize / 2,
                        y = maxHeight * layout.faceY - faceSize / 2,
                    )
                    .size(faceSize)
                    .draggableGroup(layout.faceX, layout.faceY) { dx, dy ->
                        layoutState.value = layoutState.value.copy(
                            faceX = (layoutState.value.faceX + dx).coerceIn(0.10f, 0.90f),
                            faceY = (layoutState.value.faceY + dy).coerceIn(0.30f, 0.94f),
                        )
                    },
                enabled = !editing,
                scale = scale,
                onButton = { mask, pressed, label ->
                    input.setButton(mask, pressed)
                    if (pressed) markInput(label)
                    send()
                },
            )

            // Center buttons.
            Row(
                modifier = Modifier
                    .offset(x = maxWidth * 0.5f - 86.dp, y = maxHeight * 0.56f)
                    .width(172.dp),
                horizontalArrangement = Arrangement.SpaceEvenly,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                GamepadHoldButton(
                    label = "Back",
                    modifier = Modifier.size(width = 52.dp, height = 36.dp),
                    enabled = !editing,
                    onPressedChange = { pressed ->
                        input.setButton(GamepadButtons.BACK, pressed)
                        if (pressed) markInput("Back")
                        send()
                    },
                )
                GamepadHoldButton(
                    label = "Guide",
                    modifier = Modifier.size(width = 52.dp, height = 36.dp),
                    enabled = !editing,
                    onPressedChange = { pressed ->
                        input.setButton(GamepadButtons.GUIDE, pressed)
                        if (pressed) markInput("Guide")
                        send()
                    },
                )
                GamepadHoldButton(
                    label = "Start",
                    modifier = Modifier.size(width = 52.dp, height = 36.dp),
                    enabled = !editing,
                    onPressedChange = { pressed ->
                        input.setButton(GamepadButtons.START, pressed)
                        if (pressed) markInput("Start")
                        send()
                    },
                )
            }
        }

        if (editing) {
            Row(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = 68.dp, start = 12.dp, end = 12.dp)
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(NorteRadius.Pill))
                    .background(NorteColors.SurfaceOverlay.copy(alpha = 0.94f))
                    .border(1.dp, NorteColors.Accent, RoundedCornerShape(NorteRadius.Pill))
                    .padding(start = 16.dp, end = 6.dp, top = 4.dp, bottom = 4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Drag controls",
                    color = NorteColors.Text,
                    style = MaterialTheme.typography.labelMedium,
                    modifier = Modifier.weight(1f),
                )
                TextButton(onClick = { viewModel.resetGamepadLayout() }) { Text("Reset") }
                Button(onClick = {
                    viewModel.setGamepadEditingLayout(false)
                    viewModel.updateGamepadLayout(layoutState.value)
                }) { Text("Done") }
            }
        }

        if (lockedReason != null) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = 112.dp)
                    .clip(RoundedCornerShape(NorteRadius.Pill))
                    .background(NorteColors.SurfaceOverlay.copy(alpha = 0.94f))
                    .border(1.dp, NorteColors.Warning, RoundedCornerShape(NorteRadius.Pill))
                    .padding(horizontal = 14.dp, vertical = 8.dp),
            ) {
                Text(
                    text = lockedReason,
                    color = NorteColors.Warning,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }

        if (lastInput != null) {
            Box(
                modifier = Modifier
                    .align(Alignment.BottomCenter)
                    .padding(bottom = 24.dp)
                    .clip(RoundedCornerShape(NorteRadius.Pill))
                    .background(NorteColors.SurfaceOverlay.copy(alpha = 0.9f))
                    .border(1.dp, NorteColors.Border, RoundedCornerShape(NorteRadius.Pill))
                    .padding(horizontal = 14.dp, vertical = 6.dp),
            ) {
                Text(
                    text = lastInput.orEmpty(),
                    color = NorteColors.Text,
                    style = MaterialTheme.typography.labelMedium,
                    fontFamily = FontFamily.Monospace,
                )
            }
        }
    }
}

@Composable
private fun GamepadStick(
    label: String,
    modifier: Modifier,
    enabled: Boolean,
    value: Offset,
    scale: Float,
    onChange: (Offset) -> Unit,
) {
    val shape = CircleShape
    Box(
        modifier = modifier
            .clip(shape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.55f))
            .border(1.dp, NorteColors.BorderStrong, shape)
            .then(
                if (enabled) {
                    Modifier.pointerInput(Unit) {
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            fun update(position: Offset) {
                                val radius = (size.width.coerceAtMost(size.height) / 2f) * 0.78f
                                val center = Offset(size.width / 2f, size.height / 2f)
                                var nx = (position.x - center.x) / radius
                                var ny = (position.y - center.y) / radius
                                val magnitude = sqrt(nx * nx + ny * ny)
                                if (magnitude > 1f) {
                                    nx /= magnitude
                                    ny /= magnitude
                                }
                                onChange(Offset(nx, ny))
                            }
                            update(down.position)
                            while (true) {
                                val event = awaitPointerEvent()
                                val change = event.changes.firstOrNull { it.id == down.id }
                                    ?: event.changes.firstOrNull()
                                    ?: break
                                if (!change.pressed) break
                                update(change.position)
                                change.consume()
                            }
                            onChange(Offset.Zero)
                        }
                    }
                } else {
                    Modifier
                },
            ),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .offset(x = (value.x * 34f * scale).dp, y = (value.y * 34f * scale).dp)
                .size(58.dp * scale)
                .clip(CircleShape)
                .background(
                    if (value == Offset.Zero) {
                        NorteColors.SurfaceRaised.copy(alpha = 0.9f)
                    } else {
                        NorteColors.Accent.copy(alpha = 0.85f)
                    },
                )
                .border(1.dp, NorteColors.Accent, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = label,
                color = NorteColors.Text,
                style = MaterialTheme.typography.labelMedium,
                fontWeight = FontWeight.Bold,
            )
        }
    }
}

@Composable
private fun GamepadDpad(
    modifier: Modifier,
    enabled: Boolean,
    scale: Float,
    onDirection: (Int, Boolean, String) -> Unit,
) {
    val size = 48.dp * scale
    Box(modifier = modifier, contentAlignment = Alignment.Center) {
        GamepadHoldButton(
            label = "▲",
            modifier = Modifier.align(Alignment.TopCenter).size(size),
            enabled = enabled,
            onPressedChange = { pressed -> onDirection(GamepadButtons.DPAD_UP, pressed, "D-pad up") },
        )
        GamepadHoldButton(
            label = "▼",
            modifier = Modifier.align(Alignment.BottomCenter).size(size),
            enabled = enabled,
            onPressedChange = { pressed -> onDirection(GamepadButtons.DPAD_DOWN, pressed, "D-pad down") },
        )
        GamepadHoldButton(
            label = "◀",
            modifier = Modifier.align(Alignment.CenterStart).size(size),
            enabled = enabled,
            onPressedChange = { pressed -> onDirection(GamepadButtons.DPAD_LEFT, pressed, "D-pad left") },
        )
        GamepadHoldButton(
            label = "▶",
            modifier = Modifier.align(Alignment.CenterEnd).size(size),
            enabled = enabled,
            onPressedChange = { pressed -> onDirection(GamepadButtons.DPAD_RIGHT, pressed, "D-pad right") },
        )
    }
}

@Composable
private fun GamepadFaceButtons(
    modifier: Modifier,
    enabled: Boolean,
    scale: Float,
    onButton: (Int, Boolean, String) -> Unit,
) {
    val size = 54.dp * scale
    Box(modifier = modifier, contentAlignment = Alignment.Center) {
        GamepadHoldButton(
            label = "Y",
            modifier = Modifier.align(Alignment.TopCenter).size(size),
            enabled = enabled,
            accent = Color(0xFFF2C94C),
            onPressedChange = { pressed -> onButton(GamepadButtons.Y, pressed, "Y") },
        )
        GamepadHoldButton(
            label = "X",
            modifier = Modifier.align(Alignment.CenterStart).size(size),
            enabled = enabled,
            accent = Color(0xFF5AA9FF),
            onPressedChange = { pressed -> onButton(GamepadButtons.X, pressed, "X") },
        )
        GamepadHoldButton(
            label = "B",
            modifier = Modifier.align(Alignment.CenterEnd).size(size),
            enabled = enabled,
            accent = Color(0xFFF26E6E),
            onPressedChange = { pressed -> onButton(GamepadButtons.B, pressed, "B") },
        )
        GamepadHoldButton(
            label = "A",
            modifier = Modifier.align(Alignment.BottomCenter).size(size),
            enabled = enabled,
            accent = Color(0xFF47D18C),
            onPressedChange = { pressed -> onButton(GamepadButtons.A, pressed, "A") },
        )
    }
}

@Composable
private fun GamepadHoldButton(
    label: String,
    modifier: Modifier,
    enabled: Boolean = true,
    accent: Color = NorteColors.Accent,
    onPressedChange: (Boolean) -> Unit,
) {
    var pressed by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(NorteRadius.Md)
    Box(
        modifier = modifier
            .clip(shape)
            .background(
                if (pressed) {
                    accent.copy(alpha = 0.75f)
                } else {
                    NorteColors.SurfaceOverlay.copy(alpha = 0.62f)
                },
            )
            .border(
                1.dp,
                if (pressed) accent else NorteColors.BorderStrong,
                shape,
            )
            .then(
                if (enabled) {
                    Modifier.pointerInput(Unit) {
                        detectTapGestures(
                            onPress = {
                                pressed = true
                                onPressedChange(true)
                                try {
                                    tryAwaitRelease()
                                } finally {
                                    pressed = false
                                    onPressedChange(false)
                                }
                            },
                        )
                    }
                } else {
                    Modifier
                },
            ),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            color = NorteColors.Text,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

@Composable
private fun GamepadTriggerControl(
    label: String,
    value: Float,
    modifier: Modifier,
    onValueChange: (Float) -> Unit,
    onRelease: () -> Unit,
) {
    val shape = RoundedCornerShape(NorteRadius.Md)
    Box(
        modifier = modifier
            .clip(shape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.62f))
            .border(1.dp, if (value > 0f) NorteColors.Accent else NorteColors.BorderStrong, shape)
            .pointerInput(Unit) {
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    fun update(position: Offset) {
                        val height = size.height.toFloat().coerceAtLeast(1f)
                        onValueChange((1f - position.y / height).coerceIn(0f, 1f))
                    }
                    update(down.position)
                    while (true) {
                        val event = awaitPointerEvent()
                        val change = event.changes.firstOrNull { it.id == down.id }
                            ?: event.changes.firstOrNull()
                            ?: break
                        if (!change.pressed) break
                        update(change.position)
                        change.consume()
                    }
                    onRelease()
                }
            },
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .height((56 * value).coerceAtLeast(0f).dp)
                .background(NorteColors.Accent.copy(alpha = 0.32f)),
        )
        Text(
            text = if (value > 0.02f) "$label ${(value * 100).toInt()}%" else label,
            color = NorteColors.Text,
            style = MaterialTheme.typography.labelMedium,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

@Composable
fun GamepadSettingsDialog(
    state: ClientUiState,
    viewModel: ClientViewModel,
    onDismiss: () -> Unit,
) {
    val profile = state.activeGamepadProfile
    var newName by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Gamepad layout & profiles") },
        text = {
            Column(
                modifier = Modifier.verticalScroll(rememberScrollState()),
            ) {
                Text(
                    text = "PROFILES",
                    style = MaterialTheme.typography.labelSmall,
                    color = NorteColors.TextMuted,
                )
                Spacer(Modifier.height(6.dp))
                Row(
                    modifier = Modifier.horizontalScroll(rememberScrollState()),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    for (item in state.gamepadProfiles) {
                        val active = item.id == state.activeGamepadProfileId
                        val shape = RoundedCornerShape(NorteRadius.Md)
                        Box(
                            modifier = Modifier
                                .clip(shape)
                                .background(
                                    if (active) NorteColors.Accent.copy(alpha = 0.22f) else NorteColors.SurfaceRaised,
                                )
                                .border(
                                    1.dp,
                                    if (active) NorteColors.Accent else NorteColors.BorderStrong,
                                    shape,
                                )
                                .clickable { viewModel.selectGamepadProfile(item.id) }
                                .padding(horizontal = 12.dp, vertical = 8.dp),
                        ) {
                            Text(
                                text = item.name,
                                color = if (active) NorteColors.Text else NorteColors.TextMuted,
                                style = MaterialTheme.typography.labelMedium,
                            )
                        }
                    }
                }
                Spacer(Modifier.height(8.dp))
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedTextField(
                        value = newName,
                        onValueChange = { newName = it },
                        label = { Text("New profile") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                        colors = norteTextFieldColors(),
                    )
                    OutlinedButton(
                        onClick = {
                            viewModel.createGamepadProfile(newName)
                            newName = ""
                        },
                    ) {
                        Text("Add")
                    }
                }
                if (state.gamepadProfiles.size > 1) {
                    TextButton(onClick = { viewModel.deleteGamepadProfile(profile.id) }) {
                        Text("Delete active profile", color = NorteColors.Danger)
                    }
                }

                Spacer(Modifier.height(10.dp))
                Text(
                    text = "Sensitivity ${"%.2f".format(profile.sensitivity)}×",
                    style = MaterialTheme.typography.labelMedium,
                    color = NorteColors.Text,
                )
                Slider(
                    value = profile.sensitivity,
                    onValueChange = { value ->
                        viewModel.updateGamepadProfile { it.copy(sensitivity = value) }
                    },
                    valueRange = 0.5f..2.0f,
                )
                Text(
                    text = "Deadzone ${"%.2f".format(profile.deadzone)}",
                    style = MaterialTheme.typography.labelMedium,
                    color = NorteColors.Text,
                )
                Slider(
                    value = profile.deadzone,
                    onValueChange = { value ->
                        viewModel.updateGamepadProfile { it.copy(deadzone = value) }
                    },
                    valueRange = 0.0f..0.4f,
                )
                Text(
                    text = "Control scale ${"%.2f".format(profile.layout.scale)}×",
                    style = MaterialTheme.typography.labelMedium,
                    color = NorteColors.Text,
                )
                Slider(
                    value = profile.layout.scale,
                    onValueChange = { value ->
                        viewModel.updateGamepadLayout(profile.layout.copy(scale = value))
                    },
                    valueRange = 0.80f..1.20f,
                )
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(
                        text = "Rumble vibration",
                        style = MaterialTheme.typography.bodyMedium,
                        modifier = Modifier.weight(1f),
                    )
                    Switch(
                        checked = profile.vibration,
                        onCheckedChange = { enabled ->
                            viewModel.updateGamepadProfile { it.copy(vibration = enabled) }
                        },
                    )
                }
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Button(
                        onClick = {
                            viewModel.setGamepadEditingLayout(true)
                            onDismiss()
                        },
                        enabled = state.gamepadMode,
                    ) {
                        Text("Edit layout")
                    }
                    OutlinedButton(onClick = { viewModel.resetGamepadLayout() }) {
                        Text("Reset layout")
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("Close") }
        },
    )
}
