# THIRDPARTYNOTICES — COLD COLOSSEUM (kaken)

本ソフトウェアに含まれるサードパーティコンポーネントとアセットの一覧。
最終更新: 2026-12-21

## 1. Rust クレート依存（直接依存）

すべて crates.io から取得。推移的依存を含む全 756 クレートの正確な
バージョンとライセンスは `Cargo.lock` を参照のこと。主要な直接依存の
ライセンスは以下のとおり（いずれも permissive 系で、GPL コードの
同梱・静的リンクはない）。

| クレート | ライセンス |
|---|---|
| bevy 0.19 | MIT OR Apache-2.0 |
| avian3d 0.7 | MIT OR Apache-2.0 |
| bevy_kira_audio 0.26 | MIT OR Apache-2.0 |
| bevy_hanabi 0.19 | MIT OR Apache-2.0 |
| bevy_embedded_assets 0.16 | MIT OR Apache-2.0 |
| bevy-inspector-egui 0.37（オプション） | MIT OR Apache-2.0 |
| ureq 3.6 | MIT OR Apache-2.0 |
| rustls / rustls-webpki | Apache-2.0 OR ISC OR MIT |
| aws-lc-rs / aws-lc-sys | ISC OR Apache-2.0（LLVM 例外付き） |
| serde / serde_json | MIT OR Apache-2.0 |
| ron 0.12 | MIT OR Apache-2.0 |
| rand 0.8 | MIT OR Apache-2.0 |
| image 0.25 | MIT OR Apache-2.0 |
| sysinfo 0.38 | MIT |
| time 0.3 | MIT OR Apache-2.0 |
| winres 0.1 | MIT OR Apache-2.0 |
| embed-resource 3.0 | MIT OR Apache-2.0 |

## 2. 外部ツール（同梱しない）

| ツール | 用途 | ライセンス |
|---|---|---|
| ffmpeg / ffprobe | 動画デコード（パイプ再生）。**本ソフトウェアには同梱しない**。ユーザーが別途インストールしたものを PATH 等から利用する | 利用者の入手元のライセンスに従う（GPL/LGPL ビルドが一般的）。本ソフトウェアとの間でプロセス境界があり、ffmpeg のコードはリンク・同梱されない |

## 3. フォント（SIL Open Font License 1.1）

| フォント | 配置 | ライセンス |
|---|---|---|
| Orbitron（可変ウェイト） | `assets/fonts/Orbitron-VariableFont_wght.ttf` | SIL OFL 1.1 |
| Noto Sans JP（可変ウェイト） | `assets/fonts/NotoSansJP-VariableFont_wght.ttf` | SIL OFL 1.1 |

OFL 1.1 の要点: フォントソフトウェアはソフトウェアと一緒に
バンドル・再配布・販売可能。ただしフォント単体での販売は禁止、
改変版は Reserved Font Name を使えない、ライセンス文の同梱が必要。
全文は本ファイル末尾に掲載。

## 4. ゲーム内アセット

| アセット | 内容 | ライセンス/出所 |
|---|---|---|
| プレイヤー/ドラゴン等のアニメーション | Mixamo FBX を `tmp_anim/convert_all.py` で GLB 変換したもの | Mixamo ライセンス: ゲームプロジェクト内での利用・商用利用は無料で許可。アニメーション素材単体の再配布・ストック提供は不可。本ゲームへの組み込みは許可範囲内 |
| `assets/loading/load.mp4`, `assets/movie/*.mp4` | ローディング/リザルト動画 | 自作（ゲーム内キャプチャ由来） |
| `assets/sound/*.wav`, `assets/sound/bgm.wav` | 効果音・BGM | **出所未確認**。配布前にライセンスを確認し本表を更新すること |
| `assets/3d/**`, `assets/fx/*.png`, `assets/ui/**`, `assets/hud/**`, `assets/logo.png`, `assets/swordEffect.png` | 3Dモデル・テクスチャ・UI画像 | **出所未確認**。同上 |
| `assets/shaders/*.wgsl` | シェーダー | 自作 |
| `kaken.exe.manifest` | 実行マニフェスト | 自作 |

## 5. ライセンス全文: SIL Open Font License 1.1

```
Copyright (c) <dates>, <Copyright Holder> (<URL|email>),
with Reserved Font Name <Reserved Font Name>.

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
https://openfontlicense.org

————————————————————————

SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
————————————————————————

PREAMBLE

The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The fonts,
including any derivative works, can be bundled, embedded, redistributed
and/or sold with any software provided that any reserved names are not used
by derivative works. The fonts and derivatives, however, cannot be released
under any other type of license. The requirement for fonts to remain under
this license does not apply to any document created using the fonts or
their derivatives.

DEFINITIONS

"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may include
source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting – in part or in whole – any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical writer or
other person who contributed to the Font Software.

PERMISSION & CONDITIONS

Permission is hereby granted, free of charge, to any person obtaining a
copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font Software,
subject to the following conditions:

1. Neither the Font Software nor any of its individual components, in
   Original or Modified Versions, may be sold by itself.

2. Original or Modified Versions of the Font Software may be bundled,
   redistributed and/or sold with any software, provided that each copy
   contains the above copyright notice and this license. These can be
   included either as stand-alone text files, human-readable headers or in
   the appropriate machine-readable metadata fields within text or binary
   files as long as those fields can be easily viewed by the user.

3. No Modified Version of the Font Software may use the Reserved Font
   Name(s) unless explicit written permission is granted by the
   corresponding Copyright Holder. This restriction only applies to the
   primary font name as presented to the users.

4. The name(s) of the Copyright Holder(s) or the Author(s) of the Font
   Software shall not be used to promote, endorse or advertise any
   Modified Version, except to acknowledge the contribution(s) of the
   Copyright Holder(s) and the Author(s) or with their explicit written
   permission.

5. The Font Software, modified or unmodified, in part or in whole, must be
   distributed entirely under this license, and must not be distributed
   under any other license. The requirement for fonts to remain under this
   license does not apply to any document created using the Font Software.

TERMINATION

This license becomes null and void if any of the above conditions are not
met.

DISCLAIMER

THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM OTHER DEALINGS
IN THE FONT SOFTWARE.
```

（注: 同梱フォントのコピーライト表記は `assets/fonts/` 内の各フォントの
name テーブルを確認のうえ、リリース時に正式な権利者名へ差し替えること。
Orbitron: Copyright 2018 The Orbitron Project Authors /
Noto Sans JP: Copyright 2014-2021 Adobe / Copyright 2012 Google Inc. 等）
