package app.inku.mobile.ui

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.pipeline.ImportedPluginDefinition
import app.inku.mobile.pipeline.PipelineView
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

/** 指示書を新規作成 (Swift `NewDdlAuthoringSheet`, Web `DdlEditorDialog` mode `new`). */
class DdlNewDraftTest {
    private val work = HistoryItemEntity(
        id = "work", createdAt = 0, updatedAt = 0, originalInput = "a red circle",
        normalizedDdl = "studio instructions", scoreJson = "{}", displaySvg = "<svg/>",
        stage1Model = null, stage2Model = null,
        renderMetadataJson = """{"pipeline_execution_id":"run","pipeline_revision":"1"}""",
        renderHash = "hash", renderHashShort = "hash", colorCatalogId = "default", canvasAspect = "square",
        starred = false, trashed = false, elapsedMs = null, tokenMetadataJson = null,
        lineageNodeId = "parent-node",
    )
    private val run = PipelineView("run", "variation", "1", "1", "user_committed", "ddl_authoritative",
        "awaiting_patch_approval", "studio instructions", null, null, null, null, false, false, "[]")
    private val studioPlugin = ImportedPluginDefinition("""{"id":"studio"}""", "studio")
    private val draftPlugin = ImportedPluginDefinition("""{"id":"draft"}""", "draft")

    /** A studio in the middle of something: a description, a work, a waiting run and a refinement. */
    private val studio = InkuUiState(
        tab = AppTab.Compose, composeMode = ComposeMode.Write,
        prompt = "a red circle", ddl = "studio instructions", ddlEditedAfterGeneration = true,
        selectedHistory = work, lineageDetached = false, pipelineView = run, historyAuthority = "ddl_authoritative",
        importedPlugins = listOf(studioPlugin), refinementOpen = true, refinementPreviewId = "preview",
        ddlRangePreview = DdlRangePreview("studio instructions", DdlRangeBounds(
            RangeFraction.of(1, 10)!!, RangeFraction.of(1, 10)!!, RangeFraction.of(1, 2)!!, RangeFraction.of(1, 2)!!)),
        selectedCatalogId = "catalog-a", selectedCanvasAspect = "portrait", selectedModelId = "model-a",
        selectedStage2ModelId = "model-a", renderWild = true, message = "studio message",
    )

    @Test fun directDrawKeepsTheSelectedModelWhenTheWorkRecordsNone() {
        for (newDraft in listOf(false, true)) {
            val result = studio.afterDirectDdlSaved(work, newDraft, "drawn")
            assertEquals("model-a", result.selectedModelId)
            assertEquals("model-a", result.selectedStage2ModelId)
        }
    }

    private fun viewModelSource(): String {
        val relative = "app/src/main/java/app/inku/mobile/ui/InkuViewModel.kt"
        val file = listOf(File(relative), File(relative.removePrefix("app/")), File("android", relative))
            .firstOrNull(File::isFile) ?: File(relative)
        return file.readText()
    }

    private fun section(source: String, start: String, end: String): String {
        val from = source.indexOf(start)
        assertTrue("missing source section beginning $start", from >= 0)
        val until = source.indexOf(end, from + start.length)
        assertTrue("missing source section ending $end", until > from)
        return source.substring(from, until)
    }

    /** Everything but the window itself, so that "the studio did not change" is one comparison. */
    private fun InkuUiState.studioPart(): InkuUiState = copy(ddlNew = null)

