package app.inku.mobile.ui.i18n

/** The words of moving the things of a picture on the phone's work page. */
internal data class PhoneGrabStrings(
    val moveThing: String,
    val withOverlaps: String,
    val onlyThis: String,
    val cancel: String,
    val keep: String,
    val nothingHere: String,
    val fitted: String,
    val unrecorded: String,
    val cannotPlace: String,
    val alreadyThere: String,
    val busy: String,
    val nothingToMove: String,
)

private val JA = PhoneGrabStrings(
    moveThing = "物を動かす",
    withOverlaps = "重なる物も",
    onlyThis = "これだけ",
    cancel = "やめる",
    keep = "この形を残す",
    nothingHere = "ここに動かせる物はありません。",
    fitted = "別の紙にはめ込んだ作品では、物を動かせません。",
    unrecorded = "この作品では、物を動かせません。",
    cannotPlace = "そこには置けません。",
    alreadyThere = "もうそこにあります。",
    busy = "ほかの処理が終わってから、もう一度押してください。",
    nothingToMove = "この絵には動かせる物がありません。",
)

private val EN = PhoneGrabStrings(
    moveThing = "Move a thing",
    withOverlaps = "With overlaps",
    onlyThis = "Only this",
    cancel = "Cancel",
    keep = "Keep this",
    nothingHere = "Nothing here can be moved.",
    fitted = "Things can’t be moved in a work fitted onto another paper.",
    unrecorded = "Things can’t be moved in this work.",
    cannotPlace = "It can’t go there.",
    alreadyThere = "It is already there.",
    busy = "Wait for the other operation to finish, then press again.",
    nothingToMove = "Nothing in this picture can be moved.",
)

internal fun phoneGrabStrings(language: UiLanguage): PhoneGrabStrings = if (language.isEnglish) EN else JA
