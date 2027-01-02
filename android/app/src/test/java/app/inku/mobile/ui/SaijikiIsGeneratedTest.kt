package app.inku.mobile.ui

import app.inku.mobile.pipeline.SaijikiGenerated
import app.inku.mobile.ui.i18n.UiLanguage
import app.inku.mobile.ui.theme.*
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import java.io.File
import org.junit.Test

/**
 * Acceptance for stage 1 of the-interface-speaks-both-languages (2026-08-09, [I-065]).
 *
 * The point of this file is the THOROUGHFARE, not the generated snapshot. That a
 * correct `SaijikiGenerated.kt` exists is checked on the server side
 * (`test_saijiki_kt_is_current.py`); a screen still reading a hand-copied list
 * passes every one of those assertions while showing the old words. So the gates
 * below call the function the screen calls, and read the screen's own source.
 *
 * The hand-copy is not a hypothetical failure. It was written on 2026-07-26 with
 * the ten touch words of that day, the server returned the silverpoint to the
 * vocabulary on 2026-07-27 (a2d1d100), and the client displayed ten against
 * eleven until this contract.
 */
class SaijikiIsGeneratedTest {

    @Test fun bundlesFollowGeneratedOrderAndSelectedCategoryLeads() {
        for (lang in UiLanguage.entries) {
            val groups = saijikiGroups(lang)
            val bundles = saijikiGroupBundles(groups, lang)
            assertEquals(SaijikiGenerated.BUNDLES.map { it.key }, bundles.map { it.key })
            for ((bundle, generated) in bundles.zip(SaijikiGenerated.BUNDLES)) {
                assertEquals(if (lang.isEnglish) generated.nameEn else generated.nameJa, bundle.label)
                assertEquals(SaijikiGenerated.CATEGORIES.filter { it.bundle == generated.key }.map { it.key }, bundle.groups.map { it.key })
            }
            val selected = groups.first { it.key == "aida" }
            val prioritized = saijikiGroupBundles(groups, lang, selected.key)
            assertEquals(selected.bundle, prioritized.first().key)
            assertEquals(selected.key, prioritized.first().groups.first().key)
            assertEquals(SaijikiGenerated.BUNDLES.filter { it.key != selected.bundle }.map { it.key }, prioritized.drop(1).map { it.key })
            val filtered = saijikiGroupBundles(listOf(selected), lang)
            assertEquals(SaijikiGenerated.BUNDLES.size, filtered.size)
            assertTrue(filtered.filter { it.key != selected.bundle }.all { it.groups.isEmpty() })
        }
    }

    private fun sourceFile(relative: String): File {
        var file = File("src/$relative")
        if (!file.exists()) {
            file = File("app/src/$relative")
        }
        assertTrue("source not found (searched in ./src and ./app/src): $relative", file.exists())
        return file
    }

    /**
     * T1: what the screen builds, in either language, is the server's table.
     *
     * The v5 table has 14 groups including relations and 83 distinct words.
     * These move when the server's table does; the generator checks the copy.
     */
    @Test
    fun testScreenShowsV5CategoriesAndWordsInBothLanguages() {
        for (lang in UiLanguage.entries) {
            val groups = saijikiGroups(lang)
            assertEquals("$lang: display categories", 14, groups.size)
            assertEquals("$lang: display entries", 84, groups.sumOf { it.words.size })
            assertEquals("$lang: distinct words", 83, groups.flatMap { it.words }.toSet().size)
            val grounds = groups.first { it.key == "ji" }.words
            assertEquals("$lang: grounds words", 8, grounds.size)
            assertEquals(if (lang == UiLanguage.Ja) "画面比" else "aspect ratio", grounds.last())
        }
    }

    /**
     * T2: the twelve words and the category the hand-copy was missing.
     *
     * Named one by one rather than counted, so that a snapshot which gained
     * twelve OTHER words would not satisfy the count above and pass.
     */
    @Test
    fun testTheWordsTheHandCopyCouldNotReachAreOnTheScreen() {
        val ja = saijikiGroups(UiLanguage.Ja)
        val words = ja.flatMap { it.words }
        for (word in listOf("雲形", "銀筆", "黄", "橙", "紫", "敷き詰める", "細かい", "粗い", "密な", "疎な", "下塗り", "刷毛目")) {
            assertTrue("missing from the screen: $word", word in words)
        }
        for ((lang, sweep, brushmarks) in listOf(Triple(UiLanguage.Ja, "刷き", "刷毛目"), Triple(UiLanguage.En, "sweep", "brushmarks"))) {
            val surfaces = saijikiGroups(lang).first { it.key == "omote" }.words
            assertTrue("$lang: brushmarks is offered", brushmarks in surfaces)
            assertEquals("$lang: brushmarks follows sweep", surfaces.indexOf(sweep) + 1, surfaces.indexOf(brushmarks))
        }
        val aida = ja.firstOrNull { it.key == "aida" }
        assertTrue("the aida category is absent from the screen", aida != null)
        assertEquals(
            "aida words",
            listOf("鏡写し"),
            aida!!.words,
        )
    }

