## Set up a provider

To paint, set up one LLM connection: either your ChatGPT plan or an API key.

### Paint with your ChatGPT plan

To paint with your ChatGPT plan, add the two lines of "[To paint with ChatGPT, add to .env](#setup-3)" in the setup and start inku. Sign in with the browser on this PC, where you opened inku on the Web.

1. Press {{ui:web:settingsButton}} in the rail on the left.
2. In the list on the left of the settings, under {{ui:web:settingsCategoryAdministration}}, press {{ui:web:settingsNavChatgpt}}, then press {{ui:web:chatgptSignIn}}.
3. ChatGPT's sign-in opens in a new browser tab. Sign in and agree to the use.
4. When {{ui:"ChatGPT authorization completed"}} appears, close that tab and return to the inku tab. Once it says {{ui:"Connected"}}, the connection is done.
5. Press {{ui:web:chatgptOpenModelSettings}} and choose {{ui:web:chatgptPlanLabel}} in the list.
6. Press {{ui:web:settingsModelSelectModels}}. In the window that opens, press {{ui:web:settingsModelFetchModels}}.
7. Check the models you will paint with and press {{ui:web:profileSaveButton}}.

> **Caution**
> Connecting on Windows has not been verified.

{{capture:settings-chatgpt}}

### Paint with an API key

{{include:shared/api-key-sources}}

Then enter the key in inku on the Web.

1. Press {{ui:web:settingsButton}} in the rail on the left.
2. In the list on the left of the settings, under {{ui:web:settingsCategoryAdministration}}, press {{ui:web:settingsTabModels}}.
3. In {{ui:web:settingsModelConnectionsTitle}}, choose the key's service (OpenAI API Platform, Claude API or Gemini API).
4. Paste the key into {{ui:web:settingsModelApiKey}} and press {{ui:web:profileSaveButton}}.
5. Press {{ui:web:settingsModelSelectModels}}. In the window that opens, press {{ui:web:settingsModelFetchModels}}.
6. Check the models you will paint with and press {{ui:web:profileSaveButton}}.

{{capture:settings-models}}

### Choose the model to paint with

Once connected, choose the drawing model in the settings. It starts with {{ui:"gpt-6.2-sol"}} on ChatGPT. To paint with an API key, change it to a model of the service whose key you entered.

1. Press {{ui:web:settingsButton}} in the rail on the left.
2. In the list on the left of the settings, under {{ui:web:settingsCategoryMaking}}, press {{ui:web:settingsNavDrawDefaults}}.
3. Under {{ui:web:drawDefaultsDescribe}}, press {{ui:web:editButton}} on the {{ui:web:drawDefaultsModel}} row.
4. In the window that opens, press the model to use, then press {{ui:web:colorCatalogConfirm}}. Pressing the chosen model again also confirms it and closes the window.

The model you choose is saved right away and is used from the next time you press {{ui:web:clearInputBtn}}.

{{capture:model-select}}
