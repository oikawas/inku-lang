# inku アーキテクチャ

この文書群は、DDL の設計段階、現行実装、Web・サーバー・CLI・Android・Apple（macOS / iPad / iPhone）・外部プロバイダー・永続化の境界を、相互に追跡できる形で記録する。実装のベースラインは公開コミット `1b6802193e7c7acdd10a67617dc03ac3bee62bd2`（2026-12-01）、アプリ `v2.15.452 / Build 1528`、Render Engine 104、DDL 31 / DDL engine 79 である。

2026-09-14 の共有 Rust パイプライン切替後の構造に、現行までのコアとアプリの更新を加えて記す。主な更新は、構図の読み・法則の段・配色の段、言葉で描く経路、画像から書く作品（全アプリ対応）、プロバイダーへの要求本文と答えの読み・作品の同一性・保存作品の推敲規則の共有コアへの移管、共有アプリ規則を担う `inku-app-logic` の追加、画面比の宣言とはめ込み、Skia による画面表示、Apple アプリの iPad・iPhone 対応、作品名と作品パック（`.inkupack`）、ChatGPT でサインイン、そして 2026-11-13 の AI 自動推敲と取り合わせの全アプリからの廃止である。

## 推奨閲覧順

1. `evidence-inventory.ja.md` — ID と一次根拠
2. `system-context.ja.md` — システム外形
3. `runtime-containers.ja.md` — 実行単位
4. `ddl-processing-pipeline.ja.md` — DDL 処理と共有オーサリング状態機械
5. `description-to-svg.ja.md` — 記述から SVG までの判定の道筋（共有パイプラインの深掘り）
6. `server-components.ja.md` — サーバー内部
7. `client-boundaries.ja.md` — Web 内部の正本所有者図と Web・CLI・Android・Apple 境界
8. `data-history-lineage.ja.md` — DB、同一性、系譜
9. `operations-security.ja.md` — 運用・安全境界
10. `change-impact-map.ja.md` — 変更時の波及
11. `known-differences.ja.md` — 不一致・未確認
12. `future-plan.ja.md` — 生成アーキテクチャの改修計画（裁定済みの範囲）
13. `technology-stack.ja.md` — 付録：言語、フレームワーク、ランタイム構成要素、ビルド・テストツール

## 図の読み方

- 実線は実装で確認した呼出し・データ移動・生成を示す。
- 破線は仕様上の関係または実測未確認を示し、エッジのラベルに明記する。
- Mermaid のノード ID は安定した ASCII 名を使い、主要ノードと境界は各図直後の表から `evidence-inventory.ja.md` の Evidence ID へ対応づける。
- DB は正本、作品ファイルは任意の派生物として区別する。
- 「同じ Score」はシードを含まない。再現契約は**同じ Score と同じ render seed** である。

## 表記規則

本文中の `[確認済み]` は実装根拠あり、`[仕様]` は仕様のみ、`[推定]` は理由つき静的推定、`[未確認]` は今回確認していない事項を表す。仕様と実装が異なる場合は、どちらかへ丸めず `known-differences.ja.md` に併記する。

## 更新手順

1. 公開ブランチ、コミット、作業木の状態を確認する。
2. `PROJECT_CONTEXT.ja.md` を読み、関連する `SPEC.ja.md` 節だけを選ぶ。
3. エントリポイント、ルーター、スキーマ、import、テスト、マニフェストから現行値を確認する。
4. 最初に `evidence-inventory.ja.md` のスナップショットと ID を更新する。
5. 各図の直後の根拠表と日英両版を更新し、差異は `known-differences.ja.md` へ移す。
6. Mermaid フェンス、参照パス、用語、秘密値・内部識別子の混入、Git 差分が意図した文書だけであることを検査する。

英語版は同名の `.md`、日本語版は `.ja.md` とし、事実・構造・Evidence ID を同時に更新する。日本語の設計判断を正本とし、英語は `docs/i18n/glossary.md` の対応表と `web/src/lib/i18n/GLOSSARY.md` の規則に従う。
