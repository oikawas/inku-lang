package app.inku.mobile.data.db

import java.io.File

/** Runs the production migrations on a caller-provided private database copy. */
object SavedWorkContextRehearsal {
    @JvmStatic
    fun main(args: Array<String>) {
        require(args.size == 2)
        val reportFile = File(args[1])
        require(!reportFile.exists())
        HostSqlite(args[0]).use { host ->
            host.db.beginTransaction()
            try {
                InkuDatabase.MIGRATION_15_16.migrate(host.db)
                host.db.execSQL("PRAGMA user_version = 16")
                host.db.setTransactionSuccessful()
            } finally {
                host.db.endTransaction()
            }
            val report = requireNotNull(SavedWorkContextMigration().runOnce(host.db))
            check(report.getJSONArray("refused_records").length() == 0) { "Saved-work context migration refused records" }
            host.db.beginTransaction()
            try {
                InkuDatabase.MIGRATION_16_17.migrate(host.db)
                host.db.execSQL("PRAGMA user_version = 17")
                host.db.setTransactionSuccessful()
            } finally {
                host.db.endTransaction()
            }
            val wildReport = requireNotNull(RenderWildBackfill().runOnce(host.db))
            report.put("render_wild_backfill", wildReport)
            reportFile.writeText(report.toString(2))
            reportFile.setReadable(false, false)
            reportFile.setReadable(true, true)
            reportFile.setWritable(false, false)
            reportFile.setWritable(true, true)
            println("updated=${report.getInt("updated")} orphan_links=${report.getInt("orphan_links")} refused=${report.getJSONArray("refused_records").length()}")
            println("render_wild_updated=${wildReport.getInt("updated")}")
        }
    }
}
