package app.inku.mobile.ui

import app.inku.mobile.data.db.HistoryItemEntity
import app.inku.mobile.data.model.CameraInputProvenance
import app.inku.mobile.data.model.mergeInputProvenance
import app.inku.mobile.llm.VisionAnalysisRequest
import app.inku.mobile.llm.VisionAnalysisResult
import app.inku.mobile.ui.i18n.InkuStringsEn
import app.inku.mobile.ui.i18n.InkuStringsJa
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GenerationInfoSheetTest {

    @Test fun absentModelsAreDisplayedAsUnrecordedAndJsonNull() {
        app.inku.mobile.data.model.installCanvasRegistryForJvmTest()
        val item = historyItem(renderMetadataJson = "{}").copy(stage1Model = null, stage2Model = null, canvasAspect = "square")
        val rows = generationInfoSections(item).flatMap { it.rows }
        assertEquals("—", rows.single { it.field == GenerationInfoField.Stage1Model }.value)
        assertEquals("—", rows.single { it.field == GenerationInfoField.Stage2Model }.value)
        val json = org.json.JSONObject(renderJsonText(item))
        assertTrue(json.has("stage1_model") && json.isNull("stage1_model"))
        assertTrue(json.has("stage2_model") && json.isNull("stage2_model"))
    }

    @Test
    fun catalogReadingRowsAndPromptVisibilityMatchTheSavedWork() {
        val record = org.json.JSONObject("""{"catalog_reading":{"method":"model","reading_text":"紫\n青","dropped_axes":1,"dropped_colors":2}}""")
        val rows = catalogReadingRows(record)
        assertEquals("光と色の読みから選んだ", generationInfoDisplayValue(rows[0], InkuStringsJa))
        assertEquals("紫\n青", rows[1].value)
        assertEquals("Dropped as not in the description: 1 axes, 2 colors", generationInfoDisplayValue(rows[2], InkuStringsEn))
        record.getJSONObject("catalog_reading").put("method", "seed").put("dropped_axes", 0).put("dropped_colors", 0)
        assertEquals("Nothing could be read; chosen by the run's seed", generationInfoDisplayValue(catalogReadingRows(record)[0], InkuStringsEn))
        assertEquals(2, catalogReadingRows(record).size)
        record.getJSONObject("catalog_reading").remove("method")
        assertEquals("選びに失敗し既定のカタログ", generationInfoDisplayValue(catalogReadingRows(record)[0], InkuStringsJa))
        assertTrue(catalogReadingRows(org.json.JSONObject()).isEmpty())

        val prompts = app.inku.mobile.data.refinement.SentPrompts.Recorded(emptySet(), emptyMap())
        val strings = app.inku.mobile.ui.i18n.savedWorkParityStrings(app.inku.mobile.ui.i18n.UiLanguage.Ja)
        val fixed = renderSentPrompts(prompts, strings, false)
        assertFalse(fixed.contains("色の読み"))
        assertFalse(fixed.contains("色カタログの選択"))
        val auto = renderSentPrompts(prompts, strings, true)
        assertTrue(auto.contains("色の読み"))
        assertTrue(auto.contains("色カタログの選択"))
    }

    @Test
    fun existingHistoryFieldsAreGroupedWithoutLineageOrTokenRows() {
        val item = historyItem(
            renderMetadataJson = """
                {
                  "render_engine_id": "inku-svg",
                  "render_engine_version": "38",
                  "ddl_version": "40",
                  "ddl_engine_version": "88",
                  "render_canvas_aspect_ratio": 1.5
                }
            """.trimIndent(),
        )

        val sections = generationInfoSections(item)
        assertEquals(
            listOf(
                GenerationInfoSectionId.Sketch,
                GenerationInfoSectionId.Interpretation,
                GenerationInfoSectionId.Performance,
                GenerationInfoSectionId.Identity,
                GenerationInfoSectionId.Run,
            ),
            sections.map { it.id },
        )
        val rows = sections.flatMap { it.rows }.associate { it.field to it.value }
        assertEquals("fine", rows[GenerationInfoField.SketchGrain])
        assertEquals("fine", rows[GenerationInfoField.SketchState])
        assertEquals("stage-1-model", rows[GenerationInfoField.Stage1Model])
        assertEquals("stage-2-model", rows[GenerationInfoField.Stage2Model])
        assertEquals("auto", rows[GenerationInfoField.LanguageRequested])
        assertEquals("ja", rows[GenerationInfoField.LanguageResolved])
        assertEquals("101", rows[GenerationInfoField.InterpretationSeed])
        assertEquals("medium", rows[GenerationInfoField.VariationAmplitude])
        assertEquals("202", rows[GenerationInfoField.VariationSeed])
        assertEquals("303", rows[GenerationInfoField.CompositionSeed])
        assertEquals("404", rows[GenerationInfoField.RenderSeed])
        assertEquals("seed words", rows[GenerationInfoField.SeedText])
        assertEquals("true", rows[GenerationInfoField.RenderWild])
        assertEquals("default", rows[GenerationInfoField.ColorCatalog])
        assertEquals("landscape", rows[GenerationInfoField.CanvasAspect])
        assertEquals("1.5", rows[GenerationInfoField.CanvasRatio])
        assertEquals("render-hash", rows[GenerationInfoField.RenderHash])
        assertEquals(item.id, rows[GenerationInfoField.HistoryId])
        assertEquals("inku-svg", rows[GenerationInfoField.RenderEngineId])
        assertEquals("38", rows[GenerationInfoField.RenderEngineVersion])
        assertEquals("40", rows[GenerationInfoField.DdlVersion])
        assertEquals("88", rows[GenerationInfoField.DdlEngineVersion])
        assertEquals("2500 ms", rows[GenerationInfoField.Elapsed])

        val fieldNames = rows.keys.map { it.name.lowercase() }
        listOf("generation", "derivation", "comment", "batch", "token").forEach { excluded ->
            assertFalse(fieldNames.any { excluded in it })
        }
    }

    @Test
    fun retiredVariationIsShownOnlyWhenItsSavedValuesExist() {
        val oldItem = historyItem(renderMetadataJson = "{}")
        val oldRows = generationInfoSections(oldItem).flatMap { it.rows }
        val amplitude = oldRows.single { it.field == GenerationInfoField.VariationAmplitude }
        assertEquals("medium", amplitude.value)
        assertEquals("202", oldRows.single { it.field == GenerationInfoField.VariationSeed }.value)
        assertEquals("中庸", generationInfoDisplayValue(amplitude, InkuStringsJa))
        assertEquals("Moderate", generationInfoDisplayValue(amplitude, InkuStringsEn))
        assertEquals("変奏（旧）", InkuStringsJa.generationInfoVariationAmplitude)
        assertEquals("変奏（旧） seed", InkuStringsJa.generationInfoVariationSeed)
        assertEquals("Variation (retired)", InkuStringsEn.generationInfoVariationAmplitude)
        assertEquals("Variation (retired) seed", InkuStringsEn.generationInfoVariationSeed)

        val newItem = oldItem.copy(variationAmplitude = null, variationSeed = null)
        val newFields = generationInfoSections(newItem).flatMap { it.rows }.map { it.field }
        assertFalse(newFields.contains(GenerationInfoField.VariationAmplitude))
        assertFalse(newFields.contains(GenerationInfoField.VariationSeed))
    }

    @Test
    fun brokenMetadataReturnsFallbacksWithoutDroppingTheSections() {
        val sections = generationInfoSections(
            historyItem(
                renderMetadataJson = "{broken",
                stage1Model = null,
                renderWild = null,
                elapsedMs = null,
            ),
        )
        val rows = sections.flatMap { it.rows }.associate { it.field to it.value }

        assertEquals(5, sections.size)
        assertEquals("—", rows[GenerationInfoField.Stage1Model])
        assertEquals("—", rows[GenerationInfoField.RenderWild])
        assertEquals("—", rows[GenerationInfoField.RenderEngineId])
        assertEquals("—", rows[GenerationInfoField.RenderEngineVersion])
        assertEquals("—", rows[GenerationInfoField.DdlVersion])
        assertEquals("—", rows[GenerationInfoField.DdlEngineVersion])
        assertEquals("—", rows[GenerationInfoField.CanvasRatio])
        assertEquals("—", rows[GenerationInfoField.Elapsed])
        assertTrue(rows.values.none { it.contains("broken") })
    }

    @Test
    fun validCameraProvenanceAddsACompleteInputSectionBeforeTheExistingFive() {
        val metadata = mergeInputProvenance(
            """{"render_engine_id":"inku-svg"}""",
            CameraInputProvenance.fromAnalysis(
                request = VisionAnalysisRequest(
                    normalizedJpeg = byteArrayOf(1),
                    width = 720,
                    height = 1280,
                    languageCode = "ja",
                ),
                result = VisionAnalysisResult(
                    text = "赤い円が見える。",
                    modelId = "local-litert-lm:gemma-4-e2b",
                    elapsedMs = 321L,
                ),
            ),
        )
        val sections = generationInfoSections(
            historyItem(renderMetadataJson = metadata),
        )

        assertEquals(
            listOf(
                GenerationInfoSectionId.Input,
                GenerationInfoSectionId.Sketch,
                GenerationInfoSectionId.Interpretation,
                GenerationInfoSectionId.Performance,
                GenerationInfoSectionId.Identity,
                GenerationInfoSectionId.Run,
            ),
            sections.map { it.id },
        )
        val inputRows = sections.first().rows.associate { it.field to it.value }
        assertEquals(7, inputRows.size)
        assertEquals("camera", inputRows[GenerationInfoField.InputOrigin])
        assertEquals("description_to_pipeline", inputRows[GenerationInfoField.InputRoute])
        assertEquals("local-litert-lm", inputRows[GenerationInfoField.VisionProvider])
        assertEquals("local-litert-lm:gemma-4-e2b", inputRows[GenerationInfoField.VisionModel])
        assertEquals("camera-description-v4", inputRows[GenerationInfoField.VisionPromptVersion])
        assertEquals("description", inputRows[GenerationInfoField.VisionOutputMode])
        assertEquals("720 × 1280", inputRows[GenerationInfoField.NormalizedImageDimensions])

        assertEquals(
            "カメラ",
            generationInfoDisplayValue(
                sections.first().rows.first { it.field == GenerationInfoField.InputOrigin },
                InkuStringsJa,
            ),
        )
        assertEquals(
            "Photo description → drawing settings",
            generationInfoDisplayValue(
                sections.first().rows.first { it.field == GenerationInfoField.InputRoute },
                InkuStringsEn,
            ),
        )
        assertEquals(
            "Description",
            generationInfoDisplayValue(
                sections.first().rows.first { it.field == GenerationInfoField.VisionOutputMode },
                InkuStringsEn,
            ),
        )
        assertEquals("観察指示版", InkuStringsJa.generationInfoVisionPromptVersion)
        assertEquals("正規化撮影寸法", InkuStringsJa.generationInfoNormalizedImageDimensions)
        assertEquals("Observation version", InkuStringsEn.generationInfoVisionPromptVersion)
        assertEquals("Normalized capture size", InkuStringsEn.generationInfoNormalizedImageDimensions)
    }

    @Test
    fun malformedCameraProvenanceHidesOnlyTheInputSection() {
        val malformedValues = listOf(
            """{"input_provenance":"camera"}""",
            """{"input_provenance":{"origin":"camera"}}""",
            """{"input_provenance":{"origin":"camera","route":"local_description_to_nim","vision_provider_id":"local-litert-lm","vision_model_id":"model","vision_prompt_version":"v1","vision_output_mode":"description","normalized_image_width":"720","normalized_image_height":1280}}""",
        )

        malformedValues.forEach { metadata ->
            val sections = generationInfoSections(historyItem(renderMetadataJson = metadata))
            assertEquals(5, sections.size)
            assertFalse(sections.any { it.id == GenerationInfoSectionId.Input })
            assertEquals(GenerationInfoSectionId.Sketch, sections.first().id)
        }
    }

    @Test
    fun retiredDirectDdlWorksStillNameTheSkippedRouteAndLocalProducer() {
        val metadata = """{"input_provenance":{"origin":"camera","route":"ddl_to_pipeline_stage2",""" +
            """"vision_provider_id":"local-litert-lm","vision_model_id":"local-litert-lm:gemma-4-e2b",""" +
            """"vision_prompt_version":"camera-ddl-v2","vision_output_mode":"ddl",""" +
            """"normalized_image_width":720,"normalized_image_height":1280}}"""
        val item = historyItem(
            renderMetadataJson = metadata,
            stage1Model = "local-litert-lm:gemma-4-e2b",
        )
        val sections = generationInfoSections(item)
        val rows = sections.flatMap { it.rows }.associate { it.field to it.value }

        assertEquals("ddl_to_pipeline_stage2", rows[GenerationInfoField.InputRoute])
        assertEquals("camera-ddl-v2", rows[GenerationInfoField.VisionPromptVersion])
        assertEquals("ddl", rows[GenerationInfoField.VisionOutputMode])
        assertEquals("local-litert-lm:gemma-4-e2b", rows[GenerationInfoField.Stage1Model])
        assertEquals("stage-2-model", rows[GenerationInfoField.Stage2Model])
        assertEquals(
            "写真のDDL → 旧描画設定の補完",
            generationInfoDisplayValue(
                sections.first().rows.first { it.field == GenerationInfoField.InputRoute },
                InkuStringsJa,
            ),
        )
        assertEquals(
            "DDL",
            generationInfoDisplayValue(
                sections.first().rows.first { it.field == GenerationInfoField.VisionOutputMode },
                InkuStringsEn,
            ),
        )
    }

    @Test
    fun photoPickerOriginIsNamedAsAnExistingPhotoInBothLanguages() {
        val row = GenerationInfoRow(GenerationInfoField.InputOrigin, "photo_picker")

        assertEquals("既存の写真", generationInfoDisplayValue(row, InkuStringsJa))
        assertEquals("Existing photo", generationInfoDisplayValue(row, InkuStringsEn))
    }

    private fun historyItem(
        renderMetadataJson: String,
        stage1Model: String? = "stage-1-model",
        renderWild: Boolean? = true,
        elapsedMs: Long? = 2500L,
    ): HistoryItemEntity = HistoryItemEntity(
        id = "history-id",
        createdAt = 1_722_470_400_000L,
        updatedAt = 1_722_470_400_000L,
        originalInput = "雲を描く",
        normalizedDdl = "雲",
        scoreJson = "{}",
        displaySvg = "<svg/>",
        stage1Model = stage1Model,
        stage2Model = "stage-2-model",
        renderMetadataJson = renderMetadataJson,
        renderHash = "render-hash",
        renderHashShort = "HASH",
        colorCatalogId = "default",
        canvasAspect = "landscape",
        starred = false,
        trashed = false,
        elapsedMs = elapsedMs,
        tokenMetadataJson = "{\"input\":12,\"output\":34}",
        renderWild = renderWild,
        renderSeed = "404",
        compositionSeed = "303",
        interpretationSeed = "101",
        variationAmplitude = "medium",
        variationSeed = "202",
        seedText = "seed words",
        instructionLangRequested = "auto",
        instructionLangResolved = "ja",
        sketchGrain = "fine",
        sketchState = "fine",
    )
}
