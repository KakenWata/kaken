use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};

const LOADING_VIDEO_BYTES: &[u8] = include_bytes!("../../assets/loading/load.mp4");

pub(super) struct VideoStream {
    child: Child,
    stdout: ChildStdout,
    ffmpeg: PathBuf,
    video_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub fps: f32,
    pub duration: f32,
    pub playhead: f32,
    pub frame_index: u32,
    pub finished: bool,
    /// 読み込み中は動画がアセットより短い場合にループする。
    /// アセット読み込み完了後は false にして最後まで再生しきる。
    pub loop_playback: bool,
    frame_bytes: usize,
}

impl Drop for VideoStream {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        // ffmpeg の終了を待ってから一時ファイルを消す。
        // 予測可能な固定名だと %TEMP% での事前作成・リンク攻撃の
        // 余地があるため、書き込み側もプロセスID入りの一意名にしている。
        let _ = std::fs::remove_file(&self.video_path);
    }
}

pub(super) fn start_loading_video() -> Option<VideoStream> {
    start_embedded_video(LOADING_VIDEO_BYTES, "kaken_pause_load.mp4", true)
}

/// GameOver / GameClear で1回だけ再生する結果動画。
/// ffmpeg が使えない環境では None を返し、呼び出し側は
/// 動画なしの従来UIをそのまま表示する。
pub(super) fn start_result_video(bytes: &'static [u8], temp_name: &str) -> Option<VideoStream> {
    start_embedded_video(bytes, temp_name, false)
}

fn start_embedded_video(
    bytes: &'static [u8],
    temp_name: &str,
    loop_playback: bool,
) -> Option<VideoStream> {
    let ffmpeg = find_tool("ffmpeg")?;
    let ffprobe = find_tool("ffprobe").unwrap_or_else(|| ffmpeg.clone());
    let path = write_temp_video(temp_name, bytes)?;
    let Some((width, height, fps, duration)) = probe_video(&ffprobe, &path) else {
        eprintln!("[LoadingVideo] probe_video failed for {}", path.display());
        return None;
    };
    let Some(stream) = spawn_ffmpeg(&ffmpeg, &path) else {
        return None;
    };
    let (child, stdout) = stream;
    Some(VideoStream {
        child,
        stdout,
        ffmpeg,
        video_path: path,
        width,
        height,
        fps,
        duration,
        playhead: 0.0,
        frame_index: 0,
        finished: false,
        loop_playback,
        frame_bytes: width as usize * height as usize * 4,
    })
}

fn spawn_ffmpeg(ffmpeg: &Path, path: &Path) -> Option<(Child, ChildStdout)> {
    let mut command = Command::new(ffmpeg);
    command
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-i")
        .arg(path)
        .arg("-f")
        .arg("rawvideo")
        .arg("-pix_fmt")
        .arg("rgba")
        .arg("-an")
        .arg("pipe:1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            eprintln!("[LoadingVideo] ffmpeg spawn failed: {err}");
            return None;
        }
    };
    let Some(stdout) = child.stdout.take() else {
        eprintln!("[LoadingVideo] ffmpeg stdout pipe missing");
        return None;
    };
    Some((child, stdout))
}

impl VideoStream {
    pub(super) fn advance(&mut self, delta_secs: f32, speed: f32, frame: &mut [u8]) {
        if self.finished {
            return;
        }
        self.playhead += delta_secs * speed;
        if self.playhead >= self.duration {
            if !self.loop_playback {
                // 読み込み完了後：ループせず終了して遷移を許可する。
                self.playhead = self.duration;
                self.finished = true;
                return;
            }
            // 動画をループ：読み込みがクリップより長引くと、最後の
            // フレームで止まる（または高速ロードで即終了して）
            // 画面が黒くなる。ffmpegパイプは逐次なのでデコーダを再起動する。
            if !self.restart() {
                self.finished = true;
                return;
            }
            self.playhead -= self.duration;
            self.frame_index = 0;
        }
        let target_frame = (self.playhead * self.fps).floor() as u32;
        while self.frame_index <= target_frame && !self.finished {
            if !self.read_frame(frame) {
                eprintln!(
                    "[LoadingVideo] read_frame failed at frame_index={} target={} playhead={:.2}/{:.2}",
                    self.frame_index, target_frame, self.playhead, self.duration
                );
                self.finished = true;
                return;
            }
            self.frame_index += 1;
        }
    }

    fn restart(&mut self) -> bool {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let ffmpeg = self.ffmpeg.clone();
        let path = self.video_path.clone();
        match spawn_ffmpeg(&ffmpeg, &path) {
            Some((child, stdout)) => {
                self.child = child;
                self.stdout = stdout;
                true
            }
            None => false,
        }
    }

    fn read_frame(&mut self, frame: &mut [u8]) -> bool {
        if frame.len() < self.frame_bytes {
            return false;
        }
        self.stdout
            .read_exact(&mut frame[..self.frame_bytes])
            .is_ok()
    }
}

fn write_temp_video(name: &str, bytes: &[u8]) -> Option<PathBuf> {
    // %TEMP% はユーザー共有ディレクトリのため、固定名だと別プロセスが
    // 事前に同名ファイル/リンクを置ける。PID を挟んで一意化する。
    let unique = match Path::new(name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::to_string)
    {
        Some(stem) => {
            let ext = Path::new(name)
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("mp4");
            format!("{stem}_{}.{}", std::process::id(), ext)
        }
        None => format!("kaken_video_{}", std::process::id()),
    };
    let path = std::env::temp_dir().join(unique);
    std::fs::write(&path, bytes).ok()?;
    Some(path)
}

