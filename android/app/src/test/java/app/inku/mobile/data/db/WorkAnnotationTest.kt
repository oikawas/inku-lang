package app.inku.mobile.data.db

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class WorkAnnotationTest {

    @Test
    fun normalizeAnnotationNoteTrimsAndCapsAt240Chars() {
        assertNull(normalizeAnnotationNote(null))
        assertNull(normalizeAnnotationNote("   \n\t  "))
        assertEquals("余白を広げる", normalizeAnnotationNote("  余白を広げる  "))
        val long = "あ".repeat(300)
        assertEquals(WORK_ANNOTATION_MAX_LENGTH, normalizeAnnotationNote(long)?.length)
    }
}
