import bpy, sys

TEX = r"C:\Rust\kaken\assets\fx\flame.png"
OUT = r"C:\Rust\kaken\assets\3d\dragon\dragonFire.glb"

img = bpy.data.images.load(TEX)
img.name = "flame"

mat = bpy.data.materials["マテリアル"]
mat.use_nodes = True
nt = mat.node_tree
nt.nodes.clear()

out = nt.nodes.new("ShaderNodeOutputMaterial")
bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
tex = nt.nodes.new("ShaderNodeTexImage")
tex.image = img
tex.interpolation = "Linear"

nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
nt.links.new(tex.outputs["Alpha"], bsdf.inputs["Alpha"])
nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

bsdf.inputs["Roughness"].default_value = 1.0
bsdf.inputs["Metallic"].default_value = 0.0
# AgX トーンマッピング下で橙色が白飛びしないよう強度を抑える
# （6.0 だと輝度≈3.3でハイライトが無彩色化し、ゲーム内で白く見える）。
bsdf.inputs["Emission Color"].default_value = (1.0, 0.45, 0.12, 1.0)
bsdf.inputs["Emission Strength"].default_value = 2.0

try:
    mat.surface_render_method = "DITHERED"
except Exception:
    pass
try:
    mat.blend_method = "BLEND"
except Exception:
    pass

bpy.ops.export_scene.gltf(
    filepath=OUT,
    export_format="GLB",
    export_animations=True,
    export_yup=True,
    export_apply=False,
    export_image_format="AUTO",
)
print("EXPORTED", OUT)
