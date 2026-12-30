package app.inku.mobile.ui.phone

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.db.ManagedHistoryRead
import app.inku.mobile.data.db.RoomSharedPipelineStore
import app.inku.mobile.data.model.CanvasAspects
import app.inku.mobile.data.refinement.RefinementPlan
import app.inku.mobile.data.refinement.SeriesReading
import app.inku.mobile.data.refinement.seriesCompositionEdge
import app.inku.mobile.data.refinement.seriesReadingPlan
import app.inku.mobile.data.refinement.seriesReadingRequest
import app.inku.mobile.data.refinement.seriesWordsRequest
import app.inku.mobile.data.refinement.settings
import app.inku.mobile.llm.ModelRequest
import app.inku.mobile.pipeline.CompositionTheses
import app.inku.mobile.pipeline.NativePipelineBridge
import app.inku.mobile.pipeline.PaintRequest
import app.inku.mobile.pipeline.PaintResult
import app.inku.mobile.pipeline.PositionNotation
import app.inku.mobile.ui.DrawRoute
import app.inku.mobile.ui.i18n.InkuStringsJa
import app.inku.mobile.ui.phone.PhoneRunTest.Disk
import app.inku.mobile.ui.phone.PhoneRunTest.Phone
import app.inku.mobile.ui.sourceTextOf
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The refinements that ask a model, on the real pipeline in memory (the examples of Swift `PhoneRefineTests`). */
class PhoneRefineRunTest {
    init { CanvasAspects.installRegistry(NativePipelineBridge.canvasRegistry()) }

    /** Every stage of both routes, as Swift `RefineFixture` answers it. */
    private class Fixture {
        val sent = mutableListOf<ModelRequest>()
        val failing = mutableSetOf<String>()
        val holding = mutableSetOf<String>()
        var held = false
        /** Answers to the requests for theses, in order; the last one repeats. */
        var theses = listOf(FOUR)

        suspend fun answer(request: ModelRequest): String {
            val model = request.modelId.removePrefix("openai:")
            sent += request
            if (model in failing) error("no connection")
            if (model in holding) {
                held = true
                awaitCancellation()
            }
            if (asksTheses(request)) return theses[(sent.count(::asksTheses) - 1).coerceAtMost(theses.lastIndex)]
            return when (request.pipelineAction) {
                "read_description" -> """{"viewpoint":{"speaker":"我","speaker_quote":"","eye":"妹の姿を見る。","addressee_quote":"","speaker_seen_quote":""},"core":["紫の姿"],"items":[{"kind":"scene","quote":"紫の にほへる妹","image":"紫の円"}],"reading":"紫の姿を読んだ。"}"""
                "compose_description" -> {
                    val form = runCatching { JSONObject(request.prompt).optString("composition_form") }.getOrNull()?.ifEmpty { null } ?: "one_corner"
                    """{"thesis":"紫の妹を左上に置く。","form":"$form","things":[{"thing":1,"what":"妹","role":"focal","kind":"cluster","quote":"妹"},{"thing":2,"what":"紫の影","role":"accent","kind":"cluster","quote":"紫"}],"main_law":"B1","laws":{"B1":{"targets":[{"thing":1,"at":"point_ul"}]}},"reason":"妹を画の中心にする。"}"""
                }
                "write_description_ddl" -> """{"sentences":[{"thing":0,"text":"背景を白で埋める。"},{"thing":1,"text":"画面の横0.381966、縦0.381966の位置に、直径0.3の紫の塗りの円を1個置く。"},{"thing":2,"text":"画面の横0.6、縦0.6の位置に、幅0.2、高さ0.15の青の薄い塗りの三角を1個置く。"}],"figures":[]}"""
                "choose_colors" -> """{"main_law":"C8","laws":{"C8":{"chord":"complement","assignments":[{"layer":1,"color":"yellow"}]}},"reason":"影を黄にする。"}"""
                "generate_normalized_ddl" -> """{"normalized_ddl":"place one red circle at horizontal 0.5, vertical 0.5."}"""
                "generate_sketch" -> """{"sketch":"紫の衣の人が野に立つ。"}"""
                else -> error("unexpected ${request.pipelineAction}")
            }
        }

        fun asksTheses(request: ModelRequest) = "theses" in request.tool!!.parametersJson
    }

