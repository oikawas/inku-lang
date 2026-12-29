## Paint your first work

This page shows the screen with the UI mode set to {{ui:web:uiModeFull}}. Press the {{ui:web:uiModeLabel}} button (the icon with bars) in the rail on the left and choose {{ui:web:uiModeFull}}. Leave every drawing setting at its default.

For your first work, try this sentence.

```text
Half a lemon on a round blue plate, cut side up: a yellow wheel with white spokes.
```

A short line is enough. Write what you want to see, in plain words. The same sentence gives a different picture each time you paint it.

1. In the input panel, press {{ui:web:clearInputBtn}} to the right of {{ui:web:inputSectionLabel}}. The previous work and description are cleared.
2. Type the sentence above into the {{ui:web:inputSectionLabel}} box. You can also choose it from {{ui:web:examplesTitle}}, to the left of {{ui:web:clearInputBtn}}, where it is one of the texts. The text you choose becomes the description of a new work.
3. Press {{ui:web:submitBtn}}.

{{capture:first-work-input}}

While it paints, the progress shows. When it is done, the work appears in the {{ui:web:tabCanvas}} tab on the right. The work is saved on its own and appears in {{ui:web:historyTitle}} at the bottom of the screen.

{{capture:first-work-result}}

> **Tip**
> Pressing {{ui:web:submitBtn}} while a work is shown paints a child of that work. To start a new work, press {{ui:web:clearInputBtn}} first.

### Adjust placement

For {{ui:web:drawDefaultsRead}}, choose {{ui:web:drawDefaultsPlacement}} only in {{ui:web:settingsNavDrawDefaults}}. Choose {{ui:web:placementWords}} (default) or {{ui:web:placementNumbers}} separately for descriptions and description batches. A child drawn from the input panel uses the current tab’s setting.

Click words with a dotted underline to show their numbers. Click the same words again to hide the numbers. Drawing places only phrases marked {{ui:web:placementWordsTag}} or {{ui:web:placementEmpty}}. Turn on {{ui:web:placementShow}} and drag a cross, frame or line. Dashed marks show recorded positions and solid marks show current positions. For a numeric rotation on one object with a definite center, drag the handle at the tip of the short line from the center to change the angle.

If a saved range has a record, editing just its words makes the drawing model update its bounds without approval, even without quotes. If other passages need completion, you approve them first. This takes two requests. Edited bounds and ranges without a record keep their numbers.

In {{ui:web:ddlNewButton}}, quoted words also appear without vocabulary highlighting and numbers are folded. When there are phrases to place, “Uses an LLM” and the phrase count appear below the editor before you draw.

Click {{ui:web:placementMoved}} and then {{ui:web:placementBind}} to keep its current words and numbers together. For {{ui:web:placementOff}}, press {{ui:web:placementFit}} to restore the target without contacting a model. For an untagged phrase, click its words or mark and open Refine. The same menu offers actions for all phrases. {{ui:web:placementAgain}} asks the model to place one or all phrases again and creates a child work.

### View it in the exhibition

See the picture across the whole screen with music. It plays sound.

1. In the {{ui:web:tabCanvas}} tab, press the {{ui:web:museumLaunch}} button (the easel icon) at the bottom right of the work.
2. Press {{ui:web:museumOptions}} to choose {{ui:web:museumView}}. It starts with {{ui:web:museumViewAuto}}, which selects the one that suits the work. {{ui:web:museumViewSolid}} turns the shapes into solids that move. {{ui:web:museumViewSpace}} spreads sky, sea and land at the back, with things standing in them.
3. Press {{ui:web:museumExit}} to return.

{{ui:web:museumView}} can be changed while the music plays, and this browser remembers it for each work. The saved work does not change.

### Batch descriptions

1. Open the {{ui:web:modeBatch}} tab and choose {{ui:web:batchSourceText}}.
2. Write one description per line. The box shows the work and character counts. It allows 20,000 characters, including newlines and spaces.
3. For longer batches, press {{ui:web:batchFilePick}} and select one `.txt` file in UTF-8 (with or without BOM) or Shift_JIS. Blank lines and lines with only numbers or comments are skipped. The file limit is 10,000 works, 2,000,000 characters in total, and 20,000 characters per line.
4. Press {{ui:web:batchNewRunBtn}}. If the file has more than 100 works, check the count and model name and press {{ui:web:batchFileDraw}}.
5. To continue a stopped file batch, press {{ui:web:batchResumeBtn}}. You do not need to select the file again. To return to your draft in the box, press {{ui:web:batchFileRemove}}.
