import os
import trimesh
import coacd

def process_all():
    input_file = "mainMap.glb"
    output_file = input_file.replace(".glb", "_col.glb")
    
    if not os.path.exists(input_file):
        print(f"ç¹§?½¨ç¹ï½©ç¹ï½¼: {input_file} ç¸ºç‘šï½¦ä¹â–½ç¸ºä¹ï½Šç¸º?½¾ç¸ºå¸™ï½“ç¸²?¿½")
        return

    print("éš±?½­ç¸º?½¿éœï½¼ç¸º?½¿è³?½­...")
    scene = trimesh.load(input_file)
    
    hulls = []
    total_nodes = len(scene.graph.nodes_geometry)
    print(f"èœˆï½¨ {total_nodes} ç¹å¼±?¿½?½¼ç¹å³¨?½’é¬??¿½è°º?½¡èœ??½¦é€??¿½ç¸ºåŠ±âˆªç¸ºå¶Â€?¿½")
    
    # èœ??½¦é€??¿½ç¹ï½ªç¹§?½¹ç¹åŒ»?½’è å¥ç‡•è´æ‡ˆï¿½?¿½
    nodes = list(scene.graph.nodes_geometry)
    
    for i, node_name in enumerate(nodes):
        transform, geom_name = scene.graph[node_name]
        mesh = scene.geometry[geom_name].copy()
        mesh.apply_transform(transform)

        # 1. è®Œï½µèŸ?ä¸ŠÎ“ç¹ï¿½ç¹§?½·ç¹ï½¥ç¸º?½¯è¾Ÿï½¡éš•å„?½¼åŒ»ãƒ®ç¹§?½¤ç¹§?½ºé«¯?½¤èœ´?½»?¿½?½¼?¿½
        if len(mesh.vertices) < 30: 
            continue

        # 2. Landscapeç¸º?½¯ç¸ºæ˜´?¿½?½®ç¸º?½¾ç¸º?½¾è«æ™?æˆ?
        if "landscape" in node_name.lower():
            hulls.append((node_name, mesh))
            continue

        # 3. ç¹ï½¡ç¹ï¿½ç¹§?½·ç¹ï½¥èœ??½¦é€??¿½?¿½?½¼äº¥?½®ç‰™ï½®å£½Â€?½§é©¥å´ï½¦æ‚¶?¿½?½®éšª?½­è³å¤²?½¼?¿½
        try:
            print(f"èœ??½¦é€??¿½è³?½­ ({i+1}/{total_nodes}): {node_name} (Vertices: {len(mesh.vertices)})")
            coacd_mesh = coacd.Mesh(mesh.vertices, mesh.faces)
            
            # éš§?½°ç¸º?½¾ç¹§ç¿«?½’é«¦?½²ç¸ºèˆŒâ—†ç¹§âˆšï¿½?½®éšª?½­è³?¿½
            parts = coacd.run_coacd(
                coacd_mesh,
                threshold=0.1,       # èŸ?ä»£?¼?ç¸º?¿½ç¸ºé·¹æ˜è›Ÿ?½¤ç¹§å ¤?½·?½©ç¹§âˆšï½‹ï¿½?½¼è‚²?½©?½´èªæ§­â„?é«¦?½²è±??½¢ç¸º?½¨éšªè‚²?½®æ€œï½®ç‰™ï½®å£¹?¿½?½®ç¸ºæº˜ï½??¿½?½¼?¿½
                max_convex_hull=32,   # èŸ¾?½¨èŸï½§ç¸º?½ªè›»?¿½èœ‘ï½²ç¹§å¸âˆ©ç¸ºä»£?½?
                resolution=1500,      # éš—ï½£èœ’ä¸ï½º?½¦ç¹§å‰??½¸ä¹ï¿¡ç¸º?½¦é¨¾æº·?½º?½¦é’ï½ºè«?¿½
                mcts_iterations=20,   # éšªè‚²?½®åŠ±?¿½?½®é™²å¥?½°å‰°?½·?½¯ç¹§å¸âˆ©ç¸ºä»£?½‹ç¸ºæº˜ï½ç¸º?½®ç¹ï½ªç¹æº˜ãƒ£ç¹ï¿½
                decimate=True         # éšï¿½é«®ä»£â†‘ç¹ï½¡ç¹ï¿½ç¹§?½·ç¹ï½¥ç¸º?½¯è ‘ï½·è›»?½¶é€§?¿½ç¸º?½«é«¢ç˜ï½¼è¼”ï¼ç¸º?½¦éšªè‚²?½®?¿½
            )
            
            for idx, (v, f) in enumerate(parts):
                hulls.append((f"{node_name}_p{idx}", trimesh.Trimesh(v, f)))
                
        except Exception as e:
            print(f"!! ç¹§?½¹ç¹§?½­ç¹ï¿½ç¹ï¿½: {node_name} ç¸º?½§ç¹§?½¨ç¹ï½©ç¹ï½¼ç¸ºæªåŒ±é€•æº˜ï¼?ç¸º?½¾ç¸ºåŠ±â—?ç¸²ã‚‰ç‚Šé€•ï½±: {e}")
            continue 

    # ç¹§?½¨ç¹§?½¯ç¹§?½¹ç¹æ˜´?¿½?½¼ç¹ï¿½
    print("ç¹§?½·ç¹ï½¼ç¹ï½³è®’ç‹—?½¯æˆ‘ï½¸?½­...")
    export_scene = trimesh.Scene()
    for name, mesh in hulls:
        export_scene.add_geometry(mesh, node_name=name)
        
    export_scene.export(output_file)
    print(f"è³æ¢§?¿½?¿½: {output_file}")

if __name__ == "__main__":
    process_all()