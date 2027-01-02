package app.inku.mobile.ui.settings

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ManagementPanelsTest {
    @Test
    fun validatesSqliteMagicHeader() {
        assertTrue(isValidSqliteHeader("SQLite format 3\u0000rest".toByteArray(Charsets.US_ASCII)))
        assertFalse(isValidSqliteHeader("not a sqlite file".toByteArray(Charsets.UTF_8)))
    }
}
