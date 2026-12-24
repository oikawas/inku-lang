package app.inku.mobile.ui.i18n

/** The words of the phone's root. */
internal data class PhoneSeamStrings(
    val make: String,
    val closeNotice: String,
)

private val JA = PhoneSeamStrings(
    make = "作る",
    closeNotice = "お知らせを閉じる",
)

private val EN = PhoneSeamStrings(
    make = "Make",
    closeNotice = "Close the notice",
)

internal fun phoneSeamStrings(language: UiLanguage): PhoneSeamStrings = if (language.isEnglish) EN else JA
