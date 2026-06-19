import os
import trimesh
import coacd


input_file = "mainMap.glb"


name = os.path.splitext(input_file)[0]
name = name.replace("_col", "")
output_file = name + "_col.glb"


scene = trimesh.load(input_file)


floors = []
meshes = []


for node_name in scene.graph.nodes_geometry:

    lower_name = node_name.lower()

    transform, geom_name = scene.graph[node_name]

    mesh = scene.geometry[geom_name].copy()

    mesh.apply_transform(transform)


    # Landscapeはそのまま
    if "landscape" in lower_name:
        print("keep:", node_name)

        floors.append(mesh)
        continue


    meshes.append(mesh)



print("COACD対象:", len(meshes))
print("そのまま:", len(floors))



hulls = []


if meshes:

    mesh = trimesh.util.concatenate(meshes)

    print(
        "vertices:",
        len(mesh.vertices),
        "faces:",
        len(mesh.faces)
    )


    coacd_mesh = coacd.Mesh(
        mesh.vertices,
        mesh.faces
    )


    parts = coacd.run_coacd(
        coacd_mesh,

        # 細かく
        threshold=0.01,

        # 分割数増加
        max_convex_hull=512,

        # 精度アップ
        resolution=4000,

        # 簡略化しない
        decimate=False
    )


    print("生成Hull:", len(parts))


    for vertices, faces in parts:

        hulls.append(
            trimesh.Trimesh(
                vertices=vertices,
                faces=faces
            )
        )



# Landscape追加
hulls.extend(floors)



trimesh.Scene(hulls).export(output_file)


print("完成:", output_file)