package app.inku.mobile.ui.i18n

/** The words of the phone's root and of its pages that are not built yet. */
internal data class PhoneSeamStrings(
    val make: String,
    val closeNotice: String,
    val notBuiltYet: String,
)

private val JA = PhoneSeamStrings(
    make = "作る",
    closeNotice = "お知らせを閉じる",
    notBuiltYet = "この画面はまだ作っていません。",
)

private val EN = PhoneSeamStrings(
    make = "Make",
    closeNotice = "Close the notice",
    notBuiltYet = "This screen is not built yet.",
)

internal fun phoneSeamStrings(language: UiLanguage): PhoneSeamStrings = if (language.isEnglish) EN else JA
