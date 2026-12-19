package com.gabrielsantoslima.r2p.data

import java.io.File
import java.nio.file.Files
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TrustedHostStoreTest {
    private fun tempFile(): File =
        Files.createTempDirectory("r2p-trusted-test").toFile().resolve("trusted.properties")

    private fun sampleHost(hostId: String, address: String = "192.168.1.20") = TrustedHost(
        hostId = hostId,
        hostName = "DESKTOP-R2P",
        address = address,
        port = 47820,
        certFingerprintHex = "aa".repeat(32),
        hostPublicKeyBase64 = "cHVibGljLWtleQ==",
        lastConnectedMs = 1_000L,
    )

    @Test
    fun missingFileStartsEmpty() {
        val store = TrustedHostStore(tempFile())
        assertTrue(store.load().isEmpty())
    }

    @Test
    fun upsertSaveAndLoadRoundTrip() {
        val file = tempFile()
        val store = TrustedHostStore(file)
        val host = sampleHost("host-1")

        val result = store.upsert(host)

        assertTrue(result.isSuccess)
        assertTrue(file.exists())
        assertEquals(listOf(host), store.load())
        assertEquals(host, store.findByHostId("host-1"))
        assertEquals(host, store.findByAddress("192.168.1.20", 47820))
    }

    @Test
    fun upsertReplacesExistingHost() {
        val store = TrustedHostStore(tempFile())
        store.upsert(sampleHost("host-1"))
        val updated = sampleHost("host-1", address = "192.168.1.99").copy(lastConnectedMs = 2_000L)

        store.upsert(updated)

        assertEquals(1, store.load().size)
        assertEquals("192.168.1.99", store.findByHostId("host-1")?.address)
    }

    @Test
    fun removeDeletesHost() {
        val store = TrustedHostStore(tempFile())
        store.upsert(sampleHost("host-1"))

        val result = store.remove("host-1")

        assertTrue(result.isSuccess)
        assertTrue(store.load().isEmpty())
        assertNull(store.findByHostId("host-1"))
    }
}
