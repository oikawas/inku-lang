package app.inku.mobile.data

import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test

class DdlExportSaijikiTest {
    @Test fun englishLegacyDdlWithoutLanguageMigratesInJapaneseUi() {
        for (schema in listOf(DdlExport.SCHEMA, "inku.history_item")) {
            for (language in listOf(null, "", "auto")) {
                val file = JSONObject().put("schema", schema).put("ddl", "Draw a blue fine-brush line.")
                if (language != null) file.put("language", language)
                val result = DdlExport.parse(file.toString(), "ja")
                assertEquals("Draw a blue gouache line.", result.ddl)
                assertEquals(1, result.migratedChanges)
                assertEquals("Migrated 1 change from the older Saijiki.", app.inku.mobile.ui.i18n.InkuStringsEn.ddlImportMigrated(result.migratedChanges))
            }
        }
        assertEquals("Migrated 2 changes from the older Saijiki.", app.inku.mobile.ui.i18n.InkuStringsEn.ddlImportMigrated(2))
    }

    @Test fun exportEditionAndLegacyImport() {
        val export = DdlExport.build("赤いガッシュの線。", "ja", null, null, JSONObject())
        assertEquals("inku.saijiki.v4", export.getString("saijiki"))
        assertEquals("赤いガッシュの線。", DdlExport.parse(export.toString()).ddl)
        assertEquals(0, DdlExport.parse(export.toString()).migratedChanges)
        for (schema in listOf(DdlExport.SCHEMA, "inku.history_item")) {
            val file = JSONObject().put("schema", schema).put("ddl", "青の細筆の線を3個引く。").put("language", "ja")
            val result = DdlExport.parse(file.toString())
            assertEquals("青のガッシュの線を3個引く。", result.ddl)
            assertEquals(1, result.migratedChanges)
        }
    }
    @Test fun otherEditionsAndInvalidDefinitionsAreRefused() {
        val file = JSONObject().put("schema", DdlExport.SCHEMA).put("ddl", "赤い円。")
        try { DdlExport.parse(file.put("saijiki", "inku.saijiki.v5").toString()); fail() } catch (_: IllegalArgumentException) { }
        file.remove("saijiki")
        file.put("plugins", org.json.JSONArray().put(JSONObject().put("definition", JSONObject())))
        try { DdlExport.parse(file.toString()); fail() } catch (_: IllegalArgumentException) { }
        assertEquals("細筆の線。", DdlExport.parse("細筆の線。").ddl)
    }

    @Test fun v3ExportMigratesToCurrentEdition() {
        val file = JSONObject().put("schema", DdlExport.SCHEMA).put("saijiki", "inku.saijiki.v3")
            .put("ddl", "一点鎖線の線を引く。").put("language", "ja")
        val result = DdlExport.parse(file.toString())
        assertEquals("破線の線を引く。", result.ddl)
        assertEquals(1, result.migratedChanges)
    }

    @Test fun approximationCountsAreReadAndWordedWithoutEmptyPhrases() {
        val result = DdlExport.parse(JSONObject().put("schema", DdlExport.SCHEMA).put("ddl", "赤い円。").toString())
        assertEquals(0, result.approximatedWords)
        assertEquals(0, result.approximatedDefinitionReferenceCount)
        val ja = app.inku.mobile.ui.i18n.InkuStringsJa
        val en = app.inku.mobile.ui.i18n.InkuStringsEn
        assertEquals("旧い歳時記に無い語 2 箇所と定義の参照 3 件は、近い語で読みました。", ja.ddlImportApproximated(2, 3))
        assertEquals("旧い歳時記に無い語 2 箇所は、近い語で読みました。", ja.ddlImportApproximated(2, 0))
        assertEquals("旧い歳時記に無い定義の参照 1 件は、近い語で読みました。", ja.ddlImportApproximated(0, 1))
        assertEquals("Read 1 word and 3 definition references missing from the old saijiki as their closest words.", en.ddlImportApproximated(1, 3))
        assertEquals("Read 2 words missing from the old saijiki as their closest words.", en.ddlImportApproximated(2, 0))
    }
}
