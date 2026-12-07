package app.inku.mobile.ui.home

import app.inku.mobile.data.db.CompositionHistoryFacts
import app.inku.mobile.data.db.HistoryListItem
import app.inku.mobile.data.db.LineageEdgeEntity
import app.inku.mobile.data.db.LineageNodeEntity
import app.inku.mobile.data.db.productFile
import app.inku.mobile.pipeline.CompositionRecords
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.WorkCompositionRecord
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * The tables of Web `history-manager-description-mode.test.ts` and Swift
 * `DescriptionColumnsTests.swift`, read with the Android column rules: the
 * three hosts give the same answers.
 */
class DescriptionColumnsTest {
    private fun used(form: String, mainLaw: String) =
        JSONObject().put("state", "used").put("answer", JSONObject().put("form", form).put("main_law", mainLaw))

    private fun entry(id: String, at: Long, record: WorkCompositionRecord, model: String? = null) =
        DescriptionEntry(id, at, descriptionCompositionOf(record).form, model)

    private val knownForms by lazy { compositionFormIds(NativePipelineBridge.compositionNames()) }

    /** Web: form columns in table order, a child in its ancestor's column, no record last. */
    @Test fun webFormColumnsStandInTableOrderAChildInItsAncestorsColumnNoRecordLast() {
        val (first, second) = knownForms.filter { it != "grid" }.take(2)
        val inherited = WorkCompositionRecord(null, used(first, "B6"), "tool_change", null)
        val none = WorkCompositionRecord(null, null, null, null)
        val items = listOf(
            entry("c", 3, WorkCompositionRecord(used(second, "B1"), null, null, null)),
            entry("a", 2, WorkCompositionRecord(used(first, "B6"), null, null, null)),
            entry("n", 1, none),
            entry("k", 4, inherited),
            entry("z", 0, WorkCompositionRecord(used("a_form_from_a_newer_core", "B1"), null, null, null)),
        )
        val columns = DescriptionColumns.byForm(items, knownForms)
        assertEquals(listOf(first, second, "a_form_from_a_newer_core", null), columns.map { it.key })
        assertEquals(listOf("a", "k"), columns[0].ids)
        assertEquals(DescriptionComposition(first, "tool_change"), descriptionCompositionOf(inherited))
        assertEquals(DescriptionComposition(null, null), descriptionCompositionOf(none))
    }

    /** Swift: known forms in table order, other forms after by text, no record last. */
    @Test fun swiftFormColumnsStandInTableOrderOtherFormsAfterAndNoRecordLast() {
        val known = listOf("first", "second", "third")
        val items = listOf(
            DescriptionEntry("c", 3, form = "second"), DescriptionEntry("a", 2, form = "first"), DescriptionEntry("n", 1),
            DescriptionEntry("k", 4, form = "first"), DescriptionEntry("z", 0, form = "a_form_from_a_newer_core"),
            DescriptionEntry("y", 5, form = "a_form_before_it"),
        )
        val columns = DescriptionColumns.byForm(items, known)
        assertEquals(listOf("first", "second", "a_form_before_it", "a_form_from_a_newer_core", null), columns.map { it.key })
        assertEquals(listOf("a", "k"), columns[0].ids)
        assertEquals(listOf("n"), columns[4].ids)
    }

    /** Web and Swift: most works first, equal counts by text, no record last, oldest first inside. */
    @Test fun modelColumnsMostWorksFirstEqualCountsByTextNoRecordLastOldestFirstInside() {
        val items = listOf(
            DescriptionEntry("a", 5, model = "m-b"), DescriptionEntry("b", 1, model = "m-b"), DescriptionEntry("c", 3, model = "m-a"),
            DescriptionEntry("d", 2, model = "m-z"), DescriptionEntry("e", 4, model = " "), DescriptionEntry("f", 6, model = null),
            DescriptionEntry("g", 7),
        )
        val columns = DescriptionColumns.byModel(items)
        assertEquals(listOf("m-b", "m-a", "m-z", null), columns.map { it.key })
        assertEquals(listOf("b", "a"), columns[0].ids)
        assertEquals(listOf("e", "f", "g"), columns[3].ids)
    }

    @Test fun timelineIsNewestFirstAndEqualTimesGoById() {
        assertEquals(
            listOf("z", "x", "y"),
            DescriptionColumns.timeline(listOf(DescriptionEntry("y", 2), DescriptionEntry("x", 2), DescriptionEntry("z", 9))),
        )
    }

