## プロバイダを設定する

描くには、LLM の接続を 1 つ設定する。ChatGPT のプランで描くか、API キーで描くかを選ぶ。

### ChatGPT のプランで描く（Mac の inku ChatGPT アプリ）

Mac では、専用アプリ「inku ChatGPT」で ChatGPT にサインインし、その接続を Web の inku へ渡す。先に「[ChatGPT で描くときは .env を作る](#setup-3)」を済ませておく。

1. 左のレールの「{{ui:web:settingsButton}}」を押す。
2. 設定の左の並びで「{{ui:web:settingsNavChatgpt}}」を押す。「{{ui:web:chatgptPlanLabel}}」の画面が開く。
3. 「{{ui:web:chatgptConnectHelper}}」を押す。
4. Chrome または Brave が、ウィンドウの上に、アプリを開くかの確認を出す。「inku ChatGPT を開く」を押す。開かないときは、画面の「{{ui:web:chatgptReopenHelper}}」を押す。
5. Mac の確認の画面に、接続先が出る。確かめて「続ける」を押す。
6. 同じブラウザで、ChatGPT のサインインと利用の同意の画面が開く。サインインして同意する。
7. Web の inku のページへ戻ると、ページが接続の状態を読み直す。「接続済み」と出れば接続は済みである。

{{capture:settings-chatgpt}}

8. 「{{ui:web:chatgptOpenModelSettings}}」を押し、一覧の「ChatGPT」を選ぶ。
9. 「{{ui:web:settingsModelSelectModels}}」を押す。開いた窓で「{{ui:web:settingsModelFetchModels}}」を押す。
10. 描くのに使うモデルにチェックを付けて、「{{ui:web:profileSaveButton}}」を押す。

> **注意**
> この道には、Mac に「inku ChatGPT」アプリが入っている必要がある。アプリが無いとき、Mac 以外の PC のとき、コマンドで接続するときは、[Docker Desktop で始める](https://github.com/oikawas/inku-lang/blob/main/docs/guide/docker-desktop.ja.md#4-chatgpt-と接続する) と [ChatGPT でサインイン](https://github.com/oikawas/inku-lang/blob/main/docs/guide/chatgpt-plan.ja.md) の手順で接続する。Windows での ChatGPT の接続は、まだ確かめていない。

### API キーで描く

{{include:shared/api-key-sources}}

取った鍵を、Web の inku に入れる。

1. 左のレールの「{{ui:web:settingsButton}}」を押す。
2. 設定の左の並びの「{{ui:web:settingsCategoryAdministration}}」にある「{{ui:web:settingsTabModels}}」を押す。
3. 「{{ui:web:settingsModelConnectionsTitle}}」の一覧から、鍵のサービス（OpenAI API Platform、Claude API、Gemini API）を選ぶ。
4. 「{{ui:web:settingsModelApiKey}}」の欄に鍵を貼り、「{{ui:web:profileSaveButton}}」を押す。
5. 「{{ui:web:settingsModelSelectModels}}」を押す。開いた窓で「{{ui:web:settingsModelFetchModels}}」を押す。
6. 描くのに使うモデルにチェックを付けて、「{{ui:web:profileSaveButton}}」を押す。

{{capture:settings-models}}

### 描くモデルを選ぶ

接続を済ませたら、制作の画面で描くモデルを選ぶ。

1. 入力の欄の「{{ui:web:nextWorkConditions}}」にある「{{ui:web:modelButton}}」の行で、「{{ui:web:editButton}}」を押す。
2. 開いた「{{ui:web:modelSelectButton}}」の窓で、使うモデルを押して選ぶ。
3. 「{{ui:web:colorCatalogConfirm}}」を押す。

{{capture:model-select}}
