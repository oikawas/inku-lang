package app.inku.mobile.ui.phone

import app.inku.mobile.ui.SettingsPane
import app.inku.mobile.ui.settings.DrawDefaultPurpose

/** A page over the library (Swift `PhoneRoute`). The library itself is the empty path. */
sealed interface PhoneRoute {
    /** The drawing that is about to become a work. */
    data object Drawing : PhoneRoute
    /** The work on view: [PhoneViewingOrder.currentId]. */
    data object Work : PhoneRoute
    /** The instructions of a work, at a section's title or at their head. */
    data class Instructions(val workId: String, val section: String? = null) : PhoneRoute
    data class Series(val key: String, val workId: String) : PhoneRoute
    data object Saijiki : PhoneRoute
    /** The settings, at their list or at one page. */
    data class Settings(val pane: SettingsPane? = null) : PhoneRoute
    data class Exhibit(val workId: String) : PhoneRoute

    /** The page is black in both themes, so the system bars are light on it. */
    val onBlack: Boolean get() = this is Drawing || this is Work || this is Exhibit
}

/** A window over the pages. */
sealed interface PhoneSheet {
    data object Make : PhoneSheet
    /** The texts [Make] may start from; it gives way to that window. */
    data object Examples : PhoneSheet
    /** What is missing before [purpose] can draw. */
    data class Guide(val purpose: DrawDefaultPurpose) : PhoneSheet
    data object Review : PhoneSheet
}

/** What covers the work inside its own page; back closes it before the page. */
enum class PhoneCover {
    /** ▶: how the work was drawn. */
    Replay,
    /** The picture alone. */
    Picture,
}

/** The pages in order. A back button and a gesture can both ask to close the same page; it closes once. */
data class PhoneRoutePath(val routes: List<PhoneRoute> = emptyList()) {
    fun open(route: PhoneRoute) = if (routes.lastOrNull() == route) this else PhoneRoutePath(routes + route)

    /** Closes the page and whatever it opened. */
    fun close(route: PhoneRoute): PhoneRoutePath {
        val index = routes.lastIndexOf(route)
        return if (index < 0) this else PhoneRoutePath(routes.take(index))
    }
}