    /** Swift `testOrderedIDsFollowTheChosenLayout`. */
    @Test fun orderedIdsFollowTheChosenLayout() {
        val items = listOf(
            DescriptionEntry("a", 5, form = "f2", model = "m-b"),
            DescriptionEntry("b", 1, form = "f1", model = "m-a"),
            DescriptionEntry("c", 3, form = "f1", model = "m-b"),
        )
        val known = listOf("f1", "f2")
        assertEquals(listOf("b", "c", "a"), DescriptionColumns.orderedIds(items, DescriptionOrder.Composition, known))
        assertEquals(listOf("c", "a", "b"), DescriptionColumns.orderedIds(items, DescriptionOrder.Model, known))
        assertEquals(listOf("a", "c", "b"), DescriptionColumns.orderedIds(items, DescriptionOrder.Chronological, known))
    }

    /** A presentation steps through the groups in the core's order, each in the chosen layout's order. */
    @Test fun theViewingOrderRunsGroupByGroupInTheChosenLayout() {
        val library = DescriptionLibrary(
            groups = listOf(
                LibraryItemGroup("g1", "雪", listOf(item("a", 5, "m-b"), item("b", 1, "m-a"), item("c", 3, "m-b"))),
                LibraryItemGroup("g2", "雨", listOf(item("d", 9, null), item("e", 8, "m-a"))),
            ),
            compositions = mapOf("a" to DescriptionComposition("f2", null), "b" to DescriptionComposition("f1", null),
                "c" to DescriptionComposition("f1", "tool_change")),
        )
        assertEquals(listOf("b", "c", "a", "e", "d"), library.orderedIds(DescriptionOrder.Composition, listOf("f1", "f2")))
        assertEquals(listOf("c", "a", "b", "e", "d"), library.orderedIds(DescriptionOrder.Model, listOf("f1", "f2")))
        assertEquals(listOf("a", "c", "b", "d", "e"), library.orderedIds(DescriptionOrder.Chronological, listOf("f1", "f2")))
    }

    /** Web: the order is remembered; an unknown value falls back to composition. */
    @Test fun theStoredOrderReadsBackAndAnUnknownValueIsComposition() {
        DescriptionOrder.entries.forEach { assertEquals(it, descriptionOrderFromSetting(descriptionOrderSetting(it))) }
        assertEquals("""{"value":"model"}""", descriptionOrderSetting(DescriptionOrder.Model))
        assertEquals(DescriptionOrder.Chronological, DescriptionOrder.fromStorage("chronological"))
        assertEquals(DescriptionOrder.Composition, DescriptionOrder.fromStorage("bogus"))
        assertEquals(DescriptionOrder.Composition, DescriptionOrder.fromStorage(null))
        assertEquals(DescriptionOrder.Composition, descriptionOrderFromSetting("""{"value":"bogus"}"""))
        assertEquals(DescriptionOrder.Composition, descriptionOrderFromSetting("not json"))
        assertNull(descriptionOrderFromSetting(null))
        assertEquals(DescriptionOrder.Composition, app.inku.mobile.ui.InkuUiState().historyDescriptionOrder)
    }

    @Test fun modelHeadSplitsProviderAndModelIntoTwoLines() {
        assertEquals("claude-haiku-5-5" to "Claude API (Cloud)", DescriptionColumns.modelHeadParts("Claude API (Cloud) / claude-haiku-5-5"))
        assertEquals("gpt-6.1-sol" to null, DescriptionColumns.modelHeadParts("gpt-6.1-sol"))
    }

    /** Web `workComposition`: the own record counts only when it was used; it wins over an inherited one. */
    @Test fun theOwnRecordCountsWhenUsedAndTheFormIsTrimmed() {
        val fallback = JSONObject().put("state", "fallback").put("answer", JSONObject().put("form", "x"))
        assertNull(descriptionCompositionOf(WorkCompositionRecord(fallback, null, null, null)).form)
        val own = used("  spaced  ", "B1")
        assertEquals(DescriptionComposition("spaced", null), descriptionCompositionOf(WorkCompositionRecord(own, used("other", "B2"), "layout_change", null)))
        assertNull(descriptionCompositionOf(WorkCompositionRecord(used("   ", "B1"), null, null, null)).form)
    }