    @Test
    fun theDrawIsHandedNoDescriptionParentOrRunAndOnlyTheDraftsDefinitions() {
        val draft = DdlNewDraft(text = "new instructions", importedPlugins = listOf(draftPlugin), importedPluginNames = listOf("draft"))
        val snapshot = studio.copy(ddlNew = draft).ddlNewDrawSnapshot(draft)

        assertEquals("", snapshot.prompt)
        assertEquals("new instructions", snapshot.ddl)
        assertNull("no parent work", snapshot.selectedHistory)
        assertTrue("the next save is a root", snapshot.lineageDetached)
        assertNull("no run to join", snapshot.pipelineView)
        assertEquals(listOf(draftPlugin), snapshot.importedPlugins)
        assertFalse("no refinement preview to hang the work off", snapshot.refinementOpen)
        // The paper, the catalog (auto stays the selection id), the model and Wild are the studio's.
        assertEquals("portrait", snapshot.selectedCanvasAspect)
        assertEquals("catalog-a", snapshot.selectedCatalogId)
        assertEquals("model-a", snapshot.selectedModelId)
        assertTrue(snapshot.renderWild)

        // The ordinary DDL drawing reads the parent, the run and the definitions
        // from the state it is handed, so the copy is what reaches the save.
        val source = viewModelSource()
        val drawNew = section(source, "fun drawNewDdl(placement:", "fun drawFromDdl(placement:")
        assertTrue(drawNew.contains("requestDdlDraw(state.value.ddlNewDrawSnapshot(draft), newDraft = true, placement)"))
        val draw = section(source, "private fun drawFromDdl(current: InkuUiState, canvasFit: String?, newDraft: Boolean, placement: PlacementSubmission?)", "fun runBatch()")
        assertTrue(draw.contains("val parentHistoryId = current.selectedHistory?.id?.takeUnless { current.lineageDetached }"))
        assertTrue(draw.contains("current.prompt, ddl, current.selectedCatalogId"))
        assertTrue(draw.contains("executionId = matchingPipelineExecutionId(current)"))
        assertTrue(draw.contains("importedPlugins = if (parentHistoryId == null) current.importedPlugins else emptyList()"))
        // The aspect question keeps the copy: its answer never draws the studio's instructions.
        val request = section(source, "private fun requestDdlDraw", "private fun drawFromDdl(")
        assertTrue(request.contains("pendingCanvasFitDraw = PendingCanvasFitDraw(current, newDraft, placement)"))
        val answer = section(source, "fun answerCanvasFit(", "fun drawNewDdl(placement:")
        assertTrue(answer.contains("drawFromDdl(pending.snapshot, if (contain) \"contain\" else \"none\", pending.newDraft, pending.placement)"))
    }

    @Test fun placementMenuKeepsTheWaitingRunAndEntersOtherWorksThroughTheReturnPath() {
        assertTrue(studio.usesPlacementDraft(work))
        assertTrue(studio.copy(pipelineView = null).usesPlacementDraft(work))
        assertFalse(studio.usesPlacementDraft(work.copy(id = "other")))
        val body = section(viewModelSource(), "internal fun editPlacement(", "fun setDdl(")
        assertTrue(body.contains("enterWorkContext(item)"))
        assertFalse(body.contains("applyHistorySelection("))
        val apply = section(viewModelSource(), "internal fun applyPlacementAnswer(", "internal fun editPlacement(")
        assertTrue(apply.contains("if (source != current.ddl) return"))
    }

    @Test fun editedInstructionsKeepPlacementConsentAndLocalizedFailure() {
        val source = viewModelSource()
        val overwrite = section(source, "fun confirmDdlOverwriteRenderEdited(", "private fun beginDrawingRun")
        assertTrue(overwrite.contains("drawFromDdl(placement)"))
        assertTrue(overwrite.contains("placement.record != localState.value.placementDraft"))
        val error = app.inku.mobile.ui.i18n.InkuFailure { it.inputTooLong("ddl", 5001, 5000) }
        for (strings in listOf(app.inku.mobile.ui.i18n.InkuStringsJa, app.inku.mobile.ui.i18n.InkuStringsEn)) {
            assertEquals(strings.inputTooLong("ddl", 5001, 5000), placementFailureText(error, strings))
        }
    }

    @Test
    fun openingTypingReadingAndCancellingLeaveTheStudioAsItWas() {
        val opened = studio.openDdlNew()
        assertEquals(DdlNewDraft(), opened.ddlNew)
        assertEquals(studio, opened.studioPart())

        val typed = opened.withDdlNewText("typed instructions")
        assertEquals("typed instructions", typed.ddlNew?.text)
        assertEquals(studio, typed.studioPart())

        val read = typed.withDdlNewImport("read instructions", listOf(draftPlugin), listOf("draft"), "notice")
        assertEquals(DdlNewDraft("read instructions", listOf(draftPlugin), listOf("draft"), importNotice = "notice"), read.ddlNew)
        assertEquals(studio, read.studioPart())
        assertEquals("the studio's own definitions are not replaced", listOf(studioPlugin), read.importedPlugins)

        val failedRead = read.withDdlNewImportError("unreadable")
        assertEquals("unreadable", failedRead.ddlNew?.importError)
        assertEquals("read instructions", failedRead.ddlNew?.text)
        assertEquals(studio, failedRead.studioPart())

        val cancelled = failedRead.closeDdlNew()
        assertNull("the draft goes with the window", cancelled.ddlNew)
        assertEquals(studio, cancelled)

        // Nothing is written when the window is closed.
        assertSame(studio, studio.withDdlNewText("x"))
        assertSame(studio, studio.withDdlNewImport("x", emptyList(), emptyList(), null))
        assertSame(studio, studio.withDdlNewImportError("x"))

        // The import writes the draft alone (it used to detach the studio's work and drop its run).
        val import = section(viewModelSource(), "fun importDdlFile(text: String): Boolean", "fun ddlImportFailed()")
        assertTrue(import.contains("withDdlNewImport(parsed.ddl.orEmpty(), parsed.plugins, parsed.names, notice)"))
        assertFalse(import.contains("lineageDetached ="))
        assertFalse(import.contains("pipelineView ="))
        assertFalse(import.contains("ddl = "))
    }

