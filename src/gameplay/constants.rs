use bevy::prelude::*;

// ============================================================================
// ゲームプレイ定数
// ============================================================================

// 移動定数
// sprint アニメの実測歩幅は約4.0m/s で、再生速度は
// 実速度/4.0 に自動スケールされる（上限 LOCOMOTION_CLIP_SPEED_MAX=3.5）。
// つまりアニメが破綻しない速度上限は約 14m/s（DASH_SPEED=12 は余裕あり）。
pub const MOVE_SPEED: f32 = 8.0;
pub const DASH_SPEED: f32 = 12.0;
pub const JUMP_SPEED: f32 = 6.0;
pub const PLAYER_COLLIDER_HALF_HEIGHT: f32 = 0.546;
pub const PLAYER_GROUND_PROBE_START: f32 = 0.1;
pub const PLAYER_GROUND_PROBE_DISTANCE: f32 = 0.4;
pub const MIN_GROUND_NORMAL_Y: f32 = 0.5;

/// true の場合、`ground_probe.rs` の共有グラウンドプローブが
/// IK・アニメーション・足音判定用の下向きレイを1フレーム1回だけ飛ばす。
/// `false` にすると従来のシステムごとのレイキャストに戻る。
pub const SHARED_GROUND_PROBE: bool = true;

/// 足滑り（フットスライド）対策の速度同期モード。
/// - `true`（標準）: アニメーションの再生速度を実移動速度に比例させる
///   （`anim_speed = (horizontal_speed / 基準速度)^0.75`。指数で緩和し、
///   残りの滑りは足IKが補正）。移動速度は従来通り。
/// - `false`: アニメーションは等速(1.0)のまま、移動速度を
///   アニメーション基準速度（`WALK_CLIP_REFERENCE_SPEED`）にクランプする。
///   Mixamoクリップの歩幅が遅く、動かすと滑って見える場合の切替用。
pub const SYNC_ANIMATION_SPEED_TO_MOVEMENT: bool = true;

/// ゲーム開始時に操作チュートリアル（キー一覧オーバーレイ）を表示するか。
/// `false` にするとチュートリアル自体をスポーンしない。
pub const SHOW_CONTROLS_TUTORIAL: bool = true;

/// リザルト画面にドラゴン戦統計・スコア/ランクを表示するか。
/// `false` にすると従来のTIME/BEST表示だけに戻る。
pub const SHOW_RUN_STATS_ON_RESULTS: bool = true;

/// アニメーションで足が床から浮いて見える時、両足の共有ズレ分だけ
/// プレイヤーの視覚ルートを上下に補正するか（ik.rs）。
/// `false` にすると補正せず、アニメーションの見たままになる。
pub const PLAYER_VISUAL_FOOT_GROUNDING: bool = true;

/// オンラインランキング（Supabase Edge Functions）を使うか。
/// `LEADERBOARD_API_URL` が空、またはこれが false の場合は
/// ローカルTOP10（leaderboard.ron）のみが使われる。
pub const ONLINE_LEADERBOARD: bool = true;
/// Edge Function のエンドポイントURL。
/// 例: "https://<project-ref>.supabase.co/functions/v1/leaderboard"
/// セットアップ手順は docs/maintenance/online-leaderboard.md を参照。
pub const LEADERBOARD_API_URL: &str =
    "https://pxzujrehgblbocmjnzcm.supabase.co/functions/v1/leaderboard";

/// 近接攻撃時に swordEffect.png の円弧スラッシュを表示するか。
/// `false` にすると剣振りの見た目エフェクトだけを無効化する
/// （ダメージ・当たり判定には影響しない）。
pub const SWORD_SLASH_ARC_FX: bool = true;

/// ドラゴン戦闘中に専用BGM（sound/gameBGM.mp3）へ切り替えるか。
/// `false` にすると戦闘中も通常BGM（sound/bgm.wav）のまま。
pub const BATTLE_BGM: bool = true;

/// 3Dカメラのトーンマッピングを Blender 4.x 既定の AgX にするか。
/// `true` で `Tonemapping::AgX`（Blender の View Transform=AgX と同系の
/// 表示変換）をTPSカメラとタイトルの3Dカメラへ適用する。
/// `false` で Bevy 既定の TonyMcMapFace に戻る。
/// Blender 側が Filmic 等の旧 View Transform の場合は `false` にするか、
/// `Tonemapping::BlenderFilmic` への変更を検討する。
pub const BLENDER_AGX_TONEMAPPING: bool = true;

