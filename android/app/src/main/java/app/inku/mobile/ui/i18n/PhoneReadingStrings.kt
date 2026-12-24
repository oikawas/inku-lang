package app.inku.mobile.ui.i18n

/** The words of the phone's pages to read. */
internal data class PhoneReadingStrings(
    val instructions: String,
    val openSaijiki: String,
    val library: String,
    val workGone: String,
    val workTrashed: String,
    val noInstructions: String,
    val unreadable: String,
    val otherNames: (String) -> String,
    val example: (String) -> String,
)

private val JA = PhoneReadingStrings(
    instructions = "指示書",
    openSaijiki = "歳時記を開く",
    library = "一覧へ",
    workGone = "この作品はもうありません。",
    workTrashed = "この作品はごみ箱にあります。",
    noInstructions = "この作品には指示書がありません。",
    unreadable = "指示書を読めませんでした。",
    otherNames = { "ほかの名：$it" },
    example = { "指示書の例：$it" },
)

private val EN = PhoneReadingStrings(
    instructions = "Instructions",
    openSaijiki = "Open the Saijiki",
    library = "To the library",
    workGone = "This work is no longer here.",
    workTrashed = "This work is in the trash.",
    noInstructions = "This work has no instructions.",
    unreadable = "The instructions could not be read.",
    otherNames = { "Other names: $it" },
    example = { "Example instructions: $it" },
)

internal fun phoneReadingStrings(language: UiLanguage): PhoneReadingStrings = if (language.isEnglish) EN else JA
