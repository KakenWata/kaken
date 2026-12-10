# -*- coding: utf-8 -*-
"""Generate WBS deliverables: WBS.xlsx, WBS.drawio, WBS.md into Documents/."""
import html
from openpyxl import Workbook
from openpyxl.styles import Font, PatternFill, Alignment, Border, Side
from openpyxl.utils import get_column_letter

PHASES = [
    ("フェーズ1：〜12/14（作品完成ライン）", [
        ("W", "ドラゴン最低限アニメーション（待機・テレグラフ・被弾のみ）",
         "assets/3d/dragon/dragon.glb（ボーン作成済み）、src/gameplay/dragon/animation.rs の DragonAnimations/DragonBehaviorState、想定パス assets/3d/dragon/animations/<name>.glb",
         "afk.ai不一致の代替としてブレス/チャージ/尻尾払いは既存モーションの流用・スケール・位相ずらしで仮組み。最低限 idle/telegraph/stagger の3本を納品。フェーズ2以降に本実装",
         "assets/3d/dragon/animations/idle.glb / telegraph.glb / stagger.glb（+dragon.glbへの同梱確認）"),
        ("W", "衣装対応（頭部・最低限の服1着）",
         "assets/3d/player/SiroinoSotai.glb、assets/3d/player/panime.glb（スキン・ボーン仕様）",
         "素体への頭部・簡易衣装のスキニング。全アニメ（converted/*.glb 10本）で破綻しないか開発側が cargo run で確認",
         "差し替え用 SiroinoSotai 衣装版.glb"),
        ("自分/A/Y", "ドラゴンアニメ組み込み",
         "W納品GLB、dragon/animation.rs の build_dragon_animations、dragon/behavior.rs の状態機械",
         "AnimationGraphへのノード登録、クリップ名マッピング、RepeatAnimation設定。不足分はプレースホルダーモーションで代替し「動く」状態に",
         "ドラゴンが待機〜3種攻撃〜被弾でアニメーション再生される kaken.exe"),
        ("自分/A/Y", "プレイヤー衣装組み込み＋見た目調整",
         "衣装版GLB、scene.rs のプレイヤースポーン、player/animation.rs",
         "GLB差し替え、IK（ik.rs）・足ボーン識別の再確認、全クリップ再生確認",
         "衣装付きプレイヤーが全アクションで破綻なく動作"),
        ("自分/A/Y", "移動アニメ速度問題の最終調整",
         "player/animation.rs の WALK_CLIP_REFERENCE_SPEED(0.7)/SPRINT_CLIP_REFERENCE_SPEED(4.0)、constants.rs の SYNC_ANIMATION_SPEED_TO_MOVEMENT、実測値（walk 0.69m/s / sprint 4.0m/s）",
         "発表デモで見栄え優先の数値に微調整。クリップ自体の再変換は行わない（工数対効果）",
         "デモで不自然さが目立たない移動速度・再生速度バランス"),
        ("自分/A/Y", "バグ潰し・デモ動作安定化",
         "現行 target/release/kaken.exe、既知課題：カクつき、木箱破壊、ポーズ/設定UI",
         "デモ導線（タイトル→開始→エレベーター→ボス戦→クリア/ゲームオーバー）を通しで確認。debug_flags.rs で不要ログ抑制",
         "発表で落ちない安定版exe"),
        ("R", "マップ微調整",
         "assets/3d/map/mainMap.glb、src/gameplay/map.rs、scene.rs スポーン位置",
         "カメラ視界・足の引っかかり（step_up.rs 関連）・戦闘エリアの見通しを調整。GLB再エクスポート",
         "調整済み mainMap.glb"),
        ("2DデザインM", "UI最終確認・不足分補完",
         "assets/hud/（HP_BAR、DRAGON_HP_BAR、buttons、settings_tab）、src/menu/hud/",
         "タイトル/ポーズ/設定/HP/スキルHUDの表示崩れ確認。ロゴ・アイコンの不足があれば簡易版を作成",
         "表示崩れゼロのUI一式"),
        ("3DデザインM", "エフェクト・ビジュアル最終調整",
         "src/gameplay/fx/（particles/trail/blob_shadow）、assets/3d/crystal/、assets/3d/sky/",
         "ボス登場・氷攻撃・被弾のエフェクト強度調整。新規アセット制作は最小限",
         "デモ映えするエフェクト設定"),
        ("K", "BGM・SE最終調整",
         "assets/sound/bgm.wav、dragon_*.wav、combat_*.wav、player_*.wav、src/gameplay/sound/",
         "土日完成BGMの差し替え・音量バランス（sound/settings.rs）。ドラゴン戦のSE過不足確認",
         "音量調整済み assets/sound/"),
        ("自分/A/Y", "発表デモ準備・バックアップ映画収録",
         "安定版exe、発表資料（完成済み）",
         "デモ手順のリハーサル、操作不能時のバックアップ用プレイ動画をOBS等で収録",
         "デモ手順書＋バックアップ動画"),
    ]),
    ("フェーズ2：12/18〜1/18（発表準備・リハーサル・校内発表会）", [
        ("W", "ドラゴンアニメ本実装（攻撃3種＋遷移）",
         "フェーズ1の仮アニメ、ボーン仕様",
         "breath/charge/tail_sweep の本アニメ制作、フェーズ変化（HP50%/25%）時のモーション差分",
         "assets/3d/dragon/animations/ 完成版一式"),
        ("自分/A/Y", "本アニメ組み込み・フェーズ演出",
         "W納品GLB、dragon/behavior.rs、dragon/attack.rs",
         "フェーズごとの攻撃モーション切替、テレグラフ→攻撃→リカバリの繋ぎ確認",
         "ボス戦の見た目完成版"),
        ("R", "発表会仕様への最終適合",
         "フェーズ1調整済みマップ",
         "発表会の投影・操作環境での最終動作確認、既知の引っかかり残件潰し",
         "発表環境で動作確認済みマップ"),
        ("2DデザインM", "発表会ビジュアル素材（ポスター/サムネ等）",
         "完成ゲーム画面",
         "発表会掲示・配布用ビジュアルの作成",
         "発表会用画像素材"),
        ("3DデザインM", "タイトル/クリア演出の強化",
         "src/menu/game_clear.rs、game_over.rs、fx",
         "クリア/ゲームオーバー画面の演出強化（余力があれば）",
         "演出強化版メニュー"),
        ("K", "発表会向け音響最終チェック",
         "フェーズ1調整済みBGM/SE",
         "会場スピーカー想定の音量・BGMループ確認",
         "音響チェック済み"),
        ("全員", "リハーサル・発表会運用",
         "完成版exe、バックアップ動画、発表資料",
         "12/21リハーサル、1/15リハーサル、1/18発表（2〜4限）。進行係・デモ順・バックアップ動画切替手順を確認",
         "発表完了"),
        ("自分/A/Y", "当日トラブル対応・hotfix",
         "発表版exe",
         "発表直前の最終ビルド、既知バグの緊急修正",
         "発表当日版exe"),
    ]),
    ("フェーズ3：1/22〜2/9（データ整理・合同発表会）", [
        ("自分/A/Y", "リポジトリ・データ整理",
         "src/、assets/、tmp_anim/（未追跡のBlender変換スクリプト・GLB）",
         "不要ファイル削除、AGENTS.md へのビルド/実行手順追記、未コミット変更の整理・コミット",
         "整理済みリポジトリ"),
        ("自分/A/Y", "合同発表会向け最終版",
         "発表会仕様（5,6限）",
         "発表時間に合わせたデモ尺調整、最終リリースビルド（--no-default-features）",
         "2/9発表用最終exe"),
        ("全員", "合同発表会準備・発表",
         "完成版一式",
         "1/22〜の合同発表会準備、2/9発表（5,6限）",
         "発表完了"),
        ("自分/A/Y", "研究紀要・記録物の最終化",
         "発表内容・開発記録",
         "研究紀要の追記（技術的な学び：Blender変換、ルートモーション検証、Bevy最適化等）",
         "完成した研究紀要"),
    ]),
]

