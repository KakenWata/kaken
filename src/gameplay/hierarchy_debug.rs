//! B0004（ChildOf の親に必須コンポーネントが無い）警告の発生源を
//! 特定する診断システム。`KAKEN_DEBUG_HIERARCHY=1` のときだけ動作する。
//! 通常運用ではフレームあたり1回のフラグ確認のみで早期returnする。
//!
//! B0004 の実体: bevy_transform の
//! `ValidateParentHasComponentPlugin<GlobalTransform>` と
//! bevy_camera の `ValidateParentHasComponentPlugin<InheritedVisibility>`
//! が、`ChildOf` を持つ子に対象コンポーネントが挿入された時点で
//! 親に同コンポーネントが無いと `Last` で警告する。
//! `InheritedVisibility` は `Visibility` の required component なので、
//! 実際の不整合は「可視性を持つ子が、Visibility を持たない親の下に
//! ぶら下がっている」ことを意味する。
//!
//! コンポーネント名は bevy debug feature 無しでは匿名化されるため、
//! 既知のプロジェクト/bevy コンポーネントの有無をマーカーとして記録する。

use bevy::prelude::*;
use std::collections::HashSet;
use std::sync::OnceLock;

use crate::gameplay::breakable::BreakableBarrel;
use crate::gameplay::character::damage::{DamageNumber, DamageNumberLayer, ParryPopupText};
use crate::gameplay::dragon::attack::{
    DragonAttack, DragonLunge, DragonSwoop, TelegraphMarker, TelegraphTimingRing,
};
use crate::gameplay::dragon::crystal::{ArenaCenter, BreakableCrystal, CrystalLinkBeam, CrystalWave};
use crate::gameplay::dragon::origin_glow::AttackOriginGlow;
use crate::gameplay::fx::flame::FlameVisual;
use crate::gameplay::fx::hit_stop::HitStop;
use crate::gameplay::fx::parry_impact::ParryImpactRing;
use crate::gameplay::fx::particles::{DelayedEffect, FxLifetime};
use crate::gameplay::fx::screen_pulse::ParryScreenPulse;
use crate::gameplay::fx::slash_arc::SlashArcFx;
use crate::gameplay::player::attack::{HomingSword, SwordAttack};
use crate::gameplay::player::skill::IceConeAttack;
use crate::gameplay::player::weapon::HeldSword;
use crate::gameplay::{Dragon, GameplayEntity, LocalPlayer, Player, SkyDome, ThirdPersonCamera};

#[derive(Resource, Default)]
struct HierarchyWarned {
    entities: HashSet<(Entity, &'static str)>,
}

fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var_os("KAKEN_DEBUG_HIERARCHY").is_some())
}

fn entity_name(world: &World, entity: Entity) -> String {
    world
        .get::<Name>(entity)
        .map(|n| n.as_str().to_string())
        .unwrap_or_else(|| "<unnamed-or-despawned>".to_string())
}

