package app.inku.mobile.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** The phone's work page, ▶ and the exhibit. They are black in both themes. Sizes are before [LocalUiTextScale]. */
internal object PhoneWorkTokens {
    val page = Color(0xFF000000)
    val ink = Color(0xFFFFFFFF)
    val star = Color(0xFFFFD60A)
    /** Behind the exhibit's two buttons. */
    val button = Color(0x29FFFFFF)

    val none = 0.dp
    val touch = 48.dp
    val icon = 22.dp
    val playStroke = 1.6.dp
    val barInset = 10.dp
    val wordsInset = 26.dp
    val wordsTop = 22.dp
    val noticeGap = 14.dp
    val actionsInset = 14.dp
    val actionsBottom = 6.dp
    val actionHeight = 64.dp
    val actionGap = 6.dp
    val sceneGap = 12.dp

    val exhibitGap = 12.dp
    val exhibitInset = 22.dp
    /** The exhibit's buttons beside a picture lying wide. */
    val exhibitSide = 180.dp
    val exhibitButton = 52.dp

    val words = 20.sp
    val wordsLine = 34.sp
    val smallestLabel = 8.sp
}
