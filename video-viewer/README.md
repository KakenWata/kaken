# COLD COLOSSEUM — Asset Viewer

GitHub Pages で公開するゲーム開発アセットビューア。
HTML / CSS / vanilla JS のみ。バックエンド・ビルド・依存パッケージ不要。

## 構成

```
video-viewer/
  index.html            # エントリポイント
  style.css             # ダークテーマUI（モバイル対応）
  script.js             # カタログ読み込み・フィルタ・プレビュー
  build-registry.ps1    # captures/ をスキャンして assets.json を再生成
  data/
    categories.json     # カテゴリ定義（gameplay / player-skills / particles / scenes / other）
    assets.json         # アセットレジストリ（手動 or スクリプトで管理）
  thumbnails/           # グリッド用サムネイル（動画・画像とも640px jpg）
captures/               # 実アセット（ゲーム側の自動キャプチャ出力）
assets/                 # ゲームアセット（ロゴ・テクスチャ等）
```

## GitHub Pages へのデプロイ

リポジトリ全体を Pages のルートとして公開する場合：

1. Settings → Pages → Source: `Deploy from a branch` → `main` / `/ (root)`
2. ビューアは `https://<user>.github.io/<repo>/video-viewer/` で公開される
3. リポジトリルートに `.nojekyll` を配置済み（Jekyll による `_`/`.` 始まりの
   ファイル除外を無効化）

`gh-pages` ブランチ等で一部だけ公開する場合は、`video-viewer/`・`captures/`・
`assets/`（必要な分）を同じ相対位置にコピーすること。
`assets.json` の `path` はリポジトリルート相対なので、
`video-viewer/` の1つ上に `captures/` `assets/` がある構成を維持すれば動く。

## 使い方

- カテゴリサイドバーで絞り込み（モバイルでは横スクロールのタブ）
- 検索ボックス：名前・説明・タグを対象にインクリメンタル検索
- タグチップ：クリックでタグ絞り込み（もう一度で解除）
- カードクリック：プレビュー。動画は HTML5 `<video>`（H.264/MP4、
  `playsinline` で iOS Safari もインライン再生）、画像はそのまま表示
- `Esc` またはオーバーレイクリック / × ボタンで閉じる

動画は選択された1本だけが読み込まれる（`preload="metadata"`）。
グリッドのサムネイルは `<img loading="lazy">` で遅延読み込み。

## アセットの追加方法

### A. 手動（個別メタデータを付けたい場合）

`data/assets.json` の `assets` 配列に1エントリ追加：

```json
{
  "id": "my-video",
  "name": "サンプル動画",
  "category": "gameplay",
  "type": "video",
  "path": "captures/my_video.mp4",
  "thumbnail": "thumbnails/my-video.jpg",
  "description": "説明文",
  "tags": ["tag1", "tag2"]
}
```

- `type`: `video` / `image` / `file`
- `path`: リポジトリルート相対（ビューアからは `../` 基準で解決）
- `thumbnail`: `video-viewer/` 相対。省略時は画像は自身を、動画はプレースホルダ
- 新カテゴリを増やす場合は `data/categories.json` にも追加

### B. 自動スキャン（手軽だが説明文は自動生成）

```powershell
powershell -File video-viewer/build-registry.ps1
```

- `captures/` を再帰スキャン（`*_frames/` の生フレーム連番は除外）
- `captures/particles/` では同名 `.mp4` がある静止画より動画を優先
- ディレクトリ規約でカテゴリ自動判定：
  `particles/`→particles、`screens/`→scenes、`dragon_*`→gameplay、
  `skill*`→player-skills、それ以外→other
- 既存エントリの `name`/`description`/`tags`/`thumbnail` は保持
- 動画・画像のサムネイルを ffmpeg で自動生成（ffmpeg が PATH に必要）

## 注意

- `captures/dragon_frames/` `captures/skill_frames/` は生フレーム連番のため
  レジストリ対象外（数百枚あるため）。動画化した `.mp4` のみ登録する。
- Git LFS 未使用のため、大きな動画・PNG はそのままリポジトリサイズに乗る。
  GitHub Pages の帯域・リポジトリ上限に注意。
