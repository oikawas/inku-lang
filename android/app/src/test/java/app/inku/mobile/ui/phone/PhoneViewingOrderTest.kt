package app.inku.mobile.ui.phone

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** The examples of Swift `PhoneViewingTests`. */
class PhoneViewingOrderTest {
    private fun entry(series: String, workId: String = series + "1") = PhoneViewingOrder.Entry(series, workId)

    @Test
    fun theOrderIsKeptThroughPagingDeletionAndNewWorks() {
        var order = PhoneViewingOrder(listOf(entry("a"), entry("b"), entry("c"), entry("b")), entry("b"))
        assertEquals(listOf("a1", "b1", "c1"), order.ids)
        order = order.move(1); assertEquals("c1", order.currentId)
        order = order.append(listOf(entry("c"), entry("d"), entry("e"))).move(1); assertEquals("d1", order.currentId)
        order = order.insertFirst(entry("new"), select = false); assertEquals("d1", order.currentId)
        order = order.insertFirst(entry("other"), select = true); assertEquals("other1", order.currentId)
        order = order.remove("other1"); assertEquals("new1", order.currentId)
        order = order.move(5).remove("e1"); assertEquals("d1", order.currentId)
        order = order.move(5); assertEquals("the end stays", "d1", order.currentId)
        order.ids.forEach { order = order.remove(it) }
        assertNull(order.currentId)
    }

    @Test
    fun removingTheLastGoesToTheOneBefore() {
        val order = PhoneViewingOrder(listOf(entry("a"), entry("b")), entry("b"))
        assertEquals("a1", order.remove("b1").currentId)
    }

    @Test
    fun aNewWorkOfASeriesTakesItsPlace() {
        var order = PhoneViewingOrder(listOf(entry("a"), entry("b"), entry("c")), entry("b"))
        order = order.insertFirst(entry("c", "c2"), select = false)
        assertEquals(listOf("a1", "b1", "c2"), order.ids)
        assertEquals("b1", order.currentId)
        order = order.insertFirst(entry("a", "a2"), select = true)
        assertEquals("a2", order.currentId)
        assertEquals(listOf("new1", "a2", "b1", "c2"), order.insertFirst(entry("new"), select = false).ids)
    }

    @Test
    fun openingAtAnotherWorkOfASeriesKeepsItsPlace() {
        val order = PhoneViewingOrder(listOf(entry("a"), entry("b", "b3"), entry("c")), entry("b", "b2"))
        assertEquals(listOf("a1", "b2", "c1"), order.ids)
        assertEquals("c1", order.move(1).currentId)
        assertEquals("b2", order.move(1).move(-1).currentId)
    }
}
