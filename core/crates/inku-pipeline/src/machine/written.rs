//! What a run that writes its DDL directly does with each answer, from an
//! image (the image tab, 2026-10-24) or from a description that is read and
//! drawn (2026-10-25).
//!
//! Each answer is compiled as the run compiles it; lines the compiler did not
//! draw as written are given back once; the DDL is shown to the model as the
//! host draws it and asked about once more; and the DDL the run is left with
//! is committed. The two routes differ in how an answer becomes a source, how
//! the requests are written and how the commit is authorized.

use serde_json::json;

use super::{
    CommitReason, DescriptionDdlRecord, ImageDdlRecord, PipelinePhase, PipelineRenderCanvas,
    PipelineRenderOptions, PipelineSnapshot, VisibleDocument, WrittenDdlRound, WrittenDdlStop,
    message_names, proposal,
};
use crate::core_boundary::{
    SerializableClipPolicy, compile_committed, render_delivery, render_delivery_with_svg_limit,
};
use crate::description_ddl::{
    DrawnFigure, parse_composed_description_ddl_response, parse_description_ddl_edits_response,
    parse_description_ddl_response, with_composed_description_ddl_feedback,
    with_description_ddl_feedback,
};
use crate::description_laws::{
    CardGround, ThingDocument, ThingProblem, ThingSentence, build_cards_with_locks, measure,
    thing_problems,
};
use crate::image_ddl::{
    ImageDdlCheck, REVIEW_DRAWING_MEDIA_TYPE, check_image_document, image_ddl_source,
    parse_image_ddl_response, review_drawing_size, salvage_image_document_with, validate_image,
    with_image_ddl_feedback,
};
use crate::prompts::{LlmPrompt, LlmStage, PromptImage};
use crate::protocol::{PipelineEvent, ProtocolError, ProviderFailure};

pub enum ImageReviewError {
    Protocol(ProtocolError),
    Svg(inku_render::render::RenderError),
}

impl From<ProtocolError> for ImageReviewError {
    fn from(error: ProtocolError) -> Self {
        Self::Protocol(error)
    }
}

impl ImageReviewError {
    pub fn into_json(self) -> serde_json::Value {
        match self {
            Self::Protocol(error) => json!({"error": error}),
            Self::Svg(error) => inku_render::render::svg_limit_refusal(&error)
                .unwrap_or_else(|| json!({"error": ProtocolError::SemanticViolation})),
        }
    }
}

/// The effect that asks the host to draw the written DDL for the model to see.
pub(super) const DRAW_IMAGE_REVIEW: &str = "draw_image_review";

/// Why a review's answer was not used: it drew nothing.
const UNDRAWABLE: &str = "undrawable";
/// Why a review's answer was not used: the limits left out more of its
/// sentences than of the DDL the review was shown.
const OVER_LIMIT: &str = "over_limit";

/// Which run writes its DDL directly.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Written {
    Image,
    Description,
}

impl Written {
    /// The word the route's events and failures begin with.
    fn prefix(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Description => "description",
        }
    }

    /// The stage that reviews the written DDL beside its drawing.
    fn review(self) -> LlmStage {
        match self {
            Self::Image => LlmStage::ReviewImageDdl,
            Self::Description => LlmStage::ReviewDescriptionDdl,
        }
    }

    /// Whether `stage` writes the DDL (the other stage reviews it).
    fn writes(stage: LlmStage) -> bool {
        matches!(
            stage,
            LlmStage::WriteImageDdl | LlmStage::WriteDescriptionDdl
        )
    }
}

/// The parts of a run's record each answer and drawing fills.
trait WrittenRecord {
    fn rounds(&mut self) -> &mut Vec<WrittenDdlRound>;
    fn before_review(&mut self) -> &mut Option<String>;
    fn drawing(&mut self) -> &mut Option<PromptImage>;
    fn dropped(&mut self) -> &mut Vec<String>;
    fn stops(&mut self) -> &mut Vec<WrittenDdlStop>;
}

impl WrittenRecord for ImageDdlRecord {
    fn rounds(&mut self) -> &mut Vec<WrittenDdlRound> {
        &mut self.rounds
    }
    fn before_review(&mut self) -> &mut Option<String> {
        &mut self.before_review
    }
    fn drawing(&mut self) -> &mut Option<PromptImage> {
        &mut self.drawing
    }
    fn dropped(&mut self) -> &mut Vec<String> {
        &mut self.dropped
    }
    fn stops(&mut self) -> &mut Vec<WrittenDdlStop> {
        &mut self.stops
    }
}

impl WrittenRecord for DescriptionDdlRecord {
    fn rounds(&mut self) -> &mut Vec<WrittenDdlRound> {
        &mut self.rounds
    }
    fn before_review(&mut self) -> &mut Option<String> {
        &mut self.before_review
    }
    fn drawing(&mut self) -> &mut Option<PromptImage> {
        &mut self.drawing
    }
    fn dropped(&mut self) -> &mut Vec<String> {
        &mut self.dropped
    }
    fn stops(&mut self) -> &mut Vec<WrittenDdlStop> {
        &mut self.stops
    }
}

impl super::WrittenCounts {
    fn prefer_over(
        self,
        drawable: bool,
        problems: usize,
        instructions: usize,
    ) -> Option<&'static str> {
        if !drawable {
            Some(UNDRAWABLE)
        } else if self.problems < problems && self.instructions >= instructions.div_ceil(2) {
            Some("more_problems")
        } else {
            None
        }
    }
}

