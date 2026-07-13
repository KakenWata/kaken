// use bevy::prelude::*;

// use super::*;

// /// Minimum camera distance from player when obstructed
// const CAMERA_MIN_DISTANCE: f32 = 1.5;

// /// Applies pitch rotation to the camera, which is a child of the `LocalPlayer`.
// /// The camera's yaw is determined by the parent player's rotation.
// /// Also handles collision detection to prevent camera clipping through geometry.
// pub(super) fn update_camera_pitch(
//     mut params: ParamSet<(
//         Query<(&LookAngles, &Children, &GlobalTransform), With<LocalPlayer>>,
//         Query<&mut Transform, With<ThirdPersonCamera>>,
//     )>,
//     spatial_query: SpatialQuery,
// ) {
//     let (pitch, player_pos) = if let Ok((look, _, player_transform)) = params.p0().single() {
//         (look.pitch, player_transform.translation())
//     } else {
//         return;
//     };

//     for mut camera_transform in &mut params.p1() {
//         let clamped_pitch = pitch.clamp(PITCH_MIN, PITCH_MAX);

//         // Orbit around the pivot without rotating the offset vector directly.
//         // This keeps the camera above the player when looking up at max pitch.
//         let desired_local_offset = Vec3::new(
//             0.0,
//             CAMERA_HEIGHT_BASE + CAMERA_HORIZONTAL_DIST * clamped_pitch.sin(),
//             CAMERA_HORIZONTAL_DIST * clamped_pitch.cos(),
//         );

//         let desired_world_pos = player_pos + desired_local_offset;

//         let direction = desired_world_pos - player_pos;
//         let distance = direction.length();

//         let mut actual_distance = distance;

//         if distance > 0.01 {
//             let ray_dir = direction / distance;
//             let filter = SpatialQueryFilter::default();
//             if let Some(hit) = spatial_query.cast_ray(
//                 player_pos,
//                 Dir3::new(ray_dir).unwrap_or(Dir3::Z),
//                 distance,
//                 true,
//                 &filter,
//             ) {
//                 actual_distance = (hit.distance - 0.3).max(CAMERA_MIN_DISTANCE);
//             }
//         }

//         let adjusted_offset = if distance > 0.01 {
//             let adjusted_direction = desired_local_offset / distance;
//             adjusted_direction * actual_distance
//         } else {
//             desired_local_offset
//         };

//         camera_transform.translation = adjusted_offset;
//         // Look at the player's feet (origin in local space) to prevent the camera
//         // from clipping through the player model at extreme pitch angles.
//         camera_transform.look_at(Vec3::ZERO, Vec3::Y);
//     }
// }
use bevy::prelude::*;

use super::*;

// ---------------------------------------------------------------------------
// 感覚調整用パラメータ
// ---------------------------------------------------------------------------

/// カメラの初期スポーン位置、および以下のオービット距離・高さの算出元となるオフセット。
pub const CAMERA_LOCAL_OFFSET: Vec3 = Vec3::new(0.0, 2.0, 4.5);

/// デフォルトのカメラオフセットから算出した水平方向のオービット距離。
pub const CAMERA_HORIZONTAL_DIST: f32 = CAMERA_LOCAL_OFFSET.z;
/// ピッチ角0のときのプレイヤー基準のカメラ高さ。
pub const CAMERA_HEIGHT_BASE: f32 = CAMERA_LOCAL_OFFSET.y;
/// ピッチ角の下限（ラジアン）- 見下ろし制限。
pub const PITCH_MIN: f32 = -0.9;
/// ピッチ角の上限（ラジアン）- 見上げ制限。
pub const PITCH_MAX: f32 = 0.9;

/// カメラと障害物表面との間に保つバッファ距離。
const CAMERA_COLLISION_BUFFER: f32 = 0.3;

/// ピボットからのカメラ距離の絶対的な下限値。プレイヤーの体格
/// (コライダー半径 約0.3〜0.4)より十分大きく確保し、この距離を
/// 割り込むとカメラが自キャラにめり込んでしまうラインとする。
/// 【重要】以前はこの下限より「壁のヒット点より手前に出す」制約を
/// 優先していたため、壁が近すぎる隅ではこの下限が無視され、
/// カメラが自キャラの中に埋まっていた。下のロジックで優先順位を
/// 逆転させ、常にこの値を死守するように修正した。
const CAMERA_NEAR_CLIP: f32 = 1.2;

/// カメラの「太さ」を近似するために円周上に配置するプローブレイの半径。
const CAMERA_PROBE_RADIUS: f32 = 0.25;

