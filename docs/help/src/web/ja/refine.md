## 推敲する

{{include:shared/refine-idea}}

ここでは、LLM を使わない{{ui:web:workActionColorArrangement}}で子を作る。

1. {{ui:web:tabCanvas}}のタブで、作品の右上の{{ui:web:workActionRefine}}を押す。{{ui:web:workActionMenuTitle}}のメニューが開く。
2. {{ui:web:workActionGroupLook}}の群の{{ui:web:workActionColorArrangement}}を押す。

{{capture:refine-menu}}

3. 開いた窓に、配色の候補が 8 案並ぶ。ほかの案を見るときは{{ui:web:colorArrangementNext}}を押す。
4. 気に入った候補の右上の丸いボタン（＋）を押して選ぶ。いくつ選んでもよい。
5. {{ui:web:refineSaveAndClose}}を押す。

{{capture:color-arrangement}}

選んだ候補は、元の作品の子として履歴に保存される。右の{{ui:web:canvasTabLineage}}のタブで、親と子のつながりを見られる。

### 絵の中の物を動かす

保存した自分の作品では、絵の中の物を引いて動かせる。元の作品は変わらず、LLM は使わない。

1. 絵の左下の{{ui:web:grabMoveThing}}（掴む手のボタン）を押す。{{ui:web:workActionRefine}}のメニューの{{ui:web:grabMoveThing}}からも始められる。
2. 物を引いて、置きたい所で離す。影などの重なる物を残して動かすときは、絵の下の{{ui:web:grabOnlyThis}}を押す。初めは{{ui:web:grabWithOverlaps}}である。
3. 続けて別の物も動かせる。1 枚で 32 回までで、同じ物を続けて動かす間は 1 回と数える。
4. {{ui:web:grabKeep}}を押すと、同じ系列の新しい 1 枚になる。{{ui:web:grabCancel}}を押すと、元の絵に戻る。物を動かした後は確かめの窓が出るので、{{ui:web:grabLeaveRun}}を押す。

{{ui:web:grabChooseFromList}}を押すと、絵に触れずに、物と 9 つの置き場を選んで動かせる。キーボードだけでも使える。

動かしている間は、字幕と、その間に使えないボタンが隠れる。残すかやめると元に戻る。

別の紙にはめ込んだ作品、古い形で描いた作品、描いたときの条件が記録されていない作品では動かせない。残した作品は、色・配色・支持体・てざわり・配置・指示書を変えて推敲でき、物も続けて動かせる。記述から描き直す推敲は、動かした位置が失われるのでできない。

ほかの推敲は、マニュアルの「[推敲する](https://github.com/oikawas/inku-lang/blob/main/manual/ja/image-creation.md#8-推敲する)」と「[推敲の詳細](https://github.com/oikawas/inku-lang/blob/main/docs/guide/revision.ja.md)」にある。
