use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};

const LOADING_VIDEO_BYTES: &[u8] = include_bytes!("../../assets/loading/load.mp4");
const MIN_PLAYBACK_SPEED: f32 = 0.005;
// 再生速度は遅くするだけで、早送りはしない（最大等倍）。
const MAX_PLAYBACK_SPEED: f32 = 0.2;

pub(super) struct LoadingVideoStream {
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

impl Drop for LoadingVideoStream {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub(super) fn start_loading_video() -> Option<LoadingVideoStream> {
    let ffmpeg = find_tool("ffmpeg")?;
    let ffprobe = find_tool("ffprobe").unwrap_or_else(|| ffmpeg.clone());
    let path = write_temp_video()?;
    let Some((width, height, fps, duration)) = probe_video(&ffprobe, &path) else {
        eprintln!("[LoadingVideo] probe_video failed for {}", path.display());
        return None;
    };
    let Some(stream) = spawn_ffmpeg(&ffmpeg, &path) else {
        return None;
    };
    let (child, stdout) = stream;
    Some(LoadingVideoStream {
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
        loop_playback: true,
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

pub(super) fn playback_speed(remaining_video: f32, remaining_load: f32) -> f32 {
    if remaining_video <= 0.0 {
        return 0.0;
    }
    (remaining_video / remaining_load.max(0.05)).clamp(MIN_PLAYBACK_SPEED, MAX_PLAYBACK_SPEED)
}

pub(super) fn remaining_load_seconds(
    loaded_assets: usize,
    total_assets: usize,
    elapsed: f32,
    fallback: f32,
) -> f32 {
    if total_assets == 0 || loaded_assets >= total_assets {
        return 0.05;
    }
    if loaded_assets == 0 || elapsed <= 0.001 {
        return fallback.max(0.25);
    }
    let rate = loaded_assets as f32 / elapsed;
    (total_assets - loaded_assets) as f32 / rate.max(0.05)
}

impl LoadingVideoStream {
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

fn write_temp_video() -> Option<PathBuf> {
    let path = std::env::temp_dir().join("kaken_pause_load.mp4");
    std::fs::write(&path, LOADING_VIDEO_BYTES).ok()?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_speed_matches_remaining_load_time() {
        assert!((playback_speed(2.0, 4.0) - 0.5).abs() < f32::EPSILON);
        assert_eq!(playback_speed(0.0, 1.0), 0.0);
        assert_eq!(playback_speed(2.0, 0.01), MAX_PLAYBACK_SPEED);
        assert_eq!(playback_speed(0.04, 40.0), MIN_PLAYBACK_SPEED);
    }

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
    fn remaining_load_uses_observed_rate_once_assets_start_arriving() {
        assert_eq!(remaining_load_seconds(4, 8, 2.0, 2.0), 2.0);
        assert_eq!(remaining_load_seconds(8, 8, 2.0, 2.0), 0.05);
        assert!(remaining_load_seconds(0, 8, 0.1, 2.0) >= 2.0);
    }
}
