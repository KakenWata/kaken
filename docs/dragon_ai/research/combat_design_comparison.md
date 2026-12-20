# 『ELDEN RING』と『MONSTER HUNTER』の戦闘設計比較

## 比較の軸

| 観点 | 『ELDEN RING』で観察できる設計 | 『MONSTER HUNTER: WORLD』で確認できる設計 | 本作での読み替え |
|---|---|---|---|
| 個性 | ボスごとに専用の演出・移動・攻撃範囲が異なる。アギール、プラキドサクス、ベールは異なる空間スケールと戦闘テンポを持つ。 | 開発者は個々のモンスターに明確なテーマ／行動モチーフを設けると説明。 | 「遠くの相手に圧をかけ、距離を詰める炎竜」を軸にし、技を状況に結びつける。 |
| 間合い | 巨体・大技・飛翔でプレイヤーの立ち位置を変え、予兆を読んで安全地帯を探す。 | 近接、飛行、突進などの攻撃によりハンターの位置取りを変える。 | 距離帯で攻撃重みと移動速度を変え、遠距離待機を最適解にしない。 |
| リズム | 予備動作、攻撃、位置変化、回復を組み合わせ、学習可能な挑戦にする。 | 開発者は長時間の狩猟で多様性と良いテンポを保つこと、反復テストを説明。 | 攻撃中の追尾を避け、テレグラフ・攻撃・回復を維持。地上滞在を反撃窓にする。 |
| 適応性 | フェーズ演出や特殊移動により、戦闘強度の変化を視覚化する。内部選択ロジックは公開インタビューからは断定しない。 | 開発者は巡回、空腹、遭遇状態や環境反応を説明。 | プレイヤー速度、高度、距離、最近の技、HPフェーズを行動選択に利用する。 |
| 空間 | Xbox Wireのインタビューでは、ボスのゲーム性と登場マップを相互に設計したと明言。 | 生態分布、移動経路、障害物との相互作用をフィールドと合わせて検討。 | 既存アリーナの壁／縁をレイで避ける。広域ナビゲーションや新しい地形システムは追加しない。 |
| 公平性 | 宮崎氏は挑戦を学習・工夫で突破できるものにし、不公平な罰にしない方針を説明。 | プレイテストと調整、複数プレイヤーへの機能検証が報じられている。 | 予兆中に対象を固定し、回避できる攻撃と反撃時間を残す。 |

## 重要な違い

- 『ELDEN RING』のボス戦は、固有の空間・演出・大きな攻撃を通じて個別の試練を組み立てる。公開インタビューが説明するのは主として設計方針であり、各ボスの内部AI条件ではない。
- 『MONSTER HUNTER』は狩猟を長く続ける前提で、生態系・環境移動・行動モチーフ・テンポを並行して設計したと開発者が話している。
- いずれも「常に攻撃するほど賢い」という設計ではない。距離・地形・フェーズに応答しながら、プレイヤーが学び反応できることが重要。

## 本作への結論

現在の課題は、遠距離で安全に攻撃し続けられ、ドラゴンの攻撃選択と移動が距離・直前の技・相手の動きに十分応答しないこと。そこで広範な生態系や新しい状態機械を移植するのではなく、既存技を条件付きで選び、移動の距離帯を調整する。飛翔・接地遷移、予兆・回復、Avian3Dの空間クエリは既存基盤を継続利用する。

## 出典

- 開発者方針: [Xbox Wire Japan](https://news.xbox.com/ja-jp/2022/05/26/elden-ring-interview/)、[PlayStation Blog](https://blog.playstation.com/2022/01/28/an-interview-with-fromsoftwares-hidetaka-miyazki)
- 開発者方針／技術説明: [電撃PlayStation](https://dengekionline.com/elem/000/001/707/1707613/)、[4Gamer](https://www.4gamer.net/games/384/G038421/20171028004/)、[Famitsu GDC 2018報道](https://www.famitsu.com/news/201803/23154202.html)、[Game Developer](https://www.gamedeveloper.com/design/how-capcom-designed-i-monster-hunter-world-i-to-feel-approachable-and-alive)
- ゲーム上の観察用二次資料: [Agheel](https://eldenring.wiki.fextralife.com/Flying+Dragon+Agheel)、[Placidusax](https://eldenring.wiki.fextralife.com/Dragonlord+Placidusax)、[Bayle](https://eldenring.wiki.fextralife.com/Bayle+the+Dread)、[Rathalos](https://monsterhunterworld.wiki.fextralife.com/Rathalos)、[Nergigante](https://monsterhunterworld.wiki.fextralife.com/Nergigante)、[Anjanath](https://monsterhunterworld.wiki.fextralife.com/Anjanath)
