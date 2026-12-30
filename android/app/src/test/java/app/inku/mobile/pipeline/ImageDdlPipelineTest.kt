package app.inku.mobile.pipeline

import app.inku.mobile.data.db.*
import app.inku.mobile.data.workpack.*
import app.inku.mobile.llm.ModelProvider
import app.inku.mobile.llm.ModelRequest
import app.inku.mobile.llm.ModelResponse
import app.inku.mobile.llm.ProviderWireTransport
import app.inku.mobile.llm.chatGptRequest
import app.inku.mobile.ui.camera.CameraImageDdl
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.json.JSONArray
import java.io.File
import org.junit.Assert.*
import org.junit.Test

/**
 * A camera work written from its photo by the shared core (SPEC §12.6.6):
 * the production Android entry points and the native core, with a scripted
 * model in place of the provider. No device and no provider is involved.
 */
class ImageDdlPipelineTest {
    @Test
    fun textCatalogReadingAndSeedFallbackAreSavedWithoutLeakingToFixedChild() = runBlocking {
        val readingId = "inku.description-color-reading-prompt.v1"
        val choiceId = "inku.description-catalog-choice-prompt.v1"
        val reading = """{"note":"light","brightness":{"value":"dark","quote":"紫"},"vividness":{"value":"none","quote":""},"warmth":{"value":"cool","quote":"紫"},"colors":[{"word":"紫","lightness":"deep","vividness":"muted","quote":"紫"}]}"""
        val empty = """{"note":"","brightness":{"value":"none","quote":""},"vividness":{"value":"none","quote":""},"warmth":{"value":"none","quote":""},"colors":[]}"""
        val writing = """{"ddl":"中心に赤の円を1個置く。","figures":[]}"""
        fun fixture(answer: String) = Fixture(mapOf(readingId to answer, choiceId to """{"catalog_id":"k01"}""",
            "write_description_ddl" to writing, "review_description_ddl" to writing))
        val request = PaintRequest(description = "紫の妹", stage1Model = "anthropic:claude-opus-5-5",
            stage2Model = "anthropic:claude-opus-5-5", colorCatalogId = "auto", canvasAspect = "square",
            autoRepair = true, renderSeed = 7, uiLang = "ja", sketch = SketchInput(text = "紫の妹"),
            readAndDraw = true)
        val first = fixture(reading)
        val result = first.pipeline.paint(request)
        assertEquals(listOf(readingId, choiceId), first.promptIds.filter { it == readingId || it == choiceId })
        val metadata = JSONObject(result.renderMetadataJson)
        val record = JSONObject(result.managedHistoryLink!!.snapshotJson).getJSONObject("catalog_reading")
        assertEquals("model", record.getString("method"))
        assertEquals(record.getJSONArray("candidate_order").getString(0), record.getString("catalog_id"))
        assertEquals(record.getJSONArray("candidate_order").getString(0), metadata.getString("catalog_id"))
        val prompts = metadata.getJSONObject("sent_system_prompts")
        assertEquals(readingId, prompts.getJSONObject("catalog_reading").getString("prompt_id"))
        assertEquals(choiceId, prompts.getJSONObject("catalog").getString("prompt_id"))
        val stages = metadata.getJSONArray("sent_system_prompt_stages").toString()
        assertTrue(stages.contains("catalog_reading"))
        assertTrue(stages.contains("catalog"))

        val link = result.managedHistoryLink!!
        val history = app.inku.mobile.data.db.HistoryItemEntity(
            id = "parent", createdAt = 1, updatedAt = 1, originalInput = request.description,
            normalizedDdl = result.normalizedDdl, scoreJson = result.scoreJson, displaySvg = result.displaySvg,
            stage1Model = request.stage1Model, stage2Model = request.stage2Model, renderMetadataJson = result.renderMetadataJson,
            renderHash = result.renderHash, renderHashShort = result.renderHashShort, colorCatalogId = metadata.getString("catalog_id"),
            canvasAspect = "square", starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null)
        val forkContext = app.inku.mobile.data.db.RoomSharedPipelineStore.buildSavedHistoryLink(history, link)
            .forkContextBytes.decodeToString()
        first.parent = app.inku.mobile.data.db.ManagedHistoryRead(history, "managed", link.variationId,
            link.revision, link.ddlDigest, forkContext)
        val child = first.pipeline.paint(request.copy(colorCatalogId = "default", parentHistoryId = "parent"))
        val childSnapshot = JSONObject(child.managedHistoryLink!!.snapshotJson)
        assertFalse(childSnapshot.getJSONObject("config").has("catalog_seed"))
        assertFalse(JSONObject(child.renderMetadataJson).has("catalog_reading"))

        val fallback = fixture(empty)
        val seeded = fallback.pipeline.paint(request)
        assertEquals(listOf(readingId), fallback.promptIds.filter { it == readingId || it == choiceId })
        assertEquals("seed", JSONObject(seeded.managedHistoryLink!!.snapshotJson).getJSONObject("catalog_reading").getString("method"))
    }

    @Test
    fun sourceLabelsUseCoreScalarOffsetsIncludingEmoji() {
        val labels = JSONArray(NativePipelineBridge.descriptionSourceLabels("1. 🌸花 [ 作者 ] ［本］"))
        assertEquals(listOf("作者", "本"), (0 until labels.length()).map { labels.getString(it) })
    }

    @Test
    fun sourceLabelsMatchSharedDescriptionCases() {
        val cases = JSONObject(File(requireNotNull(System.getProperty("inku.descriptionLabelCases"))).readText()).getJSONArray("cases")
        for (index in 0 until cases.length()) {
            val case = cases.getJSONObject(index)
            val expected = case.getJSONArray("source_labels")
            val actual = JSONArray(NativePipelineBridge.descriptionSourceLabels(case.getString("text")))
            assertEquals(case.getString("why"), (0 until expected.length()).map { expected.getString(it) },
                (0 until actual.length()).map { actual.getString(it) })
        }
    }

