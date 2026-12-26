package app.inku.mobile.ui.phone

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

data class PhoneNavigationState(
    val path: List<PhoneRoute> = emptyList(),
    val sheet: PhoneSheet? = null,
    val cover: PhoneCover? = null,
    /** The series the viewing goes through; there is one only while a work is in [path]. */
    val order: PhoneViewingOrder? = null,
) {
    val canGoBack: Boolean get() = sheet != null || cover != null || path.isNotEmpty()
}

/**
 * The phone's pages, kept in memory. The pages do not call each other: every
 * move goes through here.
 *
 * [listed] is the library's order at the moment a work is opened, and [act]
 * does what a band asks of its owner beyond a move (`PhoneSession`).
 */
class PhoneNavigation(
    private val listed: () -> List<PhoneViewingOrder.Entry> = { emptyList() },
    private val act: (PhoneRunBand) -> Unit = {},
) {
    private val mutableState = MutableStateFlow(PhoneNavigationState())
    val state: StateFlow<PhoneNavigationState> = mutableState.asStateFlow()

    fun open(route: PhoneRoute) = setPath { it.open(route) }

    /** Closes the page and whatever it opened. */
    fun close(route: PhoneRoute) = setPath { it.close(route) }

    /** The library, with every page and window closed. */
    fun home() {
        mutableState.value = PhoneNavigationState()
    }

    /** The settings close from their own header too, whichever page they were opened at. */
    fun closeSettings() {
        state.value.path.lastOrNull { it is PhoneRoute.Settings }?.let(::close)
    }

    fun openSheet(sheet: PhoneSheet) = mutableState.update { it.copy(sheet = sheet) }

    fun closeSheet() = mutableState.update { it.copy(sheet = null) }

    /** The examples go back to 「作る」. A late dismissal finds another window and leaves it. */
    fun closeExamples() = mutableState.update { if (it.sheet == PhoneSheet.Examples) it.copy(sheet = PhoneSheet.Make) else it }

    /** Only the work's page has covers. */
    fun openCover(cover: PhoneCover) =
        mutableState.update { if (it.path.lastOrNull() == PhoneRoute.Work) it.copy(cover = cover) else it }

    fun closeCover() = mutableState.update { it.copy(cover = null) }

    /** A picture of the library opened: its order is the library's now. */
    fun openWork(entry: PhoneViewingOrder.Entry) = showWork(PhoneViewingOrder(listedWith(entry), entry))

    /**
     * A finished drawing, or a work named by a series, a band or a
     * notification. The order of the viewing under way stays.
     */
    fun showWork(entry: PhoneViewingOrder.Entry) =
        showWork((state.value.order ?: PhoneViewingOrder(listedWith(entry), entry)).insertFirst(entry, select = true))

    /** The drawing's page stands directly over the library, as a work does. */
    fun showDrawing() {
        mutableState.value = PhoneNavigationState(path = listOf(PhoneRoute.Drawing))
    }

    /** The neighbouring series of the viewing. */
    fun move(delta: Int) = mutableState.update { it.copy(order = it.order?.move(delta), cover = null) }

    /** A work saved while another is on view. */
    fun insertSaved(entry: PhoneViewingOrder.Entry) =
        mutableState.update { it.copy(order = it.order?.insertFirst(entry, select = false)) }

    /**
     * The work left for the trash. [left], the newest work still in its
     * series, takes its place; or else the next series, or the library.
     */
    fun leaveTrashed(workId: String, left: PhoneViewingOrder.Entry?) = mutableState.update { current ->
        val order = current.order ?: return@update current
        if (workId !in order.ids) return@update current
        val next = if (left != null) order.insertFirst(left, select = order.currentId == workId) else order.remove(workId)
        if (next.currentId == null) PhoneNavigationState(sheet = current.sheet) else current.copy(order = next, cover = null)
    }

    /** Where a press on the band leads. Another run belongs to no screen here. */
    fun openBand(band: PhoneRunBand) {
        when (band) {
            PhoneRunBand.Drawing -> showDrawing()
            PhoneRunBand.OtherRun -> return
            PhoneRunBand.Review -> openSheet(PhoneSheet.Review)
            is PhoneRunBand.Refining -> open(PhoneRoute.Series(band.seriesKey, band.workId))
            is PhoneRunBand.RefinementFailed -> open(PhoneRoute.Series(band.seriesKey, band.workId))
            // The photo at hand is drawn again by its owner; words come back to their window.
            is PhoneRunBand.Failed -> if (!band.photo) openSheet(PhoneSheet.Make)
            is PhoneRunBand.Completed -> Unit
        }
        act(band)
    }

    /** One step back: a window, what covers the page, then the page. False at the library, where back leaves the app. */
    fun back(): Boolean {
        val current = state.value
        when {
            current.sheet == PhoneSheet.Examples -> closeExamples()
            current.sheet != null -> closeSheet()
            current.cover != null -> closeCover()
            current.path.isNotEmpty() -> close(current.path.last())
            else -> return false
        }
        return true
    }

    private fun showWork(order: PhoneViewingOrder) {
        // A work opened from anywhere stands directly over the library.
        mutableState.value = PhoneNavigationState(path = listOf(PhoneRoute.Work), order = order)
    }

    /** A series saved a moment ago may not be listed yet: it comes first. */
    private fun listedWith(entry: PhoneViewingOrder.Entry): List<PhoneViewingOrder.Entry> =
        listed().let { all -> if (all.any { it.series == entry.series }) all else listOf(entry) + all }

    private fun setPath(change: (PhoneRoutePath) -> PhoneRoutePath) = mutableState.update { current ->
        val path = change(PhoneRoutePath(current.path)).routes
        if (path == current.path) current
        else current.copy(path = path, cover = null, order = current.order.takeIf { PhoneRoute.Work in path })
    }
}
