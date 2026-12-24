package app.inku.mobile.ui.theme

import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** The phone's pages to read: the instructions, the saijiki and the window of a word. Sizes are before [LocalUiTextScale]. */
internal object PhoneReadingTokens {
    val body = 17.sp
    val bodyLine = 29.sp
    val title = 21.sp
    val titleLine = 32.sp
    val caption = 13.sp
    val captionLine = 20.sp
    /** A word of the saijiki, large enough to look through. */
    val word = 20.sp
    val wordLine = 26.sp
    /** The word its window explains. */
    val wordHeading = 28.sp
    val wordHeadingLine = 38.sp

    val pageInset = 24.dp
    val barInset = 8.dp
    val pageTop = 14.dp
    val pageBottom = 80.dp
    val sectionGap = 20.dp
    val titleGap = 18.dp
    val sentenceGap = 23.dp
    val categoryGap = 26.dp
    val headingGap = 6.dp
    val wordGap = 14.dp
    val windowBottom = 40.dp
    val touch = 48.dp

    /** The colour behind a word, in parts of its text size above and below the baseline. */
    const val WORD_ABOVE = 0.98f
    const val WORD_BELOW = 0.26f
    val wordCorner = 4.dp
    val wordInset = 1.dp

    /** The section that was asked for, for a moment. */
    const val ARRIVAL_ALPHA = 0.1f
}
