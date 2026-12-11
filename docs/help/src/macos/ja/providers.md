## プロバイダを設定する

描くには、LLM の接続を 1 つ設定する。ChatGPT のプランで描くか、API キーで描くかを選ぶ。設定は、左のレールの{{ui:apple:settingsTitle}}を押すか、`⌘,` で開く。

### ChatGPT のプランで描く

サインインは、この Mac の既定のブラウザで行う。Web 版と違い、前もって足す設定は無い。

1. 設定の左の並びで{{ui:apple:settingsNavChatgpt}}を押し、{{ui:apple:chatgptSignIn}}を押す。
2. 既定のブラウザに ChatGPT のサインインの画面が開く。サインインして、利用に同意する。
3. {{ui:"ChatGPTの認証が完了しました"}}と出たら、そのタブを閉じて Inku へ戻る。{{ui:"接続済み"}}と出れば、接続は済んでいる。
4. {{ui:apple:chatgptOpenModelSettings}}を押し、一覧の{{ui:apple:chatgptPlanLabel}}を選ぶ。
5. {{ui:apple:モデル選択}}を押す。開いた窓で{{ui:apple:chatgptRefreshModels}}を押す。
6. 描くのに使うモデルにチェックを付けて、{{ui:apple:保存}}を押す。

{{capture:settings-chatgpt}}

### API キーで描く

{{include:shared/api-key-sources}}

取った鍵を、Inku に入れる。鍵は macOS のキーチェーンに保存される。

1. 設定の左の並びの{{ui:apple:settingsCategoryAdministration}}にある{{ui:apple:モデル設定}}を押す。
2. 上に並ぶカードから、鍵のサービス（OpenAI API Platform、Claude API、Gemini API）を選ぶ。
3. {{ui:apple:接続設定}}を開き、{{ui:apple:APIキー}}の欄に鍵を貼って、横の{{ui:apple:保存}}を押す。
4. {{ui:apple:モデル選択}}を押す。開いた窓で{{ui:apple:モデルリスト取得}}を押す。
5. 描くのに使うモデルにチェックを付けて、{{ui:apple:保存}}を押す。

{{capture:settings-models}}

### 描くモデルを選ぶ

接続を済ませたら、制作の画面で描くモデルを選ぶ。

1. 入力の欄の{{ui:apple:nextWorkConditions}}にある{{ui:apple:modelButton}}の行で、{{ui:apple:editButton}}を押す。
2. 開いた{{ui:apple:モデル選択}}の窓で、使うモデルを押して選ぶ。
3. {{ui:apple:決定}}を押す。

{{capture:model-select}}
