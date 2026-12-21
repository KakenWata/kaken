# オンラインランキング（Firebase）セットアップ

ローカルTOP10（`leaderboard.ron`）に加えて、Firebase Cloud Functions +
Firestore のグローバルTOP10を表示する機能。未設定でもローカルのみで動く。

## 構成

- `firebase/functions/index.js` … Cloud Functions (v2, HTTPS)。
  `POST` でスコア登録、`GET` で TOP10 返却。Firestore `scores`
  コレクションに保存し、101件目以降は書き込み時に削る。
- `firebase/firestore.rules` … クライアント直アクセス全拒否
  （Admin SDK 経由のみ）。
- クライアント側: `src/menu/leaderboard/online.rs`。
  `ureq` で別スレッドから HTTP 通信し、結果を mpsc → Bevy Resource
  経由でランキングパネルに反映する。

## セットアップ手順

1. Firebase プロジェクトを作成（https://console.firebase.google.com）
2. Blaze（従量課金）プランへアップグレード
   ※ Cloud Functions のデプロイに必要。無料枠内でほぼ収まる。
3. Firestore Database を作成（asia-northeast1 推奨）
4. Firebase CLI をインストールしてログイン

   ```powershell
   npm install -g firebase-tools
   firebase login
   ```

5. このリポジトリの `firebase/` で初期化＆デプロイ

   ```powershell
   cd firebase
   firebase use --add        # プロジェクトを選択
   cd functions; npm install; cd ..
   firebase deploy --only functions,firestore
   ```

6. デプロイ後に表示される Function URL を
   `src/gameplay/constants.rs` の `LEADERBOARD_API_URL` に設定

   ```rust
   pub const LEADERBOARD_API_URL: &str =
       "https://asia-northeast1-<project>.cloudfunctions.net/leaderboard";
   ```

   `ONLINE_LEADERBOARD` は既定で `true`。止めたい場合は `false`。

## 動作

- GameClear 時: ローカル記録（`leaderboard.ron`）と同時に
  `submit_score` が POST を投げる（失敗してもローカルは無事）。
- RANKING パネルを開くと GET で GLOBAL TOP 10 を取得し、
  LOCAL TOP 10 の下に表示する。未接続時は "Offline" 表示。
- 名前は GameClear/GameOver の結果パネルとタイトルの
  RANKING パネル内の入力欄で編集でき、`player_name.txt` に保存。
  GameClear で入力を変えると、そのランの記録名も更新される。

## 注意

- APIキーやシークレットはクライアントに埋め込まない。
  誰でも POST できるためスコアの改ざんは防げない
  （ランキング用途としては許容。厳密にするなら App Check 導入）。
- Firestore の読み取りは Function 経由のみ。ルールで直アクセス禁止。
