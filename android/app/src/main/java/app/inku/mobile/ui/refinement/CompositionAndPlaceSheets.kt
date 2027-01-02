package app.inku.mobile.ui.refinement

internal fun placeSlotLabel(slotId: String, isEn: Boolean): String = when (slotId) {
    "golden_ul" -> if (isEn) "Golden upper-left" else "黄金分割・左上"
    "golden_ur" -> if (isEn) "Golden upper-right" else "黄金分割・右上"
    "golden_ll" -> if (isEn) "Golden lower-left" else "黄金分割・左下"
    "golden_lr" -> if (isEn) "Golden lower-right" else "黄金分割・右下"
    "third_top" -> if (isEn) "Upper third" else "三分割・上"
    "third_bottom" -> if (isEn) "Lower third" else "三分割・下"
    "third_left" -> if (isEn) "Left third" else "三分割・左"
    "third_right" -> if (isEn) "Right third" else "三分割・右"
    "center" -> if (isEn) "Center" else "中心"
    else -> slotId
}