    /** The repository's part, over works in memory: the same requests, plans and edges. */
    private class Works : PhoneRefiner {
        lateinit var phone: Phone
        val items = linkedMapOf<String, HistoryItemEntity>()
        val contexts = mutableMapOf<String, JSONObject>()
        val plans = linkedMapOf<String, RefinementPlan>()
        val requests = mutableListOf<PaintRequest>()

        fun keep(result: PaintResult, id: String, model: String, words: String) {
            val item = HistoryItemEntity(id = id, createdAt = 1, updatedAt = 1, originalInput = words, sourceText = words,
                normalizedDdl = result.normalizedDdl, scoreJson = result.scoreJson, displaySvg = result.displaySvg, stage1Model = model, stage2Model = model,
                renderMetadataJson = result.renderMetadataJson, renderHash = result.renderHash, renderHashShort = result.renderHashShort,
                colorCatalogId = JSONObject(result.renderMetadataJson).getString("catalog_id"), canvasAspect = "square", starred = false, trashed = false,
                elapsedMs = null, tokenMetadataJson = null, lineageNodeId = "node-$id",
                renderSeed = result.renderSeed?.let { java.lang.Long.toUnsignedString(it) }, compositionSeed = result.compositionSeed?.toString(),
                instructionLangRequested = result.instructionLangRequested, instructionLangResolved = result.instructionLangResolved,
                sketchText = result.sketchText, sketchGrain = result.sketchGrain, sketchState = result.sketchState, drawRoute = result.drawRoute,
                sketchRequested = result.sketchRequested, compositionRequested = result.compositionRequested, koteiRequested = result.koteiRequested)
            items[id] = item
            contexts[id] = JSONObject(RoomSharedPipelineStore.buildSavedHistoryLink(item, result.managedHistoryLink!!).forkContextBytes.decodeToString())
        }

        fun read(id: String) = items[id]?.let {
            val context = contexts.getValue(id)
            ManagedHistoryRead(it, context.getJSONObject("authority").getString("authority"), variationId = "variation-$id", forkContextJson = context.toString())
        }

        private fun answerOf(id: String) = contexts.getValue(id).optJSONObject("description_ddl")?.optJSONObject("composition")?.optJSONObject("answer")

        override suspend fun colors(workId: String, seriesKey: String, count: Int) = error("not asked here")
        override suspend fun touches(workId: String, seriesKey: String, count: Int, japanese: Boolean) = error("not asked here")
        override suspend fun composition(workId: String) =
            PhoneComposition.of(answerOf(workId), contexts.getValue(workId).optJSONObject("description_ddl") != null)

        override suspend fun theses(workId: String, modelId: String) = items.getValue(workId).let {
            phone.pipeline.proposeCompositionTheses(CompositionTheses.ask(sourceTextOf(it), it.instructionLangResolved, contexts[workId],
                answerOf(workId)?.getString("thesis")), modelId)
        }

        override suspend fun read(workId: String, reading: SeriesReading, modelId: String, placement: PositionNotation): PhoneCandidate {
            val item = items.getValue(workId)
            val edge = (reading as? SeriesReading.Composition)?.let { seriesCompositionEdge(item, answerOf(workId), it.settings(modelId), false) }.orEmpty()
            val request = seriesReadingRequest(item, sourceTextOf(item), contexts[workId], reading, modelId, placement).also { requests += it }
            return PhoneCandidate(seriesReadingPlan(item, request, reading, edge), phone.pipeline.paint(request), modelId, modelId)
        }

        override suspend fun words(workId: String, text: String, defaults: PaintRequest): HistoryItemEntity {
            val request = seriesWordsRequest(items.getValue(workId), text, defaults).also { requests += it }
            val id = phone.paint(request)
            keep(phone.disk.works.getValue(id), id, request.stage1Model, text)
            return items.getValue(id)
        }

        override suspend fun save(parentId: String, candidate: PhoneCandidate, elapsedMs: Long): String {
            val id = "child-${items.size}"
            keep(candidate.result, id, candidate.stage1ModelId!!, sourceTextOf(items.getValue(parentId)))
            plans[id] = candidate.plan
            return id
        }
    }

    private class Desk(val phone: Phone, val works: Works, val model: Fixture) {
        val run get() = phone.session.seriesRun
        val now get() = run.state.value
        val children get() = works.items.values.drop(1)
        suspend fun ended() = phone.until { !phone.ui.value.isRunning && !now.running }

        fun compose(change: PhoneCompositionChange, count: Int, model: String = OWN) =
            run.startComposition(works, PARENT, "series", change, count, model, PositionNotation.Words, NAMES)