    @Test
    fun editedReadingIsSuppliedWithoutCallingTheReader() = runBlocking {
        val written = """{"ddl":"「中心」（横0.5、縦0.5）に、赤の円を1個置く。","figures":[]}"""
        val fixture = Fixture(mapOf("write_description_ddl" to written, "review_description_ddl" to written))
        val result = fixture.pipeline.paint(PaintRequest(
            description = "赤い円", stage1Model = "anthropic:claude-opus-5-5", stage2Model = "anthropic:claude-opus-5-5",
            colorCatalogId = "default", canvasAspect = "square", autoRepair = true, renderSeed = 7,
            uiLang = "ja", sketch = SketchInput(text = "作者が直した読み"), readAndDraw = true,
        ))
        assertEquals(listOf("write_description_ddl", "review_description_ddl"), fixture.requests.map { it.pipelineAction })
        assertEquals("作者が直した読み", result.sketchText)
        assertEquals("supplied", JSONObject(result.managedHistoryLink!!.snapshotJson).getJSONObject("description_ddl").getString("reading_state"))
    }

    @Test
    fun compositionAndColorsAreDrivenAndSaved() = runBlocking {
        val composition = """{"thesis":"女を左上に置く","form":"one_corner","things":[{"thing":1,"what":"女の姿","role":"focal","kind":"cluster","quote":"妹"},{"thing":2,"what":"紫の影","role":"accent","kind":"cluster","quote":"紫"}],"main_law":"B1","laws":{"B1":{"targets":[{"thing":1,"at":"point_ul"}]}},"reason":"妹を左上に置く"}"""
        val written = """{"sentences":[{"thing":0,"text":"背景を白で埋める。"},{"thing":1,"text":"画面の横0.4、縦0.4の位置に、直径0.3の紫の塗りの円を1個置く。"},{"thing":2,"text":"画面の横0.6、縦0.6の位置に、幅0.2、高さ0.15の灰の薄い塗りの三角を1個置く。"}],"figures":[]}"""
        val fixture = Fixture(mapOf("compose_description" to composition, "write_description_ddl" to written,
            "review_description_ddl" to written, "choose_colors" to """{"main_law":"D5","laws":{"D5":{"hue":"blue","layer":1}},"reason":"青を軸にまとめる"}"""))
        val result = fixture.pipeline.paint(PaintRequest(
            description = "紫の妹", stage1Model = "anthropic:claude-opus-5-5", stage2Model = "anthropic:claude-opus-5-5",
            colorCatalogId = "default", canvasAspect = "square", autoRepair = true, renderSeed = 7,
            uiLang = "ja", readAndDraw = true, descriptionComposition = true,
        ))
        assertEquals(listOf("compose_description", "write_description_ddl", "review_description_ddl", "choose_colors"), fixture.requests.map { it.pipelineAction })
        val record = JSONObject(result.managedHistoryLink!!.snapshotJson).getJSONObject("description_ddl").getJSONObject("composition")
        assertEquals("used", record.getString("state"))
        assertEquals("used", record.getJSONObject("colors").getString("state"))
    }

    @Test
    fun readAndDrawReadsWritesReviewsAndKeepsItsRecord() = runBlocking {
        val fixture = Fixture(mapOf(
            "read_description" to """{"viewpoint":{"speaker":"我","speaker_quote":"我","eye":"女を見ている","addressee_quote":"妹","speaker_seen_quote":""},"core":["紫の女"],"items":[{"kind":"scene","quote":"紫の妹","image":"紫の女"}],"reading":"紫の姿を見ている。"}""",
            "write_description_ddl" to """{"ddl":"背景を黄で埋める。\n「中心」（横0.5、縦0.5）に、赤の円を1個置く。","figures":[{"who":"addressee","what":"妹"}]}""",
            "review_description_ddl" to """{"ddl":"背景を黄で埋める。\n「中心」（横0.5、縦0.5）に、赤の円を1個置く。","figures":[{"who":"addressee","what":"妹"}]}""",
        ))
        val result = try { fixture.pipeline.paint(PaintRequest(
            description = "紫の妹を我は見る [大海人皇子]", stage1Model = "anthropic:claude-opus-5-5",
            stage2Model = "anthropic:claude-opus-5-5", colorCatalogId = "default", canvasAspect = "square",
            autoRepair = true, renderSeed = 7, uiLang = "ja", sketch = SketchInput(requested = true),
            readAndDraw = true,
        )) } catch (error: PipelineInteractionRequired) {
            throw AssertionError("phase=${error.view.phaseReason} failure=${error.view.providerFailure} events=${error.view.eventsJson} requests=${fixture.requests.map { it.pipelineAction }}", error)
        }
        assertEquals(listOf("read_description", "write_description_ddl", "review_description_ddl"), fixture.requests.map { it.pipelineAction })
        val metadata = JSONObject(result.renderMetadataJson)
        assertEquals("read_and_draw", result.drawRoute)
        assertEquals("大海人皇子", JSONObject(result.managedHistoryLink!!.snapshotJson).getJSONObject("description_ddl").getJSONArray("source_labels").getString(0))
        assertEquals("supplemented", result.sketchState)
        assertTrue(result.sketchText.orEmpty().isNotBlank())
        assertEquals(1, fixture.requests.last().pipelineImages!!.dataUrls.size)
        val prompts = metadata.getJSONObject("sent_system_prompts")
        assertTrue(prompts.getJSONObject("reading").getString("message").isNotBlank())
        assertTrue(prompts.getJSONObject("description_ddl").getString("message").isNotBlank())
        assertTrue(prompts.getJSONObject("description_review").getString("message").isNotBlank())
    }

    @Test fun placerOnlyRunsForAnAnnouncedDirectDrawOrExplicitReposition() = runBlocking {
        val fixture = Fixture(mapOf("place_words" to
            """{"placements":[{"id":1,"kind":"point","numbers":[0.25,0.3],"refs":[]}]}"""))
        val request = PaintRequest(description = "private description", stage1Model = "anthropic:claude-opus-5-5",
            stage2Model = "anthropic:claude-opus-5-5", colorCatalogId = "default", canvasAspect = "square",
            autoRepair = true, renderSeed = 7, uiLang = "en", allowPlacement = true)
        val source = """place one red circle at "above" ()."""
        val editor = fixture.pipeline.placementEditor(source, request)
        assertEquals(1, editor.pending)
        assertTrue(fixture.requests.isEmpty())
        val result = fixture.pipeline.composeFromDdl(source, request)
        val call = fixture.requests.single()
        assertEquals("place_words", call.pipelineAction)
        assertEquals("inku.placement-prompt.v1", fixture.promptIds.single())
        assertFalse(call.prompt.contains("private description"))
        assertNull(call.pipelineImages)
        val placed = requireNotNull(result.normalizedDdl)
        assertTrue(placed.contains("horizontal 0.25"))
        val record = requireNotNull(result.pipelineView?.placementRecordJson)
        val edited = request.copy(placementRecordJson = record)
        fixture.pipeline.composeFromDdl(placed.replace("0.25", "0.4"), edited)
        assertEquals(1, fixture.requests.size)
        fixture.pipeline.composeFromDdl(placed, edited.copy(reposition = listOf(0)))
        assertEquals(2, fixture.requests.size)
        assertEquals(0, fixture.pipeline.placementEditor("place one red circle at the top (horizontal 0 to 1, vertical 0 to 1/3).", request).pending)
        assertEquals(2, fixture.requests.size)
    }