    /**
     * T3: the touch words, in the server's order, including the oil paint.
     *
     * This replaces `WebDdlSpecTest.testStage5dDisplayVocabulary10TermsExactOrder`,
     * which asserted the ten words of 2026-07-26 and so held the drift in place
     * rather than reporting it.
     */
    @Test
    fun testTouchWordsMatchTheServerOrderIncludingTheSilverpoint() {
        val touch = saijikiGroups(UiLanguage.Ja).first { it.key == "tezawari" }
        assertEquals(
            listOf("銀筆", "鉛筆", "ペン", "チョーク", "オイルパステル", "ガッシュ", "水彩", "油彩", "ペインティングナイフ", "エッチング", "デジタル", "製図ペン"),
            touch.words,
        )
        val touchEn = saijikiGroups(UiLanguage.En).first { it.key == "tezawari" }
        assertEquals(
            listOf("silverpoint", "pencil", "pen", "chalk", "oil pastel", "gouache", "watercolor", "oil paint", "painting knife", "etching", "digital", "technical pen"),
            touchEn.words,
        )
    }

    /**
     * T4: the words come from the generated file and nowhere else.
     *
     * T1--T3 are satisfied by a hand-written list that happens to be correct
     * today, which is exactly the state this contract found. This one reads the
     * screen's source: no vocabulary may be spelled out in the ui package.
     */
    @Test
    fun testTheUiPackageSpellsOutNoVocabularyOfItsOwn() {
        val ui = sourceFile("main/java/app/inku/mobile/ui")
        val files = ui.walkTopDown().filter { it.extension == "kt" }.toList()
        assertTrue(files.isNotEmpty())
        for (file in files) {
            val relative = file.relativeTo(ui)
            // Plugin previews use an empty group, without any built-in vocabulary.
            val text = file.readText().replace("""SaijikiGroup("plugin", "plugin", "Plugin", "Plugin", emptyList())""", "")

            assertFalse(
                "$relative constructs a SaijikiGroup from literals; the words must come from SaijikiGenerated",
                Regex("""SaijikiGroup\(\s*"""").containsMatchIn(text),
            )
            for (word in listOf("ロットリング", "ドライポイント", "一点鎖線", "三日月")) {
                assertFalse("$relative spells out the vocabulary word $word", text.contains("\"$word\""))
            }
        }
        val display = File(ui, "InkuApp.kt").readText()
        assertTrue(
            "the display groups must be built from SaijikiGenerated.CATEGORIES",
            Regex("""fun saijikiGroups\([^)]*\)[^=]*=\s*SaijikiGenerated\.CATEGORIES""").containsMatchIn(display),
        )
    }

    /**
     * T5: recognising a word in the DDL is a different question from which words
     * to offer.
     *
     * `highlight.ts:41-42` matches against the Japanese AND the English lists
     * whatever the interface language is, because a work's language is chosen
     * separately from the reader's. A client that matched only the displayed
     * language would stop highlighting a Japanese DDL the moment the reader
     * switched to English -- the same input, a different judgement.
     */
    @Test
    fun testDetectionMatchesBothLanguagesWhicheverOneIsDisplayed() {
        for (lang in UiLanguage.entries) {
            val words = saijikiDetectionWords(lang).map { it.first }.toSet()
            assertTrue("$lang: does not recognise the Japanese 円", "円" in words)
            assertTrue("$lang: does not recognise the English circle", "circle" in words)
            assertTrue("$lang: does not recognise 刷毛目", "刷毛目" in words)
            assertTrue("$lang: does not recognise brushmarks", "brushmarks" in words)
            assertTrue("$lang: does not recognise 画面比", "画面比" in words)
            assertTrue("$lang: does not recognise aspect ratio", "aspect ratio" in words)
            assertTrue("$lang: does not recognise 製図ペン", "製図ペン" in words)
            assertTrue("$lang: does not recognise technical pen", "technical pen" in words)
            assertEquals("$lang: detection surfaces", 166, words.size)
            assertFalse(words.any { it in setOf("中心", "隅", "沿う", "center", "corner", "along") })
        }
    }

    /**
     * T6: every category has a colour of its own.
     *
     * The lookup uses category keys, so reordering cannot change existing colours.
     */
    @Test
    fun testEveryCategoryHasItsOwnColour() {
        val colors = SaijikiGenerated.CATEGORIES.map { saijikiGroupColor(it.key) }
        assertEquals("one colour per category", SaijikiGenerated.CATEGORIES.size, colors.toSet().size)
        val previousColours = mapOf(
            "katachi" to SaijikiGroupSand,
            "tezawari" to SaijikiGroupLeaf, "tsuranari" to SaijikiGroupClay,
            "omote" to SaijikiGroupIris, "sabaki" to SaijikiGroupMint,
            "kime" to SaijikiGroupLilac, "futosa" to SaijikiGroupFlax,
            "ji" to SaijikiGroupAmber, "iro" to SaijikiGroupSlate,
            "yuragi" to SaijikiGroupBlossom,
            "ugoki" to SaijikiGroupShell, "jun" to SaijikiGroupMist,
            "aida" to SaijikiGroupPeach,
        )
        for ((key, color) in previousColours) {
            assertTrue("$key exists", SaijikiGenerated.CATEGORIES.any { it.key == key })
            assertEquals("$key keeps its colour", color, saijikiGroupColor(key))
        }
    }
}