/// `src/vfx` の Hero Core 層（カスタムメッシュ＋stylized_*.wgsl）を有効化。
/// `false` にすると共有メッシュ/マテリアルの構築と update_vfx を止める
/// （プリセット spawn 関数自体は残るが描画されない）。
pub const VFX_HERO_CORE: bool = true;

/// `src/vfx` の装飾 Hanabi レイヤー（火花・結晶・霧）を有効化。
/// Hero Core のシルエットには使わない二次/三次レイヤー専用。
pub const VFX_HANABI_DECOR: bool = true;

/// 移動時に剣を背中に固定する（鞘に差す）。
/// `true` にすると移動中（walk/sprint）にguardアニメーションを強ブレンドして
/// 武器を後ろに引く。移動中の激しい剣の振れを抑制するための機能。
pub const SHEATH_SWORD_DURING_MOVEMENT: bool = true;

/// 非戦闘時に剣を背中（Chest ボーン）へ収納し、戦闘時に手へ抜刀する
/// シースル/ドロー機能全体の ON/OFF。`false` にすると従来通り
/// 常に右手に装備されたままになる（設定項目は別途
/// `GameSettings::sword_back_sheath` でユーザーが切替可能）。
/// 収納ポーズ自体の有効/無効は設定側で制御するため、
/// この const は機能の根幹を止めたい時の非常用トグル。
pub const SWORD_BACK_SHEATH: bool = true;

/// `src/vfx` の juice 層（ヒットストップ橋渡し・カメラシェイク・FOVパンチ）を有効化。
pub const VFX_JUICE: bool = true;

/// パリィ・オーラ殻（スキンドメッシュ複製＋Fresnelシェーダ）を有効化。
/// `false` にするとパリィ中の身体発光エフェクト全体が消える
/// （パーティクルやリング等の他レイヤーは影響を受けない）。
/// 旧実装は本体マテリアルをオレンジに差し替えていたため廃止し、
/// 本体を汚さない外殻方式へ置き換えた。
pub const PARRY_AURA_SHELL: bool = true;

/// パリィ成功時、接触面の法線に沿って展開するメッシュリング群
/// （エネルギーリング＋遅延衝撃波リング）を出すか。
/// `false` にすると Hanabi 複合エフェクトのみになる。
pub const PARRY_IMPACT_RINGS: bool = true;

/// パリィ成功の余韻として、接触点から漂う微細な残光粒子
/// （ParryMotes）を遅延発生させるか。
pub const PARRY_AFTERGLOW_MOTES: bool = true;

/// Contact Debug（設定のデバッグ表示）中に、パリィ接触点と
/// 接触面法線をガイド線で可視化するか。
pub const PARRY_CONTACT_DEBUG_LINES: bool = true;

/// ドラゴンの攻撃テレグラフ中、攻撃を出すボーン（頭・尾先端・脚・胸）
/// に追従する「起点グロー」（黄金のジャイロリング＋ポイントライト）
/// を表示するか。`false` にすると従来の地面マーカーのみになる。
pub const DRAGON_ATTACK_ORIGIN_GLOW: bool = true;

/// `src/blender_pipeline` のカメラ既定値（Exposure::BLENDER 挿入）を有効化。
/// Tonemapping は BLENDER_AGX_TONEMAPPING が担当するため別トグル。
pub const BLENDER_PARITY_CAMERA_DEFAULTS: bool = true;

/// 戦闘タイミングバー（パリィ判定窓・回避無敵時間の残り表示、
/// 画面下部中央）を出すか。`false` にすると非表示に戻る。
pub const SHOW_COMBAT_TIMING_BAR: bool = true;

/// パリィ可能攻撃の予兆SE（カメラシャッター音）に上乗せする
/// 追加ゲイン[dB]。テレグラフは「押すべきタイミング」の最重要情報なので、
/// BGM・咆哮・剣振り音に埋もれないよう SFX 基準より持ち上げる。
pub const PARRY_CUE_EXTRA_GAIN_DB: f32 = 4.0;

/// head.glb の髪・ポニテ（NURBSパス系オブジェクト）を
/// 移動加速度と頭の回転に合わせて揺らすか。
/// `false` にすると揺れを行わず静止したままになる。
pub const PLAYER_HAIR_SWAY: bool = true;

