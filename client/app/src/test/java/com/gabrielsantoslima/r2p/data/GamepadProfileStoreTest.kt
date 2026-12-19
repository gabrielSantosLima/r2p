package com.gabrielsantoslima.r2p.data

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class GamepadProfileStoreTest {
    @get:Rule
    val temp = TemporaryFolder()

    @Test
    fun missingFileReturnsDefaultProfile() {
        val store = GamepadProfileStore(File(temp.root, "missing.properties"))
        val state = store.load()
        assertEquals(1, state.profiles.size)
        assertEquals(GamepadProfile.DEFAULT_ID, state.activeId)
        assertTrue(state.activeProfile.layout == GamepadLayout())
    }

    @Test
    fun profilesAndLayoutRoundTrip() {
        val file = File(temp.root, "gamepad.properties")
        val store = GamepadProfileStore(file)
        val custom = GamepadProfile(
            id = "p1",
            name = "Racing",
            sensitivity = 1.4f,
            deadzone = 0.2f,
            vibration = false,
            layout = GamepadLayout(
                leftStickX = 0.3f,
                leftStickY = 0.7f,
                rightStickX = 0.8f,
                rightStickY = 0.75f,
                dpadX = 0.2f,
                dpadY = 0.85f,
                faceX = 0.7f,
                faceY = 0.6f,
                scale = 1.1f,
            ),
        )
        val saved = GamepadProfileState(
            profiles = listOf(GamepadProfile.defaultProfile(), custom),
            activeId = "p1",
        )
        store.save(saved).getOrThrow()
        val loaded = GamepadProfileStore(file).load()
        assertEquals(2, loaded.profiles.size)
        assertEquals("p1", loaded.activeId)
        val loadedCustom = loaded.profiles.first { it.id == "p1" }
        assertEquals("Racing", loadedCustom.name)
        assertEquals(1.4f, loadedCustom.sensitivity)
        assertEquals(0.2f, loadedCustom.deadzone)
        assertEquals(false, loadedCustom.vibration)
        assertEquals(custom.layout, loadedCustom.layout)
    }

    @Test
    fun invalidActiveIdFallsBackToFirstProfile() {
        val file = File(temp.root, "gamepad.properties")
        GamepadProfileStore(file).save(
            GamepadProfileState(
                profiles = listOf(GamepadProfile.defaultProfile()),
                activeId = "missing",
            ),
        ).getOrThrow()
        val loaded = GamepadProfileStore(file).load()
        assertEquals(GamepadProfile.DEFAULT_ID, loaded.activeId)
    }
}
