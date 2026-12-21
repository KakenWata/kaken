// COLD COLOSSEUM オンラインランキング API
//
//   POST /leaderboard  {"name":"...","score":12345,"time_secs":98.7}
//   GET  /leaderboard  -> {"entries":[{"name","score","time_secs"}, ...]}
//
// デプロイ: firebase deploy --only functions,firestore
// エンドポイントは constants::LEADERBOARD_API_URL に設定する。

const { onRequest } = require("firebase-functions/v2/https");
const { initializeApp } = require("firebase-admin/app");
const { getFirestore } = require("firebase-admin/firestore");

initializeApp();
const db = getFirestore();

const COLLECTION = "scores";
const TOP_LIMIT = 10;
const MAX_NAME_LEN = 12;
const MAX_SCORE = 1_000_000;
const MAX_TIME_SECS = 86_400; // 24h

function sanitizeName(name) {
  if (typeof name !== "string") return "PLAYER";
  const cleaned = name.replace(/[\s\p{C}]/gu, "").slice(0, MAX_NAME_LEN);
  return cleaned.length > 0 ? cleaned : "PLAYER";
}

function validPayload(body) {
  if (!body || typeof body !== "object") return null;
  const score = Number(body.score);
  const timeSecs = Number(body.time_secs ?? body.clear_time_secs);
  if (!Number.isFinite(score) || score < 0 || score > MAX_SCORE) return null;
  if (!Number.isFinite(timeSecs) || timeSecs < 0 || timeSecs > MAX_TIME_SECS) return null;
  return { name: sanitizeName(body.name), score: Math.floor(score), time_secs: timeSecs };
}

async function fetchTop() {
  const snapshot = await db
    .collection(COLLECTION)
    .orderBy("score", "desc")
    .orderBy("time_secs", "asc")
    .limit(TOP_LIMIT)
    .get();
  return snapshot.docs.map((doc) => {
    const d = doc.data();
    return { name: d.name, score: d.score, time_secs: d.time_secs };
  });
}

exports.leaderboard = onRequest(async (req, res) => {
  // CORS はブラウザクライアント用。ネイティブexeからは不要だが無害。
  res.set("Access-Control-Allow-Origin", "*");
  res.set("Access-Control-Allow-Methods", "GET, POST, OPTIONS");
  res.set("Access-Control-Allow-Headers", "Content-Type");
  if (req.method === "OPTIONS") {
    res.status(204).send("");
    return;
  }

  try {
    if (req.method === "GET") {
      const entries = await fetchTop();
      res.json({ entries });
      return;
    }

    if (req.method === "POST") {
      const entry = validPayload(req.body);
      if (!entry) {
        res.status(400).json({ error: "invalid payload" });
        return;
      }
      await db.collection(COLLECTION).add({
        ...entry,
        created_at: new Date().toISOString(),
      });
      // 肥大化防止: 上位100件だけ残す。POST ごとに1件しか増えないので
      // 「101位を1件消す」で定常的に上限が保たれる。
      const top = await db
        .collection(COLLECTION)
        .orderBy("score", "desc")
        .orderBy("time_secs", "asc")
        .limit(101)
        .get();
      if (top.docs.length > 100) {
        await top.docs[100].ref.delete();
      }
      res.json({ ok: true });
      return;
    }

    res.status(405).json({ error: "method not allowed" });
  } catch (error) {
    console.error("leaderboard error", error);
    res.status(500).json({ error: "internal error" });
  }
});