/// 通常攻撃（左クリック）を GreatSwordPack のスラッシュアニメーションで
/// 再生するか。`true` で3段コンボ（slash1→slash5→heavy）の実クリップを使い、
/// ヒット判定は剣の実位置＋アニメの速度プロファイル実測ウィンドウに同期する。
/// `false` にすると従来のプロシージャル剣振り
/// （剣の追従オフセット＋腕ボーン補正）に戻る。
pub const GREAT_SWORD_ATTACK_ANIMS: bool = true;
/// 攻撃アニメーションを状況（空中/移動速度/コンボ段階）と
/// 振るたびのランダムで切り替えるか。`false` なら常に
/// コンボ段階固定の3クリップ（slash1→slash5→heavy）を使う。
pub const ATTACK_ANIM_VARIETY: bool = true;
/// アニメーション攻撃中、剣の刃先を手のスイング方向へ合わせる
/// プロシージャル補正を掛けるか。実測では速度推定のブレで
/// 刃がふらつくため既定は false（Hand_R のアニメーション
/// そのままの剣の向き）。見た目を詰める時だけ true にする。
pub const SWORD_ATTACK_BLADE_ALIGN: bool = false;
pub const PITCH_MIN: f32 = -0.9;
pub const PITCH_MAX: f32 = 0.9;

// アセットパス
/// パノラマ空テクスチャ（HDR）。内側から見える球体に貼る。
pub const SKY_PANORAMA_TEXTURE: &str = "3d/sky/DayInTheClouds4k.hdr";
/// GLB スカイボックス。`assets/3d/sky/skybox.glb` を置くと
/// パノラマテクスチャの代わりにこのGLBシーンを空として使う。
pub const SKY_GLB: &str = "3d/sky/skybox.glb";
/// GLB スカイボックスを優先するか。`false` ならパノラマテクスチャを使う。
pub const SKY_USE_GLB: bool = false;

/// パノラマ空テクスチャの明るさ倍率（unlit マテリアルの base_color として掛かる）。
/// Blender レンダリング（blenderDragon.png）の暗いトーンに合わせて 1.0 未満。
pub const SKY_TEXTURE_BRIGHTNESS: f32 = 0.5;

/// ディレクショナルライトの照度 [lux]。
/// Blender レンダリングに合わせた暗めの環境光に調整する値。
pub const SUN_ILLUMINANCE: f32 = 2_200.0;

/// GLB スカイボックスを使うかどうか。
/// `SKY_USE_GLB` が有効でファイルが存在すれば true（パノラマより優先）。
/// 読み込み画面とシーン構築の両方から同じ判定を使う。
pub fn skybox_uses_glb() -> bool {
    SKY_USE_GLB
        && (std::path::Path::new("assets").join(SKY_GLB).exists()
            || std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("assets")
                .join(SKY_GLB)
                .exists())
}
pub const SKY_DOME_ROTATION: Vec3 = Vec3::new(
    std::f32::consts::FRAC_PI_6,
    std::f32::consts::FRAC_PI_6,
    -std::f32::consts::FRAC_PI_3,
);
/// パノラマをワールドY軸まわりに追加で回す角度（ラジアン）。
/// `DayInTheClouds4k.hdr` の明部（雲の切れ間・日差し）が
/// プレイヤーの後方(+Z)を向いていたため、π で前後を入れ替える。
/// 地平線は水平のまま、方位だけが180°回る。
pub const SKY_DOME_YAW_OFFSET: f32 = std::f32::consts::PI;
pub const MAP_GLB: &str = "3d/map/mainMap.glb";
pub const MAP_COL_GLB: &str = "3d/map/mainMap.glb"; // 軽量化のためmainMap_col.glbを使用
pub const DRAGON_GLTF: &str = "3d/dragon/dragon.glb";
/// 炎ブラストのシェーダー近似で使うメッシュ群（炎.blend の
/// 平面.001〜004、Displace適用済み・マテリアル無しでエクスポート済み）。
pub const HONOO_LAYERS_GLB: &str = "3d/dragon/honoo_layers.glb";
/// Blender パーティクルをアニメーションベイクしたブレス炎。
pub const DRAGON_FIRE_BAKED_GLB: &str = "3d/dragon/dragonFire.glb";
/// 炎.blend の連番レンダーを64コマにまとめたフリップブック。
pub const FLAME_FLIPBOOK_TEXTURE: &str = "3d/dragon/flame_flipbook.png";
/// Blenderレンダーから密度・温度・煙量をRGBにパックしたテクスチャ。
pub const FLAME_PACKED_TEXTURE: &str = "3d/dragon/flame_packed.png";
/// 炎.blendのパーティクル密度をスライス格納した3Dボリュームアトラス。
pub const FLAME_VOLUME_ATLAS: &str = "3d/dragon/flame_volume_atlas.png";
/// 炎シェーダーのノイズテクスチャ（512x512 グレースケール、Repeat サンプル）。
pub const FLAME_NOISE_GLB_PATH: &str = "3d/dragon/flame_noise.png";
/// ドラゴンのアニメーションクリップ。プレイヤーと同じくリグを共有する
/// 別GLBを `GltfAssetLabel::Animation(0)` として読み込む。
/// `assets/3d/dragon/animations/<name>.glb` に置くと自動で読み込まれる
/// （存在しないクリップはスキップされ、プレースホルダ表示のままになる）。
pub const DRAGON_ANIMATIONS_DIR: &str = "3d/dragon/animations";
/// ドラゴンのプロシージャル仮アニメーション（dragon/procedural_animation.rs）。
/// 本番GLBクリップが1本でも配置されると自動的に無効化される。
/// 見た目の確認用にOFFにしたい場合は false にする。
pub const DRAGON_PROCEDURAL_ANIMATION: bool = true;
pub const PLAYER_GLB: &str = "3d/player/panime.glb"; // Mixamo互換アニメーションに対応したSiroinoのPCメッシュ。
pub const PLAYER_IDLE_ANIMATION_GLB: &str = "3d/player/animations/converted/idle.glb";
pub const PLAYER_WALK_ANIMATION_GLB: &str = "3d/player/animations/converted/walk.glb";
pub const PLAYER_SPRINT_ANIMATION_GLB: &str = "3d/player/animations/converted/sprint.glb";
pub const PLAYER_SPRINT_LEFT_ANIMATION_GLB: &str = "3d/player/animations/converted/sprint_left.glb";
pub const PLAYER_JOG_DIAGONAL_ANIMATION_GLB: &str =
    "3d/player/animations/converted/jog_diagonal.glb";
