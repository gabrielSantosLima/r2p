package com.gabrielsantoslima.r2p.data

import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ConfigStoreTest {
    private fun tempFile(): File =
        Files.createTempDirectory("r2p-config-test").toFile().resolve("client.properties")

    @Test
    fun missingFileReturnsDefaults() {
        val store = ConfigStore(tempFile())
        val config = store.load().getOrThrow()
        assertEquals(ClientConfig.DEFAULT_DISPLAY_NAME, config.displayName)
        assertEquals(ClientConfig.DEFAULT_TAB, config.lastTab)
    }

    @Test
    fun saveAndLoadRoundTrip() {
        val file = tempFile()
        val store = ConfigStore(file)
        val config = ClientConfig(displayName = "Sam's phone", lastTab = "settings")

        val result = store.save(config)

        assertTrue(result.isSuccess)
        assertTrue(file.exists())
        assertEquals(config, store.load().getOrThrow())
    }

    @Test
    fun blankDisplayNameFallsBackToDefault() {
        val file = tempFile()
        file.writeText("display_name=\nlast_tab=game\n")
        val store = ConfigStore(file)

        val config = store.load().getOrThrow()

        assertEquals(ClientConfig.DEFAULT_DISPLAY_NAME, config.displayName)
        assertEquals("game", config.lastTab)
    }

    @Test
    fun unknownTabIsLoadedAsIs() {
        val file = tempFile()
        file.writeText("display_name=Phone\nlast_tab=unknown\n")
        val store = ConfigStore(file)

        val config = store.load().getOrThrow()

        assertEquals("Phone", config.displayName)
        assertEquals("unknown", config.lastTab)
    }
}
