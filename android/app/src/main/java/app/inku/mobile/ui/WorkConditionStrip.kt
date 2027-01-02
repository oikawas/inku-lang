package app.inku.mobile.ui

import app.inku.mobile.pipeline.PositionNotation
import app.inku.mobile.ui.i18n.InkuStrings

internal fun PositionNotation.positionLabel(strings: InkuStrings): String = when (this) {
    PositionNotation.Words -> strings.positionWords
    PositionNotation.Numbers -> strings.positionNumbers
}
