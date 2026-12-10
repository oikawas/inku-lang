## Set up a provider

To paint, set up one LLM connection: either your ChatGPT plan or an API key.

### Paint with your ChatGPT plan

To paint with your ChatGPT plan, add the two lines of "[To paint with ChatGPT, add to .env](#setup-3)" in the setup and start inku. Sign in with the browser on this PC, where you opened inku on the Web.

1. Press **{{ui:web:settingsButton}}** in the rail on the left.
2. In the list on the left of the settings, press **{{ui:web:settingsNavChatgpt}}**, then press **{{ui:web:chatgptSignIn}}**.
3. ChatGPT's sign-in opens in a new browser tab. Sign in and agree to the use.
4. When **ChatGPT authorization completed** appears, close that tab and return to the inku tab. Once it says **Connected**, the connection is done.
5. Press **{{ui:web:chatgptOpenModelSettings}}** and choose **ChatGPT** in the list.
6. Press **{{ui:web:settingsModelSelectModels}}**. In the window that opens, press **{{ui:web:settingsModelFetchModels}}**.
7. Check the models you will paint with and press **{{ui:web:profileSaveButton}}**.

> **Caution**
> Connecting on Windows has not been verified.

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