HEADERS = ["担当", "タスク名", "Input（前提・素材・参照先）", "Process（作業内容）", "Output（完了条件・成果物）"]

# ---------------- XLSX ----------------
wb = Workbook()
wb.remove(wb.active)
thin = Side(style="thin", color="999999")
border = Border(left=thin, right=thin, top=thin, bottom=thin)
head_fill = PatternFill("solid", fgColor="2F5597")
head_font = Font(bold=True, color="FFFFFF", size=11)
phase_fill = PatternFill("solid", fgColor="D9E2F3")
wrap = Alignment(wrap_text=True, vertical="top")

for phase_name, tasks in PHASES:
    ws = wb.create_sheet(title=phase_name.split("：")[0][:31])
    ws.append([phase_name])
    ws.merge_cells(start_row=1, start_column=1, end_row=1, end_column=5)
    c = ws.cell(1, 1)
    c.font = Font(bold=True, size=13)
    c.fill = phase_fill
    ws.append(HEADERS)
    for j in range(1, 6):
        cell = ws.cell(2, j)
        cell.fill = head_fill
        cell.font = head_font
        cell.alignment = Alignment(wrap_text=True, vertical="center", horizontal="center")
        cell.border = border
    for row in tasks:
        ws.append(list(row))
    for r in range(3, ws.max_row + 1):
        for j in range(1, 6):
            cell = ws.cell(r, j)
            cell.alignment = wrap
            cell.border = border
    widths = [14, 34, 55, 60, 40]
    for j, w in enumerate(widths, 1):
        ws.column_dimensions[get_column_letter(j)].width = w
    ws.freeze_panes = "A3"

