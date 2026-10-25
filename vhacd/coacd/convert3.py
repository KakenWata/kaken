# -*- coding: utf-8 -*-
"""
GPU collider generator using CuACD.

Input : assets/3d/map/mainMap.glb
Output: assets/3d/map/mainMap_col_cuacd.glb

Run from this file's normal project location. This script does not overwrite
mainMap_col.glb, so the CoACD result remains available for comparison.

Install dependencies with the same Python used to run this script:
    python -m pip install cuacd trimesh scipy rtree
"""

import time
from pathlib import Path
from datetime import datetime, timedelta

import numpy as np
import trimesh

try:
    import cuacd
except ImportError as exc:
    raise SystemExit(
        "CuACD is not installed in this Python environment.\n"
        "Install it with:\n"
        "  python -m pip install cuacd trimesh scipy rtree"
    ) from exc


# ============================================================
# File settings
# ============================================================

PROJECT_ROOT = Path(__file__).resolve().parents[2]
INPUT_FILE = PROJECT_ROOT / "assets" / "3d" / "map" / "mainMap.glb"

# Keep the original CoACD output untouched for comparison.
OUTPUT_FILE = INPUT_FILE.with_name("mainMap_col_cuacd.glb")


# ============================================================
# Collider selection settings
# ============================================================

MIN_VERTICES = 30

# Preserve these as triangle meshes instead of decomposing them.
PRESERVE_MESH_NAMES = (
    "landscape",
    "koroseosita1.002",
    "elevator",
)
# Objects containing these names get no collider.
IGNORE_NAMES = ("gear",)


# ============================================================
# CuACD settings
# ============================================================
# CuACD is a different algorithm from CoACD. threshold=0.05 uses the
# same numeric tolerance, but does NOT guarantee identical geometry or
# an identical number of convex parts.
#
# These are CuACD API options, not direct equivalents of CoACD's
# resolution / MCTS iterations / max_convex_hull.
CUACD_THRESHOLD = 0.02  # さらに厳密にする場合（0.01でもOK）
CUACD_MAX_ITERS = 200    # 複雑な形状の収束を良くするために増やす
CUACD_WIDTH = 120        # ※元の倍程度に上げて解像度を強化（斜めの階段状を軽減）
CUACD_WIDTH2 = 10        # サポート側の幅も必要に応じて調整
CUACD_DEPTH = 4          # 深さを一段階増やして細かい入り組みに対応
CUACD_QUICK_DEPTH = 1    # 必要に応じて有効化、または 0 のまま
CUACD_MERGE_HULLS = False  # 自動マージで斜めのエッジが潰れるのを防ぐ


def matches_name(name, patterns):
    name_lower = name.lower()
    return any(pattern.lower() in name_lower for pattern in patterns)


def normalize_vertices(vertices):
    """Normalize the largest mesh extent to 2, as required by CuACD."""
    vertices = np.ascontiguousarray(vertices, dtype=np.float32)

    lo = vertices.min(axis=0)
    hi = vertices.max(axis=0)
    center = (lo + hi) / 2.0
    scale = float((hi - lo).max()) / 2.0

    if not np.isfinite(scale) or scale <= 1e-12:
        raise ValueError(f"Mesh has invalid/zero extent: scale={scale}")

    normalized = np.ascontiguousarray(
        (vertices - center) / scale,
        dtype=np.float32,
    )
    return normalized, center.astype(np.float64), scale


def make_hull_mesh(hull_vertices, hull_faces, center, scale):
    """Convert a CuACD normalized convex hull back to world coordinates."""
    hull_vertices = np.asarray(hull_vertices, dtype=np.float64)
    hull_faces = np.asarray(hull_faces, dtype=np.int64)

    if len(hull_vertices) < 4 or len(hull_faces) < 4:
        raise ValueError("CuACD returned a hull with too few vertices/faces")

    world_vertices = hull_vertices * scale + center
    hull = trimesh.Trimesh(
        vertices=world_vertices,
        faces=hull_faces,
        process=False,
    )
    return hull


