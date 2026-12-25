package app.inku.mobile.data.model

import app.inku.mobile.ui.i18n.InkuStringsEn
import app.inku.mobile.ui.i18n.InkuStringsJa
import app.inku.mobile.ReferenceCorpus
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DerivationKindTest {

    private fun serverKinds(): List<String> {
        val kinds = ReferenceCorpus.json("lineage_wiring.json").getJSONArray("derivation_kinds")
        return (0 until kinds.length()).map { kinds.getString(it) }
    }

    /**
     * T-6. The list is the server's `LINEAGE_DERIVATION_KINDS`, read out of the
     * baked fixture rather than retyped, so a kind added on the server shows up
     * here as a failure instead of as silence.
     *
     * The registry also keeps `variation` readable: the server stopped accepting
     * it on 2026-10-04, and the edges saved before still have to show a label.
     * The fixture's `derivation_kinds` was rebaked from
     * `persistence/history.py` on 2026-10-18; its cases were not. On
     * 2026-11-28 `chunk_move` and `composition_form_change` were added to it
     * by hand from the same set (twenty-three).
     */
    @Test
    fun derivationKindRegistry_isTheServersKindsAndTheRetiredVariation() {
        val kinds = serverKinds()

        assertEquals(24, kinds.size)
        assertEquals(25, DerivationKindRegistry.allKinds.size)
        assertEquals("置き直し", InkuStringsJa.derivationLabel("placement_change"))
        assertEquals("Reposition", InkuStringsEn.derivationLabel("placement_change"))
        assertEquals((kinds + "variation").sorted(), DerivationKindRegistry.allKinds)
    }

    @Test
    fun everyKindHasALabelInBothLanguages() {
        // Both packs, not just the source language: a kind added to the server's
        // list with no English label would otherwise show as "Unknown" to half
        // the readers and nothing would say so.
        listOf(InkuStringsJa, InkuStringsEn).forEach { strings ->
            DerivationKindRegistry.allKinds.forEach { kind ->
                val label = strings.derivationLabel(kind)
                assertTrue("${'$'}kind has an empty ${'$'}{strings.code} label", label.isNotEmpty())
                assertNotEquals(
                    "${'$'}kind has no ${'$'}{strings.code} label of its own",
                    strings.derivationUnknown,
                    label,
                )
            }
        }
        assertEquals(25, DerivationKindRegistry.ALL_INFOS.size)
        // As on macOS and the web (derivation.ts).
        assertEquals("構図と法則", InkuStringsJa.derivationLabel("composition_form_change"))
        assertEquals("Composition and laws", InkuStringsEn.derivationLabel("composition_form_change"))
        assertEquals("まとまりの手", InkuStringsJa.derivationLabel("chunk_move"))
        assertEquals("はめ込み", InkuStringsJa.derivationLabel("canvas_fit"))
        assertEquals("Fit", InkuStringsEn.derivationLabel("canvas_fit"))

        // Active kinds keep their wording; the retired kind remains readable.
        assertEquals("タッチ", InkuStringsJa.derivationLabel("touch_change"))
        // As on macOS and the web (derivation.ts), 2026-11-28.
        assertEquals("配置", InkuStringsJa.derivationLabel("layout_change"))
        assertEquals("Placement", InkuStringsEn.derivationLabel("layout_change"))
        assertEquals("色", InkuStringsJa.derivationLabel("catalog_change"))
        assertEquals("Color catalog", InkuStringsEn.derivationLabel("catalog_change"))
        assertEquals("配色", InkuStringsJa.derivationLabel("color_arrangement_change"))
        assertEquals("Color arrangement", InkuStringsEn.derivationLabel("color_arrangement_change"))
        assertEquals("支持体", InkuStringsJa.derivationLabel("ground_change"))
        assertEquals("Ground", InkuStringsEn.derivationLabel("ground_change"))
        assertEquals("解釈", InkuStringsJa.derivationLabel("reinterpretation"))
        assertEquals("モデル", InkuStringsJa.derivationLabel("model_comparison"))
        assertEquals("言語", InkuStringsJa.derivationLabel("language_comparison"))
        assertEquals("DDL編集", InkuStringsJa.derivationLabel("ddl_edit"))
        assertEquals("記述編集", InkuStringsJa.derivationLabel("description_edit"))
        assertEquals("再描画", InkuStringsJa.derivationLabel("replay"))
        assertEquals("キャンバス変更", InkuStringsJa.derivationLabel("canvas_aspect_change"))
        assertEquals("変奏（旧）", InkuStringsJa.derivationLabel("variation"))
        assertEquals("Variation (retired)", InkuStringsEn.derivationLabel("variation"))

        // The five this contract added.
        assertEquals("描画エンジン", InkuStringsJa.derivationLabel("render_engine_change"))
        assertEquals("経年", InkuStringsJa.derivationLabel("age_change"))
        assertEquals("破調", InkuStringsJa.derivationLabel("hacho_change"))
        assertEquals("連歌の付句", InkuStringsJa.derivationLabel("renga_reply"))
        assertEquals("外部の種", InkuStringsJa.derivationLabel("external_seed_change"))

        // 写生 (Stage 0.5). The wording is the web client's ([I-137]).
        // 写生 became on/off with method A; web names the edge the same way (`derivation.ts`).
        assertEquals("写生の有無", InkuStringsJa.derivationLabel("sketch_grain_change"))

        assertEquals("起点", InkuStringsJa.derivationOrigin)
        assertEquals("起点", InkuStringsJa.derivationOrigin)
        assertEquals(InkuStringsJa.derivationUnknown, InkuStringsJa.derivationLabel("not_a_kind"))
    }
}
