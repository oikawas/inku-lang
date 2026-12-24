package app.inku.mobile.ui.i18n

/** The words of the phone's work page, of ▶ and of the exhibit. */
internal data class PhoneWorkStrings(
    val work: String,
    val replay: String,
    val exhibit: String,
    val star: String,
    val instructions: String,
    val refine: String,
    val share: String,
    val pictureOnly: String,
    val showWords: String,
    val nextWork: String,
    val previousWork: String,
    val toPicture: String,
    val endExhibit: String,
    val stopSound: String,
    val playSound: String,
)

private val JA = PhoneWorkStrings(
    work = "作品",
    replay = "描かれる様子を見る",
    exhibit = "展示",
    star = "スター",
    instructions = "指示書",
    refine = "推敲",
    share = "共有",
    pictureOnly = "絵だけにする",
    showWords = "言葉を出す",
    nextWork = "次の作品",
    previousWork = "前の作品",
    toPicture = "絵へ進む",
    endExhibit = "終了",
    stopSound = "音を止める",
    playSound = "音を流す",
)

private val EN = PhoneWorkStrings(
    work = "Work",
    replay = "See how it was drawn",
    exhibit = "Exhibit",
    star = "Star",
    instructions = "Instructions",
    refine = "Refine",
    share = "Share",
    pictureOnly = "Show the picture alone",
    showWords = "Show the words",
    nextWork = "Next work",
    previousWork = "Previous work",
    toPicture = "Go to the picture",
    endExhibit = "Close",
    stopSound = "Stop sound",
    playSound = "Play sound",
)

internal fun phoneWorkStrings(language: UiLanguage): PhoneWorkStrings = if (language.isEnglish) EN else JA