    @Test fun migrationSendIsClaimedBeforeTheProviderAndASecondClaimStops() = runBlocking {
        val fixture = Fixture(mapOf("place_words" to
            """{"placements":[{"id":1,"kind":"point","numbers":[0.25,0.3],"refs":[]}]}"""))
        val request = PaintRequest("", stage1Model = "anthropic:claude-opus-5-5", stage2Model = "anthropic:claude-opus-5-5",
            colorCatalogId = "default", canvasAspect = "square", autoRepair = true, renderSeed = 7, uiLang = "en")
        val result = fixture.pipeline.composeFromDdl("place one red circle.", request)
        val link = requireNotNull(result.managedHistoryLink)
        val marker = JSONObject("""{"words":["above"],"legacy_redraw":false,"consumed":false}""")
        val metadata = JSONObject(result.renderMetadataJson).put("migration_placement", marker)
        val item = app.inku.mobile.data.db.HistoryItemEntity(
            id = "parent", createdAt = 1, updatedAt = 1, originalInput = "", normalizedDdl = result.normalizedDdl,
            scoreJson = result.scoreJson, displaySvg = result.displaySvg, stage1Model = request.stage1Model,
            stage2Model = request.stage2Model, renderMetadataJson = metadata.toString(),
            renderHash = result.renderHash, renderHashShort = result.renderHashShort, colorCatalogId = "default",
            canvasAspect = "square", starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null)
        val context = app.inku.mobile.data.db.RoomSharedPipelineStore.buildSavedHistoryLink(item, link)
        fixture.parent = app.inku.mobile.data.db.ManagedHistoryRead(item, "managed", link.variationId,
            link.revision, link.ddlDigest, context.forkContextBytes.decodeToString())
        val source = """place one red circle at "above" ()."""
        val run = request.copy(parentHistoryId = "parent", allowPlacement = true)
        fixture.pipeline.composeFromDdl(source, run)
        assertTrue(fixture.claimed)
        assertEquals(1, fixture.requests.size)
        assertTrue(runCatching { fixture.pipeline.composeFromDdl(source, run) }.isFailure)
        assertEquals(1, fixture.requests.size)
        marker.put("consumed", true)
        fixture.parent = fixture.parent!!.copy(history = item.copy(renderMetadataJson = metadata.toString()))
        assertEquals(0, fixture.pipeline.placementEditor(source, run).pending)
        assertEquals(1, fixture.pipeline.placementEditor("$source\n$source", run).pending)
    }

    private fun Fixture.adopt(id: String, request: PaintRequest, result: PaintResult): PipelineHistoryLinkEntity {
        val link = requireNotNull(result.managedHistoryLink)
        val item = HistoryItemEntity(id = id, createdAt = 1, updatedAt = 1, originalInput = request.description,
            drawRoute = result.drawRoute,
            normalizedDdl = result.normalizedDdl, scoreJson = result.scoreJson, displaySvg = result.displaySvg,
            stage1Model = request.stage1Model, stage2Model = request.stage2Model, renderMetadataJson = result.renderMetadataJson,
            renderHash = result.renderHash, renderHashShort = result.renderHashShort, colorCatalogId = "default",
            canvasAspect = "square", starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null,
            renderSeed = result.renderSeed?.toString(), compositionSeed = result.compositionSeed?.toString())
        val stored = RoomSharedPipelineStore.buildSavedHistoryLink(item, link)
        parent = ManagedHistoryRead(item, "managed", link.variationId, link.revision, link.ddlDigest,
            stored.forkContextBytes.decodeToString())
        return stored
    }

    @Test fun currentTabWinsForManagedAndLegacyParentsAndSurvivesWorkPack() = runBlocking {
        val written = """{"ddl":"画面の横0.5、縦0.5の位置に、直径0.3の赤い円を1個置く。","figures":[]}"""
        val fixture = Fixture(mapOf("write_description_ddl" to written, "review_description_ddl" to written))
        val request = PaintRequest("赤い円", stage1Model = "anthropic:claude-opus-5-5",
            stage2Model = "anthropic:claude-opus-5-5", colorCatalogId = "default", canvasAspect = "square",
            autoRepair = true, renderSeed = 7, uiLang = "ja", sketch = SketchInput(text = "赤い円"), readAndDraw = true)
        fun mode(bytes: String) = JSONObject(bytes).getJSONObject("config")
            .getJSONObject("description_ddl").getString("placement")
        val first = fixture.pipeline.paint(request)
        val link = fixture.adopt("parent", request, first)
        assertEquals("words", mode(link.forkContextBytes.decodeToString()))
        val parent = fixture.parent!!
        val child = request.copy(parentHistoryId = parent.history.id, placement = PositionNotation.Numbers)
        val result = fixture.pipeline.paint(child)
        val stored = fixture.adopt("child", child, result)
        val restored = packRoundTrip(fixture.parent!!.history, stored)
        assertEquals("numbers", mode(restored.forkContextJson!!))
        assertEquals("read_and_draw", restored.history.drawRoute)
        fixture.parent = ManagedHistoryRead(parent.history, "legacy_unknown")
        assertEquals("numbers", mode(fixture.pipeline.paint(child).managedHistoryLink!!.snapshotJson))
        assertEquals(listOf(true, true, false, false, false, false), fixture.requests.map { "13. 位置は言葉と半角小数を一緒に書く。" in it.systemInstruction.orEmpty() })
        assertEquals(List(3) { listOf("write_description_ddl", "review_description_ddl") }.flatten(),
            fixture.requests.map { it.pipelineAction })
    }