#[test]
fn retry_selection_requires_at_least_half_the_instructions() {
    let first = |problems, instructions| super::WrittenCounts {
        problems,
        instructions,
    };
    assert_eq!(
        first(2, 63).prefer_over(true, 15, 64),
        Some("more_problems")
    );
    assert_eq!(first(1, 1).prefer_over(true, 2, 50), None);
    assert_eq!(first(1, 25).prefer_over(true, 2, 50), Some("more_problems"));
    assert_eq!(first(1, 25).prefer_over(true, 2, 51), None);
    assert_eq!(first(1, 1).prefer_over(false, 0, 0), Some(UNDRAWABLE));
}

impl PipelineSnapshot {
    fn written(&self) -> Result<Written, ProtocolError> {
        match (&self.image_ddl, &self.description_ddl) {
            (Some(_), None) => Ok(Written::Image),
            (None, Some(_)) => Ok(Written::Description),
            _ => Err(ProtocolError::InternalInvariant),
        }
    }

    fn written_record(&mut self) -> Result<&mut dyn WrittenRecord, ProtocolError> {
        if let Some(record) = self.image_ddl.as_mut() {
            return Ok(record);
        }
        match self.description_ddl.as_mut() {
            Some(record) => Ok(record),
            None => Err(ProtocolError::InternalInvariant),
        }
    }

