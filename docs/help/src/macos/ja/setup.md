## 入手と導入

macOS 版は、GitHub の Releases で dmg のファイルとして配っている。アプリは Developer ID で署名し、Apple の公証を受けている。

### 1. dmg を取る

1. [Releases](https://github.com/oikawas/inku-lang/releases) の一覧を開く。
2. 名前が `macos-v` で始まる release のうち、いちばん新しいものを開く。
3. Assets の `Inku-macOS-<版>.dmg` を取る。

> **注意**
> 一覧で「Latest」の印が付いた release は Web 版のもので、dmg は付いていない。名前が `macos-v` で始まる release から取る。

### 2. 検算する（任意）

取ったファイルが壊れていないかを確かめるときは、同じ release の `SHA256SUMS` を dmg と同じフォルダに取る。そのフォルダで、ターミナルから次を打つ。

```sh
shasum -a 256 --ignore-missing -c SHA256SUMS
```

`Inku-macOS-<版>.dmg: OK` と出れば一致している。`--ignore-missing` は、取っていないファイルを飛ばす。

### 3. アプリケーションに入れる

1. dmg を開く。
2. `Inku.app` を{{ui:"アプリケーション"}}のフォルダへドラッグする。
3. {{ui:"アプリケーション"}}の Inku を開く。初めて開くときは、インターネットから取ったアプリを開くかを macOS が問う。{{ui:"開く"}}を押す。

制作の画面が開く。

{{capture:home}}

### 使い方を開く

このページは、アプリからも開ける。左のレールの{{ui:apple:railHelpLabel}}を押すか、メニューバーの{{ui:"ヘルプ"}}で{{ui:apple:railHelpLabel}}を選ぶ。既定のブラウザで開く。

### 新しい版にする

自動の更新は無い。新しい版は、1 と同じく `macos-v` で始まる release から取る。Inku を終了し、新しい dmg の `Inku.app` で、{{ui:"アプリケーション"}}の Inku を置き換える。

作品と設定は `~/Library/Application Support/app.inku.macos/` に、API キーは macOS のキーチェーンに入っている。アプリを置き換えても消えない。

詳しい手順は、セットアップガイドの「[macOS 版の導入](https://github.com/oikawas/inku-lang/blob/main/SETUP.ja.md#macos-版の導入)」にある。
