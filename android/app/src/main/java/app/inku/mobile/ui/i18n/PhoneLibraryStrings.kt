package app.inku.mobile.ui.i18n

/** What stands for the words of a work that has none. */
internal data class PhoneLibraryStrings(
    val fromPhoto: String,
    val untitled: String,
)

private val JA = PhoneLibraryStrings(
    fromPhoto = "写真から",
    untitled = "無題",
)

private val EN = PhoneLibraryStrings(
    fromPhoto = "From a photo",
    untitled = "Untitled",
)

internal fun phoneLibraryStrings(language: UiLanguage): PhoneLibraryStrings = if (language.isEnglish) EN else JA