/// 中心レイに加えて円周上に均等配置するプローブレイの本数。
const CAMERA_PROBE_SAMPLES: usize = 8;

/// 障害物にカメラを引き寄せる際の指数平滑化レート（1秒あたり）。
const CAMERA_PULL_IN_RATE: f32 = 50.0;

/// 障害物がなくなった後、カメラを本来の距離へ戻す際の指数平滑化レート。
const CAMERA_RELEASE_RATE: f32 = 10.0;

/// カメラが注視するプレイヤー基準のローカル高さ。
const CAMERA_LOOK_TARGET_HEIGHT: f32 = 0.7;

/// カメラ位置と注視点の両方に適用する、肩越し構図のための横方向オフセット。
const CAMERA_SHOULDER_OFFSET: f32 = 0.35;

/// 衝突でアームが縮んだ際に許容するFOV拡大の最大倍率。
/// 前回の1.8は「急なズーム」を強調して見せてしまっていたため、
/// より控えめな値に調整し、FOV自体にも別途平滑化をかけることで
/// 変化を滑らかにする。
const CAMERA_MAX_FOV_MULTIPLIER: f32 = 1.35;

/// FOVの変化に対する指数平滑化レート（1秒あたり）。距離の平滑化とは
/// 別に持たせることで、tan関数による非線形な急変化(distanceが
/// NEAR_CLIPに近づくほどFOV補正のカーブが急になる)を緩和し、
/// 「急にズームされる」ように見える体感を防ぐ。
const CAMERA_FOV_LAG_RATE: f32 = 12.0;

