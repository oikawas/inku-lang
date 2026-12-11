## Set up a provider

To paint, set up one LLM connection: either your ChatGPT plan or an API key. Open the settings with {{ui:apple:settingsTitle}} in the rail on the left, or with `⌘,`.

### Paint with your ChatGPT plan

Sign in with the default browser on this Mac. Unlike the Web, there is nothing to add beforehand.

1. In the list on the left of the settings, press {{ui:apple:settingsNavChatgpt}}, then press {{ui:apple:chatgptSignIn}}.
2. ChatGPT's sign-in opens in your default browser. Sign in and agree to the use.
3. When {{ui:"ChatGPT authorization completed"}} appears, close that tab and return to Inku. Once it says {{ui:"Connected"}}, the connection is done.
4. Press {{ui:apple:chatgptOpenModelSettings}} and choose {{ui:apple:chatgptPlanLabel}} in the list.
5. Press {{ui:apple:モデル選択}}. In the window that opens, press {{ui:apple:chatgptRefreshModels}}.
6. Check the models you will paint with and press {{ui:apple:保存}}.

{{capture:settings-chatgpt}}

### Paint with an API key

{{include:shared/api-key-sources}}

Then enter the key in Inku. The key is kept in the macOS keychain.

1. In the list on the left of the settings, under {{ui:apple:settingsCategoryAdministration}}, press {{ui:apple:モデル設定}}.
2. From the cards at the top, choose the key's service (OpenAI API Platform, Claude API or Gemini API).
3. Open {{ui:apple:接続設定}}, paste the key into {{ui:apple:APIキー}} and press {{ui:apple:保存}} beside it.
4. Press {{ui:apple:モデル選択}}. In the window that opens, press {{ui:apple:モデルリスト取得}}.
5. Check the models you will paint with and press {{ui:apple:保存}}.

{{capture:settings-models}}

### Choose the model to paint with

Once connected, choose the model on the painting screen.

1. In the input panel, under {{ui:apple:nextWorkConditions}}, press {{ui:apple:editButton}} on the {{ui:apple:modelButton}} row.
2. In the {{ui:apple:モデル選択}} window, press the model to use.
3. Press {{ui:apple:決定}}.

{{capture:model-select}}