/// コンポーネント名が匿名化されるため、既知コンポーネントの有無で
/// エンティティの種類を推定するマーカー一覧。
fn markers(world: &World, entity: Entity) -> Vec<&'static str> {
    let mut out = Vec::new();
    let mut check = |label: &'static str, present: bool| {
        if present {
            out.push(label);
        }
    };
    macro_rules! m {
        ($label:literal, $ty:ty) => {
            check($label, world.get::<$ty>(entity).is_some())
        };
    }
    // ゲームプレイのルートマーカー
    m!("GameplayEntity", GameplayEntity);
    m!("Player", Player);
    m!("LocalPlayer", LocalPlayer);
    m!("Dragon", Dragon);
    m!("ThirdPersonCamera", ThirdPersonCamera);
    m!("SkyDome", SkyDome);
    // 戦闘・UI
    m!("DamageNumber", DamageNumber);
    m!("DamageNumberLayer", DamageNumberLayer);
    m!("ParryPopupText", ParryPopupText);
    m!("HeldSword", HeldSword);
    m!("SwordAttack", SwordAttack);
    m!("HomingSword", HomingSword);
    m!("IceConeAttack", IceConeAttack);
    // ドラゴン
    m!("DragonAttack", DragonAttack);
    m!("TelegraphMarker", TelegraphMarker);
    m!("TelegraphTimingRing", TelegraphTimingRing);
    m!("DragonLunge", DragonLunge);
    m!("DragonSwoop", DragonSwoop);
    m!("AttackOriginGlow", AttackOriginGlow);
    m!("BreakableCrystal", BreakableCrystal);
    m!("CrystalWave", CrystalWave);
    m!("CrystalLinkBeam", CrystalLinkBeam);
    m!("ArenaCenter", ArenaCenter);
    // 破壊・FX
    m!("BreakableBarrel", BreakableBarrel);
    m!("HitStop", HitStop);
    m!("ParryImpactRing", ParryImpactRing);
    m!("SlashArcFx", SlashArcFx);
    m!("FxLifetime", FxLifetime);
    m!("DelayedEffect", DelayedEffect);
    m!("ParryScreenPulse", ParryScreenPulse);
    m!("FlameVisual", FlameVisual);
    // bevy 標準（見た目系）
    m!("Mesh3d", Mesh3d);
    m!("Text2d", Text2d);
    m!("ImageNode", ImageNode);
    m!("Node", Node);
    m!("Button", Button);
    m!("Text", Text);
    m!("Sprite", Sprite);
    m!("DirectionalLight", DirectionalLight);
    m!("PointLight", PointLight);
    m!("SpotLight", SpotLight);
    m!("Camera", Camera);
    m!("Audio", bevy_kira_audio::prelude::Audio);
    m!("WorldAssetRoot", WorldAssetRoot);
    m!("Collider", avian3d::prelude::Collider);
    m!("RigidBody", avian3d::prelude::RigidBody);
    m!("Name", Name);
    m!("ChildOf", ChildOf);
    m!("Children", Children);
    m!("Visibility", Visibility);
    m!("InheritedVisibility", InheritedVisibility);
    m!("GlobalTransform", GlobalTransform);
    out
}

/// `ChildOf` を持つ子が持つが親に無いコンポーネントを検出する。
/// B0004 の対象は GlobalTransform / InheritedVisibility の2種。
pub fn diagnose_broken_childof(world: &mut World) {
    if !enabled() {
        return;
    }

    let mut query = world.query::<Entity>();
    let mut offenders: Vec<(Entity, Entity, &'static str)> = Vec::new();
    for entity in query.iter(world) {
        let Some(child_of) = world.get::<ChildOf>(entity) else {
            continue;
        };
        let parent = child_of.parent();
        if world.get::<GlobalTransform>(entity).is_some()
            && world.get::<GlobalTransform>(parent).is_none()
        {
            offenders.push((entity, parent, "GlobalTransform"));
        }
        if world.get::<InheritedVisibility>(entity).is_some()
            && world.get::<InheritedVisibility>(parent).is_none()
        {
            offenders.push((entity, parent, "InheritedVisibility"));
        }
    }
    drop(query);

    if offenders.is_empty() {
        return;
    }

    // ワールドの不変借用と Resource の可変借用を同時に持てないため、
    // 警告済みセットは一時的に取り出して最後に戻す。
    let mut warned = world
        .remove_resource::<HierarchyWarned>()
        .unwrap_or_default();

    for (entity, parent, missing) in offenders {
        if !warned.entities.insert((entity, missing)) {
            continue;
        }
        warn!(
            "[HierarchyDebug] B0004 missing={missing} child={entity} child_name={:?} parent={parent} parent_name={:?}\n  child_markers={:?}\n  parent_markers={:?}",
            entity_name(world, entity),
            entity_name(world, parent),
            markers(world, entity),
            markers(world, parent),
        );
    }

    world.insert_resource(warned);
}