        fun models(vararg names: String) =
            run.startModels(works, PARENT, "series", names.map { PhoneModel("openai:$it", it, ready = true) }, PositionNotation.Words)

        fun words(text: String) = run.startWords(works, PARENT, "series", text, phoneWordsRequest(phone.ui.value, text, OWN))

        /** A refinement holds nothing back: the next picture is drawn from 「作る」. */
        suspend fun drawsNext() {
            phone.ui.update { it.copy(drawDefaults = it.drawDefaults.copy(describe = it.drawDefaults.describe.copy(drawRoute = DrawRoute.Stages))) }
            phone.drawsNext()
        }
    }

    /** A work drawn in words with composition, the first of its series. */
    private fun desk(test: suspend Desk.() -> Unit) = runBlocking {
        val scope = CoroutineScope(coroutineContext + SupervisorJob(coroutineContext[Job]) + CoroutineExceptionHandler { _, _ -> })
        val works = Works()
        val phone = Phone(Disk(), scope, refiner = works)
        works.phone = phone
        val model = Fixture()
        phone.answers = model::answer
        phone.history = works::read
        phone.ui.update { state ->
            state.copy(drawDefaults = state.drawDefaults.copy(describe = state.drawDefaults.describe.copy(drawRoute = DrawRoute.ReadAndDraw, descriptionComposition = true)))
        }
        try {
            works.keep(phone.pipeline.paint(phoneWordsRequest(phone.ui.value, WORDS, OWN).copy(saveHistory = false, renderSeed = SEED)), PARENT, OWN, WORDS)
            model.sent.clear()
            Desk(phone, works, model).test()
        } finally {
            scope.cancel()
        }
    }

    private fun titles(item: HistoryItemEntity) = phoneSections(sourceTextOf(item), item.normalizedDdl.orEmpty()).toString()

    // --- Models and composition ---------------------------------------------

    @Test
    fun modelsAreDrawnAndSavedWithTheCompositionOfTheirParent() = desk {
        assertFalse("at most four", models("a", "b", "c", "d", "e"))
        assertTrue(models("a", "b", "c", "d"))
        assertEquals(4, now.lanes.size)
        ended()
        assertNull(now.notice)
        assertEquals(listOf("openai:a", "openai:b", "openai:c", "openai:d"), children.map { it.stage1Model })
        val parent = works.items.getValue(PARENT)
        for (child in children) {
            assertEquals("model_comparison", works.plans.getValue(child.id).derivationKind)
            assertNotNull("the composition", works.contexts.getValue(child.id).getJSONObject("description_ddl").optJSONObject("composition"))
            assertEquals(parent.normalizedDdl, child.normalizedDdl)
            assertEquals("the titles of the phrases", titles(parent), titles(child))
            assertEquals(listOf(parent.renderSeed, parent.drawRoute, parent.compositionRequested, parent.koteiRequested),
                listOf(child.renderSeed, child.drawRoute, child.compositionRequested, child.koteiRequested))
        }
        assertTrue(phone.bands.isEmpty())
        drawsNext()
    }

    /** Each field Swift `makeRefinementRequest` settles, for a parent that kept them otherwise than the defaults. */
    @Test
    fun aReadingTakesWhatTheWorkWasDrawnWith() = desk {
        val item = works.items.getValue(PARENT)
        val context = works.contexts.getValue(PARENT)
        fun request(parent: HistoryItemEntity, reading: SeriesReading = SeriesReading.Model, model: String = OWN, saved: JSONObject? = context) =
            seriesReadingRequest(parent, WORDS, saved, reading, model, PositionNotation.Numbers)
        val models = request(item)
        assertEquals(listOf(true, true, false, false), listOf(models.readAndDraw, models.descriptionComposition, models.sketch.requested, models.saveHistory))
        val old = JSONObject(context.toString())
        old.getJSONObject("config").getJSONObject("description_ddl").put("review", false)
        assertTrue(request(item, saved = old).descriptionReview)
        assertFalse(request(item.copy(drawRoute = "stages")).descriptionReview)
        assertFalse(request(item, model = "local-litert-lm:gemma").descriptionReview)
        assertEquals(PositionNotation.Numbers, models.placement)
        assertNull("prepare takes the parent's", models.kotei)
        assertEquals(PARENT, models.parentHistoryId)
        assertFalse(request(item.copy(compositionRequested = false)).descriptionComposition)
        assertTrue("an older row says it by its record", request(item.copy(compositionRequested = null)).descriptionComposition)
        assertFalse(request(item.copy(drawRoute = null)).readAndDraw)
        assertFalse("an on-device model draws by stages", request(item, model = "local-litert-lm:gemma").readAndDraw)
        assertTrue(request(item.copy(sketchRequested = true)).sketch.requested)
        assertTrue(request(item.copy(sketchRequested = null, sketchState = "failed")).sketch.requested)
        assertEquals("紫の衣", request(item.copy(sketchText = "紫の衣")).sketch.text)
        val law = request(item.copy(drawRoute = "stages", compositionRequested = false), SeriesReading.MainLaw("B3", "grid"))
        assertEquals(listOf(true, true, true, false), listOf(law.readAndDraw, law.descriptionComposition, law.sketch.requested, law.descriptionReview))
        assertEquals(listOf("grid", "B3", null), listOf(law.compositionForm, law.compositionMainLaw, law.compositionThesis))
    }