    /// An answer's source and the figures it names. A composed run's answer
    /// is its sentences with their things, which the run keeps.
    fn written_source(
        &mut self,
        written: Written,
        response: &str,
    ) -> Result<Option<(String, Vec<DrawnFigure>)>, ProtocolError> {
        let limits = self.config.prompt_limits;
        if written == Written::Description && self.composed().is_some() {
            let Ok((sentences, figures)) =
                parse_composed_description_ddl_response(response, self.config.language, limits)
            else {
                return Ok(None);
            };
            let ddl = sentences
                .iter()
                .map(|item| item.text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let source = self.description_ddl_source(&ddl)?;
            self.composition_mut()?.known.extend(sentences);
            return Ok(Some((source, figures)));
        }
        Ok(match written {
            Written::Image => parse_image_ddl_response(response, limits)
                .ok()
                .map(|ddl| {
                    self.image_canvas().map(|canvas| {
                        (
                            image_ddl_source(&ddl, canvas, self.config.language),
                            Vec::new(),
                        )
                    })
                })
                .transpose()?,
            Written::Description => match self.edits_base() {
                Some(rejected) => parse_description_ddl_edits_response(
                    response,
                    &rejected,
                    self.config.language,
                    limits,
                ),
                None => parse_description_ddl_response(response, limits),
            }
            .ok()
            .map(|(ddl, figures)| {
                self.description_ddl_source(&ddl)
                    .map(|source| (source, figures))
            })
            .transpose()?,
        })
    }

    /// The rejected DDL a request asked again numbered for an answer of the
    /// lines to change (the line keeping of 2026-12-08), when the request in
    /// flight is one: its answer is applied to that DDL, the texts of its
    /// numbered lines joined by line breaks. A request asked again before,
    /// or for the whole DDL, has none.
    fn edits_base(&self) -> Option<String> {
        let message = self.action.as_ref()?.payload["prompt"]["message"].as_str()?;
        let message: serde_json::Value = serde_json::from_str(message).ok()?;
        let lines = message.get("compiler_feedback")?.get("rejected_lines")?;
        lines
            .as_array()?
            .iter()
            .map(|line| line["text"].as_str())
            .collect::<Option<Vec<_>>>()
            .map(|texts| texts.join("\n"))
    }

    /// A composed run's committed source with a title before each thing's
    /// sentences (DDL 27). The run reaches its commit without titles, so its
    /// requests and records read the sentences as they were written. A source
    /// the titles would carry past the source limit is committed without them,
    /// as one the ratio declaration would.
    fn with_thing_titles(
        &self,
        document: VisibleDocument,
        owners: &[u64],
    ) -> Result<VisibleDocument, ProtocolError> {
        let Some(answer) = self
            .composed()
            .and_then(|composition| composition.answer.as_ref())
        else {
            return Ok(document);
        };
        let source = crate::description_composition::titled_composed_source(
            &document.source,
            owners,
            &answer.things,
            self.config.language,
        );
        if source == document.source || source.len() > self.config.prompt_limits.max_source_bytes {
            return Ok(document);
        }
        let wire = VisibleDocument { source, ..document };
        Ok(VisibleDocument::from_document(&wire.document()?))
    }

    /// A composed source's ratio sentence and its other sentences, each with
    /// the thing the answers that wrote it said it draws.
    fn thing_sentences(&self, source: &str) -> (String, Vec<ThingSentence>) {
        let mut lines = source.lines();
        let head = lines.next().unwrap_or_default().to_owned();
        let sentences = lines
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(|line| ThingSentence {
                thing: self
                    .composed()
                    .map_or(0, |composition| composition.thing_of(line)),
                text: line.to_owned(),
            })
            .collect();
        (head, sentences)
    }

    /// The canvas in units of its short side.
    fn paper_units(&self) -> Result<[f64; 2], ProtocolError> {
        let ratio = self.paper_ratio()?;
        let short = f64::from(ratio.width_units.min(ratio.height_units));
        Ok([
            f64::from(ratio.width_units) / short,
            f64::from(ratio.height_units) / short,
        ])
    }

    /// What a composed run's writing answer is asked again about: the things
    /// far from their laws, the things no sentence draws, and the cards'
    /// things written in too many sentences. None for any other answer.
    fn thing_problems_of(
        &self,
        stage: LlmStage,
        candidate: &VisibleDocument,
    ) -> Result<Vec<ThingProblem>, ProtocolError> {
        let Some(composition) = self.composed() else {
            return Ok(Vec::new());
        };
        if stage != LlmStage::WriteDescriptionDdl {
            return Ok(Vec::new());
        }
        let answer = composition
            .answer
            .as_ref()
            .ok_or(ProtocolError::InternalInvariant)?;
        let (_, sentences) = self.thing_sentences(&candidate.source);
        let mut doc = ThingDocument::new_with_locks(
            &sentences,
            self.config.language,
            self.paper_units()?,
            &self.config.definitions,
            crate::description_laws::locks_of_with_identities(
                &self.config.definitions,
                self.identities.of(&self.config.definitions),
            ),
        );
        if let Some(result) = self.compile_for_run(candidate) {
            doc.resolved_rows(&candidate.source, &result);
        }
        let records = measure(&mut doc.clone(), answer, true);
        Ok(thing_problems(&doc, &records, answer, self.config.language))
    }

    /// Preserve the previous writer when review leaves a phrase's position unchanged.
    fn record_writing(
        &mut self,
        document: &VisibleDocument,
        stage: LlmStage,
    ) -> Result<(), ProtocolError> {
        let doc = document.document()?;
        let set = inku_ddl::placement_record::PlacementRecord::resolve(
            &doc,
            self.placement_record.as_ref(),
            None,
        );
        let mut rows = vec![];
        for (p, m) in set.phrases.iter().zip(&set.matches) {
            if p.quotes.is_none() || p.numbers.is_empty() {
                continue;
            }
            let mut row = json!({"kind":p.kind,"words":p.words,"numbers":p.numbers,"sentence":p.sentence,"by":"placer","stage":if stage==LlmStage::WriteDescriptionDdl{"write"}else{"review"}});
            if let Some(reader) = &self.config.placement_reader {
                row["reader"] = json!(reader);
            }
            if stage == LlmStage::ReviewDescriptionDdl
                && matches!(m.state, "placed" | "words_changed")
                && let Some(j) = m.index
            {
                row = set.record["placements"][j].clone();
                row["sentence"] = json!(p.sentence);
                row["words"] = json!(p.words);
            }
            rows.push(row);
        }
        self.placement_record = (!rows.is_empty())
            .then(|| json!({"schema":inku_ddl::placement_record::SCHEMA,"placements":rows}));
        Ok(())
    }

    fn composed_description_document(
        &mut self,
        document: VisibleDocument,
        stage: LlmStage,
    ) -> Result<VisibleDocument, ProtocolError> {
        self.record_writing(&document, stage)?;
        let Some(composition) = self.composed() else {
            return Ok(document);
        };
        let answer = composition
            .answer
            .clone()
            .ok_or(ProtocolError::InternalInvariant)?;
        let language = self.config.language;
        let units = self.paper_units()?;
        let (head, sentences) = self.thing_sentences(&document.source);
        let joined = |sentences: &[ThingSentence]| {
            std::iter::once(head.as_str())
                .chain(sentences.iter().map(|item| item.text.as_str()))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let compilations = std::cell::RefCell::new(std::collections::BTreeMap::new());
        let ensure_compiled = |source: &str| {
            if !compilations.borrow().contains_key(source) {
                let compiled = self
                    .new_document(source.to_owned())
                    .ok()
                    .and_then(|candidate| self.compile_for_run(&candidate));
                compilations
                    .borrow_mut()
                    .insert(source.to_owned(), compiled);
            }
        };
        let mut problem_checks = std::collections::BTreeMap::new();
        let mut problems_of = |source: String| -> Option<(bool, usize)> {
            if let Some(result) = problem_checks.get(&source) {
                return *result;
            }
            ensure_compiled(&source);
            let result = self
                .new_document(source.clone())
                .ok()
                .and_then(|candidate| {
                    let document = candidate.document().ok()?;
                    let compilations = compilations.borrow();
                    let compiled = compilations.get(&source)?.as_ref()?;
                    let check = crate::image_ddl::check_image_document_with_compilation(
                        &document,
                        &self.config.definitions,
                        &self.config.compiler,
                        compiled,
                    )
                    .ok()?;
                    Some((check.drawable, check.problems.len()))
                });
            problem_checks.insert(source, result);
            result
        };
        let resolved = |mut doc: ThingDocument, lines: &[ThingSentence]| {
            let src = joined(lines);
            ensure_compiled(&src);
            if let Some(Some(result)) = compilations.borrow().get(&src) {
                doc.resolved_rows(&src, result);
            }
            doc
        };
        let doc = resolved(
            ThingDocument::new_with_locks(
                &sentences,
                language,
                units,
                &self.config.definitions,
                crate::description_laws::locks_of_with_identities(
                    &self.config.definitions,
                    self.identities.of(&self.config.definitions),
                ),
            ),
            &sentences,
        );
        let written = measure(&mut doc.clone(), &answer, false);
        let mut fitted = doc.clone();
        let fit = measure(&mut fitted, &answer, true);
        let base = problems_of(joined(&sentences));
        let writers = fitted.writers.clone();
        let fitted = fitted.sentences();
        let fitted_lines = fitted.clone();
        let (fit_kept, mut current) = if fitted == sentences {
            (
                base.is_some_and(|(drawable, _)| drawable),
                sentences.clone(),
            )
        } else {
            match (base, problems_of(joined(&fitted))) {
                (Some((_, before)), Some((true, after))) if after <= before => (true, fitted),
                _ => (false, sentences.clone()),
            }
        };
        let ground = CardGround {
            palette: self.config.compiler.host.palette(),
            canvas_format_id: self.config.compiler.host.canvas_format_id(),
            limits: crate::laws::ScoreLimits::of(&self.config.compiler),
        };
        let compile = |source: &str| {
            ensure_compiled(source);
            compilations
                .borrow()
                .get(source)?
                .as_ref()?
                .score()
                .cloned()
        };
        let card_locks = crate::description_laws::locks_of_with_identities(
            &self.config.definitions,
            self.identities.of(&self.config.definitions),
        );
        let (carded, mut cards) = build_cards_with_locks(
            &current,
            &head,
            &answer,
            &ground,
            language,
            &self.config.definitions,
            card_locks.as_deref(),
            &compile,
            if stage == LlmStage::ReviewDescriptionDdl {
                &composition.cards
            } else {
                &[]
            },
        );
        if cards.iter().any(|card| card.built) {
            let before = problems_of(joined(&current));
            match (before, problems_of(joined(&carded))) {
                (Some((_, before)), Some((true, after))) if after <= before => current = carded,
                _ => {
                    for card in cards.iter_mut().filter(|card| card.built) {
                        card.built = false;
                        "compile".clone_into(&mut card.reason);
                    }
                }
            }
        }
        let after = crate::description_laws::measure_after_cards(
            &mut resolved(
                ThingDocument::new_with_locks(
                    &current,
                    language,
                    units,
                    &self.config.definitions,
                    crate::description_laws::locks_of_with_identities(
                        &self.config.definitions,
                        self.identities.of(&self.config.definitions),
                    ),
                ),
                &current,
            ),
            &answer,
            &cards,
        );
        let source = joined(&current);
        record_law_writers(
            self.placement_record.as_mut(),
            fit_kept,
            &writers,
            &sentences,
            &fitted_lines,
            &current,
            language,
            &self.config.definitions,
        );
        if cards.iter().any(|card| card.built) && self.placement_record.is_some() {
            let mut rows = Vec::new();
            for (i, line) in current.iter().enumerate() {
                let Some(doc) = crate::description_laws::locked_document(
                    &line.text,
                    language,
                    &self.config.definitions,
                ) else {
                    continue;
                };
                let set = inku_ddl::placement_record::PlacementRecord::resolve(
                    &doc,
                    self.placement_record.as_ref(),
                    None,
                );
                for (p, m) in set.phrases.iter().zip(&set.matches) {
                    if p.quotes.is_none() || p.numbers.is_empty() {
                        continue;
                    }
                    let prior = m.index.map(|j| &set.record["placements"][j]);
                    if let Some(card) = cards
                        .iter()
                        .find(|card| card.built && card.things.contains(&line.thing))
                        && (current.iter().filter(|s| s.thing == line.thing).count()
                            > card.motif.iter().filter(|s| s.thing == line.thing).count()
                            || !matches!(m.state, "placed"))
                    {
                        rows.push(json!({"kind":p.kind,"words":p.words,"numbers":p.numbers,"sentence":p.sentence,"by":"law","law":card.law,"goal":p.numbers,"layer":i,"thing":line.thing}));
                    } else if let Some(old) = prior {
                        let mut row = old.clone();
                        row["sentence"] = json!(p.sentence);
                        rows.push(row);
                    }
                }
            }
            if let Some(record) = &mut self.placement_record {
                record["placements"] = json!(rows);
            }
        }
        let composition = self.composition_mut()?;
        composition.measures.push(super::CompositionMeasures {
            stage,
            written,
            fit,
            fit_kept,
            after,
        });
        composition.cards = cards;
        composition.known.extend(current.iter().cloned());
        if stage == LlmStage::WriteDescriptionDdl {
            composition.drawn = current;
        }
        self.new_document(source)
    }

    /// Read a DDL written or reviewed. Lines the compiler did not draw are
    /// given back once; then the DDL is kept, or, when it draws nothing, the
    /// drawable DDL kept before it.
    pub(super) fn written_ddl_response(
        &mut self,
        stage: LlmStage,
        response: &str,
        spent_ms: u64,
        total: u64,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let written = self.written()?;
        let known_before = self.composed().map(|record| record.known.len());
        let Some((source, figures)) = self.written_source(written, response)? else {
            return self.failure(ProviderFailure::SchemaViolation, spent_ms, events);
        };
        let Ok(mut candidate) = self.new_document(source) else {
            return self.failure(ProviderFailure::SchemaViolation, spent_ms, events);
        };
        let Ok(mut check) = self.check_written(&candidate) else {
            return self.failure(ProviderFailure::SemanticViolation, spent_ms, events);
        };
        if let Some(source) = check.without_pen_dense(&candidate.source, self.config.language)
            && let Ok(edited) = self.new_document(source)
            && let Ok(after) = self.check_written(&edited)
            && check.accepts_pen_edit(&candidate.source, &after)
        {
            // A plugin may choose another form (and mark count) from the
            // revised source. Keep the original thing numbers by line.
            if let Some(composition) = self.composed() {
                let changed = candidate
                    .source
                    .lines()
                    .zip(edited.source.lines())
                    .filter(|(before, after)| before != after)
                    .map(|(before, after)| ThingSentence {
                        thing: composition.thing_of(before.trim()),
                        text: after.trim().to_owned(),
                    })
                    .collect::<Vec<_>>();
                self.composition_mut()?.known.extend(changed);
            }
            candidate = edited;
            check = after;
        }
        if written == Written::Description {
            for line in candidate.source.lines() {
                if inku_ddl::numeric_range::placement_phrase::phrases(line, self.config.language)
                    .any(|p| line[p.body.start_byte..p.body.end_byte].trim().is_empty())
                {
                    check.problems.push(crate::image_ddl::ImageDdlProblem {
                        line: line.to_owned(),
                        kind: "placement_unplaced".into(),
                        hint: None,
                    });
                }
            }
        }
        self.mark_focal_lines(&mut check);
        let things = self.thing_problems_of(stage, &candidate)?;
        let action = self.action.as_ref().ok_or(ProtocolError::InvalidState)?;
        let asked_again = message_names(&action.payload, "compiler_feedback");
        let prompt: LlmPrompt = serde_json::from_value(action.payload["prompt"].clone())
            .map_err(|_| ProtocolError::InternalInvariant)?;
        self.written_record()?.rounds().push(WrittenDdlRound {
            stage,
            prompt_id: prompt.prompt_id.clone(),
            prompt_digest: prompt.prompt_digest.clone(),
            asked_again,
            problems: check.problems.len(),
            instructions: check.instructions,
            figures,
        });
        if (!check.problems.is_empty() || !things.is_empty())
            && !asked_again
            && self.ask_written_again(stage, prompt, &candidate, &check, &things, total, events)?
        {
            return Ok(());
        }
        self.action = None;
        let usable = self.select_written_document(
            stage,
            candidate,
            &check,
            things.len(),
            known_before,
            asked_again,
        )?;
        let prefix = written.prefix();
        if Written::writes(stage) {
            match usable.or_else(|| self.image_fallback.take()) {
                Some(document) => self.after_written(written, document, events),
                // Nothing draws even after asking again: the run stops rather
                // than save an empty work.
                None => {
                    self.phase = PipelinePhase::Failed {
                        reason: format!("{prefix}_ddl_undrawable"),
                    };
                    self.event(
                        events,
                        "failed",
                        json!({"stage": stage, "reason": ProviderFailure::SemanticViolation, "detail": "undrawable"}),
                    )
                }
            }
        } else {
            if let Some(reviewed) = &usable
                && let Some(shown) = self.shown_before_review_if_it_loses_less(reviewed)?
            {
                self.record_stop(stage, asked_again, OVER_LIMIT)?;
                self.event(
                    events,
                    &format!("{prefix}_review_fallback"),
                    json!({"stage": stage, "reason": OVER_LIMIT}),
                )?;
                self.image_fallback = None;
                return self.commit_written(written, shown, false, events);
            }
            let reviewer_arranged = usable.is_some() && self.review_owns_pattern();
            let document = match usable {
                Some(document) => self.composed_description_document(document, stage)?,
                None => {
                    self.record_stop(stage, asked_again, UNDRAWABLE)?;
                    self.event(
                        events,
                        &format!("{prefix}_review_fallback"),
                        json!({"stage": stage, "reason": "undrawable"}),
                    )?;
                    self.image_fallback
                        .take()
                        .ok_or(ProtocolError::InternalInvariant)?
                }
            };
            self.commit_written(written, document, reviewer_arranged, events)
        }
    }

    /// Say which of the lines left out for a limit draws the focal thing, as
    /// the composition reading named it. Only a composed run has one.
    fn mark_focal_lines(&self, check: &mut ImageDdlCheck) {
        let Some(composition) = self.composed() else {
            return;
        };
        let Some(answer) = composition.answer.as_ref() else {
            return;
        };
        for problem in &mut check.problems {
            if let Some(hint) = &mut problem.hint {
                let thing = composition.thing_of(&problem.line);
                if answer
                    .things
                    .iter()
                    .any(|item| item.thing == thing && item.role == "focal")
                {
                    hint.push_str(match self.config.language {
                        inku_ddl::ResolvedInstructionLanguage::Ja => "（主役）",
                        inku_ddl::ResolvedInstructionLanguage::En => " (focal)",
                    });
                }
            }
        }
    }

    /// The DDL the review was shown, when the limits leave out fewer of its
    /// sentences than of the reviewed DDL.
    fn shown_before_review_if_it_loses_less(
        &mut self,
        reviewed: &VisibleDocument,
    ) -> Result<Option<VisibleDocument>, ProtocolError> {
        let lost = self.check_written(reviewed)?.over_limit;
        if lost == 0 {
            return Ok(None);
        }
        let Some(source) = self.written_record()?.before_review().clone() else {
            return Ok(None);
        };
        let shown = self.new_document(source)?;
        Ok((self.check_written(&shown)?.over_limit < lost).then_some(shown))
    }

    // Keep both rounds for diagnostics, but only repair the selected answer.
    pub(super) fn select_written_document(
        &mut self,
        stage: LlmStage,
        mut candidate: VisibleDocument,
        check: &ImageDdlCheck,
        thing_problems: usize,
        known_before: Option<usize>,
        asked_again: bool,
    ) -> Result<Option<VisibleDocument>, ProtocolError> {
        let reason = self
            .written_counts
            .take()
            .filter(|_| asked_again)
            .and_then(|first| {
                first.prefer_over(
                    check.drawable,
                    check.problems.len() + thing_problems,
                    check.instructions,
                )
            });
        if let Some(reason) = reason {
            candidate = self
                .image_fallback
                .take()
                .ok_or(ProtocolError::InvalidState)?;
            if let Some(len) = known_before {
                self.composition_mut()?.known.truncate(len);
            }
            self.record_stop(stage, true, reason)?;
        }
        if self.written()? == Written::Description
            && let Some(cleared) = inku_ddl::numeric_range::placement_phrase::clear_overlong_paths(
                &candidate.source,
                self.config.language,
            )
        {
            let empty = self.new_document(cleared)?;
            let after = self.check_written(&empty)?;
            return Ok(self
                .usable_written_document(&empty, &after)?
                .or_else(|| reason.map(|_| candidate)));
        }
        if reason.is_some() {
            return Ok(Some(candidate));
        }
        self.usable_written_document(&candidate, check)
    }

    fn check_written(&self, candidate: &VisibleDocument) -> Result<ImageDdlCheck, ProtocolError> {
        check_image_document(
            &candidate.document()?,
            &self.config.definitions,
            &self.config.compiler,
        )
        .map_err(|_| ProtocolError::SemanticViolation)
    }

    /// Ask once more with the lines the compiler did not draw (and in a
    /// composed run, the things the tool measured), within the stage's
    /// budget. A drawable candidate is kept for a failed answer.
    #[allow(clippy::too_many_arguments)]
    fn ask_written_again(
        &mut self,
        stage: LlmStage,
        prompt: LlmPrompt,
        candidate: &VisibleDocument,
        check: &ImageDdlCheck,
        things: &[ThingProblem],
        total: u64,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<bool, ProtocolError> {
        let written = self.written()?;
        let attempt = self
            .action
            .as_ref()
            .ok_or(ProtocolError::InvalidState)?
            .identity
            .attempt;
        let Some(next) = self
            .retry_policy(stage)
            .next_budgeted_attempt(attempt, total)
        else {
            return Ok(false);
        };
        let limits = self.config.prompt_limits;
        let again = match written {
            Written::Image => {
                with_image_ddl_feedback(prompt, &candidate.source, &check.problems, limits)
            }
            Written::Description => {
                let read = self
                    .description_ddl
                    .as_ref()
                    .is_some_and(|record| record.reading.is_some());
                if self.composed().is_some() {
                    with_composed_description_ddl_feedback(
                        prompt,
                        &candidate.source,
                        &check.problems,
                        check.unread(),
                        things,
                        read,
                        limits,
                    )
                } else {
                    // The lines behind the named ones are found by compiling
                    // the candidate without them as the candidate was
                    // compiled (I-775).
                    let recheck = |source: &str| {
                        let document = self.new_document(source.to_owned()).ok()?;
                        self.check_written(&document).ok()
                    };
                    with_description_ddl_feedback(
                        prompt,
                        &candidate.source,
                        &check.problems,
                        check.unread(),
                        check.lines(),
                        read,
                        limits,
                        Some(&recheck),
                    )
                }
            }
        };
        let Ok(again) = again else {
            return Ok(false);
        };
        if check.drawable {
            self.image_fallback = Some(candidate.clone());
            self.written_counts = Some(super::WrittenCounts {
                problems: check.problems.len() + things.len(),
                instructions: check.instructions,
            });
        } else if !Written::writes(stage) {
            self.record_stop(stage, false, UNDRAWABLE)?;
        }
        self.reissue(stage, again, None, total, next, events)?;
        self.event(
            events,
            "retry_scheduled",
            json!({
                "identity": self.action.as_ref().unwrap().identity,
                "failure": ProviderFailure::SemanticViolation,
                "detail": format!("{}_ddl_problems", written.prefix()),
                "problems": check.problems.len() + things.len(),
            }),
        )?;
        Ok(true)
    }

    /// The candidate when it draws; else the candidate without the lines
    /// that each alone stop the whole work, when what is left draws.
    fn usable_written_document(
        &mut self,
        candidate: &VisibleDocument,
        check: &ImageDdlCheck,
    ) -> Result<Option<VisibleDocument>, ProtocolError> {
        if check.drawable {
            return Ok(Some(candidate.clone()));
        }
        let Ok(Some((salvaged, dropped))) = salvage_image_document_with(
            &candidate.document()?,
            &self.config.definitions,
            &self.config.compiler,
            check.stopping.as_deref(),
        ) else {
            return Ok(None);
        };
        self.written_record()?.dropped().extend(dropped);
        Ok(Some(VisibleDocument::from_document(&salvaged)))
    }

    /// Show the written DDL's drawing to the model when the run reviews, else
    /// commit it.
    fn after_written(
        &mut self,
        written: Written,
        document: VisibleDocument,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let document = match written {
            Written::Image => document,
            Written::Description => {
                self.composed_description_document(document, LlmStage::WriteDescriptionDdl)?
            }
        };
        let review = match written {
            Written::Image => self.config.image.is_some_and(|config| config.review),
            Written::Description => self
                .config
                .description_ddl
                .is_some_and(|config| config.review),
        };
        let size = review_drawing_size(self.config.compiler.host.canvas_format_id());
        let Some((width, height)) = size.filter(|_| review) else {
            return self.commit_written(written, document, false, events);
        };
        *self.written_record()?.before_review() = Some(document.source.clone());
        self.written_counts = None;
        self.image_fallback = Some(document.clone());
        self.phase = PipelinePhase::AwaitingImageReviewDrawing;
        self.delivery = None;
        let payload = json!({
            "document": document,
            "canvas_format_id": self.config.compiler.host.canvas_format_id(),
            "width": width,
            "height": height,
        });
        self.issue(DRAW_IMAGE_REVIEW, payload, 0, events)
    }

    /// The host's drawing of the written DDL: ask for the review with it.
    pub(super) fn review_drawn(
        &mut self,
        drawing: PromptImage,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        if !matches!(self.phase, PipelinePhase::AwaitingImageReviewDrawing) {
            return Err(ProtocolError::StaleResult);
        }
        let action = self.action.as_ref().ok_or(ProtocolError::StaleResult)?;
        let size = (
            action.payload["width"].as_u64(),
            action.payload["height"].as_u64(),
        );
        if validate_image(&drawing).is_err()
            || drawing.media_type != REVIEW_DRAWING_MEDIA_TYPE
            || size
                != (
                    Some(u64::from(drawing.width)),
                    Some(u64::from(drawing.height)),
                )
        {
            return Err(ProtocolError::SchemaViolation);
        }
        let document = self
            .image_fallback
            .clone()
            .ok_or(ProtocolError::InternalInvariant)?;
        self.action = None;
        *self.written_record()?.drawing() = Some(drawing.clone());
        let written = self.written()?;
        let prompt = match written {
            Written::Image => self.image_prompt(Some((&drawing, &document.source))),
            Written::Description => self.description_ddl_prompt(Some((&drawing, &document.source))),
        };
        match prompt {
            Ok(prompt) => self.begin_llm(prompt, None, Vec::new(), events),
            Err(_) => {
                self.event(
                    events,
                    &format!("{}_review_skipped", written.prefix()),
                    json!({"reason": "prompt"}),
                )?;
                self.record_stop(written.review(), false, "prompt")?;
                self.image_fallback = None;
                self.commit_written(written, document, false, events)
            }
        }
    }

    /// The host could not draw the written DDL: commit it without a review.
    pub(super) fn review_undrawn(
        &mut self,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        if !matches!(self.phase, PipelinePhase::AwaitingImageReviewDrawing) {
            return Err(ProtocolError::StaleResult);
        }
        self.action = None;
        let document = self
            .image_fallback
            .take()
            .ok_or(ProtocolError::InternalInvariant)?;
        let written = self.written()?;
        self.event(
            events,
            &format!("{}_review_skipped", written.prefix()),
            json!({"reason": "undrawn"}),
        )?;
        self.record_stop(written.review(), false, "undrawn")?;
        self.commit_written(written, document, false, events)
    }

    /// A writing or review stage whose attempts are spent: the kept DDL, or,
    /// when nothing was written, a failed run.
    pub(super) fn written_stage_failed(
        &mut self,
        stage: LlmStage,
        failure: ProviderFailure,
        detail: Option<&str>,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        let written = self.written()?;
        let prefix = written.prefix();
        let mut payload = json!({"stage": stage, "reason": failure});
        if let Some(detail) = detail {
            payload["detail"] = json!(detail);
        }
        let reason = match detail {
            Some(detail) => detail.to_owned(),
            None => json!(failure).as_str().unwrap_or_default().to_owned(),
        };
        // A stage that has answered once was asked again.
        let asked_again = self
            .written_record()?
            .rounds()
            .iter()
            .any(|round| round.stage == stage);
        self.record_stop(stage, asked_again, &reason)?;
        if Written::writes(stage) {
            match self.image_fallback.take() {
                Some(document) => {
                    self.event(events, &format!("{prefix}_ddl_fallback"), payload)?;
                    self.after_written(written, document, events)
                }
                None => {
                    self.phase = PipelinePhase::Failed {
                        reason: format!("{prefix}_ddl_failed"),
                    };
                    self.event(events, "failed", payload)
                }
            }
        } else {
            let document = self
                .image_fallback
                .take()
                .ok_or(ProtocolError::InternalInvariant)?;
            self.event(events, &format!("{prefix}_review_fallback"), payload)?;
            // Only a drawable first review replaces the already assembled
            // writing fallback and leaves counts for the second answer.
            let reviewer_arranged = self.written_counts.is_some() && self.review_owns_pattern();
            let document = if written == Written::Description
                && self.written_counts.is_some()
                && self.composed().is_some()
            {
                self.composed_description_document(document, stage)?
            } else {
                document
            };
            self.commit_written(written, document, reviewer_arranged, events)
        }
    }

    /// Keep in the work's record why a request brought no answer to use.
    fn record_stop(
        &mut self,
        stage: LlmStage,
        asked_again: bool,
        reason: &str,
    ) -> Result<(), ProtocolError> {
        self.written_record()?.stops().push(WrittenDdlStop {
            stage,
            asked_again,
            reason: reason.to_owned(),
        });
        Ok(())
    }

    // A previously refused card is handed to the reviewer. Even an identical
    // sentence in a selected review is then the reviewer's own arrangement.
    fn review_owns_pattern(&self) -> bool {
        self.composed().is_some_and(|c| {
            c.cards
                .iter()
                .any(|card| card.law == "C2" && card.unarranged())
        })
    }

    fn without_unused_pattern(
        &mut self,
        document: VisibleDocument,
    ) -> Result<VisibleDocument, ProtocolError> {
        let Some(composition) = self.composed() else {
            return Ok(document);
        };
        let Some(index) = composition
            .cards
            .iter()
            .position(|c| c.law == "C2" && c.unarranged())
        else {
            return Ok(document);
        };
        let (head, mut lines) = self.thing_sentences(&document.source);
        let language = self.config.language;
        let Some(i) =
            composition.cards[index].unused_unit(&lines, language, &self.config.definitions)
        else {
            return Ok(document);
        };
        lines.remove(i);
        let source = std::iter::once(head.as_str())
            .chain(lines.iter().map(|s| s.text.as_str()))
            .collect::<Vec<_>>()
            .join("\n");
        let Ok(candidate) = self.new_document(source) else {
            return Ok(document);
        };
        let Some(compiled) = self.compile_for_run(&candidate) else {
            return Ok(document);
        };
        if compiled.score().is_none_or(|s| s.instructions.is_empty()) {
            return Ok(document);
        }
        let mut doc = ThingDocument::new_with_definitions(
            &lines,
            language,
            self.paper_units()?,
            &self.config.definitions,
        );
        doc.resolved_rows(&candidate.source, &compiled);
        let c = self.composition_mut()?;
        c.cards[index].unit_removed = true;
        if let (Some(answer), Some(last)) = (&c.answer, c.measures.last_mut()) {
            last.after = crate::description_laws::measure_after_cards(&mut doc, answer, &c.cards);
        }
        c.drawn = lines;
        Ok(candidate)
    }

    /// Commit the DDL a run is left with; a composed description's work
    /// chooses its colors first when the run does.
    fn commit_written(
        &mut self,
        written: Written,
        document: VisibleDocument,
        reviewer_arranged: bool,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        self.image_fallback = None;
        self.written_counts = None;
        let document = if written == Written::Description && !reviewer_arranged {
            self.without_unused_pattern(document)?
        } else {
            document
        };
        if written == Written::Description && self.colors_before_commit() {
            return self.begin_description_colors(document, events);
        }
        self.commit_written_document(written, document, events)
    }

    /// Commit a written DDL: an image's as a DDL edit, a description's as a
    /// description's work, whose description stays the work's own and can be
    /// drawn again.
    pub(super) fn commit_written_document(
        &mut self,
        written: Written,
        mut document: VisibleDocument,
        events: &mut Vec<PipelineEvent>,
    ) -> Result<(), ProtocolError> {
        if written == Written::Description && self.composed().is_some() {
            let (_, sentences) = self.thing_sentences(&document.source);
            let things = sentences.iter().map(|item| item.thing).collect::<Vec<_>>();
            document = self.with_thing_titles(document, &things)?;
            self.composition_mut()?.things = things;
        }
        let revision = self.authority.revision();
        let (outcome, reason) = match written {
            Written::Image => (
                self.authority
                    .propose_committed_user_ddl_mutation(revision, true),
                CommitReason::ImageDdl,
            ),
            Written::Description => (
                self.authority.propose_stage1_result_commit(revision),
                CommitReason::DescriptionDdl,
            ),
        };
        let next = proposal(outcome)?.ok_or(ProtocolError::InternalInvariant)?;
        self.commit_document(document, next, reason, events)
    }

    /// The SVG a host makes the `draw_image_review` PNG from: the action's DDL
    /// compiled as the run compiles it, and drawn with the host's render
    /// options on the run's paper at the drawing's size. The host gives the
    /// options it draws the work with (its colour map for the run's catalog,
    /// its render seed); the canvas is set here.
    pub fn image_review_svg(
        &self,
        mut options: PipelineRenderOptions,
        clip: SerializableClipPolicy,
        max_svg_bytes: Option<usize>,
    ) -> Result<String, ImageReviewError> {
        self.validate()?;
        let (PipelinePhase::AwaitingImageReviewDrawing, Some(action)) = (&self.phase, &self.action)
        else {
            return Err(ProtocolError::InvalidState.into());
        };
        let document: VisibleDocument = serde_json::from_value(action.payload["document"].clone())
            .map_err(|_| ProtocolError::InternalInvariant)?;
        let (Some(width), Some(height)) = (
            action.payload["width"].as_f64(),
            action.payload["height"].as_f64(),
        ) else {
            return Err(ProtocolError::InternalInvariant.into());
        };
        let delivery = compile_committed(
            document.document()?,
            &self.config.definitions,
            &self.config.compiler,
        )
        .map_err(|_| ProtocolError::SemanticViolation)?;
        options.canvas = PipelineRenderCanvas { width, height };
        options.canvas_aspect_id = self.config.compiler.host.canvas_format_id().to_owned();
        let compiler = &self.config.compiler;
        let result = match max_svg_bytes {
            Some(maximum) => {
                render_delivery_with_svg_limit(&delivery, options.into(), compiler, clip, maximum)
            }
            None => render_delivery(&delivery, options.into(), compiler, clip),
        };
        let result = match max_svg_bytes {
            Some(limit) => crate::core_boundary::finish_limited_render(result, limit),
            None => result,
        };
        result
            .map(|output| output.svg)
            .map_err(|error| match error {
                crate::core_boundary::BoundaryError::Render(
                    error @ inku_render::render::RenderError::SvgOutputTooLarge { .. },
                ) => ImageReviewError::Svg(error),
                _ => ImageReviewError::Protocol(ProtocolError::SemanticViolation),
            })
    }
}

#[allow(clippy::too_many_arguments)]
fn record_law_writers(
    record: Option<&mut serde_json::Value>,
    fit_kept: bool,
    writers: &std::collections::BTreeMap<usize, (String, u64)>,
    sentences: &[ThingSentence],
    fitted_lines: &[ThingSentence],
    current: &[ThingSentence],
    language: inku_ddl::ResolvedInstructionLanguage,
    definitions: &[inku_ddl::MacroDefinition],
) {
    if fit_kept
        && !writers.is_empty()
        && let Some(record) = record
    {
        let mut slot = 0;
        for (i, item) in sentences.iter().enumerate() {
            for phrase in inku_ddl::numeric_range::placement_phrase::phrases(&item.text, language)
                .filter(|p| p.body.start_byte != p.body.end_byte)
            {
                if !phrase.angle
                    && let Some((law, thing)) = writers.get(&i)
                    && let Some(new) = current
                        .iter()
                        .find(|line| line.thing == item.thing && line.text == fitted_lines[i].text)
                    && let Some(doc) =
                        crate::description_laws::locked_document(&new.text, language, definitions)
                    && let Some(p) = inku_ddl::placement_record::written(&doc)
                        .iter()
                        .find(|p| p.kind != "angle")
                    && let Some(row) = record["placements"].get_mut(slot)
                {
                    *row = json!({"kind":p.kind,"words":p.words,"numbers":p.numbers,"sentence":p.sentence,"by":"law","law":law,"thing":thing});
                }
                slot += 1;
            }
        }
    }
}

#[test]
fn placement_discarded_fit_never_takes_credit() {
    let input = [ThingSentence {
        thing: 1,
        text: "「左」（横0.4、縦0.4）に、赤い円を1個置く。".into(),
    }];
    let fitted = [ThingSentence {
        thing: 1,
        text: input[0].text.replace("0.4", "0.381966"),
    }];
    let mut record =
        json!({"placements":[{"by":"placer","stage":"write","numbers":["0.4","0.4"]}]});
    let old = record.clone();
    for kept in [false, true] {
        record_law_writers(
            Some(&mut record),
            kept,
            &[(0, ("B1".into(), 1))].into(),
            &input,
            &fitted,
            &fitted,
            inku_ddl::ResolvedInstructionLanguage::Ja,
            &[],
        );
        if kept {
            assert_eq!(record["placements"][0]["by"], "law");
        } else {
            assert_eq!(record, old);
        }
    }
}
