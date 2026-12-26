# Using the Android app

With inku on Android you enter a few words, watch them become a picture, and branch new works from it. The app opens to the library of your saved works.

## Library

- Works appear in two columns. Under each picture are the first two lines of its description. A work drawn from a photo says **From a photo**.
- Works that grew from one work through refinement are stacked under the newest one, with their number.
- Tap the star at the top left to show only starred works. Tap it again to show everything.
- **Saijiki** at the top right opens the saijiki, and the button beside it opens Settings.
- Tap a work to open it. Long-press it for star, refinement, share, and trash.

To go back from a work, a refinement, or another page, tap the back button at the top left or use the phone's own back gesture or button.

## Create

1. Tap **Create** at the bottom of the library.
2. Describe something you saw or remembered in a few words, then tap **Draw**. To draw from a photo, tap the camera at the top right and take a picture.

The **Description** and **Image** sections of **Drawing defaults** in Settings decide how works are drawn. If a model connection or an API key is missing, **Ready to draw** opens instead and shows what is missing and how to fix it. **Create** is unavailable while drawing.

Before a photo goes to an external model for the first time, the app asks once whether it may be sent.

What you typed stays when you close the window, and also after a stop or a failure.

### Start from an example

Tap **Examples** at the top right of the **Create** window to see example texts in Japanese and English. Choosing one puts it in the description. Drawing does not start, so you can change the text before you tap **Draw**. If you have written words of your own, the app asks before replacing them.

**Edit examples** opens **Examples** in Settings.

## Watch it being drawn

The page moves through **Words → Phrases → Instructions → Picture**. When you draw from a photo, the photo takes the place of the words. Below are the current step, the elapsed time, and what each step decided. When the color catalog is chosen automatically from the words or the photo, its name and color bar appear as soon as it is chosen.

- Tap **Stop** to stop drawing.
- Drawing continues if you go back. Tap the band at the bottom of the screen to return to this page.
- When the drawing is finished, the picture builds up and the work opens.
- If you are elsewhere in the app, the band says **Drawing finished**. Outside the app, Android can notify you if you have granted permission. Tap the notification to open the work.

If you see **There is something to review.**, tap **Review** and follow the window. You can draw the next work once the review is done. If a drawing fails, the band says why. Use **Retry** to edit the words, or **Draw again** to draw from the same photo.

## View a work

The whole description appears under the picture.

- Tap ▶ at the top to see again how the work was drawn. Nothing is sent. Tap during the replay to go to the picture.
- Swipe left or right to move between works, or swipe down to close. Pinch to zoom.
- Tap the picture to see it alone, and tap again to return. With the phone's auto-rotate on, turning the phone sideways also shows the picture alone.
- Tap the star to star the work.
- If some of the words are underlined, tap them to open their section of the instructions.

**Refine** and the exhibit are unavailable while drawing.

## Move things in the picture

On the page of a work you can move the things in its picture with your finger. The original does not change, and no LLM is used. Hold the phone upright, with the words showing under the picture.

1. Long-press a thing in the picture. The phone vibrates briefly, and the thing lights up together with whatever moves with it.
2. Without lifting your finger, move it, then let go where you want it. It stops at the limit of where it can go. When you let go, the picture is drawn again with the thing in its new place.
3. To move something else as well, long-press that too.
4. Tap **Keep this** to save everything you moved as one new work in the same series. To return to the saved picture, tap **Cancel** or the back button, or use the phone's own back gesture or button.

When something overlaps the thing, such as its shadow, choose **With overlaps** or **Only this** under the picture. It starts with **With overlaps**. The choice applies to the thing you held last.

Nothing is saved until you keep it. Your moves stay if you turn the phone sideways before then. While you are moving things, other pages such as the instructions cannot be opened. A work you keep can be refined only with **Change the colors** and **Change the touch**.

If a thing cannot be held, a short note near the bottom of the picture says why for a moment.

- **Nothing here can be moved.** Backgrounds, things that spread over the whole paper, and things whose instructions give no position in numbers cannot be moved.
- **Things can’t be moved in a work fitted onto another paper.** The work was fitted onto a different canvas.
- **Things can’t be moved in this work.** For example, it is an old work without the conditions it was drawn with.

