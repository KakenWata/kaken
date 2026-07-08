import os
import trimesh
import coacd

def process_all():
    input_file = "mainMap.glb"
    output_file = input_file.replace(".glb", "_col.glb")
    
    if not os.path.exists(input_file):
        print(f"繧?��繝ｩ繝ｼ: {input_file} 縺瑚ｦ九▽縺九ｊ縺?��縺帙ｓ縲?��")
        return

    print("隱?��縺?��霎ｼ縺?��荳?��...")
    scene = trimesh.load(input_file)
    
    hulls = []
    total_nodes = len(scene.graph.nodes_geometry)
    print(f"蜈ｨ {total_nodes} 繝弱?��?��繝峨?���??��谺?���??���??��縺励∪縺吶?��")
    
    # �??���??��繝ｪ繧?��繝医?��莠句燕菴懈�?��
    nodes = list(scene.graph.nodes_geometry)
    
    for i, node_name in enumerate(nodes):
        transform, geom_name = scene.graph[node_name]
        mesh = scene.geometry[geom_name].copy()
        mesh.apply_transform(transform)

        # 1. 讌ｵ�?上Γ繝�繧?��繝･縺?��辟｡隕厄?��医ヮ繧?��繧?��髯?��蜴?��?��?��?��
        if len(mesh.vertices) < 30: 
            continue

        # 2. Landscape縺?��縺昴?��?��縺?��縺?��菫�?�?
        if "landscape" in node_name.lower():
            hulls.append((node_name, mesh))
            continue

        # 3. 繝｡繝�繧?��繝･�??���??��?��?��亥?��牙ｮ壽?��驥崎ｦ悶?��?��險?��螳夲?��?��
        try:
            print(f"�??���??��荳?�� ({i+1}/{total_nodes}): {node_name} (Vertices: {len(mesh.vertices)})")
            coacd_mesh = coacd.Mesh(mesh.vertices, mesh.faces)
            
            # 隧?��縺?��繧翫?��髦?��縺舌◆繧√�?��險?��螳?��
            parts = coacd.run_coacd(
                coacd_mesh,
                threshold=0.1,       # �?代?�?縺?��縺鷹明蛟?��繧堤?��?��繧√ｋ�?��育?��?��蝪槭�?髦?���??��縺?��險育?��怜ｮ牙ｮ壹?��?��縺溘�??��?��?��
                max_convex_hull=32,   # 蟾?��螟ｧ縺?��蛻?��蜑ｲ繧帝∩縺代?�?
                resolution=1500,      # 隗｣蜒丞ｺ?��繧�??��九￡縺?��騾溷?��?��遒ｺ菫?��
                mcts_iterations=20,   # 險育?��励?��?��陲句?��剰?��?��繧帝∩縺代?��縺溘ａ縺?��繝ｪ繝溘ャ繝�
                decimate=True         # 隍�髮代↑繝｡繝�繧?��繝･縺?��蠑ｷ蛻?��逧?��縺?��髢灘ｼ輔＞縺?��險育?��?��
            )
            
            for idx, (v, f) in enumerate(parts):
                hulls.append((f"{node_name}_p{idx}", trimesh.Trimesh(v, f)))
                
        except Exception as e:
            print(f"!! 繧?��繧?��繝�繝�: {node_name} 縺?��繧?��繝ｩ繝ｼ縺檎匱逕溘�?縺?��縺励�?縲ら炊逕ｱ: {e}")
            continue 

    # 繧?��繧?��繧?��繝昴?��?��繝�
    print("繧?��繝ｼ繝ｳ讒狗?��我ｸ?��...")
    export_scene = trimesh.Scene()
    for name, mesh in hulls:
        export_scene.add_geometry(mesh, node_name=name)
        
    export_scene.export(output_file)
    print(f"螳梧?��?��: {output_file}")

if __name__ == "__main__":
    process_all()