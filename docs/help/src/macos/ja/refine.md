## 推敲する

{{include:shared/refine-idea}}

ここでは、LLM を使わない{{ui:apple:workActionColorArrangement}}で子を作る。

1. {{ui:apple:tabCanvas}}のタブで、作品の右上の{{ui:apple:workActionRefine}}を押す。{{ui:apple:workActionMenuTitle}}のメニューが開く。
2. {{ui:apple:workActionGroupLook}}の群の{{ui:apple:workActionColorArrangement}}を押す。

{{capture:refine-menu}}

3. 開いた窓に、配色の候補が 8 案並ぶ。ほかの案を見るときは{{ui:apple:次の8案}}を押す。
4. 気に入った候補の右上の丸いボタン（＋）を押して選ぶ。いくつ選んでもよい。候補を押すと元の作品の横に大きく出て、{{ui:apple:refinePickOption}}でも選べる。左右のキーで隣の候補へ移り、{{ui:apple:一覧へ戻る}}で一覧に戻る。
5. {{ui:apple:選んだ候補を保存して閉じる}}を押す。

{{capture:color-arrangement}}

選んだ候補は、元の作品の子として履歴に保存される。右の{{ui:apple:canvasTabLineage}}のタブで、親と子のつながりを見られる。

### 絵の中の物を動かす

保存した作品では、絵の中の物を引いて動かせる。元の作品は変わらず、LLM は使わない。

1. 絵の左下の{{ui:apple:grabMoveThing}}（掴む手のボタン）を押す。{{ui:apple:workActionRefine}}のメニューの{{ui:apple:grabMoveThing}}からも始められる。
2. 物にポインタを合わせると、動かせる物が光る。引いて、置きたい所で離す。影などの重なる物を残して動かすときは、絵の下の{{ui:apple:grabOnlyThis}}を押す。初めは{{ui:apple:grabWithOverlaps}}である。
3. 続けて別の物も動かせる。1 枚で 32 回までで、同じ物を続けて動かす間は 1 回と数える。
4. {{ui:apple:grabKeep}}を押すと、同じ系列の新しい 1 枚になる。{{ui:apple:grabCancel}}か Esc を押すと、元の絵に戻る。動かした物があれば、先に確かめる窓が出る。

{{ui:apple:grabChooseFromList}}を押すと、絵に触れずに、物と 9 つの置き場を選んで動かせる。

絵を拡大しているときは、物の無い所を引くか、スペースキーを押しながら引くと、絵が動く。

動かしている間は、字幕と、その間に使えないボタンが隠れる。残すかやめると元に戻る。3D 表示の間は動かせない。

別の紙にはめ込んだ作品、古い形で描いた作品、描いたときの条件が記録されていない作品では動かせない。残した作品は、色・配色・支持体・てざわり・配置・指示書を変えて推敲でき、物も続けて動かせる。記述から描き直す推敲は、動かした位置が失われるのでできない。

ほかの推敲は、マニュアルの「[推敲する](https://github.com/oikawas/inku-lang/blob/main/manual/ja/image-creation.md#8-推敲する)」と「[推敲の詳細](https://github.com/oikawas/inku-lang/blob/main/docs/guide/revision.ja.md)」にある。
