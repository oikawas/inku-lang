# inku アーキテクチャ

この文書群は、DDL の設計段階、現行実装、Web・サーバー・CLI・Android・Apple（macOS / iPadOS / iOS）・外部およびローカル LLM プロバイダー・永続化の境界を、相互に追跡できる形で記録する。実装のベースラインは公開起点コミット `c2a788590ca7b1356c48240e47d76181ad2f136a`（2026-12-02）、アプリ `v2.15.453 / Build 1529`、Render Engine 104、DDL 31 / DDL engine 79、Score `0.10.0`〜`0.24.0` である。

2026-09-14 の共有 Rust パイプライン切替後の構造に、現行までのコアと各ホストの更新を揃えて記す。現在の中心構造は、ホスト非依存 7 crate＋バインディング・ホスト実行体 4 crate から成る **11 crate の共有 Rust コア**（統合ファサード `inku-app-logic` を中心に Python・JNI・UniFFI が接続）、**3 つの生成入口**（既定の「言葉で描く」・構造化の「型で描く」・「画像から書く」、および Direct DDL）、2 段階アンカー付き色カタログ選択（`catalog_reading`）と自動作品名（`work_title`）、構図・法則・配色の各段、歳時記 v4（16 分類＋11 関係）・10 プリミティブ・13 色カタログ、データ専用プラグイン `inku.plugin-package.v2`（同梱 `Nature.leaves` `2.1.0`）、4 種の SVG プロファイル（`display` / `editable` / `compat` / `live`）と画面比宣言・はめ込み、Skia 画面表示（macOS 拡大表示用別プロセス `inku-display-gpu` を含む）と実験的 3D ビューア、作品パック（`.inkupack`）、ChatGPT でサインインおよびローカル LLM（Ollama・MLX・Android 端末内 LiteRT-LM）、ならびに 2026-11-13 の AI 自動推敲と取り合わせの全アプリからの廃止である。

## コアのアーキテクチャ概説

- [描画コア概説（HTML）](draw-core-overview.ja.html)
- [音譜（Onpu）コア概説（HTML）](onpu-core-overview.ja.html)

## 推奨閲覧順

1. `evidence-inventory.ja.md` — ID と一次根拠
2. `system-context.ja.md` — システム外形
3. `runtime-containers.ja.md` — 実行単位
4. `ddl-processing-pipeline.ja.md` — DDL 処理と共有オーサリング状態機械
5. `description-to-svg.ja.md` — 記述から SVG までの判定の道筋（共有パイプラインの深掘り）
6. `server-components.ja.md` — サーバー内部と共有 Rust コア 11 crate 構成
7. `client-boundaries.ja.md` — Web 内部の正本所有者図と Web・CLI・Android・Apple 境界
8. `data-history-lineage.ja.md` — DB、同一性、系譜
9. `operations-security.ja.md` — 運用・安全境界
10. `change-impact-map.ja.md` — 変更時の波及
11. `known-differences.ja.md` — 不一致・未確認
12. `future-plan.ja.md` — 生成アーキテクチャの改修計画（裁定済みの範囲と退役記録）
13. `technology-stack.ja.md` — 付録：言語、フレームワーク、ランタイム構成要素、ビルド・テストツール

## 図の読み方

- 実線は実装で確認した呼出し・データ移動・生成を示す。
- 破線は仕様上の関係、任意機能、ビルド時限定の依存、または禁止・除外の境界を示し、エッジのラベルに明記する。
- Mermaid のノード ID は安定した ASCII 名を使い、主要ノードと境界は各図直後の表から `evidence-inventory.ja.md` の Evidence ID へ対応づける。
- DB は正本、作品ファイルやサムネイルキャッシュは派生として区別する。
- 「同じ Score」はシードを含まない。再現契約は**同じ Score と同じ render seed** である。

## 表記規則

本文中の `[確認済み]` は実装根拠あり、`[仕様]` は仕様のみ、`[推定]` は理由つき静的推定、`[未確認]` は今回確認していない事項を表す。仕様と実装が異なる場合は、どちらかへ丸めず `known-differences.ja.md` に併記する。

## 更新手順

1. 公開ブランチ、コミット、作業木の状態を確認する。
2. `PROJECT_CONTEXT.ja.md` を読み、関連する `SPEC.ja.md`・`README.ja.md`・`SETUP.ja.md`・`PLUGIN.ja.md` を確認する。
3. エントリポイント、ルーター、スキーマ、依存マニフェスト（`Cargo.toml` / `pyproject.toml` / `package.json`）、テストから現行値を確認する。
4. 最初に `evidence-inventory.ja.md` のスナップショットと ID を更新する。
5. 各図の直後の根拠表と日英両版を更新し、差異は `known-differences.ja.md` へ移す。
6. `server/scripts/check_docs.py`、Mermaid 構文、参照パス、用語、秘密値・非公開識別子の混入がないことを検査する。

英語版は同名の `.md`、日本語版は `.ja.md` とし、事実・構造・Evidence ID を同時に更新する。日本語の設計判断を正本とし、英語は `docs/i18n/glossary.md` の対応表と `web/src/lib/i18n/GLOSSARY.md` の規則に従う。