    @Test
    fun theWindowClosesOnlyWhenTheStudioTakesTheDrawingOver() {
        val draft = DdlNewDraft(text = "new instructions", importedPlugins = listOf(draftPlugin))
        val open = studio.copy(ddlNew = draft)

        assertNull(open.afterDdlNewDraw(DdlNewDrawOutcome.Saved).ddlNew)
        assertNull(open.afterDdlNewDraw(DdlNewDrawOutcome.HandedToStudio).ddlNew)

        val failed = open.afterDdlNewDraw(DdlNewDrawOutcome.Failed, "it failed")
        assertEquals(draft.copy(drawError = "it failed"), failed.ddlNew)
        assertEquals(draft, open.afterDdlNewDraw(DdlNewDrawOutcome.Stopped).ddlNew)
        assertEquals(draft, open.afterDdlNewDraw(DdlNewDrawOutcome.FitDeclined).ddlNew)

        // While its drawing runs the window cannot be cancelled.
        assertNotNull(open.copy(isDrawing = true).closeDdlNew().ddlNew)

        // Each ending reaches its branch in the drawing.
        val source = viewModelSource()
        val draw = section(source, "private fun drawFromDdl(current: InkuUiState, canvasFit: String?, newDraft: Boolean, placement: PlacementSubmission?)", "fun runBatch()")
        assertTrue(draw.contains("latest.afterDirectDdlSaved(item, newDraft,"))
        assertTrue(source.contains("if (newDraft) it.afterDdlNewDraw(DdlNewDrawOutcome.Saved) else it"))
        assertTrue(draw.contains("if (newDraft) localState.value = localState.value.afterDdlNewDraw(DdlNewDrawOutcome.HandedToStudio)"))
        assertTrue(draw.contains("stopped -> it.afterDdlNewDraw(DdlNewDrawOutcome.Stopped)"))
        assertTrue(draw.contains("else -> it.afterDdlNewDraw(DdlNewDrawOutcome.Failed, message)"))
        val cancelFit = section(source, "fun cancelCanvasFit()", "fun answerCanvasFit(")
        assertTrue(cancelFit.contains("afterDdlNewDraw(DdlNewDrawOutcome.FitDeclined)"))
        // The two ways out of a workspace close the window and its draft too.
        assertNull(open.returnToDescriptionWorkspace().ddlNew)
        assertTrue(section(source, "private fun InkuUiState.restoreAuthoring", "refinementBusy = false").contains("ddlNew = null"))
    }

    @Test
    fun theEntryShowsOnTheDescriptionTabAndCannotBePressedWhileSomethingRuns() {
        assertTrue(studio.ddlNewAvailable())
        assertFalse(studio.copy(composeMode = ComposeMode.Image).ddlNewAvailable())
        assertFalse(studio.copy(composeMode = ComposeMode.Batch).ddlNewAvailable())

        assertFalse(studio.ddlNewBlocked())
        assertTrue(studio.copy(isDrawing = true).ddlNewBlocked())
        assertTrue(studio.copy(refinementBusy = true).ddlNewBlocked())
        assertTrue(studio.copy(replayBusy = true).ddlNewBlocked())
        assertTrue(studio.copy(replaySaving = true).ddlNewBlocked())
        assertTrue(studio.copy(canvasFitQuestion = app.inku.mobile.data.model.CanvasFitQuestion(app.inku.mobile.data.model.CanvasRatio(4, 3), "square")).ddlNewBlocked())

        // A pressed entry that should not have been pressed opens nothing.
        assertNull(studio.copy(isDrawing = true).openDdlNew().ddlNew)
        assertNull(studio.copy(composeMode = ComposeMode.Batch).openDdlNew().ddlNew)
        // An open window is not replaced by a second opening.
        val open = studio.copy(ddlNew = DdlNewDraft(text = "kept"))
        assertEquals("kept", open.openDdlNew().ddlNew?.text)
    }
}