    /**
     * The bulk read gives what `compositionRecordOf` gives one work at a time,
     * with the core's walk: a copying edge inherits the parent's record, an
     * edge that redraws from the words keeps its own, and an ancestor in the
     * trash lends nothing.
     */
    @Test fun theBulkReadWalksEachLineageWithTheCore() {
        val (first, second) = knownForms.filter { it != "grid" }.take(2)
        val parent = facts("p", "np", used(first, "B6"))
        val copy = facts("c", "nc", used(first, "B6"))
        val edited = facts("e", "ne", used(second, "B1"))
        val alone = facts("s", null, used(second, "B2"))
        val trashedParent = facts("tp", "ntp", used(first, "B6"), trashed = true)
        val orphan = facts("o", "no", null)
        val histories = listOf(parent, copy, edited, alone, trashedParent, orphan).associateBy { it.id }
        val nodes = listOf(node("np", "p"), node("nc", "c"), node("ne", "e"), node("ntp", "tp"), node("no", "o")).associateBy { it.id }
        val edges = listOf(edge("np", "nc", "tool_change"), edge("np", "ne", "description_edit"), edge("ntp", "no", "tool_change"))
            .associateBy { it.childNodeId }
        val records = CompositionRecords.recordsOf(
            listOf(parent, copy, edited, alone, orphan), histories, nodes, edges, NativePipelineBridge::compositionRules,
        )
        assertEquals(DescriptionComposition(first, null), descriptionCompositionOf(records.getValue("p")))
        assertEquals(DescriptionComposition(first, "tool_change"), descriptionCompositionOf(records.getValue("c")))
        assertNull(records.getValue("c").own)
        assertEquals(DescriptionComposition(second, null), descriptionCompositionOf(records.getValue("e")))
        assertEquals(DescriptionComposition(second, null), descriptionCompositionOf(records.getValue("s")))
        assertEquals(DescriptionComposition(null, null), descriptionCompositionOf(records.getValue("o")))
    }

    /**
     * The "<kind> child" mark's words are Web `derivationKindLabel`: every kind
     * a walk can pass (the core's kinds that keep the DDL) is in Web's table,
     * and Android's `derivationLabel` gives Web's words for every kind there.
     */
    @Test fun theChildMarkUsesTheWebsWordsForEveryKindAWalkPasses() {
        val source = productFile("web/src/lib/derivation.ts").readText()
        fun table(name: String): Map<String, String> {
            val body = Regex("const $name: Record<string, string> = \\{([^}]*)\\}").find(source)!!.groupValues[1]
            return Regex("(\\w+): '([^']*)'").findAll(body).associate { it.groupValues[1] to it.groupValues[2] }
        }
        val ja = table("JA")
        val en = table("EN")
        assertEquals(ja.keys, en.keys)
        ja.forEach { (kind, word) -> assertEquals(kind, word, app.inku.mobile.ui.i18n.InkuStringsJa.derivationLabel(kind)) }
        en.forEach { (kind, word) -> assertEquals(kind, word, app.inku.mobile.ui.i18n.InkuStringsEn.derivationLabel(kind)) }
        val answer = JSONObject(NativePipelineBridge.compositionRules("""{"action":"keeping_kinds"}""".toByteArray()).decodeToString())
        val kinds = answer.getJSONObject("result").getJSONArray("kinds")
        assertEquals(true, kinds.length() > 0)
        (0 until kinds.length()).map { kinds.getString(it) }.forEach { kind -> assertEquals(kind, true, kind in ja) }
        assertEquals("てざわりの子", app.inku.mobile.ui.i18n.InkuStringsJa.libraryDescriptionChildOf(ja.getValue("tool_change")))
        assertEquals("Touches child", app.inku.mobile.ui.i18n.InkuStringsEn.libraryDescriptionChildOf(en.getValue("tool_change")))
    }

    private fun facts(id: String, nodeId: String?, composition: JSONObject?, trashed: Boolean = false) =
        CompositionHistoryFacts(id, nodeId, trashed, "ddl-$id", composition?.toString())

    private fun node(id: String, historyId: String) = LineageNodeEntity(id = id, historyId = historyId, at = 1L)

    private fun edge(parent: String, child: String, kind: String) =
        LineageEdgeEntity(id = "$parent-$child", parentNodeId = parent, childNodeId = child, derivationKind = kind)

    private fun item(id: String, createdAt: Long, model: String?) = HistoryListItem(
        id = id, createdAt = createdAt, updatedAt = createdAt, originalInput = id, normalizedDdl = null,
        stage1Model = null, stage2Model = model, renderHash = null, renderHashShort = "", colorCatalogId = null,
        canvasAspect = null, starred = false, trashed = false, thumbnailPath = null, thumbnailWidth = null, thumbnailHeight = null,
    )
}
