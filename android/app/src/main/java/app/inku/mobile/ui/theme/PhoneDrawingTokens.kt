package app.inku.mobile.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

/** The phone's drawing page and bands. The page is black in both themes. */
internal object PhoneDrawingTokens {
    val page = Color(0xFF000000)
    val ink = Color(0xFFFFFFFF)
    val passed = Color(0xB8FFFFFF)
    val ahead = Color(0x73FFFFFF)

    val none = 0.dp
    val inset = 14.dp
    val sceneInset = 26.dp
    val headerInset = 6.dp
    val gap = 8.dp
    val rowGap = 7.dp
    val phraseGap = 20.dp
    val lineGap = 5.dp
    val sideGap = 12.dp
    /** The details stand under their stage's name. */
    val detailIndent = 40.dp
    val touch = 48.dp
    val header = 48.dp
    val mascot = 20.dp
    val markWidth = 18.dp
    val markHeight = 2.dp
    /** How far a line of a scene rises as it appears. */
    val rise = 8.dp

    val sourceText = 20.sp
    /** Of the text's own size, which shrinks to fit. */
    val sourceLine = 1.4.em
    val smallestSource = 7.sp
    val titleText = 16.sp
    val instructionText = 12.sp
    val rowTitle = 14.sp
    val rowText = 13.sp
    val clockText = 11.sp
}