# summary sheet
ws = wb.create_sheet("概要", 0)
ws.append(["COLD COLOSSEUM WBS"])
ws["A1"].font = Font(bold=True, size=16)
notes = [
    "",
    "■ フェーズ構成",
    "  フェーズ1：〜12/14（作品完成ライン）… 最低限動く範囲",
    "  フェーズ2：12/18〜1/18（発表準備・リハーサル・校内発表会）",
    "  フェーズ3：1/22〜2/9（データ整理・合同発表会）",
    "",
    "■ チーム体制",
    "  開発：自分 / A / Y（Devin・VS Code Live Share）",
    "  モデラー：W（ドラゴン・衣装）、R（マップ）",
    "  2Dデザイン：M、3Dデザイン：M、音響：K",
    "",
    "■ 補足",
    "  ・W負荷分散：フェーズ1はドラゴン待機/テレグラフ/被弾の3本のみ。攻撃3種は既存モーション流用で仮組み",
    "  ・発表資料（パワーポイント）は完成済みのため資料作成タスクなし",
    "  ・プレイヤー衣装が12/14に間に合わない場合は素体のまま発表しフェーズ2以降に回す判断も可",
]
for n in notes:
    ws.append([n])
ws.column_dimensions["A"].width = 110
for row in ws.iter_rows():
    for c in row:
        c.alignment = wrap

wb.save("Documents/WBS.xlsx")
print("WBS.xlsx saved")

# ---------------- DRAWIO ----------------
def esc(s):
    return html.escape(s, quote=True)

cells = []
y = 40
for pi, (phase_name, tasks) in enumerate(PHASES):
    h = 60 + len(tasks) * 110
    label_lines = [f"<b>{esc(phase_name)}</b>"]
    for (owner, name, inp, proc, outp) in tasks:
        label_lines.append(
            f"<hr><b>[{esc(owner)}]</b> {esc(name)}"
            f"<br><i>I:</i> {esc(inp)}"
            f"<br><i>P:</i> {esc(proc)}"
            f"<br><i>O:</i> {esc(outp)}"
        )
    label = "<div style='text-align:left;font-size:11px;white-space:normal;'>" + "".join(label_lines) + "</div>"
    cells.append(
        f'<mxCell id="phase{pi}" value="{esc(label)}" style="rounded=1;whiteSpace=wrap;html=1;fillColor=#dae8fc;strokeColor=#6c8ebf;fontSize=12;align=left;verticalAlign=top;spacing=8;" vertex="1" parent="1">'
        f'<mxGeometry x="40" y="{y}" width="760" height="{h}" as="geometry"/></mxCell>'
    )
    y += h + 40

# legend box
legend = ("<b>凡例</b><br>"
          "[自分/A/Y] 開発・実装　[W] ドラゴン・衣装モデリング　[R] マップ　"
          "[2DデザインM] 2DUI/アイコン　[3DデザインM] 3Dビジュアル/エフェクト　[K] 音響　[全員] 共通")
legend_label = f"<div style='text-align:left;font-size:11px;whiteSpace=normal;'>{legend}</div>"
cells.append(
    f'<mxCell id="legend" value="{esc(legend_label)}" style="rounded=1;whiteSpace=wrap;html=1;fillColor=#fff2cc;strokeColor=#d6b656;fontSize=12;align=left;verticalAlign=top;spacing=8;" vertex="1" parent="1">'
    f'<mxGeometry x="40" y="{y}" width="760" height="60" as="geometry"/></mxCell>'
)

drawio = f'''<mxfile host="app.diagrams.net" agent="Devin" version="24.0.0">
  <diagram id="wbs" name="WBS">
    <mxGraphModel dx="800" dy="600" grid="1" gridSize="10" guides="1" tooltips="1" connect="1" arrows="1" fold="1" page="1" pageScale="1" pageWidth="850" pageHeight="1400" math="0" shadow="0">
      <root>
        <mxCell id="0"/>
        <mxCell id="1" parent="0"/>
        {''.join(cells)}
      </root>
    </mxGraphModel>
  </diagram>
</mxfile>'''
with open("Documents/WBS.drawio", "w", encoding="utf-8") as f:
    f.write(drawio)
print("WBS.drawio saved")

# ---------------- MD ----------------
md = ["# COLD COLOSSEUM WBS（I/O形式）", ""]
for phase_name, tasks in PHASES:
    md.append(f"## {phase_name}")
    md.append("")
    md.append("| 担当 | タスク名 | Input | Process | Output |")
    md.append("|---|---|---|---|---|")
    for row in tasks:
        md.append("| " + " | ".join(c.replace("|", "／").replace("\n", " ") for c in row) + " |")
    md.append("")
md.append("## 補足")
md.append("")
md.append("- W負荷分散：フェーズ1はドラゴン待機/テレグラフ/被弾の3本のみ。攻撃3種は既存モーション流用で仮組み")
md.append("- 発表資料（パワーポイント）は完成済みのため資料作成タスクなし")
md.append("- プレイヤー衣装が12/14に間に合わない場合は素体のまま発表しフェーズ2以降に回す判断も可")
md.append("")
with open("Documents/WBS.md", "w", encoding="utf-8") as f:
    f.write("\n".join(md))
print("WBS.md saved")