pub const PLAYER_SIDE_STEP_ANIMATION_GLB: &str = "3d/player/animations/converted/side_step.glb";
pub const PLAYER_JUMP_ANIMATION_GLB: &str = "3d/player/animations/converted/jump.glb";
pub const PLAYER_ROLL_ANIMATION_GLB: &str = "3d/player/animations/converted/roll.glb";
pub const PLAYER_GUARD_ANIMATION_GLB: &str = "3d/player/animations/converted/guard.glb";
pub const PLAYER_CAST_ANIMATION_GLB: &str = "3d/player/animations/converted/cast.glb";
/// 移動アニメーション（Mixamo "Treadmill Running" をプレイヤーリグへ
/// リターゲットしたもの。tmp_anim/retarget_treadmill.py で生成）。
/// クリップはインプレース（ルートモーションなし）なので、実移動速度に
/// 対する再生速度で足の滑りを合わせる。
pub const PLAYER_RUN_ANIMATION_GLB: &str = "3d/player/animations/converted/run_treadmill.glb";
/// true のとき移動中は walk/sprint の代わりに run_treadmill を使う。
/// false にすると従来の walk/sprint ブレンドに戻る。
pub const USE_TREADMILL_RUN: bool = true;
/// 通常攻撃クリップ（GreatSwordPack 由来）。状況に応じて
/// `player::attack::select_attack_clip` が選ぶ。
/// slash1=水平斬撃、slash3/4=別斬撃、slash5=回転斬り、heavy=溜め叩きつけ、
/// impact=短い打突、spin=回転突進、slide=滑り込み斬り、jump=跳躍叩きつけ。
pub const PLAYER_ATTACK_SLASH1_GLB: &str = "3d/player/animations/converted/attack_slash1.glb";
pub const PLAYER_ATTACK_SLASH3_GLB: &str = "3d/player/animations/converted/attack_slash3.glb";
pub const PLAYER_ATTACK_SLASH4_GLB: &str = "3d/player/animations/converted/attack_slash4.glb";
pub const PLAYER_ATTACK_SLASH5_GLB: &str = "3d/player/animations/converted/attack_slash5.glb";
pub const PLAYER_ATTACK_HEAVY_GLB: &str = "3d/player/animations/converted/attack_heavy.glb";
pub const PLAYER_ATTACK_IMPACT_GLB: &str = "3d/player/animations/converted/attack_impact.glb";
pub const PLAYER_ATTACK_SPIN_GLB: &str = "3d/player/animations/converted/attack_spin.glb";
pub const PLAYER_ATTACK_SLIDE_GLB: &str = "3d/player/animations/converted/attack_slide.glb";
pub const PLAYER_ATTACK_JUMP_GLB: &str = "3d/player/animations/converted/attack_jump.glb";
/// 被弾リアクション（GreatSwordPack "great sword impact (2)" 由来）。
/// 実際の被弾モーション素材が来るまでの暫定フリンチ。
pub const PLAYER_HURT_GLB: &str = "3d/player/animations/converted/hurt.glb";
/// 死亡モーション（GreatSwordPack "two handed sword death" 由来）。
/// HP0後の GameOver 遷移前に再生する。
pub const PLAYER_DEATH_GLB: &str = "3d/player/animations/converted/death.glb";
/// 被弾リアクションアニメーションのON/OFF。
pub const PLAYER_HURT_REACTION: bool = true;
/// 死亡モーション＋遅延GameOverのON/OFF。falseなら従来通り即時遷移。
pub const PLAYER_DEATH_ANIMATION: bool = true;
pub const PLAYER_ANIMATION_GLBS: [&str; 22] = [
    PLAYER_IDLE_ANIMATION_GLB,
    PLAYER_WALK_ANIMATION_GLB,
    PLAYER_SPRINT_ANIMATION_GLB,
    PLAYER_RUN_ANIMATION_GLB,
    PLAYER_SPRINT_LEFT_ANIMATION_GLB,
    PLAYER_JOG_DIAGONAL_ANIMATION_GLB,
    PLAYER_SIDE_STEP_ANIMATION_GLB,
    PLAYER_JUMP_ANIMATION_GLB,
    PLAYER_ROLL_ANIMATION_GLB,
    PLAYER_GUARD_ANIMATION_GLB,
    PLAYER_CAST_ANIMATION_GLB,
    PLAYER_ATTACK_SLASH1_GLB,
    PLAYER_ATTACK_SLASH3_GLB,
    PLAYER_ATTACK_SLASH4_GLB,
    PLAYER_ATTACK_SLASH5_GLB,
    PLAYER_ATTACK_HEAVY_GLB,
    PLAYER_ATTACK_IMPACT_GLB,
    PLAYER_ATTACK_SPIN_GLB,
    PLAYER_ATTACK_SLIDE_GLB,
    PLAYER_ATTACK_JUMP_GLB,
    PLAYER_HURT_GLB,
    PLAYER_DEATH_GLB,
];
pub const SWORD_GLB: &str = "3d/sword.glb";
/// 近接攻撃の円弧スラッシュに使うテクスチャ（assets/ 直下）。
pub const SWORD_EFFECT_TEXTURE: &str = "swordEffect.png";
/// スキルB（氷の範囲攻撃）の見た目に使うクリスタルGLB。
pub const SKILL_CRYSTAL_GLTF: &str = "3d/crystal/crystal.glb";
pub const UI_FONT: &str = "fonts/Orbitron-VariableFont_wght.ttf";
pub const JP_FONT: &str = "fonts/NotoSansJP-VariableFont_wght.ttf";