    @Test fun legacyRangeUsesOnePlacementAndExportsOnlyTheNewRecord() = runBlocking {
        val fixture = Fixture(mapOf(
            "complete_visible_ddl_holes" to """{"results":[{"id":"h1","status":"proposed","replacement":"scatter ten orange circles at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)"}]}""",
            "place_words" to """{"placements":[{"id":1,"kind":"range","numbers":[0,0.3,0,0.3],"refs":[]}]}"""))
        val request = PaintRequest("", stage1Model = "anthropic:claude-opus-5-5", stage2Model = "anthropic:claude-opus-5-5",
            colorCatalogId = "default", canvasAspect = "square", autoRepair = true, renderSeed = 7, uiLang = "en")
        val source = "place one red circle at the bottom right (horizontal 2/3 to 1, vertical 2/3 to 1)."
        val stored = fixture.adopt("old", request, fixture.pipeline.composeFromDdl(source, request))
        val original = JSONObject(stored.forkContextBytes.decodeToString()).apply {
            remove("placement_record")
            put("completion_ranges", JSONObject("""{"schema":"inku.completion-ranges.v1","ranges":[
                {"words":"the bottom right","horizontal":["2/3","1"],"vertical":["2/3","1"],"sentence":"$source"}]}"""))
        }.toString()
        fixture.parent = fixture.parent!!.copy(forkContextJson = original)
        val edit = request.copy(parentHistoryId = "old", allowPlacement = true)
        val renamed = source.replace("the bottom right", "near the star")
        assertEquals(0, fixture.pipeline.placementEditor(source, edit).pending)
        assertEquals(1, fixture.pipeline.placementEditor(renamed, edit).pending)
        fixture.pipeline.composeFromDdl(renamed.replace("2/3", "0.6"), edit)
        assertTrue(fixture.requests.isEmpty())
        val result = fixture.pipeline.composeFromDdl(renamed, edit)
        assertEquals(listOf("place_words"), fixture.requests.map { it.pipelineAction })
        assertTrue(result.normalizedDdl.orEmpty(), result.normalizedDdl.orEmpty().contains("near the star (horizontal 0 to 0.3"))
        val mixed = renamed + "\nscatter ten orange circles randomly at the bottom right."
        val waiting = try {
            fixture.pipeline.composeFromDdl(mixed, edit)
            error("Expected approval of the ordinary hole")
        } catch (e: PipelineInteractionRequired) { e.view }
        assertEquals(listOf("place_words", "complete_visible_ddl_holes"), fixture.requests.map { it.pipelineAction })
        assertEquals("inku.visible-ddl-hole-completion-prompt.v7", fixture.promptIds.last())
        val approved = fixture.pipeline.approvePatch(waiting.executionId, waiting.revision, waiting.patchProposal!!.proposalDigest)
        assertEquals(listOf("complete_visible_ddl_holes", "place_words"), fixture.requests.drop(1).map { it.pipelineAction })
        val snapshot = JSONObject(approved.managedHistoryLink!!.snapshotJson)
        assertFalse(snapshot.has("completion_ranges"))
        assertEquals(2, snapshot.getJSONObject("placement_record").getJSONArray("placements").length())
        assertEquals(original, fixture.parent!!.forkContextJson)
        val child = fixture.adopt("child", request, result)
        val imported = packRoundTrip(fixture.parent!!.history, child)
        for (json in listOf(result.managedHistoryLink!!.snapshotJson, child.forkContextBytes.decodeToString(),
            imported.forkContextJson!!)) {
            val context = JSONObject(json)
            assertFalse(context.has("completion_ranges"))
            assertEquals("near the star", context.getJSONObject("placement_record")
                .getJSONArray("placements").getJSONObject(0).getString("words"))
        }
    }

    @Test fun consecutiveChosenLayoutsSurviveWorkPack() = runBlocking {
        val fixture = Fixture(mapOf("place_words" to
            """{"placements":[{"id":1,"kind":"point","numbers":[0.25,0.3],"refs":[]}]}"""))
        val request = PaintRequest("", stage1Model = "anthropic:claude-opus-5-5", stage2Model = "anthropic:claude-opus-5-5",
            colorCatalogId = "default", canvasAspect = "square", autoRepair = true, renderSeed = 7, uiLang = "en")
        val source = """place one red circle at "above" (horizontal 0 to 1, vertical 0 to 1/3).
place one blue circle at "nearby" ()."""
        val initial = """{"schema":"inku.placement-record.v1","placements":[{"by":"composition","kind":"range","numbers":["0","1","0","1/3"],"sentence":"place one red circle at \uFFFC","words":"above","words_by":"core","layer":1}]}"""
        fun adopt(id: String, result: PaintResult) = fixture.adopt(id, request, result)
        var selected = fixture.pipeline.composeFromDdl(source, request.copy(allowPlacement = true, placementRecordJson = initial))
        var link = adopt("initial", selected)
        assertEquals("place_words", fixture.requests.single().pipelineAction)
        val opened = selected.normalizedDdl!! + "\nplace one green square at the riverbank (horizontal 2/3 to 1, vertical 2/3 to 1)."
        val typed = opened.replace("horizontal 2/3", "horizontal 0.4")
        val configured = fixture.pipeline.placementEditor(typed, request.copy(parentHistoryId = link.historyId))
        assertNull(configured.moveNumbers(typed + " ", 0, source))
        val moved = requireNotNull(configured.moveNumbers(typed, 2, opened))
        val retained = moved.getJSONObject("placement_record").getJSONArray("placements")
        assertEquals(3, retained.length())
        assertEquals("composition", retained.getJSONObject(0).getString("by"))
        assertEquals("drag_origin", retained.getJSONObject(2).getString("by"))
        assertEquals("nearby", retained.getJSONObject(1).getString("words"))
        val edited = selected.normalizedDdl!!.replace("nearby", "far away")
        val editRequest = request.copy(parentHistoryId = link.historyId, allowPlacement = true)
        assertEquals(1, fixture.pipeline.placementEditor(edited, editRequest).pending)
        fixture.pipeline.composeFromDdl(edited, editRequest)
        assertEquals(2, fixture.requests.size)
        for (seed in 1L..2L) {
            val previous = selected.normalizedDdl!!
            selected = fixture.pipeline.composeFromDdl(previous, request.copy(parentHistoryId = link.historyId,
                recomposeMode = RecomposeMode.Principled, compositionSeed = seed))
            assertTrue(selected.recomposition!!.moves.isNotEmpty())
            assertNotEquals(previous, selected.normalizedDdl)
            link = adopt("choice-$seed", selected)
            val rows = JSONObject(link.forkContextBytes.decodeToString()).getJSONObject("placement_record").getJSONArray("placements")
            assertEquals(2, rows.length())
            assertTrue(selected.normalizedDdl!!.contains(rows.getJSONObject(0).getString("words")))
            assertEquals("nearby", rows.getJSONObject(1).getString("words"))
        }
        assertEquals(2, fixture.requests.size)
        val work = fixture.parent!!.history
        val restored = packRoundTrip(work, link)
        assertEquals(work.normalizedDdl, restored.history.normalizedDdl)
        val record = JSONObject(restored.forkContextJson!!).getJSONObject("placement_record")
        assertEquals(JSONObject(link.forkContextBytes.decodeToString()).getJSONObject("placement_record").toString(), record.toString())
        fixture.parent = restored
        val reopened = fixture.pipeline.placementEditor(restored.history.normalizedDdl!!, request.copy(parentHistoryId = work.id))
        assertEquals(0, reopened.pending)
        assertEquals(record.toString(), reopened.record)
    }

