//! CPU / FPS / GPU / メモリ使用量を表示するパフォーマンスオーバーレイ。
//!
//! Dev タブの "Perf Overlay" トグル（`GameSettings::show_perf_overlay`）で
//! 表示/非表示を切り替える。計測は 0.25 秒ごとにまとめて行い、
//! 毎フレームの sysinfo 走査を避ける。

use bevy::prelude::*;
use bevy::render::renderer::{RenderAdapterInfo, RenderDevice};

use crate::menu::settings::GameSettings;

const UPDATE_INTERVAL_SECONDS: f32 = 0.25;

#[derive(Component)]
pub(crate) struct PerfOverlayRoot;

#[derive(Component)]
pub(crate) struct PerfOverlayText;

/// 計測値のスロットリングと集計を保持するリソース。
#[derive(Resource)]
pub(crate) struct PerfMonitor {
    system: sysinfo::System,
    pid: sysinfo::Pid,
    elapsed_seconds: f32,
    frame_count: u32,
    /// 直近の確定値（テキスト表示用）。
    fps: f32,
    cpu_percent: f32,
    process_memory_bytes: u64,
    ram_used_bytes: u64,
    ram_total_bytes: u64,
    gpu_allocated_bytes: u64,
    gpu_reserved_bytes: u64,
    gpu_name: String,
}

impl Default for PerfMonitor {
    fn default() -> Self {
        Self {
            system: sysinfo::System::new(),
            pid: sysinfo::Pid::from_u32(std::process::id()),
            elapsed_seconds: 0.0,
            frame_count: 0,
            fps: 0.0,
            cpu_percent: 0.0,
            process_memory_bytes: 0,
            ram_used_bytes: 0,
            ram_total_bytes: 0,
            gpu_allocated_bytes: 0,
            gpu_reserved_bytes: 0,
            gpu_name: String::new(),
        }
    }
}

pub(crate) fn setup_perf_overlay(mut commands: Commands, settings: Res<GameSettings>) {
    let visibility = if settings.show_perf_overlay {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };

    commands
        .spawn((
            PerfOverlayRoot,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(16.0),
                left: Val::Px(16.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            visibility,
            BorderColor::all(Color::srgba(0.95, 0.75, 0.35, 0.45)),
            BackgroundColor(Color::srgba(0.05, 0.05, 0.08, 0.78)),
            ZIndex(100),
        ))
        .with_children(|root| {
            root.spawn((
                PerfOverlayText,
                Text::new("Perf: --"),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::srgba(0.95, 0.9, 0.75, 0.95)),
            ));
        });
}

pub(crate) fn sync_perf_overlay_visibility(
    settings: Res<GameSettings>,
    mut query: Query<&mut Visibility, With<PerfOverlayRoot>>,
) {
    if !settings.is_changed() {
        return;
    }

    for mut visibility in &mut query {
        *visibility = if settings.show_perf_overlay {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

fn gib(bytes: u64) -> f32 {
    bytes as f32 / (1024.0 * 1024.0 * 1024.0)
}

fn mebibytes(bytes: u64) -> f32 {
    bytes as f32 / (1024.0 * 1024.0)
}

/// 0.25 秒ごとに CPU/メモリ/GPU を再計測し、テキストを更新する。
pub(crate) fn update_perf_overlay(
    time: Res<Time>,
    settings: Res<GameSettings>,
    render_device: Res<RenderDevice>,
    adapter_info: Res<RenderAdapterInfo>,
    mut monitor: ResMut<PerfMonitor>,
    mut text_query: Query<&mut Text, With<PerfOverlayText>>,
) {
    // KAKEN_FPS_LOG=1 の計測時はオーバーレイ非表示でもメトリクスを更新する。
    let log_enabled = std::env::var_os("KAKEN_FPS_LOG").is_some();
    if !settings.show_perf_overlay && !log_enabled {
        return;
    }

    monitor.elapsed_seconds += time.delta_secs();
    monitor.frame_count += 1;
    if monitor.elapsed_seconds < UPDATE_INTERVAL_SECONDS {
        return;
    }

    let interval = monitor.elapsed_seconds;
    monitor.fps = monitor.frame_count as f32 / interval;
    monitor.elapsed_seconds = 0.0;
    monitor.frame_count = 0;

    let pid = monitor.pid;
    monitor
        .system
        .refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    if let Some(process) = monitor.system.process(pid) {
        let cpu = process.cpu_usage();
        let memory = process.memory();
        monitor.cpu_percent = cpu;
        monitor.process_memory_bytes = memory;
    }
    monitor.system.refresh_memory();
    monitor.ram_used_bytes = monitor.system.used_memory();
    monitor.ram_total_bytes = monitor.system.total_memory();

    if let Some(report) = render_device.wgpu_device().generate_allocator_report() {
        monitor.gpu_allocated_bytes = report.total_allocated_bytes;
        monitor.gpu_reserved_bytes = report.total_reserved_bytes;
    }
    if monitor.gpu_name.is_empty() {
        monitor.gpu_name = adapter_info.0.name.clone();
    }

    // KAKEN_FPS_LOG=1 で計測用にメトリクスをログへ出す（perf_measure 系用）。
    // cpu/mem/gpu はこの時点で最新値が入っている。
    if log_enabled {
        info!(
            "[Perf] fps={:.1} frame_ms={:.2} cpu={:.1}% proc_mem={:.0}MiB gpu_alloc={:.0}MiB",
            monitor.fps,
            1000.0 / monitor.fps.max(0.001),
            monitor.cpu_percent,
            mebibytes(monitor.process_memory_bytes),
            mebibytes(monitor.gpu_allocated_bytes),
        );
    }

    if !settings.show_perf_overlay {
        return;
    }

    let gpu_line = if monitor.gpu_name.is_empty() {
        format!(
            "GPU Mem: {:.0} MiB (確保 {:.0} MiB)",
            mebibytes(monitor.gpu_allocated_bytes),
            mebibytes(monitor.gpu_reserved_bytes)
        )
    } else {
        format!(
            "GPU: {} / Mem {:.0} MiB (確保 {:.0} MiB)",
            monitor.gpu_name,
            mebibytes(monitor.gpu_allocated_bytes),
            mebibytes(monitor.gpu_reserved_bytes)
        )
    };

    let text = format!(
        "FPS: {:.0}   CPU: {:.1}%\nRAM: {:.1}/{:.1} GB   Proc: {:.0} MiB\n{}",
        monitor.fps,
        monitor.cpu_percent,
        gib(monitor.ram_used_bytes),
        gib(monitor.ram_total_bytes),
        mebibytes(monitor.process_memory_bytes),
        gpu_line,
    );

    for mut label in &mut text_query {
        if label.0 != text {
            **label = text.clone();
        }
    }
}