// --- UI / FX アセット（差し替え可能） ---
/// クエストログのパネル背景。
pub const QUEST_PANEL_TEXTURE: &str = "ui/quest_panel.png";
/// タイトルメニュー：選択中ボタンのプレート。
pub const MENU_BTN_SELECTED_TEXTURE: &str = "ui/menu_btn_selected.png";
/// パーティクル：ソフト円。
pub const FX_SOFT_TEXTURE: &str = "fx/soft.png";
/// パーティクル：速度方向の火花ストリーク。
pub const FX_SPARK_TEXTURE: &str = "fx/spark.png";
/// パーティクル：煙・砂埃。
pub const FX_SMOKE_TEXTURE: &str = "fx/smoke.png";
/// パーティクル：炎。
pub const FX_FLAME_TEXTURE: &str = "fx/flame.png";
/// パーティクル：衝撃リング。
pub const FX_RING_TEXTURE: &str = "fx/ring.png";
/// パーティクル：4点星の瞬き（キラキラ）。
pub const FX_STAR_TEXTURE: &str = "fx/star.png";
/// パーティクル：鋭い菱形シャード（ヒットの破片）。
pub const FX_DIAMOND_TEXTURE: &str = "fx/diamond.png";
/// パーティクル：弧状の斬撃ストリーク。
pub const FX_CRESCENT_TEXTURE: &str = "fx/crescent.png";