    @Test
    fun oneOrFourPicturesOfTheChosenComposition() = desk {
        assertTrue(compose(PhoneCompositionChange.Form("grid"), 1))
        ended()
        assertNull(now.notice)
        val metadata = works.plans.values.single().derivationMetadata
        assertEquals(listOf("one_corner", "grid"), listOf(metadata["form_from"], metadata["form_to"]))
        assertEquals("grid", works.contexts.getValue(children.single().id).getJSONObject("description_ddl").getJSONObject("composition").getJSONObject("answer").getString("form"))
        assertTrue("the thesis is not sent", works.requests.single().compositionThesis == null)

        assertTrue(compose(PhoneCompositionChange.MainLaw("B1"), 4))
        ended()
        assertNull(now.notice)
        assertEquals(5, children.size)
        assertEquals(List(4) { "composition_form_change" }, works.plans.values.drop(1).map { it.derivationKind })
        assertEquals("the form stays", setOf<String?>("one_corner"), works.requests.drop(1).map { it.compositionForm }.toSet())
        drawsNext()
    }

    @Test
    fun aWrittenThesisIsDrawnOnce() = desk {
        assertFalse("nothing is written", compose(PhoneCompositionChange.WrittenThesis(" "), 1))
        assertFalse(compose(PhoneCompositionChange.WrittenThesis("妹を右下に置く。"), 4))
        assertFalse(PhoneCompositionChange.WrittenThesis("𠮷".repeat(PHONE_THESIS_LENGTH + 1)).allows(1))
        assertTrue(PhoneCompositionChange.WrittenThesis(phoneFirstCharacters("𠮷".repeat(PHONE_THESIS_LENGTH + 1), PHONE_THESIS_LENGTH)).allows(1))
        assertTrue(compose(PhoneCompositionChange.WrittenThesis(" 妹を右下に置く。 "), 1))
        ended()
        assertNull(now.notice)
        assertEquals(1, children.size)
        val metadata = works.plans.values.single().derivationMetadata
        assertEquals(listOf("妹を右下に置く。", "author"), listOf(metadata["thesis_to"], metadata["thesis_source"]))
        assertTrue("the model is told the thesis", model.sent.any { it.pipelineAction == "compose_description" && "妹を右下に置く。" in it.prompt })
        assertTrue(model.sent.none(model::asksTheses))
        drawsNext()
    }

    @Test
    fun proposedThesesAreAskedForOnceAndDrawnEach() = desk {
        assertFalse(compose(PhoneCompositionChange.ProposedTheses, 1))
        assertTrue(compose(PhoneCompositionChange.ProposedTheses, 4))
        ended()
        assertNull(now.notice)
        assertEquals(1, model.sent.count(model::asksTheses))
        val asked = JSONObject(model.sent.first().prompt)
        assertEquals("紫の妹を左上に置く。", asked.getString("current_thesis"))
        assertFalse("it was drawn without a reading", asked.has("reading"))
        val read = works.contexts.getValue(children.first().id)
        assertEquals("the reading goes along", "紫の姿を読んだ。",
            CompositionTheses.ask(WORDS, "ja", read, null).getJSONObject("reading").getString("note"))
        assertEquals(CompositionTheses.MAX_TOKENS, model.sent.first().maxTokens)
        val edges = works.plans.values.map { it.derivationMetadata }
        assertEquals(listOf("妹を左上に置く。", "紫を画面の底に沈める。", "円を縁へ寄せる。", "影を中心に重ねる。"), edges.map { it["thesis_to"] })
        assertEquals(setOf<Any?>("proposed"), edges.map { it["thesis_source"] }.toSet())
        assertEquals(1, edges.map { it["thesis_prompt_digest"] }.toSet().size)
        drawsNext()
    }

