package app.inku.mobile.ui

import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import app.inku.mobile.pipeline.PlacementEditor

internal fun placementText(key: String, ja: Boolean) = when (key) {
    "words_changed" -> if (ja) "言葉を直した" else "words edited"
    "numbers_changed" -> if (ja) "言葉から離れた" else "moved from the words"
    "unplaced" -> if (ja) "まだ置いていない" else "not placed yet"
    "law_fitted" -> if (ja) "法則が合わせた" else "fitted by a law"
    "off_law" -> if (ja) "法則から外れた" else "off the law"
    "reference_moved" -> if (ja) "参照先が動いた" else "reference moved"
    "bind" -> if (ja) "結び直す" else "Bind again"
    "refit" -> if (ja) "法則に合わせ直す" else "Refit to the law"
    "again" -> if (ja) "置き直す" else "Reposition"
    "all" -> if (ja) "すべての句" else "All phrases"
    "placement" -> if (ja) "置き" else "Placement"
    "show" -> if (ja) "置きを見せる" else "Show placements"
    "llm" -> if (ja) "LLM を呼びます" else "Uses an LLM"
    else -> if (ja) "置きを更新できませんでした。" else "Could not update the placement."
}

internal fun PlacementEditor.tags(ja: Boolean) = marks.mapNotNull { mark ->
    mark.badges.takeIf { it.isNotEmpty() }?.let { badges ->
        DdlEditorPlacementTag(mark.end, badges.joinToString("") { " ［${placementText(it, ja)}］" }, mark.index, mark.start, mark.label)
    }
}
