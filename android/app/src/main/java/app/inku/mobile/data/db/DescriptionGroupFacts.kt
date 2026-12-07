package app.inku.mobile.data.db

import androidx.room.ColumnInfo

/**
 * What the core's description grouping needs beyond a list summary, read only
 * while the library is grouped by description. Both are fixed once a work is
 * saved: `source_text` is written with the row, and the image mark is the saved
 * context's `image_ddl` object, the Swift host's definition
 * (`InkuDatabase.swift` `is_image`: `json_type($.performance.image_ddl) = 'object'`)
 * and the one the canvas's route label reads. A work without a readable saved
 * context is not an image work there either.
 */
data class DescriptionGroupFacts(
    val id: String,
    @ColumnInfo(name = "source_text") val sourceText: String?,
    @ColumnInfo(name = "image_work") val imageWork: Boolean,
)