    /** The core refuses the first answer, and its second request, with what was wrong, is sent once. */
    @Test
    fun aRefusedAnswerIsAskedForAgainOnce() = desk {
        model.theses = listOf("""{"theses":["妹を左上に置く。"]}""", FOUR)
        val first = works.theses(PARENT, OWN)
        assertEquals(4, first.theses.size)
        assertEquals(2, model.sent.size)
        assertTrue(JSONObject(model.sent[1].prompt).has("theses_feedback"))
        model.sent.clear()
        model.theses = listOf(FOUR)
        assertFalse("the digest names the request that was answered", first.promptDigest == works.theses(PARENT, OWN).promptDigest)

        model.sent.clear()
        model.theses = listOf("""{"theses":[]}""")
        compose(PhoneCompositionChange.ProposedTheses, 4)
        ended()
        assertEquals(2, model.sent.size)
        val reason = (now.notice as PhoneSeriesNotice.Failed).reason
        assertTrue(reason, reason.startsWith(InkuStringsJa.refinementFailed) && reason.length > InkuStringsJa.refinementFailed.length)
        assertTrue(children.isEmpty() && now.lanes.isEmpty())
        drawsNext()
    }

    // --- Failing and stopping -----------------------------------------------

    @Test
    fun aFailedModelSaysWhyAndTheOthersAreSaved() = desk {
        model.failing += "b"
        models("a", "b")
        ended()
        assertEquals(listOf("openai:a"), children.map { it.stage1Model })
        phone.until { now.lanes.size == 1 }
        val lane = now.lanes.single()
        assertEquals("b", lane.detail)
        val reason = (lane.state as PhoneLane.State.Failed).reason
        assertTrue(reason.isNotEmpty())
        assertEquals(PhoneRunBand.RefinementFailed(reason, "series", PARENT), phone.bands.last())
        run.clearNotice()
        drawsNext()
    }

    @Test
    fun stoppingModelsKeepsWhatIsSaved() = desk {
        model.holding += "b"
        models("a", "b")
        phone.until { model.held }
        assertEquals(1, now.done)
        run.stop()
        ended()
        assertEquals(1, children.size)
        assertEquals(PhoneSeriesNotice.Stopped, now.notice)
        drawsNext()
    }

    @Test
    fun stoppingWhileThesesAreAskedForAndAFailedRequestDrawNothing() = desk {
        model.holding += "own"
        compose(PhoneCompositionChange.ProposedTheses, 4)
        phone.until { model.held }
        assertEquals(4, now.lanes.size)
        run.stop()
        ended()
        assertEquals(PhoneSeriesNotice.Stopped, now.notice)
        model.holding.clear()
        model.failing += "own"
        compose(PhoneCompositionChange.ProposedTheses, 4)
        ended()
        assertTrue((now.notice as PhoneSeriesNotice.Failed).reason.startsWith(InkuStringsJa.refinementFailed))
        assertTrue(children.isEmpty() && now.lanes.isEmpty())
        drawsNext()
    }

    // --- Words ----------------------------------------------------------------

    @Test
    fun editedWordsAreSavedUnderTheirParent() = desk {
        assertTrue(words("紫の にほへる妹 人妻ゆゑに"))
        assertEquals("description_edit", now.lanes.single().kind)
        ended()
        assertNull(now.notice)
        val request = works.requests.single()
        assertEquals(PARENT, request.parentHistoryId)
        assertNull(request.kotei)
        assertTrue(request.saveHistory && request.readAndDraw && request.descriptionComposition)
        val child = children.single()
        assertEquals("紫の にほへる妹 人妻ゆゑに", child.sourceText)
        assertEquals("the hand moves as before", works.items.getValue(PARENT).renderSeed, child.renderSeed)
        assertNull(phone.session.review.state.value)
        drawsNext()
    }

