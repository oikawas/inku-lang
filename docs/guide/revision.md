# Refinement, in detail

This continues "Editing and derivation history" in [README.md](../../README.md). The Work Editing menu, the retired
ways, and the handling of lineage and editions are collected here.

## Work Editing menu

From any saved work, you can derive the next generation through Work Editing actions organized into three groups (plus replaying the saved Score). Actions that do not call an LLM derive candidates quickly and deterministically from the settled instructions or Score.

| Group | Action | LLM | What it does |
|---|---|---|---|
| **Look and materials** | Different color catalog | — | Compares candidates across other color catalogs |
| **Look and materials** | Change color arrangement | — | Swaps the color assignment within the current catalog |
| **Look and materials** | Change ground | — | Replaces the ground among the 7 grounds (washi, canvas, etc.) |
| **Look and materials** | Change touch | — | Replaces touches among the 11 touches |
| **Composition and canvas** | Change composition | — | Re-chooses numeric placement ranges in the instructions (`principled` / `chance`) |
| **Composition and canvas** | Move a chunk | — | Moves a chunk in the instructions to another placement |
| **Composition and canvas** | Fit to another aspect ratio | — | Fits the work into another paper ratio while preserving its declared ratio |
| **Description, model, instructions** | Edit description and redraw | ● | Edits the description to draw a new generation (locked once instructions are directly edited and committed) |
| **Description, model, instructions** | Redraw with another model | ● | Compares the same description across different LLM models (unavailable after description lock) |
| **Description, model, instructions** | Edit instructions | — (● only on completion) | Edits visible DDL directly and redraws; committing locks instructions as authoritative |

You can also perform the same Score again with a new render seed or replay a saved Score under the current engine.

## Variation (retired)

Variation was retired on 2026-10-04. Once the focus reinterpretation was removed on 2026-09-27 it had nothing left to move, and the word was confusing next to refinement. Works made by an earlier variation keep a "Variation (retired)" edge in their lineage, and their provenance shows the variation seed and amplitude of that time.

## Letting the AI carry it (retired)

The "Autonomous refinement process", which handed the act of accumulating generations to the AI, and "Juxtapose", which added a sentence from another work's description, left the Web on 2026-11-13 and were subsequently removed from the macOS, iOS, and Android apps as well. Works made earlier by autonomous refinement keep their edges and the record of the AI's move in the lineage, and the lineage card's details show it.

## Accumulating generations

Candidates can be made one at a time or as a grid of four. You can keep the ones you like (multiple selection is allowed), and **attach a short note** to any saved work in its generation information (history details). **Choosing is part of the work, alongside writing.**

<table><tr><td><img src="../assets/ui/lineage-dark.en.png" width="900" alt="The lineage tab: two arrows descend from the first-generation work card to two second-generation candidates, while the description and instructions remain on the left"></td></tr></table>

What you keep becomes the next parent. Change the color catalog from there, then the placement — the whole back and forth is recorded in the **lineage**, so you can trace later which generation you redrew what from to arrive at the drawing in front of you. History stores seeds and an edition ID, so any generation along the way can be reproduced exactly as it was.
