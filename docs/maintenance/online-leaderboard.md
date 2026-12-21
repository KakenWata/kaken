# オンラインランキング（Supabase）セットアップ

ローカルTOP10（`leaderboard.ron`）に加えて、Supabase Edge Functions +
Postgres のグローバルTOP10を表示する機能。未設定でもローカルのみで動く。

## 構成

- `supabase/functions/leaderboard/index.ts` … Edge Function (Deno)。
  `POST` でスコア登録、`GET` で TOP10 返却。Postgres `scores`
  テーブルに保存し、`prune_scores()` で上位100件以外を削る。
- `supabase/migrations/20251221000000_scores.sql` … `scores` テーブル
  作成・ランキング用インデックス・RLS有効化（ポリシーなし＝クライアント
  直アクセス全拒否）・`prune_scores()` 関数。
- `supabase/config.toml` … `verify_jwt = false`（クライアントは JWT を
  持たないため。DB は RLS で保護）。
- クライアント側: `src/menu/leaderboard/online.rs`。
  `ureq` で別スレッドから HTTP 通信し、結果を mpsc → Bevy Resource
  経由でランキングパネルに反映する。

## セットアップ手順

1. Supabase プロジェクトを作成（https://supabase.com）
2. Supabase CLI をインストールしてログイン

   ```powershell
   npm install -g supabase
   supabase login
   ```

3. このリポジトリでプロジェクトにリンク＆マイグレーション適用

   ```powershell
   supabase link --project-ref <project-ref>
   supabase db push
   ```

4. Edge Function をデプロイ

   ```powershell
   supabase functions deploy leaderboard
   ```

   関数は `SUPABASE_URL` を実行時環境変数として自動で受け取る。
   DB接続キーは `DB_SECRET_KEY` シークレットに service role 相当の
   キー（`sb_secret_...`）を設定する（`SUPABASE_` で始まる名前は
   予約語のため設定不可）:

   ```powershell
   npx supabase secrets set DB_SECRET_KEY=<sb_secret_...>
   ```

5. エンドポイントURLを `src/gameplay/constants.rs` の
   `LEADERBOARD_API_URL` に設定

   ```rust
   pub const LEADERBOARD_API_URL: &str =
       "https://<project-ref>.supabase.co/functions/v1/leaderboard";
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
  （ランキング用途としては許容）。
- DB の読み取りは Edge Function（service role）経由のみ。
  `scores` テーブルは RLS 有効・ポリシーなしで anon キーからの
  直アクセスを拒否している。
- `sb_secret_...` 系のキーはサーバー側シークレットとしてのみ扱い、
  リポジトリやクライアントにコミットしないこと。