/// `LocalPlayer`の子であるカメラにピッチ回転を適用する。
/// カメラのyawは親であるプレイヤーの回転に追従する。
/// 壁や床へのめり込みを防ぐための衝突判定も行う。
///
/// 【衝突時の視点安定化について】
/// カメラの「向き」は衝突による距離短縮とは独立に計算し、常に
/// 非衝突時の理想的な向きを維持する(UE5のSpringArmと同じ考え方)。
///
/// 【近すぎる障害物との優先順位について】
/// UE5のSpringArmは「プローブのヒット点より手前に出す」制約を持つが、
/// プレイヤーが壁の隅などに極端に近づき、ヒット点までの距離が
/// カメラの近接下限(CAMERA_NEAR_CLIP)を下回るケースでは、
/// 「自キャラにめり込ませない」ことを優先し、壁へのごく僅かな
/// クリップは許容する。これは多くのアクションゲームで採用されている
/// トレードオフで、自キャラにカメラがめり込んで視界が乱れる方が、
/// 一瞬壁の裏が僅かに見えるより体感の破綻が大きいため。
///
/// 【近接時の画角(FOV)補正について】
/// アームが縮んで被写体に近づくと、パースペクティブ効果で
/// キャラクターが画面からはみ出てしまうため、距離の縮小比率に応じて
/// FOVを動的に広げる。FOV自体にも専用のラグ(平滑化)をかけることで、
/// 距離が急変しても画角の変化はなめらかになり「急にズームされる」
/// 体感を抑える。
pub(super) fn update_camera_pitch(
    mut params: ParamSet<(
        Query<(Entity, &LookAngles, &Children, &GlobalTransform), With<LocalPlayer>>,
        Query<(&mut Transform, &mut Projection), With<ThirdPersonCamera>>,
    )>,
    spatial_query: SpatialQuery,
    time: Res<Time>,
    mut smoothed_distance: Local<Option<f32>>,
    mut smoothed_fov: Local<Option<f32>>,
    mut base_fov: Local<Option<f32>>,
) {
    let (player_entity, pitch, player_pos) =
        if let Ok((entity, look, _, player_transform)) = params.p0().single() {
            (entity, look.pitch, player_transform.translation())
        } else {
            return;
        };

    for (mut camera_transform, mut projection) in &mut params.p1() {
        let clamped_pitch = pitch.clamp(PITCH_MIN, PITCH_MAX);

        // ピボットを中心にオフセットベクトル自体は回転させず軌道運動させる。
        let desired_local_offset = Vec3::new(
            0.0,
            CAMERA_HEIGHT_BASE + CAMERA_HORIZONTAL_DIST * clamped_pitch.sin(),
            CAMERA_HORIZONTAL_DIST * clamped_pitch.cos(),
        );

        // 肩オフセット・注視点は「衝突していない理想位置」を基準に算出する。
        let look_target = Vec3::new(
            CAMERA_SHOULDER_OFFSET * 0.5,
            CAMERA_LOOK_TARGET_HEIGHT,
            0.0,
        );
        let desired_camera_local_pos = desired_local_offset + Vec3::X * CAMERA_SHOULDER_OFFSET;

        // 理想的な(衝突を考慮しない)カメラの向きを一度だけ計算し、
        // 以降は衝突によるアームの短縮では変化させない。
        let desired_rotation = Transform::from_translation(desired_camera_local_pos)
            .looking_at(look_target, Vec3::Y)
            .rotation;

        let desired_world_pos = player_pos + desired_local_offset;
        let direction = desired_world_pos - player_pos;
        let distance = direction.length();

        let target_distance = if distance > 0.01 {
            let ray_dir = direction / distance;
            let dir = Dir3::new(ray_dir).unwrap_or(Dir3::Z);

            let filter = SpatialQueryFilter::default().with_excluded_entities([player_entity]);

            let up = Vec3::Y;
            let right = dir.cross(up).normalize_or_zero();
            let probe_up = if right.length_squared() > 0.0 {
                right.cross(*dir).normalize_or_zero()
            } else {
                Vec3::X
            };

            let mut closest_hit: Option<f32> = None;

            if let Some(hit) = spatial_query.cast_ray(player_pos, dir, distance, true, &filter) {
                closest_hit = Some(hit.distance);
            }

            for i in 0..CAMERA_PROBE_SAMPLES {
                let angle = (i as f32 / CAMERA_PROBE_SAMPLES as f32) * std::f32::consts::TAU;
                let offset =
                    (right * angle.cos() + probe_up * angle.sin()) * CAMERA_PROBE_RADIUS;
                let origin = player_pos + offset;
                if let Some(hit) = spatial_query.cast_ray(origin, dir, distance, true, &filter) {
                    closest_hit = Some(closest_hit.map_or(hit.distance, |d: f32| d.min(hit.distance)));
                }
            }

            match closest_hit {
                Some(hit_distance) => {
                    let buffered = hit_distance - CAMERA_COLLISION_BUFFER;
                    if buffered >= CAMERA_NEAR_CLIP {
                        // 通常ケース: バッファを引いても近接下限より
                        // 余裕があるので、ヒット点の手前に安全に配置できる。
                        buffered
                    } else {
                        // 隅などでバッファ後の距離が近接下限を割り込む場合。
                        // ここが今回の修正の要: 「壁の裏を見せない」制約より
                        // 「自キャラにめり込ませない」制約を優先し、
                        // 近接下限を死守する(壁へのごく僅かなクリップは許容)。
                        CAMERA_NEAR_CLIP
                    }
                }
                None => distance,
            }
        } else {
            distance
        };

        // 非対称な平滑化: 障害物に当たった瞬間は素早く詰め、
        // なくなったらゆっくり戻す。
        let previous_distance = smoothed_distance.unwrap_or(target_distance);
        let rate = if target_distance < previous_distance {
            CAMERA_PULL_IN_RATE
        } else {
            CAMERA_RELEASE_RATE
        };
        let t = 1.0 - (-rate * time.delta_secs()).exp();
        let current_distance = previous_distance + (target_distance - previous_distance) * t;
        *smoothed_distance = Some(current_distance);

        let adjusted_offset = if distance > 0.01 {
            let adjusted_direction = desired_local_offset / distance;
            adjusted_direction * current_distance
        } else {
            desired_local_offset
        };

        camera_transform.translation = adjusted_offset + Vec3::X * CAMERA_SHOULDER_OFFSET;
        camera_transform.rotation = desired_rotation;

        if let Projection::Perspective(perspective) = projection.as_mut() {
            let reference_fov = *base_fov.get_or_insert(perspective.fov);

            let shrink_ratio = if current_distance > 0.01 {
                (distance / current_distance).clamp(1.0, CAMERA_MAX_FOV_MULTIPLIER)
            } else {
                CAMERA_MAX_FOV_MULTIPLIER
            };

            let target_half_tan = (reference_fov * 0.5).tan() * shrink_ratio;
            let target_fov = (target_half_tan.atan() * 2.0).min(std::f32::consts::PI * 0.9);

            // FOVそのものにもラグをかけ、距離の変化とタイミングをずらす
            // ことで「距離が縮んだ瞬間に画角も一緒に跳ねる」体感を防ぐ。
            let prev_fov = smoothed_fov.unwrap_or(target_fov);
            let fov_t = 1.0 - (-CAMERA_FOV_LAG_RATE * time.delta_secs()).exp();
            let new_fov = prev_fov + (target_fov - prev_fov) * fov_t;
            *smoothed_fov = Some(new_fov);

            perspective.fov = new_fov;
        }
    }
}