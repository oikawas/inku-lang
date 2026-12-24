package app.inku.mobile.ui.theme

import androidx.compose.ui.unit.dp

/** The phone's refinement page: the tiles of a series and the rows at its foot. */
internal object PhoneSeriesTokens {
    val pageInset = 16.dp
    val pageTop = 8.dp
    val pageBottom = 32.dp
    val hintInset = 24.dp
    val hintBottom = 8.dp
    val columnGap = 14.dp
    val rowGap = 20.dp
    val labelGap = 6.dp
    val lineGap = 2.dp
    val iconGap = 5.dp

    val pictureCorner = 6.dp
    /** The ring around the work the page was opened from stands off its picture. */
    val ringCorner = 9.dp
    val ringGap = 4.dp
    val ringWidth = 2.dp
    val markInset = 6.dp
    val reasonInset = 10.dp

    val footInset = 12.dp
    val footGap = 8.dp
    val touch = 48.dp

    /** A picture that is not there yet, on the text's color; the one being drawn breathes between the two. */
    const val WAITING_ALPHA = 0.08f
    const val DRAWING_ALPHA = 0.18f
}
