import os
import time
from datetime import datetime, timedelta

import trimesh
import coacd


def process_all():
    input_file = "../../assets/3d/map/mainMap.glb"
    output_file = input_file.replace(".glb", "_col.glb")

    if not os.path.exists(input_file):
        print(f"エラー: {input_file} が見つかりません")
        return

    print("読み込み中...")
    scene = trimesh.load(input_file)

    hulls = []
    total_nodes = len(scene.graph.nodes_geometry)
    print(f"全 {total_nodes} ノードのジオメトリを処理します...")

    nodes = list(scene.graph.nodes_geometry)

    start_time = time.time()
    processed_count = 0

    for i, node_name in enumerate(nodes):
        transform, geom_name = scene.graph[node_name]
        mesh = scene.geometry[geom_name].copy()
        mesh.apply_transform(transform)

        # 頂点数が少なすぎるメッシュはスキップ
        if len(mesh.vertices) < 30:
            continue

        # Landscapeは分割せずそのまま保持
        if "landscape" in node_name.lower():
            hulls.append((node_name, mesh))
            continue

        try:
            print(
                f"\n[{i+1}/{total_nodes}] {node_name} "
                f"(Vertices: {len(mesh.vertices)})"
            )

            coacd_mesh = coacd.Mesh(mesh.vertices, mesh.faces)

            parts = coacd.run_coacd(
                coacd_mesh,
                threshold=0.03,
                max_convex_hull=32,
                resolution=3000,
                mcts_iterations=20,
                decimate=True,
            )

            for idx, (v, f) in enumerate(parts):
                hulls.append((f"{node_name}_p{idx}", trimesh.Trimesh(v, f)))

            processed_count += 1

        except Exception as e:
            print(f"!! 失敗: {node_name}")
            print(f"詳細: {e}")

        # ETA表示
        elapsed = time.time() - start_time

        if processed_count > 0:
            avg = elapsed / processed_count

            remaining = max(total_nodes - (i + 1), 0)
            eta_seconds = avg * remaining

            eta = datetime.now() + timedelta(seconds=eta_seconds)

            print(
                f"経過: {elapsed/60:.1f}分 | "
                f"平均: {avg:.2f}秒/ノード | "
                f"残り: {remaining} | "
                f"完了予定時刻: {eta.strftime('%Y-%m-%d %H:%M:%S')}"
            )

    print("\nシーン構築中...")
    export_scene = trimesh.Scene()

    for name, mesh in hulls:
        export_scene.add_geometry(mesh, node_name=name)

    export_scene.export(output_file)

    total_elapsed = time.time() - start_time

    print("\n==============================")
    print("変換完了しました！")
    print(f"出力: {output_file}")
    print(f"かかった時間: {total_elapsed/60:.1f}分")
    print("==============================")


if __name__ == "__main__":
    process_all()