    private suspend fun packRoundTrip(work: HistoryItemEntity, link: PipelineHistoryLinkEntity): ManagedHistoryRead {
        val refinement = HostSqlite().use { host ->
            host.createSchema(InkuDatabase.SCHEMA_VERSION)
            val expected = JSONObject().put("digest", link.forkContextDigest).put("variation_id", link.variationId)
                .put("revision", link.revision).put("ddl_digest", link.ddlDigest).put("ddl", work.normalizedDdl)
            exportSavedRefinement(host.db, link, expected, JSONObject().put("id", work.id)
                .put("catalog_mode", JSONObject.NULL).put("draw_route", JSONObject.NULL).put("ui_lang", "en")).getJSONObject("record")
        }
        val counts = JSONObject("""{"history":1,"lineage_node":0,"lineage_edge":0,"annotation":1,"colophon":0,"refinement":1}""")
        val producer = JSONObject().put("host", "android").put("app_version", "1").put("build", 1).put("schema_version", InkuDatabase.SCHEMA_VERSION)
        val header = JSONObject().put("kind", "header").put("exported_at", 1).put("producer", producer).put("counts", counts)
        fun line(kind: String, record: JSONObject) = JSONObject().put("kind", kind).put("record", record)
        val annotation = JSONObject().put("history_id", work.id).put("note", "test data").put("for_revision", 0)
        val bytes = java.io.ByteArrayOutputStream()
        for (row in listOf(header, line("history", workPackHistory(work, null)), line("annotation", annotation), line("refinement", refinement))) {
            bytes.write(requireNotNull(WorkPackEncoder.encode(row)))
            bytes.write(10)
        }
        val cache = java.nio.file.Files.createTempDirectory("layout-pack").toFile()
        try {
            WorkPackReader.read(bytes.toByteArray().inputStream(), cache).use { pack ->
                val links = mutableListOf<PipelineHistoryLinkEntity>()
                val imported = applyWorkPack(pack, pack.plan(JSONArray(), JSONObject(), JSONObject()), object : WorkPackSink {
                    override suspend fun history(item: HistoryItemEntity) = Unit
                    override suspend fun node(item: LineageNodeEntity) = Unit
                    override suspend fun edge(item: LineageEdgeEntity) = Unit
                    override suspend fun authority(item: VariationAuthorityEntity) = Unit
                    override suspend fun link(item: PipelineHistoryLinkEntity) { links.add(item) }
                }).single()
                val saved = links.single()
                return ManagedHistoryRead(imported, "managed", saved.variationId, saved.revision, saved.ddlDigest,
                    saved.forkContextBytes.decodeToString())
            }
        } finally { cache.deleteRecursively() }
    }