def process_all():
    if not INPUT_FILE.is_file():
        print(f"ERROR: Input file not found: {INPUT_FILE}")
        print("Check PROJECT_ROOT / INPUT_FILE near the top of convert3.py.")
        return

    print("=" * 60)
    print("GPU Collider Generator (CuACD)")
    print("=" * 60)
    print(f"CuACD module: {cuacd.__file__}")
    print(f"Input file : {INPUT_FILE}")
    print(f"Output file: {OUTPUT_FILE}")
    print("Loading GLB scene...")

    scene = trimesh.load(str(INPUT_FILE), force="scene")
    nodes = list(scene.graph.nodes_geometry)
    total_nodes = len(nodes)
    print(f"Total geometry nodes: {total_nodes}")

    if total_nodes == 0:
        print("ERROR: No geometry nodes were found.")
        return

    output_meshes = []
    preserved_count = 0
    decomposed_count = 0
    ignored_count = 0
    skipped_count = 0
    failed_count = 0
    generated_hulls = 0

    start_time = time.time()

    # Keep one CUDA context alive for the whole run to avoid paying
    # context creation/JIT startup costs for every individual object.
    try:
        context_manager = cuacd.Context()
    except Exception as exc:
        print("ERROR: Could not create CuACD GPU context.")
        print(f"Details: {exc}")
        print("Check NVIDIA driver support and that cuacd imports correctly.")
        return

    with context_manager as ctx:
        for index, node_name in enumerate(nodes, start=1):
            mesh = None

            try:
                transform, geometry_name = scene.graph[node_name]
                mesh = scene.geometry[geometry_name].copy()
                mesh.apply_transform(transform)

                names_to_check = f"{node_name} {geometry_name}"

                # 1. Ignore decorative objects.
                if matches_name(names_to_check, IGNORE_NAMES):
                    ignored_count += 1
                    print(f"[{index}/{total_nodes}] IGNORED: {node_name}")
                    continue

                # 2. Preserve selected triangle meshes.
                if matches_name(names_to_check, PRESERVE_MESH_NAMES):
                    output_meshes.append((node_name, mesh))
                    preserved_count += 1
                    print(
                        f"[{index}/{total_nodes}] PRESERVED: {node_name} "
                        f"(Vertices: {len(mesh.vertices)}, Faces: {len(mesh.faces)})"
                    )
                    continue

                # 3. Skip very small meshes.
                if len(mesh.vertices) < MIN_VERTICES:
                    skipped_count += 1
                    print(f"[{index}/{total_nodes}] SKIPPED SMALL MESH: {node_name}")
                    continue

                print(
                    f"\n[{index}/{total_nodes}] GPU processing: {node_name} "
                    f"(Vertices: {len(mesh.vertices)}, Faces: {len(mesh.faces)})"
                )

                # CuACD expects normalized float32 vertices and int32 triangles.
                vertices, center, scale = normalize_vertices(mesh.vertices)
                triangles = np.ascontiguousarray(mesh.faces, dtype=np.int32)

                parts = ctx.lookahead_decompose(
                    vertices,
                    triangles,
                    threshold=CUACD_THRESHOLD,
                    max_iters=CUACD_MAX_ITERS,
                    width=CUACD_WIDTH,
                    width2=CUACD_WIDTH2,
                    depth=CUACD_DEPTH,
                    quick_depth=CUACD_QUICK_DEPTH,
                    merge_hulls=CUACD_MERGE_HULLS,
                )

                if not parts:
                    # Safe fallback: preserve the original mesh rather than
                    # silently losing collision geometry.
                    output_meshes.append((node_name, mesh))
                    failed_count += 1
                    print(
                        f"WARNING: CuACD returned no parts; "
                        f"keeping original mesh: {node_name}"
                    )
                    continue

                object_hulls = 0
                for part_index, part in enumerate(parts):
                    # CuACD returns (part_v, part_t, hull_v, hull_t).
                    if len(part) != 4:
                        raise ValueError(
                            f"Unexpected CuACD part format: expected 4 arrays, got {len(part)}"
                        )

                    _, _, hull_vertices, hull_faces = part
                    hull_mesh = make_hull_mesh(
                        hull_vertices, hull_faces, center, scale
                    )
                    output_name = f"{node_name}_col_{part_index:03d}"
                    output_meshes.append((output_name, hull_mesh))
                    object_hulls += 1

                decomposed_count += 1
                generated_hulls += object_hulls
                print(f"Generated convex parts: {object_hulls}")

            except Exception as error:
                failed_count += 1
                print(f"ERROR while processing: {node_name}")
                print(f"Details: {error}")

                # Retain original geometry as a fallback if possible.
                if (
                    mesh is not None
                    and isinstance(mesh, trimesh.Trimesh)
                    and len(mesh.vertices) >= MIN_VERTICES
                ):
                    output_meshes.append((node_name, mesh))
                    print("The original mesh will be exported as fallback.")

            elapsed = time.time() - start_time
            remaining_nodes = total_nodes - index

            if index % 10 == 0 or index == total_nodes:
                eta_seconds = elapsed / index * remaining_nodes
                eta = datetime.now() + timedelta(seconds=eta_seconds)
                print(
                    f"\nProgress: {index}/{total_nodes} "
                    f"({index / total_nodes * 100:.1f}%)"
                )
                print(f"Elapsed time: {elapsed / 60:.1f} minutes")
                print(f"Estimated remaining: {eta_seconds / 60:.1f} minutes")
                print(f"Estimated completion: {eta:%Y-%m-%d %H:%M:%S}")

    # Export to a separate filename so the existing CoACD output is preserved.
    print("\nBuilding output scene...")
    export_scene = trimesh.Scene()

    for mesh_index, (name, out_mesh) in enumerate(output_meshes):
        export_scene.add_geometry(
            out_mesh,
            node_name=name,
            geom_name=f"collider_{mesh_index:05d}",
        )

    OUTPUT_FILE.parent.mkdir(parents=True, exist_ok=True)
    export_scene.export(str(OUTPUT_FILE))

    elapsed = time.time() - start_time
    print("\n" + "=" * 60)
    print("CuACD Collider Generation Completed")
    print("=" * 60)
    print(f"Output file: {OUTPUT_FILE}")
    print(f"Preserved triangle meshes: {preserved_count}")
    print(f"Successfully decomposed objects: {decomposed_count}")
    print(f"Generated convex parts: {generated_hulls}")
    print(f"Ignored decorative objects: {ignored_count}")
    print(f"Skipped small meshes: {skipped_count}")
    print(f"Errors or failed operations: {failed_count}")
    print(f"Total output meshes: {len(output_meshes)}")
    print(f"Total processing time: {elapsed / 60:.1f} minutes")
    print("=" * 60)


if __name__ == "__main__":
    process_all()
