#!/bin/bash
set -x
cd /c/Rust/kaken
powershell -NoProfile -ExecutionPolicy Bypass -File tmp_anim/run_capture_suite.ps1 -EnvName KAKEN_CAPTURE -Marker 'sequence finished' -LogName run_capture.log -PostWaitSec 60
powershell -NoProfile -ExecutionPolicy Bypass -File tmp_anim/run_capture_suite.ps1 -EnvName KAKEN_ATTACK_CAPTURE -Marker 'AttackCapture. finished' -LogName run_attack_capture.log -PostWaitSec 10
# attack frames -> mp4 (15fps, 1280w)
for d in captures/attack/*/; do
  name=$(basename "$d")
  [ -f "captures/attack_${name}.mp4" ] && rm -f "captures/attack_${name}.mp4"
  ffmpeg -y -v error -framerate 15 -i "${d}frame_%04d.png" -vf scale=1280:-2 -pix_fmt yuv420p "captures/attack_${name}.mp4" && echo "encoded attack_${name}"
done
powershell -NoProfile -ExecutionPolicy Bypass -File tmp_anim/run_capture_suite.ps1 -EnvName KAKEN_DRAGON_CAPTURE -Marker 'all videos encoded' -LogName run_dragon_capture.log -PostWaitSec 5
powershell -NoProfile -ExecutionPolicy Bypass -File tmp_anim/run_capture_suite.ps1 -EnvName KAKEN_PARRY_CAPTURE -Marker 'all videos encoded' -LogName run_parry_capture.log -PostWaitSec 5
KAKEN_FX_PARTICLES=1 powershell -NoProfile -ExecutionPolicy Bypass -File tools/capture_flame_comparison.ps1
echo ALL_DONE
