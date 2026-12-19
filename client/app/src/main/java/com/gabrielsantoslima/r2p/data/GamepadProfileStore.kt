package com.gabrielsantoslima.r2p.data

import com.gabrielsantoslima.r2p.util.AppLog
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.util.Properties

/** Normalized positions (0..1) of the draggable gamepad control groups. */
data class GamepadLayout(
    val leftStickX: Float = 0.16f,
    val leftStickY: Float = 0.41f,
    val rightStickX: Float = 0.84f,
    val rightStickY: Float = 0.83f,
    val dpadX: Float = 0.14f,
    val dpadY: Float = 0.78f,
    val faceX: Float = 0.84f,
    val faceY: Float = 0.42f,
    val scale: Float = 1.0f,
) {
    fun clamped(): GamepadLayout = copy(
        leftStickX = leftStickX.coerceIn(0.08f, 0.92f),
        leftStickY = leftStickY.coerceIn(0.20f, 0.84f),
        rightStickX = rightStickX.coerceIn(0.08f, 0.92f),
        rightStickY = rightStickY.coerceIn(0.20f, 0.84f),
        dpadX = dpadX.coerceIn(0.08f, 0.92f),
        dpadY = dpadY.coerceIn(0.20f, 0.84f),
        faceX = faceX.coerceIn(0.08f, 0.92f),
        faceY = faceY.coerceIn(0.20f, 0.84f),
        scale = scale.coerceIn(0.80f, 1.20f),
    )
}

/** Local touch gamepad profile, optionally associated with a game title. */
data class GamepadProfile(
    val id: String,
    val name: String,
    val sensitivity: Float = 1.0f,
    val deadzone: Float = 0.12f,
    val vibration: Boolean = true,
    val layout: GamepadLayout = GamepadLayout(),
) {
    fun clamped(): GamepadProfile = copy(
        sensitivity = sensitivity.coerceIn(0.5f, 2.0f),
        deadzone = deadzone.coerceIn(0.0f, 0.4f),
        layout = layout.clamped(),
    )

    companion object {
        const val DEFAULT_ID = "default"
        const val DEFAULT_NAME = "Default"

        fun defaultProfile(): GamepadProfile = GamepadProfile(
            id = DEFAULT_ID,
            name = DEFAULT_NAME,
        )
    }
}

data class GamepadProfileState(
    val profiles: List<GamepadProfile> = listOf(GamepadProfile.defaultProfile()),
    val activeId: String = GamepadProfile.DEFAULT_ID,
) {
    val activeProfile: GamepadProfile
        get() = profiles.firstOrNull { it.id == activeId } ?: profiles.first()
}

/** Local persistence for gamepad touch layouts and per-game profiles. */
class GamepadProfileStore(private val file: File) {
    fun load(): GamepadProfileState = runCatching {
        if (!file.exists()) return@runCatching GamepadProfileState()
        val properties = Properties()
        FileInputStream(file).use { properties.load(it) }
        val count = properties.getProperty(KEY_COUNT)?.toIntOrNull()?.coerceAtLeast(0) ?: 0
        val layoutVersion = properties.getProperty(KEY_LAYOUT_VERSION)?.toIntOrNull() ?: 1
        val defaults = GamepadLayout()
        val profiles = (0 until count).mapNotNull { index ->
            val prefix = "profile.$index."
            val id = properties.getProperty(prefix + "id")?.takeIf { it.isNotBlank() }
                ?: return@mapNotNull null
            val name = properties.getProperty(prefix + "name")?.takeIf { it.isNotBlank() }
                ?: return@mapNotNull null
            val layout = if (layoutVersion < LAYOUT_VERSION) {
                defaults
            } else {
                GamepadLayout(
                    leftStickX = properties.float(prefix + "layout.leftStickX", defaults.leftStickX),
                    leftStickY = properties.float(prefix + "layout.leftStickY", defaults.leftStickY),
                    rightStickX = properties.float(prefix + "layout.rightStickX", defaults.rightStickX),
                    rightStickY = properties.float(prefix + "layout.rightStickY", defaults.rightStickY),
                    dpadX = properties.float(prefix + "layout.dpadX", defaults.dpadX),
                    dpadY = properties.float(prefix + "layout.dpadY", defaults.dpadY),
                    faceX = properties.float(prefix + "layout.faceX", defaults.faceX),
                    faceY = properties.float(prefix + "layout.faceY", defaults.faceY),
                    scale = properties.float(prefix + "layout.scale", defaults.scale),
                ).clamped()
            }
            GamepadProfile(
                id = id,
                name = name,
                sensitivity = properties.float(prefix + "sensitivity", 1.0f),
                deadzone = properties.float(prefix + "deadzone", 0.12f),
                vibration = properties.getProperty(prefix + "vibration", "true").toBoolean(),
                layout = layout,
            ).clamped()
        }.ifEmpty { listOf(GamepadProfile.defaultProfile()) }
        val activeId = properties.getProperty(KEY_ACTIVE_ID)
            ?.takeIf { id -> profiles.any { it.id == id } }
            ?: profiles.first().id
        GamepadProfileState(profiles = profiles, activeId = activeId)
    }.onFailure { error ->
        AppLog.error(
            "gamepad_profiles_load_failed",
            "path" to file.absolutePath,
            "error" to error.message,
        )
    }.getOrDefault(GamepadProfileState())

    fun save(state: GamepadProfileState): Result<Unit> = runCatching {
        file.parentFile?.mkdirs()
        val properties = Properties()
        val profiles = state.profiles.ifEmpty { listOf(GamepadProfile.defaultProfile()) }
        properties.setProperty(KEY_COUNT, profiles.size.toString())
        properties.setProperty(KEY_ACTIVE_ID, state.activeId)
        properties.setProperty(KEY_LAYOUT_VERSION, LAYOUT_VERSION.toString())
        profiles.forEachIndexed { index, profile ->
            val prefix = "profile.$index."
            properties.setProperty(prefix + "id", profile.id)
            properties.setProperty(prefix + "name", profile.name)
            properties.setProperty(prefix + "sensitivity", profile.sensitivity.toString())
            properties.setProperty(prefix + "deadzone", profile.deadzone.toString())
            properties.setProperty(prefix + "vibration", profile.vibration.toString())
            val layout = profile.layout
            properties.setProperty(prefix + "layout.leftStickX", layout.leftStickX.toString())
            properties.setProperty(prefix + "layout.leftStickY", layout.leftStickY.toString())
            properties.setProperty(prefix + "layout.rightStickX", layout.rightStickX.toString())
            properties.setProperty(prefix + "layout.rightStickY", layout.rightStickY.toString())
            properties.setProperty(prefix + "layout.dpadX", layout.dpadX.toString())
            properties.setProperty(prefix + "layout.dpadY", layout.dpadY.toString())
            properties.setProperty(prefix + "layout.faceX", layout.faceX.toString())
            properties.setProperty(prefix + "layout.faceY", layout.faceY.toString())
            properties.setProperty(prefix + "layout.scale", layout.scale.toString())
        }
        FileOutputStream(file).use { properties.store(it, "r2p gamepad profiles") }
    }.onFailure { error ->
        AppLog.error(
            "gamepad_profiles_save_failed",
            "path" to file.absolutePath,
            "error" to error.message,
        )
    }

    private fun Properties.float(key: String, default: Float): Float =
        getProperty(key)?.toFloatOrNull() ?: default

    private companion object {
        const val KEY_COUNT = "profile.count"
        const val KEY_ACTIVE_ID = "active_id"
        const val KEY_LAYOUT_VERSION = "layout_version"
        const val LAYOUT_VERSION = 3
    }
}
