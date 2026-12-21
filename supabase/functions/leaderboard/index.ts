// COLD COLOSSEUM オンラインランキング API（Supabase Edge Functions）
//
//   POST /leaderboard  {"name":"...","score":12345,"time_secs":98.7}
//   GET  /leaderboard  -> {"entries":[{"name","score","time_secs"}, ...]}
//
// デプロイ: supabase functions deploy leaderboard
// エンドポイントは constants::LEADERBOARD_API_URL に設定する。
// DBスキーマは supabase/migrations/ の scores テーブルを参照。
// RLS有効・ポリシーなしのため anon キーからの直アクセスは不可。
// 本関数は service role で接続するため verify_jwt=false で公開する。

import { createClient } from "jsr:@supabase/supabase-js@2";

const SUPABASE_URL = Deno.env.get("SUPABASE_URL") ?? "";
// 新APIキー体系では SUPABASE_* 名のシークレットを設定できないため、
// service role 相当のキーは DB_SECRET_KEY シークレットで渡す。
const SERVICE_ROLE_KEY =
  Deno.env.get("DB_SECRET_KEY") ?? Deno.env.get("SUPABASE_SERVICE_ROLE_KEY") ?? "";

const TABLE = "scores";
const TOP_LIMIT = 10;
const KEEP_LIMIT = 100;
const MAX_NAME_LEN = 12;
const MAX_SCORE = 1_000_000;
const MAX_TIME_SECS = 86_400; // 24h

const db = createClient(SUPABASE_URL, SERVICE_ROLE_KEY, {
  auth: { persistSession: false, autoRefreshToken: false },
});

const CORS_HEADERS = {
  "Access-Control-Allow-Origin": "*",
  "Access-Control-Allow-Methods": "GET, POST, OPTIONS",
  "Access-Control-Allow-Headers": "Content-Type",
};

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { ...CORS_HEADERS, "Content-Type": "application/json" },
  });
}

function sanitizeName(name: unknown): string {
  if (typeof name !== "string") return "PLAYER";
  const cleaned = name.replace(/[\s\p{C}]/gu, "").slice(0, MAX_NAME_LEN);
  return cleaned.length > 0 ? cleaned : "PLAYER";
}

interface ValidEntry {
  name: string;
  score: number;
  time_secs: number;
}

function validPayload(body: unknown): ValidEntry | null {
  if (!body || typeof body !== "object") return null;
  const b = body as Record<string, unknown>;
  const score = Number(b.score);
  const timeSecs = Number(b.time_secs ?? b.clear_time_secs);
  if (!Number.isFinite(score) || score < 0 || score > MAX_SCORE) return null;
  if (!Number.isFinite(timeSecs) || timeSecs < 0 || timeSecs > MAX_TIME_SECS) {
    return null;
  }
  return { name: sanitizeName(b.name), score: Math.floor(score), time_secs: timeSecs };
}

async function fetchTop(): Promise<ValidEntry[]> {
  const { data, error } = await db
    .from(TABLE)
    .select("name,score,time_secs")
    .order("score", { ascending: false })
    .order("time_secs", { ascending: true })
    .limit(TOP_LIMIT);
  if (error) throw error;
  return (data ?? []) as ValidEntry[];
}

Deno.serve(async (req) => {
  if (req.method === "OPTIONS") {
    return new Response(null, { status: 204, headers: CORS_HEADERS });
  }

  try {
    if (req.method === "GET") {
      return json({ entries: await fetchTop() });
    }

    if (req.method === "POST") {
      const entry = validPayload(await req.json().catch(() => null));
      if (!entry) {
        return json({ error: "invalid payload" }, 400);
      }
      const { error } = await db.from(TABLE).insert(entry);
      if (error) throw error;
      // 肥大化防止: 上位 KEEP_LIMIT 件だけ残す（migration の prune_scores）。
      const { error: pruneError } = await db.rpc("prune_scores");
      if (pruneError) console.error("prune_scores failed", pruneError);
      return json({ ok: true });
    }

    return json({ error: "method not allowed" }, 405);
  } catch (error) {
    console.error("leaderboard error", error);
    return json({ error: "internal error" }, 500);
  }
});