    private class Fixture(private val answers: Map<String, String>, private val cutOnce: MutableSet<String> = mutableSetOf()) {
        var claimed = false
        val requests = mutableListOf<ModelRequest>()
        val promptIds = mutableListOf<String>()
        var currentPromptId: String? = null
        var parent: app.inku.mobile.data.db.ManagedHistoryRead? = null
        /** The Anthropic body each request would be sent as. */
        val bodies = mutableListOf<JSONObject>()
        /** The ChatGPT plan body each request would be sent as. */
        val chatGptBodies = mutableListOf<JSONObject>()
        val starts = mutableListOf<JSONObject>()
        val reviewSvgs = mutableListOf<String>()
        val binding = object : SharedPipelineBinding by NativePipelineBridge {
            override fun stepSvgLimitedV2(snapshotBytes: ByteArray, inputEnvelopeBytes: ByteArray, maxSvgBytes: Long): NativeSvgOutput {
                val payload = JSONObject(inputEnvelopeBytes.decodeToString()).getJSONObject("payload")
                if (payload.optString("tag") == "start") starts += payload
                val result = NativePipelineBridge.stepSvgLimitedV2(snapshotBytes, inputEnvelopeBytes, maxSvgBytes)
                currentPromptId = runCatching { JSONObject(result.jsonBytes.decodeToString())
                    .getJSONObject("payload").getJSONObject("result").getJSONObject("snapshot")
                    .getJSONObject("action").getJSONObject("payload").getJSONObject("prompt").getString("prompt_id") }.getOrNull()
                return result
            }
        }
        val executions = mutableMapOf<String, ByteArray>()
        val pipeline = AndroidWorkPipeline(binding, object : ModelProvider {
            override val providerId = "anthropic"
            override suspend fun generate(request: ModelRequest): ModelResponse {
                requests += request
                promptIds += currentPromptId.orEmpty()
                val built = ProviderWireTransport.build("anthropic", "anthropic", "https://api.anthropic.com", request)
                bodies += JSONObject(built.getString("body"))
                chatGptBodies += JSONObject(chatGptRequest(request.copy(modelId = "chatgpt:gpt-6-luna")).body)
                // As the transport does: the thinking the body carried, and the core's
                // `usage` reading of the answer, a cut one included.
                request.sendRecord?.thinkingSent = built.optJSONObject("thinking_sent")
                // The core's reading of an answer cut at the output limit, once per named action.
                if (cutOnce.remove(request.pipelineAction)) {
                    request.sendRecord?.usage = app.inku.mobile.llm.providerWireUsage("anthropic",
                        """{"stop_reason":"max_tokens","usage":{"input_tokens":30,"output_tokens":4000}}""")
                    throw app.inku.mobile.llm.ProviderOutputLimitException(
                        null, JSONObject().put("schema", "inku.provider-wire.v1").put("outcome", "cut")
                            .put("cut", JSONObject().put("stop_reason", "max_tokens")))
                }
                request.sendRecord?.usage = app.inku.mobile.llm.providerWireUsage("anthropic",
                    """{"usage":{"input_tokens":10,"cache_read_input_tokens":2,"output_tokens":5}}""")
                val answer = currentPromptId?.let { answers[it] } ?: answers[request.pipelineAction] ?: error("unexpected ${request.pipelineAction} $currentPromptId")
                return ModelResponse(answer, request.modelId)
            }
        }, object : PipelineCommitStore {
            override suspend fun commit(ownerId: String, actionJson: String, createIfMissing: Boolean, context: AuthoringContext): String {
                val action = JSONObject(actionJson)
                val payload = action.getJSONObject("payload")
                return JSONObject().put("tag", "visible_normalized_ddl_committed").put("identity", action.getJSONObject("identity"))
                    .put("ddl_digest", payload.getString("ddl_digest"))
                    .put("revision", payload.getJSONObject("authority").getJSONObject("next_state").get("revision"))
                    .put("authority_digest", payload.getString("authority_digest")).toString()
            }
        }, object : PipelineExecutionStore {
            override suspend fun create(ownerId: String, executionId: String, variationId: String, sequence: String, stateBytes: ByteArray) {
                executions[executionId] = stateBytes.copyOf()
            }
            override suspend fun compareAndSet(ownerId: String, executionId: String, expectedSequence: String, nextSequence: String, stateBytes: ByteArray): Boolean {
                executions[executionId] = stateBytes.copyOf(); return true
            }
            override suspend fun compareAndSetHostState(ownerId: String, executionId: String, sequence: String,
                expectedState: ByteArray, nextState: ByteArray): Boolean {
                if (executions[executionId]?.contentEquals(expectedState) != true) return false
                executions[executionId] = nextState.copyOf(); return true
            }
            override suspend fun claimMigrationSend(ownerId: String, executionId: String, sequence: String,
                expectedState: ByteArray, nextState: ByteArray, parentId: String): Boolean {
                check(!claimed && parentId == "parent" && requests.isEmpty())
                claimed = compareAndSetHostState(ownerId, executionId, sequence, expectedState, nextState)
                return claimed
            }
            override suspend fun load(ownerId: String, executionId: String) = executions[executionId]?.copyOf()
        }, { parent }, plugins = { PluginInstallation.bundled(false) }, imageReviewPng = { svg, _, _ ->
            reviewSvgs += svg
            REVIEW_PNG
        })
    }

    /** The image default may name a paper of its own: the photo is drawn on it, as on the iPhone. */
    @Test
    fun aPhotoIsDrawnOnAPaperOtherThanItsNearest() = runBlocking {
        val fixture = Fixture(mapOf(
            "write_image_ddl" to """{"ddl":"青の円を1個置く。"}""",
            "review_image_ddl" to """{"ddl":"赤の円を1個置く。"}""",
        ))
        val image = photo()
        assertFalse(image.nearestFormatId == "square")
        val request = request(image).copy(canvasAspect = "square")
        val written = fixture.pipeline.interpretImage(request, image)
        val drawn = fixture.pipeline.composeFromDdl(written.normalizedDdl, request.copy(executionId = written.executionId))
        assertEquals("square", JSONObject(drawn.renderMetadataJson).getString("canvas_aspect_id"))
    }

    /**
     * 2026-11-27: a writing cut at the output limit is sent again with reduced
     * thinking, and the saved work keeps the count for its generation information.
     */
    @Test
    fun aCutWritingIsSentAgainThinkingLessAndTheWorkKeepsTheCount() = runBlocking {
        val fixture = Fixture(mapOf(
            "write_image_ddl" to """{"ddl":"青の円を1個置く。"}""",
            "review_image_ddl" to """{"ddl":"赤の円を1個置く。"}""",
        ), cutOnce = mutableSetOf("write_image_ddl"))
        val image = photo()
        val request = request(image)
        val written = fixture.pipeline.interpretImage(request, image)
        assertEquals(listOf("write_image_ddl", "write_image_ddl", "review_image_ddl"), fixture.requests.map { it.pipelineAction })
        // The review is another stage, so it starts without the mark.
        assertEquals(listOf(null, "reduced", null), fixture.requests.map { it.thinking })
        val drawn = fixture.pipeline.composeFromDdl(written.normalizedDdl, request.copy(executionId = written.executionId))
        val metadata = JSONObject(drawn.renderMetadataJson)
        // I-762: the work keeps the server's `provider_usage` whole, no longer `output_limits`.
        assertFalse(metadata.has("output_limits"))
        val stage = metadata.getJSONObject("provider_usage").getJSONObject("image")
        assertEquals(1, stage.getInt("output_limit_cuts"))
        assertEquals(1, stage.getInt("reduced_sends"))
        assertEquals(3, stage.getInt("sends"))
        assertEquals(0, stage.getInt("unreported_sends"))
        // The cut answer's tokens count too; input holds the cache reads (the core's `usage`).
        assertEquals(30 + 12 + 12, stage.getInt("input_tokens"))
        assertEquals(4000 + 5 + 5, stage.getInt("output_tokens"))
        assertEquals(4, stage.getInt("cached_input_tokens"))
        // Claude 5's default thinking, then the reduced retry's effort, without repeats.
        assertEquals(listOf("default:adaptive", "output_config.effort=low"),
            stage.getJSONArray("thinking_sent").let { list -> (0 until list.length()).map(list::getString) })
        // Each send also counts under its tag within the stage (2026-12-10).
        val actions = stage.getJSONObject("actions")
        assertEquals(setOf("write_image_ddl", "review_image_ddl"), actions.keys().asSequence().toSet())
        assertEquals(2, actions.getJSONObject("write_image_ddl").getInt("sends"))
        assertEquals(30 + 12, actions.getJSONObject("write_image_ddl").getInt("input_tokens"))
        assertEquals(1, actions.getJSONObject("review_image_ddl").getInt("sends"))
        assertEquals(54, metadata.getInt("tokens_in"))
        assertEquals(4010, metadata.getInt("tokens_out"))
        // The run's record of each send, as the server's `context.provider_sends`.
        val sends = JSONObject(fixture.executions.getValue(written.executionId!!).decodeToString())
            .getJSONObject("host_context").getJSONArray("provider_sends")
        assertEquals(3, sends.length())
        val cut = sends.getJSONObject(0)
        assertEquals("write_image_ddl", cut.getString("action"))
        assertEquals(1, cut.getInt("attempt"))
        assertEquals(30, cut.getInt("input_tokens"))
        assertEquals(4000, cut.getInt("output_tokens"))
        assertTrue(cut.getBoolean("usage_reported"))
        assertEquals(JSONObject("""{"fields":[],"default":"adaptive"}""").toString(), cut.getJSONObject("thinking_sent").toString())
        assertFalse(cut.has("thinking"))
        val retry = sends.getJSONObject(1)
        assertEquals("reduced", retry.getString("thinking"))
        assertEquals("output_config.effort", retry.getJSONObject("thinking_sent").getJSONArray("fields").getJSONObject(0).getString("param"))
    }

