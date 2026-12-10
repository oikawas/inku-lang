## Set up a provider

To paint, set up one LLM connection: either your ChatGPT plan or an API key.

### Paint with your ChatGPT plan

To paint with your ChatGPT plan, finish "[To paint with ChatGPT, add to .env](#setup-3)" in the setup and start inku, then import a connection signed in to ChatGPT into the inku container.

> **Caution**
> The import steps are in [Getting started with Docker Desktop](https://github.com/oikawas/inku-lang/blob/main/docs/guide/docker-desktop.md#4-connect-chatgpt). Signing in and sealing need the inku source, uv and Rust on your PC. Connecting on Windows has not been verified.

After the import, publish the models to paint with in inku on the Web.

1. Press **{{ui:web:settingsButton}}** in the rail on the left.
2. In the list on the left of the settings, press **{{ui:web:settingsNavChatgpt}}** and check that it says **Connected**.
3. Press **{{ui:web:chatgptOpenModelSettings}}** and choose **ChatGPT** in the list.
4. Press **{{ui:web:settingsModelSelectModels}}**. In the window that opens, press **{{ui:web:settingsModelFetchModels}}**.
5. Check the models you will paint with and press **{{ui:web:profileSaveButton}}**.

{{capture:settings-chatgpt}}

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