fn find_tool(name: &str) -> Option<PathBuf> {
    if let Ok(path) = std::env::var(name.to_ascii_uppercase()) {
        let candidate = PathBuf::from(path);
        if candidate.exists() {
            return Some(candidate);
        }
    }
    let exe = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let extra = [PathBuf::from(r"C:\ffmpeg\bin").join(&exe)];
    for dir in extra {
        if dir.exists() {
            return Some(dir);
        }
    }
    which(&exe)
}

fn which(exe: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    std::env::split_paths(&paths).find_map(|dir| {
        let candidate = dir.join(exe);
        candidate.exists().then_some(candidate)
    })
}

fn probe_video(ffprobe: &Path, path: &Path) -> Option<(u32, u32, f32, f32)> {
    let mut command = Command::new(ffprobe);
    command
        .arg("-v")
        .arg("error")
        .arg("-select_streams")
        .arg("v:0")
        .arg("-show_entries")
        .arg("stream=width,height,r_frame_rate,duration")
        .arg("-of")
        .arg("csv=p=0")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let output = command.output().ok()?;
    let line = String::from_utf8_lossy(&output.stdout);
    let mut parts = line.trim().split(',');
    let width = parts.next()?.parse().ok()?;
    let height = parts.next()?.parse().ok()?;
    let fps = parse_frame_rate(parts.next().unwrap_or("30/1"));
    let duration = parts.next()?.parse().ok()?;
    Some((width, height, fps, duration))
}

fn parse_frame_rate(value: &str) -> f32 {
    let mut parts = value.split('/');
    let numerator: f32 = parts.next().and_then(|n| n.parse().ok()).unwrap_or(30.0);
    let denominator: f32 = parts.next().and_then(|d| d.parse().ok()).unwrap_or(1.0);
    numerator / denominator.max(1.0)
}

/// GameOver / GameClear で共用する全画面ムービー再生リソース。
/// 動画が最後まで再生されると `finished` になり、
/// 最終フレームを保持したまま止まる。
#[derive(Resource)]
pub(super) struct ResultVideo {
    image: Handle<Image>,
    stream: Option<VideoStream>,
    finished: bool,
    scratch: Vec<u8>,
}

impl ResultVideo {
    /// 動画が最後まで再生されたか（最終フレーム保持中も true）。
    pub(super) fn is_finished(&self) -> bool {
        self.finished
    }
}

/// 結果画面の動画を開始し、UIに貼る Image ハンドルを返す。
/// ffmpeg が使えない等で開始できない場合は None を返す
/// （呼び出し側は動画ノードを出さず従来UIのみ表示する）。
pub(super) fn spawn_result_video(
    commands: &mut Commands,
    images: &mut Assets<Image>,
    bytes: &'static [u8],
    temp_name: &str,
) -> Option<Handle<Image>> {
    let stream = start_result_video(bytes, temp_name)?;
    let (width, height) = (stream.width, stream.height);
    let mut image = Image::new_fill(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    let image_handle = images.add(image);
    commands.insert_resource(ResultVideo {
        image: image_handle.clone(),
        stream: Some(stream),
        finished: false,
        scratch: vec![0; width as usize * height as usize * 4],
    });
    Some(image_handle)
}

/// 結果動画のフレームを Image へ転送する共有システム。
/// GameOver / GameClear の Update に `in_state` 付きで登録する。
/// リソースが無い画面では何もしない。
pub(super) fn update_result_video(
    time: Res<Time>,
    mut images: ResMut<Assets<Image>>,
    mut video: Option<ResMut<ResultVideo>>,
) {
    let Some(video) = video.as_mut() else {
        return;
    };
    if video.finished {
        return;
    }
    // stream が無いのは開始失敗時のみ。再生不可として終了扱いにする。
    if video.stream.is_none() {
        video.finished = true;
        return;
    }

    let mut scratch = std::mem::take(&mut video.scratch);
    {
        let stream = video.stream.as_mut().unwrap();
        stream.advance(time.delta_secs(), 1.0, &mut scratch);
        video.finished = stream.finished;
    }
    video.scratch = scratch;

    let image_handle = video.image.clone();
    if let Some(mut image) = images.get_mut(&image_handle)
        && let Some(data) = image.data.as_mut()
        && data.len() == video.scratch.len()
    {
        data.copy_from_slice(&video.scratch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_decodes_non_black_frames() {
        let Some(mut stream) = start_loading_video() else {
            // このマシンではffmpeg/ffprobeが使えない。検証するものがない。
            return;
        };
        let mut frame = vec![0u8; stream.width as usize * stream.height as usize * 4];
        stream.advance(1.0 / 30.0, 1.0, &mut frame);
        assert!(
            frame.iter().any(|&b| b > 8),
            "first video frame should not be black"
        );
    }

    #[test]
    fn result_videos_decode_non_black_frames() {
        for (bytes, name) in [
            (
                &include_bytes!("../../assets/movie/END_died_motion.mp4")[..],
                "kaken_test_end_died.mp4",
            ),
            (
                &include_bytes!("../../assets/movie/END_clear_motion.mp4")[..],
                "kaken_test_end_clear.mp4",
            ),
        ] {
            let Some(mut stream) = start_result_video(bytes, name) else {
                // このマシンではffmpeg/ffprobeが使えない。検証するものがない。
                return;
            };
            assert_eq!((stream.width, stream.height), (1920, 1080));
            assert_eq!(stream.fps, 30.0);
            assert!(!stream.loop_playback);
            let mut frame = vec![0u8; stream.width as usize * stream.height as usize * 4];
            stream.advance(1.0 / 30.0, 1.0, &mut frame);
            assert!(
                frame.iter().any(|&b| b > 8),
                "{name}: first video frame should not be black"
            );
        }
    }
}