    @Test
    fun aPhotoIsWrittenReviewedBesideItsDrawingAndDrawnOnTheNearestPaperWithoutForking() = runBlocking {
        val fixture = Fixture(mapOf(
            "write_image_ddl" to """{"ddl":"青の円を1個置く。"}""",
            "review_image_ddl" to """{"ddl":"赤の円を1個置く。"}""",
        ))
        val image = photo()
        val request = request(image)
        val written = fixture.pipeline.interpretImage(request, image)
        assertEquals(listOf("write_image_ddl", "review_image_ddl"), fixture.requests.map { it.pipelineAction })
        // The core's written-DDL budget (`answer_budget`, 16384 since 2026-11-27).
        val budget = app.inku.mobile.llm.SharedProviderWire.answerBudget("write_image_ddl")
        assertEquals("written_ddl" to 16384, budget)
        assertTrue(fixture.requests.all { it.maxTokens == budget.second })
        // The photo goes with the writing, the photo then the drawing with the review.
        val (write, review) = fixture.requests
        assertEquals(listOf("data:image/jpeg"), write.pipelineImages!!.dataUrls.map { it.substringBefore(';') })
        assertEquals(listOf("data:image/jpeg", "data:image/png"), review.pipelineImages!!.dataUrls.map { it.substringBefore(';') })
        val blocks = fixture.bodies[1].getJSONArray("messages").getJSONObject(0).getJSONArray("content")
        assertEquals(listOf("image", "image", "text"), (0 until blocks.length()).map { blocks.getJSONObject(it).getString("type") })
        assertEquals("image/png", blocks.getJSONObject(1).getJSONObject("source").getString("media_type"))
        assertTrue(fixture.reviewSvgs.single().startsWith("<svg"))
        // The ChatGPT plan body carries the same images, photo then drawing.
        assertEquals(listOf(listOf("image/jpeg"), listOf("image/jpeg", "image/png")),
            fixture.chatGptBodies.map { body -> inputImages(body).map { it.substringAfter("data:").substringBefore(';') } })
        assertTrue(written.normalizedDdl, written.normalizedDdl.contains("赤"))

        val drawn = fixture.pipeline.composeFromDdl(written.normalizedDdl, request.copy(executionId = written.executionId))
        assertEquals("The drawing must use the run that wrote it", 1, fixture.starts.size)
        assertEquals("image", fixture.starts.single().getJSONObject("authoring").getString("tag"))
        assertEquals(image.nearestFormatId, JSONObject(drawn.renderMetadataJson).getString("canvas_aspect_id"))
        // A 4:3 photo's nearest paper has its ratio, so the Score needs no fit;
        // the run still draws fitted.
        assertEquals("contain", JSONObject(drawn.managedHistoryLink!!.snapshotJson).getJSONObject("config")
            .getJSONObject("compiler").getJSONObject("host").getString("canvas_fit"))
        val record = JSONObject(drawn.managedHistoryLink!!.snapshotJson).getJSONObject("image_ddl")
        assertTrue(record.getString("before_review").contains("青"))
        assertEquals("image/png", record.getJSONObject("drawing").getString("media_type"))
        assertEquals(image.reference.sha256, record.getJSONObject("image").getJSONObject("sent").getString("sha256"))
        val saved = drawn.renderMetadataJson
        assertFalse("No image or SVG is kept with the work", saved.contains("base64") || saved.contains("data:image"))
        assertEquals("", drawn.originalInput)
    }

    @Test
    fun ddlForkOfPhotoKeepsImageRecordAndCameraProvenance() = runBlocking {
        val fixture = Fixture(mapOf("write_image_ddl" to """{"ddl":"赤の円を1個置く。"}""",
            "review_image_ddl" to """{"ddl":"赤の円を1個置く。"}"""))
        val image = photo()
        val provenance = app.inku.mobile.data.model.CameraInputProvenance(
            app.inku.mobile.data.model.CameraInputOrigin.Camera,
            app.inku.mobile.data.model.CameraInputRoute.ImageDdlToPipeline,
            "test", "test:model", "v1", app.inku.mobile.data.model.CameraVisionOutputMode.Ddl, 800, 600)
        val request = request(image).copy(inputProvenance = provenance, originalText = "写真の来歴")
        val written = fixture.pipeline.interpretImage(request, image)
        val first = fixture.pipeline.composeFromDdl(written.normalizedDdl, request.copy(executionId = written.executionId))
        val child = fixture.pipeline.composeFromDdl(written.normalizedDdl, request.copy(executionId = first.pipelineView!!.executionId,
            renderSeed = 8L, inputProvenance = null, originalText = ""))
        assertEquals("写真の来歴", child.originalInput)
        assertEquals(provenance, child.inputProvenance)
        val link = child.managedHistoryLink!!
        assertNotNull(link.inheritedImageDdlJson)
        val item = app.inku.mobile.data.db.HistoryItemEntity(id = "child", createdAt = 1, updatedAt = 1,
            originalInput = child.originalInput, normalizedDdl = child.normalizedDdl, scoreJson = child.scoreJson,
            displaySvg = child.displaySvg, stage1Model = null, stage2Model = null, renderMetadataJson = child.renderMetadataJson,
            renderHash = child.renderHash, renderHashShort = child.renderHashShort, colorCatalogId = "default",
            canvasAspect = image.nearestFormatId, starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null)
        val saved = app.inku.mobile.data.db.RoomSharedPipelineStore.buildSavedHistoryLink(item, link)
        val context = JSONObject(saved.forkContextBytes.decodeToString())
        assertNotNull(context.getJSONObject("image_ddl"))
        assertEquals("写真の来歴", context.getString("image_provenance"))
        val parent = item.copy(id = "parent", renderMetadataJson = JSONObject(item.renderMetadataJson)
            .put("input_provenance", provenance.toJson()).toString())
        fixture.parent = app.inku.mobile.data.db.ManagedHistoryRead(parent, "ddl_authoritative",
            variationId = link.variationId, forkContextJson = context.toString())
        val grandchild = fixture.pipeline.composeFromDdl(written.normalizedDdl,
            request.copy(parentHistoryId = "parent", executionId = null, renderSeed = 9L, inputProvenance = null, originalText = ""))
        assertEquals("写真の来歴", grandchild.originalInput)
        assertEquals(provenance, grandchild.inputProvenance)
        assertNotNull(grandchild.managedHistoryLink!!.inheritedImageDdlJson)
    }

