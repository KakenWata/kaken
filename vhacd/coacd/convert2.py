
# -*- coding: utf-8 -*-

import time
from pathlib import Path
from datetime import datetime, timedelta

import trimesh
import coacd


# ============================================================
# File settings
# ============================================================

PROJECT_ROOT = Path(__file__).resolve().parents[2]

INPUT_FILE = PROJECT_ROOT / "assets" / "3d" / "map" / "mainMap.glb"
OUTPUT_FILE = INPUT_FILE.with_name("mainMap_col.glb")


# ============================================================
# Collider settings
# ============================================================

MIN_VERTICES = 30

# Preserve the original triangle mesh for these objects.
PRESERVE_MESH_NAMES = (
    "landscape",
    "koroseosita1.002",
    "\u7acb\u65b9\u4f53.145",  # Japanese object name
)

# Objects containing these names will have no collider.
IGNORE_NAMES = (
    "gear",
)

# CoACD settings for other objects.
COACD_THRESHOLD = 0.05
MAX_CONVEX_HULLS = 8
COACD_RESOLUTION = 1500
MCTS_ITERATIONS = 10


def matches_name(name, patterns):
    """Return True if the name contains any specified pattern."""
    name_lower = name.lower()
    return any(pattern.lower() in name_lower for pattern in patterns)


def process_all():
    if not INPUT_FILE.is_file():
        print(f"ERROR: Input file not found: {INPUT_FILE}")
        return

    print("========================================")
    print("Battle Map Collider Generator")
    print("========================================")
    print(f"Input file: {INPUT_FILE}")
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
                print(
                    f"[{index}/{total_nodes}] "
                    f"IGNORED: {node_name}"
                )
                continue

            # 2. Preserve important objects as triangle meshes.
            # This check is before the minimum vertex check so
            # important objects are not accidentally discarded.
            if matches_name(
                names_to_check,
                PRESERVE_MESH_NAMES,
            ):
                output_meshes.append((node_name, mesh))
                preserved_count += 1

                print(
                    f"[{index}/{total_nodes}] "
                    f"PRESERVED: {node_name} "
                    f"(Vertices: {len(mesh.vertices)}, "
                    f"Faces: {len(mesh.faces)})"
                )
                continue

            # 3. Skip very small meshes.
            if len(mesh.vertices) < MIN_VERTICES:
                skipped_count += 1
                print(
                    f"[{index}/{total_nodes}] "
                    f"SKIPPED SMALL MESH: {node_name}"
                )
                continue

            # 4. Decompose other objects using CoACD.
            print(
                f"\n[{index}/{total_nodes}] "
                f"Processing: {node_name} "
                f"(Vertices: {len(mesh.vertices)})"
            )

            coacd_mesh = coacd.Mesh(
                mesh.vertices,
                mesh.faces,
            )

            parts = coacd.run_coacd(
                coacd_mesh,
                threshold=COACD_THRESHOLD,
                max_convex_hull=MAX_CONVEX_HULLS,
                resolution=COACD_RESOLUTION,
                mcts_iterations=MCTS_ITERATIONS,
                decimate=True,
            )

            if not parts:
                output_meshes.append((node_name, mesh))
                failed_count += 1
                print(
                    f"WARNING: No parts generated. "
                    f"Keeping original mesh: {node_name}"
                )
                continue

            for part_index, (vertices, faces) in enumerate(parts):
                part_mesh = trimesh.Trimesh(
                    vertices=vertices,
                    faces=faces,
                    process=False,
                )

                output_name = (
                    f"{node_name}_col_{part_index:03d}"
                )

                output_meshes.append((output_name, part_mesh))

            decomposed_count += 1
            generated_hulls += len(parts)

            print(f"Generated convex parts: {len(parts)}")

        except Exception as error:
            failed_count += 1

            print(f"ERROR while processing: {node_name}")
            print(f"Details: {error}")

            # Retain the original mesh if processing fails.
            if (
                mesh is not None
                and isinstance(mesh, trimesh.Trimesh)
                and len(mesh.vertices) >= MIN_VERTICES
            ):
                output_meshes.append((node_name, mesh))
                print("The original mesh will be exported as fallback.")

        # 5. Progress and estimated completion time.
        elapsed = time.time() - start_time
        remaining_nodes = total_nodes - index

        if index % 10 == 0 or index == total_nodes:
            eta_seconds = (
                elapsed / index * remaining_nodes
            )

            eta = datetime.now() + timedelta(
                seconds=eta_seconds
            )

            print(
                f"\nProgress: {index}/{total_nodes} "
                f"({index / total_nodes * 100:.1f}%)"
            )
            print(f"Elapsed time: {elapsed / 60:.1f} minutes")
            print(f"Estimated remaining: {eta_seconds / 60:.1f} minutes")
            print(f"Estimated completion: {eta:%Y-%m-%d %H:%M:%S}")

    # ========================================================
    # Export the collider scene.
    # ========================================================

    print("\nBuilding output scene...")

    export_scene = trimesh.Scene()

    for mesh_index, (name, mesh) in enumerate(output_meshes):
        unique_geometry_name = f"collider_{mesh_index:05d}"

        export_scene.add_geometry(
            mesh,
            node_name=name,
            geom_name=unique_geometry_name,
        )

    OUTPUT_FILE.parent.mkdir(parents=True, exist_ok=True)

    export_scene.export(str(OUTPUT_FILE))

    elapsed = time.time() - start_time

    print("\n========================================")
    print("Collider Mesh Generation Completed")
    print("========================================")
    print(f"Output file: {OUTPUT_FILE}")
    print(f"Preserved triangle meshes: {preserved_count}")
    print(f"Successfully decomposed objects: {decomposed_count}")
    print(f"Generated convex parts: {generated_hulls}")
    print(f"Ignored decorative objects: {ignored_count}")
    print(f"Skipped small meshes: {skipped_count}")
    print(f"Errors or failed operations: {failed_count}")
    print(f"Total output meshes: {len(output_meshes)}")
    print(f"Total processing time: {elapsed / 60:.1f} minutes")
    print("========================================")


if __name__ == "__main__":
    process_all()