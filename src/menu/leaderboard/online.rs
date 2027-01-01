//! オンラインランキング（Supabase Edge Functions）連携。
//!
//! エンドポイントは `constants::LEADERBOARD_API_URL`。未設定または
//! `ONLINE_LEADERBOARD=false` の場合は一切通信せず、ローカル
//! TOP10だけが使われる。
//!
//! API 契約（supabase/functions/leaderboard/index.ts と対応）:
//!   POST {url}   body: {"name": "...", "score": 12345, "time_secs": 98.7}
//!   GET  {url}   ->  {"entries": [{"name","score","time_secs"}, ...]}
//!
//! 通信は `std::thread` + `ureq` のブロッキング呼び出しを別スレッドで
//! 行い、結果は mpsc チャネル経由で `poll_online_leaderboard` が
//! `OnlineLeaderboard` リソースへ反映する。メインスレッドは止めない。

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::Duration;

use crate::gameplay::{LEADERBOARD_API_URL, ONLINE_LEADERBOARD};

/// 接続確立のタイムアウト。到達不能なエンドポイントでワーカー
/// スレッドが無制限にブロックされるのを防ぐ。
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// リクエスト全体（接続＋送受信）のタイムアウト。
const GLOBAL_TIMEOUT: Duration = Duration::from_secs(15);

/// タイムアウト設定済みの共有 Agent。接続プールも再利用される。
fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .build(),
        )
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_global(Some(GLOBAL_TIMEOUT))
        .build()
        .new_agent()
}

/// APIが返す1エントリ。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OnlineEntry {
    #[serde(default)]
    pub name: String,
    pub score: u32,
    #[serde(default, alias = "time_secs")]
    pub clear_time_secs: f32,
}

#[derive(Debug, Serialize)]
struct SubmitPayload {
    name: String,
    score: u32,
    time_secs: f32,
}

#[derive(Debug, Deserialize)]
struct TopResponse {
    #[serde(default)]
    entries: Vec<OnlineEntry>,
}

enum OnlineEvent {
    TopResult(Result<Vec<OnlineEntry>, String>),
}

/// オンラインランキングの状態。`version` は取得成功/失敗のたびに進み、
/// UI の再描画トリガに使う。
#[derive(Resource, Default)]
pub struct OnlineLeaderboard {
    /// None=未取得/無効, Some(Ok)=取得済み, Some(Err)=失敗。
    pub entries: Option<Result<Vec<OnlineEntry>, String>>,
    pub version: u64,
}

impl OnlineLeaderboard {
    pub fn status_text(&self) -> String {
        if !online_leaderboard_enabled() {
            return "Offline (local only)".to_string();
        }
        match &self.entries {
            None => "Loading...".to_string(),
            Some(Ok(entries)) if entries.is_empty() => "No records yet".to_string(),
            Some(Ok(_)) => String::new(), // 行は refresh が別途描く
            Some(Err(_)) => "Offline".to_string(),
        }
    }
}

/// パネル初回描画用。Resource がまだ無いタイミングでも使える
/// 静的なステータス文言。
pub fn initial_status_text() -> String {
    if online_leaderboard_enabled() {
        "Loading...".to_string()
    } else {
        "Offline (local only)".to_string()
    }
}

/// 取得スレッドとの mpsc チャネル。Receiver は Sync ではないため
/// Mutex で包む。Sender はスレッドへ move して使う。
#[derive(Resource)]
pub struct OnlineLeaderboardChannel {
    tx: std::sync::mpsc::Sender<OnlineEvent>,
    rx: Mutex<std::sync::mpsc::Receiver<OnlineEvent>>,
}

impl Default for OnlineLeaderboardChannel {
    fn default() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            tx,
            rx: Mutex::new(rx),
        }
    }
}

pub fn online_leaderboard_enabled() -> bool {
    ONLINE_LEADERBOARD && !LEADERBOARD_API_URL.is_empty()
}

/// スコアをオンラインへ送信する。失敗してもローカル記録には影響しない。
pub fn submit_score(player_name: &str, score: u32, clear_time_secs: f32) {
    if !online_leaderboard_enabled() || !clear_time_secs.is_finite() {
        return;
    }
    let url = LEADERBOARD_API_URL.to_string();
    let payload = SubmitPayload {
        name: player_name.chars().take(12).collect(),
        score,
        time_secs: clear_time_secs,
    };
    std::thread::spawn(move || {
        let result = agent()
            .post(&url)
            .send_json(&payload)
            .map(|response| response.status().as_u16())
            .map_err(|error| error.to_string());
        match result {
            Ok(status) if (200..300).contains(&status) => {
                info!("[Leaderboard] online submit ok: {status}");
            }
            Ok(status) => warn!("[Leaderboard] online submit http {status}"),
            Err(error) => warn!("[Leaderboard] online submit failed: {error}"),
        }
    });
}

/// トップ10の取得を別スレッドで開始する。
/// 結果は `poll_online_leaderboard` が `OnlineLeaderboard` へ反映する。
pub fn request_top(channel: &OnlineLeaderboardChannel) {
    if !online_leaderboard_enabled() {
        return;
    }
    let url = LEADERBOARD_API_URL.to_string();
    let tx = channel.tx.clone();
    std::thread::spawn(move || {
        let result = agent()
            .get(&url)
            .call()
            .and_then(|response| response.into_body().read_json::<TopResponse>())
            .map(|top| top.entries)
            .map_err(|error| error.to_string());
        let _ = tx.send(OnlineEvent::TopResult(result));
    });
}

/// チャネルに溜まった結果を `OnlineLeaderboard` へ反映する。
/// メニュー系ステートの Update で毎フレーム呼ぶ。
pub fn poll_online_leaderboard(
    channel: Option<Res<OnlineLeaderboardChannel>>,
    mut state: ResMut<OnlineLeaderboard>,
) {
    let Some(channel) = channel else { return };
    let Ok(rx) = channel.rx.lock() else { return };
    let mut received = false;
    while let Ok(event) = rx.try_recv() {
        received = true;
        match event {
            OnlineEvent::TopResult(result) => {
                if let Err(error) = &result {
                    warn!("[Leaderboard] online top fetch failed: {error}");
                }
                state.entries = Some(result);
            }
        }
    }
    if received {
        state.version = state.version.wrapping_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_edge_function_time_secs_field() {
        let response: TopResponse = serde_json::from_str(
            r#"{"entries":[{"name":"Runner","score":4200,"time_secs":87.5}]}"#,
        )
        .expect("the leaderboard API uses time_secs");

        assert_eq!(response.entries[0].clear_time_secs, 87.5);
    }
}
