package com.gabrielsantoslima.r2p.ui

import androidx.compose.foundation.BorderStroke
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
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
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
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import com.gabrielsantoslima.r2p.R
import com.gabrielsantoslima.r2p.data.GamepadProfile
import com.gabrielsantoslima.r2p.ui.theme.NorteColors
import com.gabrielsantoslima.r2p.ui.theme.NorteRadius
import java.util.Locale
import kotlin.math.roundToInt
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
    val ownPermissions = session.state.permissions
    val ownSummary = session.state.clientsList.firstOrNull { it.clientId == session.state.sessionId }
    val slot = ownPermissions.gamepadSlot
    val hasGamepad = ownPermissions.gamepad && slot in 1..4
    val lockedReason = when {
        !ownPermissions.gamepad -> "Gamepad access off"
        slot !in 1..4 -> "No slot assigned"
        ownSummary?.muted == true -> "Inputs muted by host"
        session.state.inputsPaused -> "Inputs paused by host"
        else -> null
    }
    val inputEnabled = !editing && lockedReason == null

    val input = remember { GamepadInputState() }
    val layoutState = remember(profile.id) { mutableStateOf(profile.layout) }
    val currentProfile by rememberUpdatedState(profile)
    val currentLocked by rememberUpdatedState(lockedReason)
    LaunchedEffect(profile.layout) {
        layoutState.value = profile.layout
    }
    val send = {
        if (currentLocked == null) {
            viewModel.sendGamepadSample(input.snapshot(currentProfile))
        }
    }
    DisposableEffect(Unit) {
        onDispose {
            input.neutral()
            if (currentLocked == null) {
                viewModel.sendGamepadSample(input.snapshot(currentProfile))
            }
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .windowInsetsPadding(WindowInsets.safeDrawing),
    ) {
        BoxWithConstraints(modifier = Modifier.fillMaxSize()) {
            val layout = layoutState.value
            val scale = layout.scale
            val widthPx = constraints.maxWidth.toFloat().coerceAtLeast(1f)
            val heightPx = constraints.maxHeight.toFloat().coerceAtLeast(1f)

            fun Modifier.draggableGroup(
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

            val triggerWidth = 78.dp
            val bumperWidth = 64.dp
            val cornerHeight = 44.dp

            GamepadTriggerControl(
                label = "L2",
                value = input.leftTrigger,
                enabled = inputEnabled,
                modifier = Modifier
                    .offset(
                        x = maxWidth * 0.07f - triggerWidth / 2,
                        y = maxHeight * 0.10f - cornerHeight / 2,
                    )
                    .size(width = triggerWidth, height = cornerHeight),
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
                enabled = inputEnabled,
                modifier = Modifier
                    .offset(
                        x = maxWidth * 0.93f - triggerWidth / 2,
                        y = maxHeight * 0.10f - cornerHeight / 2,
                    )
                    .size(width = triggerWidth, height = cornerHeight),
                onValueChange = { value ->
                    input.rightTrigger = value
                    send()
                },
                onRelease = {
                    input.rightTrigger = 0f
                    send()
                },
            )
            GamepadHoldButton(
                label = "LB",
                enabled = inputEnabled,
                modifier = Modifier
                    .offset(
                        x = maxWidth * 0.18f - bumperWidth / 2,
                        y = maxHeight * 0.10f - cornerHeight / 2,
                    )
                    .size(width = bumperWidth, height = cornerHeight),
                onPressedChange = { pressed ->
                    input.setButton(GamepadButtons.LEFT_BUMPER, pressed)
                    send()
                },
            )
            GamepadHoldButton(
                label = "RB",
                enabled = inputEnabled,
                modifier = Modifier
                    .offset(
                        x = maxWidth * 0.82f - bumperWidth / 2,
                        y = maxHeight * 0.10f - cornerHeight / 2,
                    )
                    .size(width = bumperWidth, height = cornerHeight),
                onPressedChange = { pressed ->
                    input.setButton(GamepadButtons.RIGHT_BUMPER, pressed)
                    send()
                },
            )

            val stickSize = 96.dp
            GamepadStick(
                label = "L",
                modifier = Modifier
                    .offset(
                        x = maxWidth * layout.leftStickX - stickSize / 2,
                        y = maxHeight * layout.leftStickY - stickSize / 2,
                    )
                    .size(stickSize)
                    .draggableGroup { dx, dy ->
                        layoutState.value = layoutState.value.copy(
                            leftStickX = (layoutState.value.leftStickX + dx).coerceIn(0.08f, 0.92f),
                            leftStickY = (layoutState.value.leftStickY + dy).coerceIn(0.20f, 0.84f),
                        )
                    },
                enabled = inputEnabled,
                value = Offset(input.leftX, input.leftY),
                onChange = { value ->
                    input.leftX = value.x
                    input.leftY = value.y
                    send()
                },
            )
            GamepadStick(
                label = "R",
                modifier = Modifier
                    .offset(
                        x = maxWidth * layout.rightStickX - stickSize / 2,
                        y = maxHeight * layout.rightStickY - stickSize / 2,
                    )
                    .size(stickSize)
                    .draggableGroup { dx, dy ->
                        layoutState.value = layoutState.value.copy(
                            rightStickX = (layoutState.value.rightStickX + dx).coerceIn(0.08f, 0.92f),
                            rightStickY = (layoutState.value.rightStickY + dy).coerceIn(0.20f, 0.84f),
                        )
                    },
                enabled = inputEnabled,
                value = Offset(input.rightX, input.rightY),
                onChange = { value ->
                    input.rightX = value.x
                    input.rightY = value.y
                    send()
                },
            )

            val dpadSize = 132.dp
            GamepadDpad(
                modifier = Modifier
                    .offset(
                        x = maxWidth * layout.dpadX - dpadSize / 2,
                        y = maxHeight * layout.dpadY - dpadSize / 2,
                    )
                    .size(dpadSize)
                    .draggableGroup { dx, dy ->
                        layoutState.value = layoutState.value.copy(
                            dpadX = (layoutState.value.dpadX + dx).coerceIn(0.08f, 0.92f),
                            dpadY = (layoutState.value.dpadY + dy).coerceIn(0.20f, 0.84f),
                        )
                    },
                enabled = inputEnabled,
                onDirection = { mask, pressed ->
                    input.setDpad(mask, pressed)
                    send()
                },
            )

            val faceSize = 152.dp
            GamepadFaceButtons(
                modifier = Modifier
                    .offset(
                        x = maxWidth * layout.faceX - faceSize / 2,
                        y = maxHeight * layout.faceY - faceSize / 2,
                    )
                    .size(faceSize)
                    .draggableGroup { dx, dy ->
                        layoutState.value = layoutState.value.copy(
                            faceX = (layoutState.value.faceX + dx).coerceIn(0.08f, 0.92f),
                            faceY = (layoutState.value.faceY + dy).coerceIn(0.20f, 0.84f),
                        )
                    },
                enabled = inputEnabled,
                onButton = { mask, pressed ->
                    input.setButton(mask, pressed)
                    send()
                },
            )

            Row(
                modifier = Modifier
                    .offset(x = maxWidth * 0.5f - 88.dp, y = maxHeight * 0.88f - 22.dp)
                    .width(176.dp),
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                GamepadHoldButton(
                    label = "Back",
                    iconRes = R.drawable.ic_back,
                    modifier = Modifier.weight(1f).height(44.dp),
                    enabled = inputEnabled,
                    onPressedChange = { pressed ->
                        input.setButton(GamepadButtons.BACK, pressed)
                        send()
                    },
                )
                GamepadHoldButton(
                    label = "Guide",
                    iconRes = R.drawable.ic_gamepad,
                    modifier = Modifier.weight(1f).height(44.dp),
                    enabled = inputEnabled,
                    onPressedChange = { pressed ->
                        input.setButton(GamepadButtons.GUIDE, pressed)
                        send()
                    },
                )
                GamepadHoldButton(
                    label = "Start",
                    iconRes = R.drawable.ic_play,
                    modifier = Modifier.weight(1f).height(44.dp),
                    enabled = inputEnabled,
                    onPressedChange = { pressed ->
                        input.setButton(GamepadButtons.START, pressed)
                        send()
                    },
                )
            }
        }

        if (editing) {
            Row(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = 60.dp, start = 12.dp, end = 12.dp)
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

        if (lockedReason != null && !editing) {
            Box(
                modifier = Modifier
                    .align(Alignment.TopCenter)
                    .padding(top = 60.dp)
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
    }
}

@Composable
private fun GamepadStick(
    label: String,
    modifier: Modifier,
    enabled: Boolean,
    value: Offset,
    onChange: (Offset) -> Unit,
) {
    val shape = CircleShape
    Box(
        modifier = modifier
            .alpha(if (enabled) 1f else 0.5f)
            .clip(shape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.78f))
            .border(1.dp, NorteColors.BorderStrong, shape)
            .then(
                if (enabled) {
                    Modifier.pointerInput(Unit) {
                        awaitEachGesture {
                            val down = awaitFirstDown(requireUnconsumed = false)
                            fun update(position: Offset) {
                                val radius = (size.width.coerceAtMost(size.height) / 2f) * 0.72f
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
                .offset(x = (value.x * 22f).dp, y = (value.y * 22f).dp)
                .size(46.dp)
                .clip(CircleShape)
                .background(
                    if (value == Offset.Zero) {
                        NorteColors.SurfaceRaised.copy(alpha = 0.92f)
                    } else {
                        NorteColors.Accent
                    },
                )
                .border(1.dp, NorteColors.Accent, CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = label,
                color = if (value == Offset.Zero) NorteColors.Text else NorteColors.AccentContrast,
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
    onDirection: (Int, Boolean) -> Unit,
) {
    Box(modifier = modifier, contentAlignment = Alignment.Center) {
        GamepadHoldButton(
            label = "D-pad up",
            iconRes = R.drawable.ic_arrow_up,
            modifier = Modifier.align(Alignment.TopCenter).size(44.dp),
            enabled = enabled,
            onPressedChange = { pressed -> onDirection(GamepadButtons.DPAD_UP, pressed) },
        )
        GamepadHoldButton(
            label = "D-pad down",
            iconRes = R.drawable.ic_arrow_up,
            iconRotation = 180f,
            modifier = Modifier.align(Alignment.BottomCenter).size(44.dp),
            enabled = enabled,
            onPressedChange = { pressed -> onDirection(GamepadButtons.DPAD_DOWN, pressed) },
        )
        GamepadHoldButton(
            label = "D-pad left",
            iconRes = R.drawable.ic_arrow_up,
            iconRotation = 270f,
            modifier = Modifier.align(Alignment.CenterStart).size(44.dp),
            enabled = enabled,
            onPressedChange = { pressed -> onDirection(GamepadButtons.DPAD_LEFT, pressed) },
        )
        GamepadHoldButton(
            label = "D-pad right",
            iconRes = R.drawable.ic_arrow_up,
            iconRotation = 90f,
            modifier = Modifier.align(Alignment.CenterEnd).size(44.dp),
            enabled = enabled,
            onPressedChange = { pressed -> onDirection(GamepadButtons.DPAD_RIGHT, pressed) },
        )
    }
}

@Composable
private fun GamepadFaceButtons(
    modifier: Modifier,
    enabled: Boolean,
    onButton: (Int, Boolean) -> Unit,
) {
    Box(modifier = modifier, contentAlignment = Alignment.Center) {
        GamepadHoldButton(
            label = "Y",
            modifier = Modifier.align(Alignment.TopCenter).size(48.dp),
            enabled = enabled,
            accent = NorteColors.Warning,
            onPressedChange = { pressed -> onButton(GamepadButtons.Y, pressed) },
        )
        GamepadHoldButton(
            label = "X",
            modifier = Modifier.align(Alignment.CenterStart).size(48.dp),
            enabled = enabled,
            accent = NorteColors.Info,
            onPressedChange = { pressed -> onButton(GamepadButtons.X, pressed) },
        )
        GamepadHoldButton(
            label = "B",
            modifier = Modifier.align(Alignment.CenterEnd).size(48.dp),
            enabled = enabled,
            accent = NorteColors.Danger,
            onPressedChange = { pressed -> onButton(GamepadButtons.B, pressed) },
        )
        GamepadHoldButton(
            label = "A",
            modifier = Modifier.align(Alignment.BottomCenter).size(48.dp),
            enabled = enabled,
            accent = NorteColors.Success,
            onPressedChange = { pressed -> onButton(GamepadButtons.A, pressed) },
        )
    }
}

@Composable
private fun GamepadHoldButton(
    label: String,
    modifier: Modifier,
    enabled: Boolean = true,
    accent: androidx.compose.ui.graphics.Color = NorteColors.Accent,
    iconRes: Int? = null,
    iconRotation: Float = 0f,
    onPressedChange: (Boolean) -> Unit,
) {
    var pressed by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(NorteRadius.Md)
    Box(
        modifier = modifier
            .alpha(if (enabled) 1f else 0.5f)
            .clip(shape)
            .background(
                if (pressed) {
                    accent
                } else {
                    NorteColors.SurfaceOverlay.copy(alpha = 0.80f)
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
        if (iconRes != null) {
            Icon(
                painter = painterResource(iconRes),
                contentDescription = label,
                tint = if (pressed) NorteColors.AccentContrast else NorteColors.Text,
                modifier = Modifier.size(24.dp).rotate(iconRotation),
            )
        } else {
            Text(
                text = label,
                color = if (pressed) NorteColors.AccentContrast else NorteColors.Text,
                style = MaterialTheme.typography.labelLarge,
                fontWeight = FontWeight.Bold,
            )
        }
    }
}

@Composable
private fun GamepadTriggerControl(
    label: String,
    value: Float,
    enabled: Boolean,
    modifier: Modifier,
    onValueChange: (Float) -> Unit,
    onRelease: () -> Unit,
) {
    val shape = RoundedCornerShape(NorteRadius.Md)
    Box(
        modifier = modifier
            .alpha(if (enabled) 1f else 0.5f)
            .clip(shape)
            .background(NorteColors.SurfaceOverlay.copy(alpha = 0.80f))
            .border(1.dp, if (value > 0f) NorteColors.Accent else NorteColors.BorderStrong, shape)
            .then(
                if (enabled) {
                    Modifier.pointerInput(Unit) {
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
                    }
                } else {
                    Modifier
                },
            ),
        contentAlignment = Alignment.Center,
    ) {
        Box(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .height((44 * value).coerceAtLeast(0f).dp)
                .background(NorteColors.Accent.copy(alpha = 0.35f)),
        )
        Text(
            text = if (value > 0.02f) "$label ${(value * 100).toInt()}%" else label,
            color = NorteColors.Text,
            style = MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.Bold,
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
    var deleteArmed by remember(profile.id) { mutableStateOf(false) }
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
            val bodyMax = maxOf(120.dp, maxHeight - 126.dp)
            Surface(
                shape = RoundedCornerShape(NorteRadius.Lg),
                color = NorteColors.Surface,
                border = BorderStroke(1.dp, NorteColors.Border),
                modifier = Modifier.widthIn(max = 760.dp).fillMaxWidth().heightIn(max = maxHeight),
            ) {
                Column(modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Gamepad settings",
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
                                            .heightIn(min = 44.dp)
                                            .padding(horizontal = 12.dp, vertical = 12.dp),
                                    ) {
                                        Text(
                                            text = item.name,
                                            color = if (active) NorteColors.Text else NorteColors.TextMuted,
                                            style = MaterialTheme.typography.labelMedium,
                                        )
                                    }
                                }
                            }
                            Spacer(Modifier.height(6.dp))
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                OutlinedTextField(
                                    value = newName,
                                    onValueChange = { newName = it.take(24) },
                                    label = { Text("New profile") },
                                    singleLine = true,
                                    modifier = Modifier.weight(1f),
                                    colors = norteTextFieldColors(),
                                )
                                Button(
                                    onClick = {
                                        viewModel.createGamepadProfile(newName)
                                        newName = ""
                                    },
                                    enabled = newName.isNotBlank(),
                                ) {
                                    Text("Add")
                                }
                            }
                            if (state.gamepadProfiles.size > 1) {
                                Spacer(Modifier.height(8.dp))
                                TextButton(
                                    onClick = {
                                        if (deleteArmed) {
                                            viewModel.deleteGamepadProfile(profile.id)
                                            deleteArmed = false
                                        } else {
                                            deleteArmed = true
                                        }
                                    },
                                ) {
                                    Text(
                                        if (deleteArmed) "Confirm delete" else "Delete profile",
                                        color = NorteColors.Danger,
                                    )
                                }
                            }
                        }
                        Spacer(Modifier.width(20.dp))
                        Column(
                            modifier = Modifier
                                .weight(1f)
                                .verticalScroll(rememberScrollState()),
                        ) {
                            Text(
                                text = "Sensitivity ${String.format(Locale.US, "%.1f", profile.sensitivity)}x",
                                style = MaterialTheme.typography.labelMedium,
                                color = NorteColors.Text,
                            )
                            Slider(
                                value = profile.sensitivity,
                                onValueChange = { value ->
                                    viewModel.previewGamepadProfile { it.copy(sensitivity = value) }
                                },
                                onValueChangeFinished = { viewModel.commitGamepadProfile() },
                                valueRange = 0.5f..2.0f,
                                modifier = Modifier.height(32.dp),
                            )
                            Text(
                                text = "Deadzone ${(profile.deadzone * 100).roundToInt()}%",
                                style = MaterialTheme.typography.labelMedium,
                                color = NorteColors.Text,
                            )
                            Slider(
                                value = profile.deadzone,
                                onValueChange = { value ->
                                    viewModel.previewGamepadProfile { it.copy(deadzone = value) }
                                },
                                onValueChangeFinished = { viewModel.commitGamepadProfile() },
                                valueRange = 0.0f..0.4f,
                                modifier = Modifier.height(32.dp),
                            )
                            Text(
                                text = "Scale ${String.format(Locale.US, "%.1f", profile.layout.scale)}x",
                                style = MaterialTheme.typography.labelMedium,
                                color = NorteColors.Text,
                            )
                            Slider(
                                value = profile.layout.scale,
                                onValueChange = { value ->
                                    viewModel.previewGamepadProfile { it.copy(layout = profile.layout.copy(scale = value)) }
                                },
                                onValueChangeFinished = { viewModel.commitGamepadProfile() },
                                valueRange = 0.80f..1.20f,
                                modifier = Modifier.height(32.dp),
                            )
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier.fillMaxWidth(),
                            ) {
                                Text(
                                    text = "Rumble",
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
                        }
                    }
                    Spacer(Modifier.height(10.dp))
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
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
                        if (!state.gamepadMode) {
                            Text(
                                text = "Enter game mode to edit the layout.",
                                style = MaterialTheme.typography.bodySmall,
                                color = NorteColors.TextMuted,
                            )
                        }
                    }
                }
            }
        }
    }
}
