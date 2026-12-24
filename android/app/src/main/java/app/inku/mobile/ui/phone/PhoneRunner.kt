package app.inku.mobile.ui.phone

import app.inku.mobile.data.InkuRepository
import app.inku.mobile.data.lineage.LineageDeclaration
import app.inku.mobile.llm.CameraDescriptionRequest
import app.inku.mobile.llm.CameraDescriptionResult
import app.inku.mobile.llm.VisionAnalysisRequest
import app.inku.mobile.llm.VisionAnalysisResult
import app.inku.mobile.pipeline.DrawingMaterial
import app.inku.mobile.pipeline.InterpretResult
import app.inku.mobile.pipeline.PaintRequest
import app.inku.mobile.pipeline.PipelineHostException
import app.inku.mobile.pipeline.PipelineView
import app.inku.mobile.pipeline.PreparedImageDdlInput
import app.inku.mobile.pipeline.ProviderAttempt
import app.inku.mobile.pipeline.RunProgress
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withContext

/**
 * What a drawing and a review ask of the repository. A drawing that saves
 * returns the work's id. A test answers with the real pipeline over a store in
 * memory and a scripted model.
 */
internal interface PhoneRunner {
    val progress: StateFlow<RunProgress?>
    val attempt: StateFlow<ProviderAttempt?>
    val material: StateFlow<DrawingMaterial?>

    suspend fun paint(request: PaintRequest): String

    /** Refuses before the photo is sent when [modelId] cannot be sent one now. */
    suspend fun requireCamera(modelId: String)
    suspend fun warmUp(modelId: String)
    suspend fun interpretImage(image: PreparedImageDdlInput, request: PaintRequest): InterpretResult
    suspend fun observe(request: VisionAnalysisRequest): VisionAnalysisResult
    suspend fun describe(request: CameraDescriptionRequest): CameraDescriptionResult
    suspend fun interpret(request: PaintRequest): InterpretResult
    /** Draws and saves [ddl] in [PaintRequest.executionId], the run that wrote it. */
    suspend fun compose(ddl: String, request: PaintRequest): String

    suspend fun approve(view: PipelineView): String
    suspend fun decline(view: PipelineView): PipelineView
    suspend fun resume(executionId: String): String
    suspend fun view(executionId: String): PipelineView
    /** The work the run has saved, if it has. */
    suspend fun savedWork(view: PipelineView): String?
    /** Ends a run for good: the next start does not bring it back. */
    suspend fun end(executionId: String): PipelineView
}

internal class RepositoryPhoneRunner(private val repository: InkuRepository) : PhoneRunner {
    override val progress get() = repository.runProgress
    override val attempt get() = repository.providerAttempt
    override val material get() = repository.drawingMaterial

    override suspend fun paint(request: PaintRequest): String = io {
        repository.paint(
            description = request.description,
            catalogId = request.colorCatalogId,
            canvasAspect = request.canvasAspect,
            stage1ModelId = request.stage1Model,
            stage2ModelId = request.stage2Model,
            autoRepair = request.autoRepair,
            lineage = LineageDeclaration(),
            instructionLang = request.instructionLang,
            uiLang = request.uiLang,
            sketch = request.sketch,
            renderWild = request.renderWild,
            readAndDraw = request.readAndDraw,
            descriptionComposition = request.descriptionComposition,
            descriptionReview = request.descriptionReview,
            kotei = request.kotei,
            placement = request.placement,
        ).id
    }

    override suspend fun requireCamera(modelId: String) {
        io { repository.requireCameraTarget(modelId) }
    }

    override suspend fun warmUp(modelId: String) = io { repository.warmupLocalModelIfReady(modelId) }

    override suspend fun interpretImage(image: PreparedImageDdlInput, request: PaintRequest) = io { repository.interpretImage(image, request) }

    override suspend fun observe(request: VisionAnalysisRequest) = repository.analyzeVision(request)

    override suspend fun describe(request: CameraDescriptionRequest) = repository.writeCameraDescription(request)

    override suspend fun interpret(request: PaintRequest) = io {
        repository.interpret(
            description = request.description,
            catalogId = request.colorCatalogId,
            canvasAspect = request.canvasAspect,
            stage1ModelId = request.stage1Model,
            stage2ModelId = request.stage2Model,
            autoRepair = request.autoRepair,
            instructionLang = request.instructionLang,
            uiLang = request.uiLang,
            sketch = request.sketch,
            inputProvenance = request.inputProvenance,
            renderWild = request.renderWild,
        )
    }

    override suspend fun compose(ddl: String, request: PaintRequest): String = io {
        repository.composeFromDdl(
            description = request.description,
            ddl = ddl,
            catalogId = request.colorCatalogId,
            canvasAspect = request.canvasAspect,
            stage1ModelId = request.stage1Model,
            stage2ModelId = request.stage2Model,
            autoRepair = request.autoRepair,
            lineage = LineageDeclaration(),
            instructionLang = request.instructionLang,
            uiLang = request.uiLang,
            sketch = request.sketch,
            inputProvenance = request.inputProvenance,
            executionId = request.executionId,
            renderWild = request.renderWild,
            canvasFit = request.canvasFit,
        ).id
    }

    /** The proposal on screen is the one approved; one that changed since is refused by the core. */
    override suspend fun approve(view: PipelineView): String = io {
        val proposal = view.patchProposal ?: throw PipelineHostException("patch_proposal_required")
        repository.approvePipelinePatch(view.executionId, view.revision, proposal.proposalDigest).id
    }

    override suspend fun decline(view: PipelineView): PipelineView = io {
        val proposal = view.patchProposal ?: throw PipelineHostException("patch_proposal_required")
        repository.declinePipelinePatch(view.executionId, proposal.proposalDigest)
    }

    override suspend fun resume(executionId: String): String = io { repository.resumePipeline(executionId).id }

    override suspend fun view(executionId: String): PipelineView = io { repository.pipelineView(executionId) }

    override suspend fun savedWork(view: PipelineView): String? = io { repository.savedPerformanceOf(view)?.id }

    override suspend fun end(executionId: String): PipelineView = io { repository.endPipeline(executionId) }

    private suspend fun <T> io(block: suspend () -> T): T = withContext(Dispatchers.IO) { block() }
}