    @Test
    fun aCatalogChosenFromThePhotoIsAskedWithThePhotoAtStageOnesLimit() = runBlocking {
        val fixture = Fixture(mapOf(
            "select_image_catalog" to """{"catalog_id":"default"}""",
            "write_image_ddl" to """{"ddl":"青の円を1個置く。"}""",
            "review_image_ddl" to """{"ddl":"青の円を1個置く。"}""",
        ))
        val image = photo()
        fixture.pipeline.interpretImage(request(image).copy(colorCatalogId = "auto"), image)
        val select = fixture.requests.first()
        assertEquals("select_image_catalog", select.pipelineAction)
        assertEquals(2048, select.maxTokens)
        assertEquals(1, select.pipelineImages!!.dataUrls.size)
        assertTrue(fixture.starts.single().getJSONObject("authoring").getBoolean("auto_catalog"))
    }

    @Test
    fun aRunWhoseImageIsGoneIsCancelledWithoutSending() = runBlocking {
        val configBuilder = SharedPipelineConfigBuilder(NativePipelineBridge)
        val image = photo()
        val config = configBuilder.build(SharedPipelineConfigRequest(
            resolvedLanguage = "ja", canvasFormatId = image.nearestFormatId, catalogSelectionId = "default",
            renderSeed = 7L, canvasFit = "contain", imageReview = true,
        ))
        var sent = 0
        val executions = mutableMapOf<String, ByteArray>()
        val host = SharedPipelineHost(
            binding = NativePipelineBridge,
            providerEffect = PipelineProviderEffect { _, _ -> sent++; error("must not send") },
            commitStore = object : PipelineCommitStore {
                override suspend fun commit(ownerId: String, actionJson: String, createIfMissing: Boolean, context: AuthoringContext) =
                    error("must not commit")
            },
            executionStore = object : PipelineExecutionStore {
                override suspend fun create(ownerId: String, executionId: String, variationId: String, sequence: String, stateBytes: ByteArray) {
                    executions[executionId] = stateBytes
                }
                override suspend fun compareAndSet(ownerId: String, executionId: String, expectedSequence: String, nextSequence: String, stateBytes: ByteArray): Boolean {
                    executions[executionId] = stateBytes; return true
                }
                override suspend fun load(ownerId: String, executionId: String) = executions[executionId]
            },
            images = PipelineImageStore(),
        )
        val failure = runCatching {
            host.start(PipelineStartRequest(
                ownerId = "owner", configJson = config.configJson,
                authoring = PipelineAuthoring.Image(image.authoringJson().toString(), autoCatalog = false),
                models = PipelineModelSelection("fixture:model", "fixture:model"), context = AuthoringContext(""),
            ))
        }.exceptionOrNull()
        assertEquals("image_missing", failure?.message)
        assertEquals(0, sent)
        val state = JSONObject(executions.values.single().decodeToString())
        val snapshot = JSONObject(String(java.util.Base64.getDecoder().decode(state.getString("snapshot_base64"))))
        assertEquals("cancelled", snapshot.getJSONObject("phase").getString("tag"))
    }

    @Test
    fun onlyARemoteVisionModelTakesThePhotoRoute() {
        assertTrue(CameraImageDdl.usesImageDdl("anthropic:claude-opus-5-5"))
        assertFalse(CameraImageDdl.usesImageDdl("local-litert-lm:gemma-4-e2b-it"))
    }

    companion object {
        /** Every `input_image` URL in a Responses body, in order. */
        private fun inputImages(value: Any?): List<String> = when (value) {
            is JSONObject -> if (value.optString("type") == "input_image") listOf(value.getString("image_url"))
                else value.keys().asSequence().toList().flatMap { inputImages(value.get(it)) }
            is org.json.JSONArray -> (0 until value.length()).flatMap { inputImages(value.get(it)) }
            else -> emptyList()
        }

        private val JPEG = "not decoded by the core".encodeToByteArray()
        private val REVIEW_PNG = "a review drawing".encodeToByteArray()

        /** A 4:3 photo as [ImageDdlInputs.prepare] hands it on, sized by the core. */
        private fun photo(): PreparedImageDdlInput {
            val canvas = ImageDdlCanvas.of(NativePipelineBridge, 800, 600)
            return PreparedImageDdlInput(
                jpeg = JPEG,
                reference = PipelineImageReference.of(JPEG, "image/jpeg", canvas.sentWidth, canvas.sentHeight),
                originalWidth = 800,
                originalHeight = 600,
                nearestFormatId = canvas.nearestFormatId,
            )
        }

        private fun request(image: PreparedImageDdlInput) = PaintRequest(
            description = "", stage1Model = "anthropic:claude-opus-5-5", stage2Model = "anthropic:claude-opus-5-5",
            colorCatalogId = "default", canvasAspect = image.nearestFormatId, autoRepair = true,
            renderSeed = 7L, uiLang = "ja", renderWild = false, canvasFit = CameraImageDdl.CANVAS_FIT,
        )
    }
}
