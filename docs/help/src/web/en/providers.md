## Set up a provider

To paint, set up one LLM connection: either your ChatGPT plan or an API key.

### Paint with your ChatGPT plan (the inku ChatGPT app on a Mac)

On a Mac, the dedicated app inku ChatGPT signs in to ChatGPT and hands the connection to inku on the Web. First finish "[To paint with ChatGPT, create .env](#setup-3)".

1. Press **{{ui:web:settingsButton}}** in the rail on the left.
2. In the list on the left of the settings, press **{{ui:web:settingsNavChatgpt}}**. The **{{ui:web:chatgptPlanLabel}}** page opens.
3. Press **{{ui:web:chatgptConnectHelper}}**.
4. Chrome or Brave asks, at the top of the window, whether to open the app. Press **Open inku ChatGPT**. If it does not open, press **{{ui:web:chatgptReopenHelper}}** on the page.
5. The Mac shows a confirmation with the destination. Check it and press **Continue**.
6. ChatGPT's sign-in and consent pages open in the same browser. Sign in and give your consent.
7. When you go back to the inku page, it reads the connection state again. **Connected** means the connection is done.

{{capture:settings-chatgpt}}

8. Press **{{ui:web:chatgptOpenModelSettings}}** and choose **ChatGPT** in the list.
9. Press **{{ui:web:settingsModelSelectModels}}**. In the window that opens, press **{{ui:web:settingsModelFetchModels}}**.
10. Check the models you will paint with and press **{{ui:web:profileSaveButton}}**.

> **Caution**
> This route needs the inku ChatGPT app on your Mac. Without the app, on a PC other than a Mac, or to connect with commands, follow [Getting started with Docker Desktop](https://github.com/oikawas/inku-lang/blob/main/docs/guide/docker-desktop.md#4-connect-chatgpt) and [Sign in with ChatGPT](https://github.com/oikawas/inku-lang/blob/main/docs/guide/chatgpt-plan.md). Connecting ChatGPT on Windows has not been verified.

### Paint with an API key

{{include:shared/api-key-sources}}

Then enter the key in inku on the Web.

1. Press **{{ui:web:settingsButton}}** in the rail on the left.
2. In the list on the left of the settings, under **{{ui:web:settingsCategoryAdministration}}**, press **{{ui:web:settingsTabModels}}**.
3. In **{{ui:web:settingsModelConnectionsTitle}}**, choose the key's service (OpenAI API Platform, Claude API or Gemini API).
4. Paste the key into **{{ui:web:settingsModelApiKey}}** and press **{{ui:web:profileSaveButton}}**.
5. Press **{{ui:web:settingsModelSelectModels}}**. In the window that opens, press **{{ui:web:settingsModelFetchModels}}**.
6. Check the models you will paint with and press **{{ui:web:profileSaveButton}}**.

{{capture:settings-models}}

### Choose the model to paint with

Once connected, choose the model on the painting screen.

1. In the input panel, under **{{ui:web:nextWorkConditions}}**, press **{{ui:web:editButton}}** on the **{{ui:web:modelButton}}** row.
2. In the **{{ui:web:modelSelectButton}}** window, press the model to use.
3. Press **{{ui:web:colorCatalogConfirm}}**.

{{capture:model-select}}