While drawing, with the phone sideways, or with the picture alone on the screen, a long press holds nothing and no note appears.

If you see **It can’t go there.**, the thing goes back to where it was before that move. Try another spot.

With TalkBack, choose **Move a thing** from the picture's actions. Choose a thing, then one of nine places, and **Keep this** and **Cancel** appear under the picture.

## Instructions and the saijiki

Tap **Instructions** to read the work's instructions on the full screen. Tap a colored word to see its illustration and explanation.

**Saijiki** at the top right opens the saijiki, which you can also open from the top right of the library. Its words are grouped by category; tap one to see its illustration and explanation.

## Refine

Tap **Refine** on a work to see the original and every work that grew from it, in two columns. The short word under a picture says what that work changed. Tap a picture to open the work.

Long-press a picture to branch from that work.

- **Change the colors** and **Change the touch** draw three works right away. Choose them again for three that have not appeared yet.
- **Change the composition** draws one or four works with the form, main law, or thesis you choose. A thesis you write draws one, and theses the AI proposes draw four.
- **Change the words** draws one work from your edited words.
- **Change the model** draws one work with each of up to four models. Models of a connection without its API key are not listed.

Composition, words, and model take longer because a model draws the work again. They do not appear for works whose description cannot be read again. A model on the device cannot change the composition. Each work is saved as soon as it is drawn, and drawing continues if you leave the screen. Works already drawn stay if you stop partway.

## Exhibit and share

Tap **Exhibit** at the top of a work, to the left of the star, to fill the screen with the picture and play the work's music. It plays at the phone's media volume. Tap **Stop sound** to stop the music and **Close** to go back.

Tap **Share** to open Android's share window with the work's share card as an image. Choose a destination it offers, such as LINE. Choose what the card shows and its watermark in Settings under **Share cards and watermark**.

## Trash

Long-press a work and choose **Move to trash**. It moves without asking. In the library the whole stack moves; on the refinement page only that work does. Tap **Undo** right after to bring it back.

To restore works later, open **Data** in Settings and tap **Put all back** under **Trash**. **Empty…** permanently deletes the works in the trash.

## Settings

- Choose the **Theme** and **Language** at the top of the list.
- **Text size and drawing motion**: turn off **Show drawing motion** to show the picture and the process at once, without motion.
- **Drawing defaults**: choose how to draw from words and from a photo, including the color catalog, canvas, and model. Changes are saved at once.
- **Examples**: rewrite, add, delete, and reorder the texts listed under **Examples** in **Create**. Japanese and English are separate lists of up to 10 each. Tap **Save** to keep them on this phone. Unsaved changes stay when you move to another page, but are lost when the app ends. To go back to the original texts, tap a button such as **Restore the original English examples**, then save.
- **Model settings**: set up model connections and API keys.
- **Sign in with ChatGPT**: draw with a ChatGPT plan.
- **Share cards and watermark**: choose what a shared image shows.
- **Data**: the trash, work packs, the drawing log, and backup and restore. Restoring replaces the works and settings on this phone and restarts inku. API keys are stored in a form only the original phone can read, so enter them again after restoring to another phone.
- **About inku**: information about the app and its licenses.

### Work packs

Use a work pack (`.inkupack`) to receive works from another device.

1. On a Mac, select the works, save them with **Export work pack** under **Export**, and send the file to your Android phone. On the Web, open inku in Chrome on your phone and download the file with the same item.
2. In Settings, open **Data**, tap **Import…**, and choose the file you received. You can also open it with inku from a file app.
3. Review the counts and previews, then tap **Import**. If a drawing is in progress, wait for it to finish.

Works you already have are skipped, and their stars and comments are kept. **Export all works…** saves the works on your phone as one work pack, without those in the trash. Nothing is exported if they exceed 256 MiB.

## What to do on Mac, iPad, or the Web

These are not available on Android. Use a Mac, an iPad, or the Web, and see [Creating Images](./image-creation.md).

- Editing instructions, **Change the placement**, and refining the ground or the sketch from life
- Searching works, filters other than the star, and the lineage map
- Provenance, comments, work titles, headnotes, and 3D
- Exporting SVG, PNG, or animations
- Drawing from an image file, batches, demos, and adding plugins
