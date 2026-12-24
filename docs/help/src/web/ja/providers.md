## プロバイダを設定する

描くには、LLM の接続を 1 つ設定する。ChatGPT のプランで描くか、API キーで描くかを選ぶ。

### ChatGPT のプランで描く

ChatGPT のプランで描くには、セットアップの「[ChatGPT で描くときは .env に足す](#setup-3)」の 2 行を足して起動しておく。サインインは、Web の inku を開いたこの PC のブラウザで行う。

1. 左のレールの{{ui:web:settingsButton}}を押す。
2. 設定の左の並びの{{ui:web:settingsCategoryAdministration}}にある{{ui:web:settingsNavChatgpt}}を押し、{{ui:web:chatgptSignIn}}を押す。
3. ブラウザの新しいタブに ChatGPT のサインインの画面が開く。サインインして、利用に同意する。
4. {{ui:"ChatGPTの認証が完了しました"}}と出たら、そのタブを閉じて inku のタブへ戻る。{{ui:"接続済み"}}と出れば、接続は済んでいる。
5. {{ui:web:chatgptOpenModelSettings}}を押し、一覧の{{ui:web:chatgptPlanLabel}}を選ぶ。
6. {{ui:web:settingsModelSelectModels}}を押す。開いた窓で{{ui:web:settingsModelFetchModels}}を押す。
7. 描くのに使うモデルにチェックを付けて、{{ui:web:profileSaveButton}}を押す。

> **注意**
> Windows での接続は、まだ確かめていない。

{{capture:settings-chatgpt}}

### API キーで描く

{{include:shared/api-key-sources}}

取った鍵を、Web の inku に入れる。

1. 左のレールの{{ui:web:settingsButton}}を押す。
2. 設定の左の並びの{{ui:web:settingsCategoryAdministration}}にある{{ui:web:settingsTabModels}}を押す。
3. {{ui:web:settingsModelConnectionsTitle}}の一覧から、鍵のサービス（OpenAI API Platform、Claude API、Gemini API）を選ぶ。
4. {{ui:web:settingsModelApiKey}}の欄に鍵を貼り、{{ui:web:profileSaveButton}}を押す。
5. {{ui:web:settingsModelSelectModels}}を押す。開いた窓で{{ui:web:settingsModelFetchModels}}を押す。
6. 描くのに使うモデルにチェックを付けて、{{ui:web:profileSaveButton}}を押す。

{{capture:settings-models}}

### 描くモデルを選ぶ

接続を済ませたら、制作の画面で描くモデルを選ぶ。

1. 入力の欄の{{ui:web:nextWorkConditions}}にある{{ui:web:modelButton}}の行で、{{ui:web:editButton}}を押す。
2. 開いた{{ui:web:modelSelectButton}}の窓で、使うモデルを押して選ぶ。
3. {{ui:web:colorCatalogConfirm}}を押す。

{{capture:model-select}}
