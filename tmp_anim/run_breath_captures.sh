#!/bin/bash
cd /c/Rust/kaken
powershell -NoProfile -ExecutionPolicy Bypass -File tmp_anim/run_capture_suite.ps1 -EnvName KAKEN_DRAGON_CAPTURE -Marker 'all videos encoded' -LogName run_dragon_breath.log -PostWaitSec 5 -TimeoutSec 600 -ExtraEnv 'KAKEN_DRAGON_CAPTURE_BREATH_ONLY=1'
KAKEN_FX_PARTICLES=1 powershell -NoProfile -ExecutionPolicy Bypass -File tools/capture_flame_comparison.ps1
echo ALL_DONE
