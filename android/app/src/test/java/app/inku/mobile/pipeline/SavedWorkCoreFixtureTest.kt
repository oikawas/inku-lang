package app.inku.mobile.pipeline

import java.io.File
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class SavedWorkCoreFixtureTest {
    @Test
    fun sharedFixturesMatchByteForByte() {
        val directory = File(requireNotNull(System.getProperty("inku.savedWorkFixtures")))
        val requests = requireNotNull(directory.listFiles()).filter { it.name.endsWith(".request.json") }.sortedBy { it.name }
        assertEquals(28, requests.size)
        requests.forEach { request ->
            val expected = File(directory, request.name.removeSuffix(".request.json") + ".answer.json")
            assertArrayEquals(request.name, expected.readBytes(), NativePipelineBridge.savedWork(request.readBytes()))
        }
    }
}
