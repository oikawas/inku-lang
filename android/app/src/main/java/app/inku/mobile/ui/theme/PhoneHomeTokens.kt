package app.inku.mobile.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** The phone's library, its 「作る」 and 「描く準備」 windows and the undo line. Sizes of text are before [LocalUiTextScale]. */
internal object PhoneHomeTokens {
    val star = Color(0xFFF2B705)
    /** Under the star, so that it is seen on a pale picture. */
    val starEdge = Color(0xB3000000)
    val badge = Color(0xA8000000)
    val badgeInk = Color(0xFFFFFFFF)

    val none = 0.dp
    val touch = 48.dp
    val icon = 22.dp
    val barInset = 8.dp
    val gridInset = 14.dp
    val gridTop = 12.dp
    val gridBottom = 16.dp
    val columnGap = 12.dp
    val rowGap = 20.dp

    val corner = 6.dp
    val titleGap = 8.dp
    val tileText = 13.4.sp
    val tileLine = 21.sp
    val markInset = 7.dp
    val tileStar = 18.dp
    val starShift = 1.dp
    val badgeText = 10.5.sp
    val badgeLine = 14.sp
    val badgeSide = 9.dp
    val badgeEnd = 2.dp
    /** How far each work behind the newest one shows. */
    val stackStep = 4.dp
    val stackInset = 1.dp
    const val STACK_NEAR = 0.28f
    const val STACK_FAR = 0.16f

    /** The library fades out above the foot. */
    val footFade = 32.dp
    const val FOOT_SOLID = 0.75f
    val footGap = 10.dp
    val makeHeight = 58.dp
    val makeSide = 34.dp
    val makeLift = 6.dp
    val drawHeight = 52.dp
    val drawSide = 38.dp
    const val MAIN_DISABLED = 0.35f

    val undoInset = 12.dp
    val undoSide = 16.dp
    val undoCorner = 12.dp
    val undoLift = 4.dp
    /** Over a page, the line stands above the buttons and the band at the page's foot. */
    val undoAboveFoot = 88.dp

    val messageInset = 24.dp
    val sheetInset = 22.dp
    val sheetBottom = 12.dp
    val sheetGap = 8.dp
    val words = 20.6.sp
    val wordsLine = 33.sp
    val wordsHeight = 132.dp

    val sectionGap = 22.dp
    val rowInset = 10.dp
    val markWidth = 20.dp
}