    /** The saved prose tells of the saved words only. */
    @Test
    fun theSketchOfEditedWordsIsMadeAnew() = desk {
        val item = works.items.getValue(PARENT).copy(sketchText = "紫の衣", canvasAspect = "portrait")
        val defaults = phoneWordsRequest(phone.ui.value, WORDS, OWN)
        assertEquals("紫の衣", seriesWordsRequest(item, WORDS, defaults).sketch.text)
        val changed = seriesWordsRequest(item, "青い円", defaults)
        assertTrue(changed.sketch.requested && changed.sketch.text == null)
        assertFalse(seriesWordsRequest(item.copy(sketchText = null), "青い円", defaults).sketch.requested)
        assertEquals(defaults.colorCatalogId, changed.colorCatalogId)
    }

    @Test
    fun wordsThatFailOrAreStoppedSaveNothing() = desk {
        model.failing += "own"
        words("青い円")
        ended()
        assertTrue(now.lanes.single().state is PhoneLane.State.Failed)
        model.failing.clear()
        model.holding += "own"
        words("青い円")
        phone.until { model.held }
        run.stop()
        ended()
        assertEquals(PhoneSeriesNotice.Stopped, now.notice)
        assertTrue(children.isEmpty() && phone.disk.works.isEmpty())
        assertNull(phone.session.review.state.value)
        drawsNext()
    }

    /** The words go back to 「作る」 without their parent, and models may be drawn while the question waits. */
    @Test
    fun wordsThatWaitForAReviewGoBackToTheDraft() = desk {
        phone.direct = "qwzx."
        words("青い円")
        ended()
        assertNotNull(phone.session.review.state.value)
        assertFalse("a review is answered first", words("赤い円"))
        phone.direct = null
        assertTrue(models("a"))
        ended()
        assertEquals(1, children.size)
        assertEquals(PhoneRunBand.Review, phone.bands.last())
        phone.session.review.finishReview(redraw = true)
        phone.until { phone.session.review.state.value == null }
        assertEquals("青い円", phone.session.drawing.words.value)
        assertEquals(PhoneSheet.Make, phone.session.navigation.state.value.sheet)
        drawsNext()
        assertNull("no tie to the parent", phone.drawn.last().parentHistoryId)
    }

    // --- The windows ------------------------------------------------------------

    @Test
    fun theWindowsOfferWhatCanDrawIt() {
        val groups = listOf(
            PhoneModelGroup("local-litert-lm", "device", listOf(PhoneModel("local-litert-lm:g", "g", true), PhoneModel("local-litert-lm:h", "h", false))),
            PhoneModelGroup("openai", "OpenAI", listOf(PhoneModel(OWN, "own", true))))
        assertEquals(listOf("local-litert-lm:g", OWN), phoneRefineModels(groups) { false }.flatMap { it.models }.map { it.id })
        assertEquals(listOf(OWN), phoneRefineModels(groups) { it.startsWith("local-litert-lm:") }.flatMap { it.models }.map { it.id })
        val own = setOf(OWN)
        assertEquals(listOf("a"), phoneModelChoice(listOf("a"), OWN, own))
        assertEquals(listOf("a", "b", "c", "d"), phoneModelChoice(listOf("a", "b", "c", "d"), "e", own))
        assertEquals(listOf("b"), phoneModelChoice(listOf("a", "b"), "a", own))
        assertEquals(listOf("a", "b"), phoneKeptModels("""["a","gone",1,"$OWN","a","b"]""", setOf("a", "b", OWN), own))
        assertEquals(emptyList<String>(), phoneKeptModels("not json", own, own))
        assertEquals(PhoneRefineKind.entries, phoneRefineWindows.keys.toList())
        for (language in listOf("ja", "en")) {
            val options = PhoneCompositionOptions(NativePipelineBridge.compositionNames(), language)
            assertEquals(7, options.forms.size)
            assertEquals("one_corner", options.forms.first().id)
            assertTrue(options.laws.any { it.id == "B1" } && options.laws.none { it.id == "B21" })
            assertTrue((options.forms + options.laws).all { it.name.isNotEmpty() && it.note.isNotEmpty() })
        }
    }

    private companion object {
        const val PARENT = "parent"
        const val OWN = "openai:own"
        /** Fixed, for the color laws the core offers follow the drawing. */
        const val SEED = 7L
        const val WORDS = "紫の にほへる妹"
        const val FOUR = """{"theses":["妹を左上に置く。","紫を画面の底に沈める。","円を縁へ寄せる。","影を中心に重ねる。"]}"""
        val NAMES = PhoneCompositionNames(NativePipelineBridge.compositionNames(), "ja")
    }
}
