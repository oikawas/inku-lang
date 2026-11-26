package app.inku.mobile.ui.theme

import androidx.compose.material3.Typography
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp

val LocalUiTextScale = compositionLocalOf { 1f }

const val MIN_SCALED_FONT_SIZE_SP: Float = 12f

/** App text magnification. sp continues to honor the device font scale. */
fun inkuTypography(scale: Float): Typography {
    val factor = if (scale.isFinite()) scale.coerceIn(0.9f, 1.5f) else 1f
    val base = Typography()
    fun TextStyle.magnified(): TextStyle {
        val scaledSize = (fontSize.value * factor).coerceAtLeast(MIN_SCALED_FONT_SIZE_SP)
        val scaledLineHeight = (lineHeight.value * factor).coerceAtLeast(scaledSize)
        return copy(
            fontSize = scaledSize.sp,
            lineHeight = scaledLineHeight.sp,
            letterSpacing = letterSpacing * factor,
        )
    }
    return Typography(
        displayLarge = base.displayLarge.magnified(),
        displayMedium = base.displayMedium.magnified(),
        displaySmall = base.displaySmall.magnified(),
        headlineLarge = base.headlineLarge.magnified(),
        headlineMedium = base.headlineMedium.magnified(),
        headlineSmall = base.headlineSmall.magnified(),
        titleLarge = base.titleLarge.magnified(),
        titleMedium = base.titleMedium.magnified(),
        titleSmall = base.titleSmall.magnified(),
        bodyLarge = base.bodyLarge.magnified(),
        bodyMedium = base.bodyMedium.magnified(),
        bodySmall = base.bodySmall.magnified(),
        labelLarge = base.labelLarge.magnified(),
        labelMedium = base.labelMedium.magnified(),
        labelSmall = base.labelSmall.magnified(),
    )
}

/**
 * Type sizes the app sets by hand, and a record of which Material scale steps it
 * actually uses.
 *
 * The app uses Material 3's default text scale through [inkuTypography].
 * What did not have a home were the eight places that override a
 * size or a line height on top of a scale step -- five distinct values, written
 * as literals. They live here now.
 *
 * As with [Dimens], the values are exactly the ones already in use. None was
 * rounded or brought onto a common ratio.
 *
 * ### Which scale steps the screens use
 *
 * Measured on the tree this file was added to, so it says what the app leans on
 * rather than what M3 offers:
 *
 * | step           | uses | what it carries                          |
 * |----------------|------|------------------------------------------|
 * | `labelSmall`   |   73 | the app's workhorse -- chips, units, hints |
 * | `bodySmall`    |   28 | prose in cards and dialogs                |
 * | `labelMedium`  |   11 | buttons and tabs                          |
 * | `titleSmall`   |    7 | card headings                             |
 * | `bodyMedium`   |    6 | longer prose                              |
 * | `titleMedium`  |    5 | dialog headings                           |
 * | `labelLarge`   |    4 | primary action labels                     |
 * | `headlineSmall`|    4 | screen headings                           |
 * | `titleLarge`   |    2 | the presentation caption                  |
 *
 * The distribution is the useful part: `labelSmall` carries more than half of
 * all text, so a change to it is a change to the whole app.
 */
object TypeScale {

    /**
     * 12sp. The model picker's action buttons, which must fit on one line.
     *
     * It was 11sp, which is under Material 3's floor: 12sp is the smallest size
     * the scale defines, and the app had gone below it to win a line break back.
     * The button is wider now instead.
     */
    val labelTiny: TextUnit = 12.sp

    /** 16sp. The multi-line DDL input, sized up from the scale step for editing. */
    val editorBody: TextUnit = 16.sp

    /** 17sp. Line height for dense monospace-ish text: the DDL preview and inputs. */
    val denseLineHeight: TextUnit = 17.sp

    /** 21sp. Line height paired with [editorBody]. */
    val editorLineHeight: TextUnit = 21.sp

    /** 22sp. Line height for the demo panel's prose. */
    val proseLineHeight: TextUnit = 22.sp
}
