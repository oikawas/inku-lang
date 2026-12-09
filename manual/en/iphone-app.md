# Using the iPhone app

On iPhone, switch between **Making**, **Library**, and **Settings** with the tabs at the bottom. The app opens to **Library**, which shows your saved works. From there you can draw from a short description, page through works, or share an image.

## Library

- Use **All** and **Starred** to switch between all works and works you have starred. Tap a work to open the viewer.
- At the top right are **Filters** (the funnel), **New** (+), **⋯**, and the Settings gear. **Filters** holds **Revision**, **Model**, **Order**, **Group by**, and **Display**; the funnel is filled while **Revision** or **Model** narrows the works. **⋯** holds **Select**, **Trash**, **Import work pack**, and **Refresh**.
- **New** empties the Making fields and output and opens the Making page (as ⌘N does on the Mac; when a paused batch can still resume, you are asked first). It is unavailable while drawing.
- Pull the works down to reveal search. Tap the gear at the top right to open Settings.
- Works appear as square thumbnails in three columns, newest first by default, and more load as you scroll down. Stars and refinement marks show at the lower left, and a check mark at the upper right shows a selected work. Tap a work to open the viewer, or long-press it for the work menu. When **Display** is set to **List**, each work is one row.

## Draw

1. Tap the description field at the bottom of **Library** to open the draw sheet, and enter a description. You can enter several lines and see an approximate sound count below the field.
2. Tap **Draw** in the sheet to create a new work with the **Describe** settings in **Drawing defaults**. **Draw in detail** takes what you typed to the Making screen.
3. The waiting page shows progress from description to instructions, score, and picture. Drawing continues if you go back. Tap the progress row on Library or another screen to return to the waiting page. Tap **Stop** to stop drawing.
4. After the work is saved, the waiting page shows the picture building up and gives haptic feedback as it opens the viewer. Tap the picture during the build-up to skip it and open the viewer. The full picture appears at once if the build-up is not ready in time or **Show drawing motion** is off. If you are elsewhere in the app, use **View** on the **Drawing finished** banner. Outside the app, iOS can notify you if you have granted permission.

A successful save clears the description field at the bottom of Library if it still matches what you submitted. Any text you changed during the run stays in the field. The description also stays if drawing fails, stops, or needs review.

To draw from a photo, tap the camera button beside the description field at the bottom of Library and take a picture. The app draws from the photo using the **Picture** settings in **Drawing defaults**.

## View works

- When zoomed out, swipe left or right to page through works, or swipe down to close the viewer. Pinch to zoom. Tap once to toggle the controls. Double-tap the picture to switch to 3D when available.
- In 3D view, double-tap the picture or tap **Return to 2D** at the top to go back to 2D.
- Use the controls below the work to star it, **Refine** it, or **Share** it.
- The **⋯** menu opens the instructions, **Provenance**, Lineage, **Open in Paint**, **Export**, and Trash actions. The instructions item is named in the language of the work’s instructions: **Instructions (Japanese DDL)** or **Instructions (English DDL)**. It shows them in full, to select or to copy all at once with **Copy** above (works without instructions do not show it). The menu you get by long-pressing a work in the Library has the same items in the same order. A work in the trash opens its **Provenance** too. The work’s facts such as the creation time, models, and ID, and its comment, are in the **Details** tab of **Provenance**; the comment’s **Save** button is below the comment field. Choose the caption’s display, vertical writing, and position in Settings under **Display and operation**.

## Share

Tap **Share** in the viewer to open the iOS share sheet with the work’s share card as an image. Choose a destination offered by the sheet, such as LINE.

## Import a work pack

1. **From a Mac.** Select the works. Under **Export**, use **Export work pack** to save an `.inkupack` file, then AirDrop the file to your iPhone.
2. **From the Web.** Open inku in Chrome on your iPhone and use **Export work pack** under **Export** to download the file.
3. Open the received file with inku. You can also save it to Files and choose it via **⋯** → **Import work pack** on home. Review the preview and counts, then tap **Import**. If a drawing is in progress, wait for it to finish.

Matching works are skipped, and their stars and comments on the receiving device are kept. You can view, share, and star imported works. If a work contains a refinement record with a Saijiki edition and its saved drawing conditions can be restored, you can also use refinements such as **Change the description**.

## Settings

- The top of the list has **UI mode** and **Display mode** (**Standard** or **Detailed**). Each section opens its own page: **Display and operation**, **Making**, **Image**, **Sign in with ChatGPT**, **Export**, **Connections and administration**, **This device**, and **About inku**. In **Detailed** mode, **Extensions and details** also appears. The list ends with **Drawing log** and the build number.
- Open **Display and operation** to choose **Text size**, the caption (showing it on the work, vertical writing, and its position), and the **Mascot shown while drawing**. **Show drawing motion** is on by default. Turn it off to hold the drawing mascot still and show the process rows and finished picture all at once.
- To draw with a ChatGPT plan, open **Sign in with ChatGPT**. Use **Model settings** to configure connections and models, and the **Describe** and **Picture** sections of **Drawing defaults** to choose the models and settings to draw with.
- **Database** lets you save a backup or set up automatic backups. The database backup lets you restore works, lineage, and working state. Connection settings and API keys are managed separately.

## Making screen

Open **Draw in detail** from the draw sheet or choose **Open in Paint** from the viewer’s **⋯** menu. The iPhone layout gives you the same core Making tools as the Mac, including editing descriptions or instructions, setting drawing conditions, and browsing Lineage. For the shared workflows, see [Creating Images](./image-creation.md).

Switch to **Lineage** at the top to see the work’s lineage as cards, two a row for each generation. The root’s card shows the description; every other card shows what changed from its parent (Reading, Color, Layout, Model and so on) as an icon and a short word. A child with a new description shows it, and a child with another model shows the models before and after. Tap a card to open that work, or tap it twice to see it in the Work tab. **n children** opens or folds a branch, and **⋯** or a long press opens the menu with the star, the revision mark, details and more. **Select** lets you choose several works to export or move to the trash (**Complete** clears the selection), and **Map** shows the whole lineage.
