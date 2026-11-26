package app.inku.mobile.data.db

import androidx.room.ColumnInfo
import androidx.room.Dao
import androidx.room.Entity
import androidx.room.Index
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.PrimaryKey
import androidx.room.Query
import androidx.room.migration.Migration
import androidx.sqlite.db.SupportSQLiteDatabase
import kotlinx.coroutines.flow.Flow

const val WORK_ANNOTATION_MAX_LENGTH = 240

@Entity(
    tableName = "work_annotations",
    indices = [Index(value = ["for_revision"])],
)
data class WorkAnnotationEntity(
    @PrimaryKey
    @ColumnInfo(name = "history_id")
    val historyId: String,
    val note: String?,
    @ColumnInfo(name = "for_revision")
    val forRevision: Boolean,
    @ColumnInfo(name = "updated_at")
    val updatedAt: Long,
)

internal fun normalizeAnnotationNote(raw: String?): String? =
    raw?.trim()?.takeIf { it.isNotEmpty() }?.take(WORK_ANNOTATION_MAX_LENGTH)

@Dao
interface WorkAnnotationDao {
    @Query("SELECT * FROM work_annotations WHERE history_id = :historyId LIMIT 1")
    suspend fun get(historyId: String): WorkAnnotationEntity?

    @Query("SELECT * FROM work_annotations WHERE history_id = :historyId LIMIT 1")
    fun observe(historyId: String): Flow<WorkAnnotationEntity?>

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(entity: WorkAnnotationEntity)

    @Query("DELETE FROM work_annotations WHERE history_id = :historyId")
    suspend fun delete(historyId: String)
}

internal object WorkAnnotationsMigration : Migration(17, 18) {
    override fun migrate(db: SupportSQLiteDatabase) {
        db.execSQL(
            """
            CREATE TABLE IF NOT EXISTS `work_annotations` (
                `history_id` TEXT NOT NULL,
                `note` TEXT,
                `for_revision` INTEGER NOT NULL,
                `updated_at` INTEGER NOT NULL,
                PRIMARY KEY(`history_id`)
            )
            """.trimIndent(),
        )
        db.execSQL("CREATE INDEX IF NOT EXISTS `index_work_annotations_for_revision` ON `work_annotations` (`for_revision`)")
    }
}
