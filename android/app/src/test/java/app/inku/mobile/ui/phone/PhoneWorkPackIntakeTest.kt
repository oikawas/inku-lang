package app.inku.mobile.ui.phone

import kotlinx.coroutines.async
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class PhoneWorkPackIntakeTest {
    @Test
    fun aPackWaitsForTheDrawingToEndAndIsTakenOnce() = runBlocking {
        withTimeout(10_000) {
            val pending = MutableStateFlow<String?>(null)
            val running = MutableStateFlow(true)
            var waits = 0
            val next = async { nextPhonePack(pending, running) { waits++ } }
            yield()
            pending.value = "first"
            repeat(5) { yield() }
            assertFalse(next.isCompleted)
            assertEquals("kept until then", "first", pending.value)
            assertEquals(1, waits)
            pending.value = "second"
            running.value = false
            assertEquals("second", next.await())
            assertNull(pending.value)
            assertEquals(1, waits)
        }
    }

    @Test
    fun aPackOpenedBeforeTheScreenIsTakenAtOnce() = runBlocking {
        val pending = MutableStateFlow<String?>("early")
        assertEquals("early", withTimeout(10_000) { nextPhonePack(pending, MutableStateFlow(false)) { error("nothing runs") } })
        assertNull(pending.value)
    }
}
