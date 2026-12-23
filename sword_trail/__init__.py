# -----------------------------------------------------------------------------
#  Sword Trail
#  Procedural sword slash trails, set up in one click.
#
#  The heavy lifting lives in a Geometry Nodes group bundled with this add-on.
#  What the add-on adds on top is the SETUP: it measures the blade, works out
#  which detection mode to use, fills in the vertex indices, decides whether the
#  blade is curved and configures the curve controls to match, orders the
#  modifier correctly against any Armature, and assigns a material.
#
#  The point is that "Blade Detection" becomes an implementation detail. After
#  clicking Add Sword Trail the only things worth touching are Timing, Shape
#  and Look -- the creative choices.
#
#  artisticasset.com
# -----------------------------------------------------------------------------

import os
import bpy
from mathutils import Vector

GROUP_NAME = "Sword Trail"
MODIFIER_NAME = "Sword Trail"
ASSET_BLEND = "sword_trail_assets.blend"
MATERIALS = ("TrailMat_ToonFire", "TrailMat_EnergyBlue", "TrailMat_PlasmaFlame")

# nicer labels for the material picker than the raw datablock names
MATERIAL_LABELS = {
    "TrailMat_ToonFire": "Toon Fire",
    "TrailMat_EnergyBlue": "Energy Blue",
    "TrailMat_PlasmaFlame": "Plasma Flame",
}

# a blade whose middle sits further than this off the straight chord
# (as a fraction of its length) is treated as curved
CURVE_THRESHOLD = 0.02


# =============================================================================
#  asset loading
# =============================================================================

def _asset_path():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), ASSET_BLEND)


def ensure_assets():
    """Append the node group and materials if they aren't in this file yet."""
    appended = []
    path = _asset_path()
    if not os.path.exists(path):
        raise RuntimeError("Bundled asset file missing: %s" % path)

    need_group = GROUP_NAME not in bpy.data.node_groups
    need_mats = [m for m in MATERIALS if m not in bpy.data.materials]

    if need_group or need_mats:
        with bpy.data.libraries.load(path, link=False) as (src, dst):
            if need_group and GROUP_NAME in src.node_groups:
                dst.node_groups = [GROUP_NAME]
                appended.append(GROUP_NAME)
            dst.materials = [m for m in need_mats if m in src.materials]
            appended.extend(dst.materials)

    ng = bpy.data.node_groups.get(GROUP_NAME)
    if ng:
        # keep it listed in the modifier's browse dropdown and safe from purge
        for flag in ("is_modifier", "use_fake_user"):
            if hasattr(ng, flag):
                try:
                    setattr(ng, flag, True)
                except Exception:
                    pass
    for mn in MATERIALS:
        m = bpy.data.materials.get(mn)
        if m:
            m.use_fake_user = True
    return appended


# =============================================================================
#  blade measurement
# =============================================================================

def _eval_coords(obj, skip_trail=True):
    """Vertex positions in WORLD space, with the trail modifier muted so its
    own ribbon can't pollute the measurement.

    World space matters: object-level scale is part of the blade's real shape.
    A 2x2x2 cube scaled to (0.07, 0.07, 1) is a long thin bar on screen, but in
    object space it is perfectly cubic and has no dominant axis at all -- measure
    there and the long axis comes out arbitrary, so the trail attaches across the
    blade instead of along it. Non-uniform scale is the case that breaks."""
    muted = []
    if skip_trail:
        for m in obj.modifiers:
            if m.type == 'NODES' and m.node_group and m.node_group.name.startswith(GROUP_NAME):
                muted.append((m, m.show_viewport))
                m.show_viewport = False
    try:
        dg = bpy.context.evaluated_depsgraph_get()
        dg.update()
        ev = obj.evaluated_get(dg)
        me = ev.to_mesh()
        mw = obj.matrix_world
        cos = [mw @ v.co for v in me.vertices]
        ev.to_mesh_clear()
    finally:
        for m, state in muted:
            m.show_viewport = state
    if cos:
        return cos
    mw = obj.matrix_world
    return [mw @ v.co for v in obj.data.vertices]


def measure_blade(obj):
    """Work out the blade's ends, its middle and how curved it is.

    Returns a dict with base/tip/mid vertex indices and the curvature as a
    fraction of blade length.
    """
    cos = _eval_coords(obj)
    if len(cos) < 3:
        raise RuntimeError("'%s' has too few vertices to measure." % obj.name)

    mn = Vector((min(c[i] for c in cos) for i in range(3)))
    mx = Vector((max(c[i] for c in cos) for i in range(3)))
    ext = mx - mn
    axis_i = max(range(3), key=lambda i: ext[i])
    axis = Vector((0.0, 0.0, 0.0))
    axis[axis_i] = 1.0

    # the two extremes along the long axis are the blade's ends
    proj = [c.dot(axis) for c in cos]
    i_lo = min(range(len(cos)), key=lambda i: proj[i])
    i_hi = max(range(len(cos)), key=lambda i: proj[i])
    # the grip is whichever end sits nearer the object's origin -- weapons are
    # nearly always modelled with the origin at the hand
    if cos[i_lo].length <= cos[i_hi].length:
        i_base, i_tip = i_lo, i_hi
    else:
        i_base, i_tip = i_hi, i_lo

    B, T = cos[i_base], cos[i_tip]
    d = T - B
    length = d.length
    if length < 1e-9:
        raise RuntimeError("'%s' is degenerate along its longest axis." % obj.name)
    dn = d.normalized()

    # Walk the blade in slices and take each slice's centroid: that traces the
    # blade's centreline. Curvature is how far that line strays from the chord.
    # Measuring from centroids (not from a single nearest vertex) is what keeps
    # this honest on low-poly blades, where there may be no vertex near the
    # middle at all and a nearest-vertex guess lands on a far corner.
    # Curvature from the centre of mass of the blade's middle section.
    #
    # Deliberately NOT sliced: any bucketing scheme puts boundaries between
    # vertex rings, and a ring that straddles one splits unevenly and throws
    # that slice's centroid a full radius off-axis -- which reads a plain
    # cylinder as curved. Averaging a large band has no boundaries to trip on.
    #
    # For a straight blade the mass sits on the chord. For a curved one it is
    # pulled toward the bow by roughly 2/3 of the sagitta, hence the 1.5.
    # The chord is measured between the CENTROIDS of the two ends, not between
    # the extreme vertices. On a flat-capped blade the extreme vertices sit on
    # the cap rim, off the centreline, which tilts the chord and makes a
    # perfectly straight blade look bowed.
    def band(lo, hi):
        return [c for c in cos if lo <= ((c - B).dot(dn) / length) <= hi]

    head, tail_pts, interior = band(0.0, 0.12), band(0.88, 1.0), band(0.2, 0.8)

    i_mid, curvature = i_base, 0.0
    if len(interior) >= 6 and head and tail_pts:
        A = sum(head, Vector()) / len(head)
        Z = sum(tail_pts, Vector()) / len(tail_pts)
        span = Z - A
        if span.length > 1e-9:
            sdn = span.normalized()
            cen = sum(interior, Vector()) / len(interior)
            t_cen = (cen - A).dot(sdn)
            dev = (cen - (A + sdn * t_cen)).length
            curvature = min(1.5 * dev / length, 1.0)

        # mid sample: nearest vertex to the centre of a wide mid band
        band = [c for c in cos
                if 0.44 <= ((c - B).dot(dn) / length) <= 0.56]
        if band:
            mid_cen = sum(band, Vector()) / len(band)
            cand = min(range(len(cos)), key=lambda i: (cos[i] - mid_cen).length)
            # a vertex that isn't actually near that centre tells us nothing
            if (cos[cand] - mid_cen).length <= 0.25 * length:
                i_mid = cand
            else:
                curvature = 0.0
        else:
            curvature = 0.0

    if i_mid in (i_base, i_tip):
        curvature = 0.0

    return {"base": i_base, "tip": i_tip, "mid": i_mid,
            "length": length, "curvature": curvature,
            "axis": "XYZ"[axis_i]}


# =============================================================================
#  configuring the modifier
# =============================================================================

def _socket_ids(ng):
    return {i.name: i.identifier for i in ng.interface.items_tree
            if getattr(i, "item_type", "") == "SOCKET" and i.in_out == 'INPUT'}


def _set(mod, ids, name, value):
    """Write a modifier input. Blender 4.2+ exposes them under
    modifier.properties.inputs; older builds use ID properties."""
    sid = ids.get(name)
    if not sid:
        return False
    try:
        getattr(mod.properties.inputs, sid).value = value
        return True
    except Exception:
        pass
    try:
        mod[sid] = value
        return True
    except Exception:
        return False


def _get(mod, ids, name, default=None):
    sid = ids.get(name)
    if not sid:
        return default
    try:
        return getattr(mod.properties.inputs, sid).value
    except Exception:
        try:
            return mod[sid]
        except Exception:
            return default


def configure(obj, mod, material_name=None):
    """Measure the blade and fill in everything under Blade Detection."""
    ng = mod.node_group
    ids = _socket_ids(ng)
    info = measure_blade(obj)

    skinned = any(m.type == 'ARMATURE' for m in obj.modifiers)
    curved = info["curvature"] > CURVE_THRESHOLD

    # Vertex mode is exact and works for deformed blades; it also beats the
    # bounding box on curved weapons, where the box's end faces sit off the steel
    _set(mod, ids, "Blade From Vertices", True)
    _set(mod, ids, "Blade Base Index", info["base"])
    _set(mod, ids, "Blade Tip Index", info["tip"])
    _set(mod, ids, "Blade Mid Index", info["mid"])
    _set(mod, ids, "Blade Curve", 1.0 if curved else 0.0)
    # Blade Segments is the ribbon's column count. A curve needs plenty of them to
    # bend through the mid point; a straight blade needs none for the geometry, but
    # the columns are also the shading resolution across the ribbon. At 2 the whole
    # width is a single quad, so the material's diagonal flame edges get linearly
    # interpolated over it and quantise into visible stair-steps along the rows.
    # 8 is cheap (48x8 verts) and removes the artefact.
    _set(mod, ids, "Blade Segments", 12 if curved else 8)

    if material_name:
        mat = bpy.data.materials.get(material_name)
        if mat:
            _set(mod, ids, "Trail Material", mat)

    info["skinned"] = skinned
    info["curved"] = curved
    return info


def order_after_armature(obj, mod):
    """The trail must evaluate after any deform modifier, or it reads the
    undeformed mesh and sits in rest pose."""
    idx = obj.modifiers.find(mod.name)
    last = len(obj.modifiers) - 1
    if idx != last:
        obj.modifiers.move(idx, last)
        return True
    return False


# =============================================================================
#  operators
# =============================================================================

class SWORDTRAIL_OT_add(bpy.types.Operator):
    bl_idname = "swordtrail.add"
    bl_label = "Add Sword Trail"
    bl_description = ("Add the trail to the selected blade and configure it "
                      "automatically (blade ends, curvature, modifier order)")
    bl_options = {'REGISTER', 'UNDO'}

    @classmethod
    def poll(cls, context):
        o = context.active_object
        return o is not None and o.type == 'MESH'

    def execute(self, context):
        obj = context.active_object
        try:
            ensure_assets()
        except Exception as e:
            self.report({'ERROR'}, str(e))
            return {'CANCELLED'}

        ng = bpy.data.node_groups.get(GROUP_NAME)
        if ng is None:
            self.report({'ERROR'}, "Could not load the '%s' node group." % GROUP_NAME)
            return {'CANCELLED'}

        mod = next((m for m in obj.modifiers
                    if m.type == 'NODES' and m.node_group is ng), None)
        if mod is None:
            mod = obj.modifiers.new(name=MODIFIER_NAME, type='NODES')
            mod.node_group = ng

        try:
            info = configure(obj, mod, material_name=context.scene.swordtrail_material)
        except Exception as e:
            self.report({'ERROR'}, "Blade measurement failed: %s" % e)
            return {'CANCELLED'}
        order_after_armature(obj, mod)

        bits = ["blade along %s" % info["axis"],
                "verts %d/%d/%d" % (info["base"], info["mid"], info["tip"])]
        bits.append("curved (%.0f%%)" % (info["curvature"] * 100) if info["curved"]
                    else "straight")
        if info["skinned"]:
            bits.append("skinned")
        self.report({'INFO'}, "Sword Trail: " + ", ".join(bits))
        return {'FINISHED'}


class SWORDTRAIL_OT_redetect(bpy.types.Operator):
    bl_idname = "swordtrail.redetect"
    bl_label = "Re-detect Blade"
    bl_description = ("Measure the blade again and refresh the Blade Detection "
                      "settings. Use after editing the mesh or swapping weapons")
    bl_options = {'REGISTER', 'UNDO'}

    @classmethod
    def poll(cls, context):
        o = context.active_object
        return o is not None and o.type == 'MESH' and _trail_modifier(o) is not None

    def execute(self, context):
        obj = context.active_object
        mod = _trail_modifier(obj)
        try:
            info = configure(obj, mod)
        except Exception as e:
            self.report({'ERROR'}, "Blade measurement failed: %s" % e)
            return {'CANCELLED'}
        self.report({'INFO'}, "Blade re-detected: verts %d/%d/%d, %s"
                    % (info["base"], info["mid"], info["tip"],
                       "curved" if info["curved"] else "straight"))
        return {'FINISHED'}


class SWORDTRAIL_OT_edit_material(bpy.types.Operator):
    bl_idname = "swordtrail.edit_material"
    bl_label = "Edit Trail Material"
    bl_description = ("Make the trail's material editable: put it in a spare "
                      "material slot and select that slot, so it opens in the "
                      "Shader Editor. Your object's own material is not touched")
    bl_options = {'REGISTER', 'UNDO'}

    @classmethod
    def poll(cls, context):
        o = context.active_object
        return o is not None and o.type == 'MESH' and _trail_modifier(o) is not None

    def execute(self, context):
        obj = context.active_object
        mod = _trail_modifier(obj)
        ids = _socket_ids(mod.node_group)
        mat = _get(mod, ids, "Trail Material")
        if mat is None:
            self.report({'ERROR'}, "No material set on the modifier's Trail Material.")
            return {'CANCELLED'}

        me = obj.data
        # already in a slot? just select it
        idx = next((i for i, m in enumerate(me.materials) if m == mat), None)

        if idx is None:
            # never write to slot 0 -- that's the object's own material, and
            # replacing it makes the weapon render invisible
            if len(me.materials) == 0:
                me.materials.append(None)      # placeholder so we stay off slot 0
            me.materials.append(mat)
            idx = len(me.materials) - 1

        obj.active_material_index = idx

        # nudge any Shader Editor to show it
        for area in context.screen.areas:
            if area.type == 'NODE_EDITOR':
                for sp in area.spaces:
                    if sp.type == 'NODE_EDITOR' and sp.tree_type == 'ShaderNodeTree':
                        sp.pin = False

        self.report({'INFO'},
                    "%s is in slot %d - open the Shader Editor to edit it "
                    "(no faces use this slot)" % (mat.name, idx + 1))
        return {'FINISHED'}


class SWORDTRAIL_OT_key(bpy.types.Operator):
    bl_idname = "swordtrail.key"
    bl_label = "Keyframe Trail Active"
    bl_description = "Keyframe the trail on or off at the current frame"
    bl_options = {'REGISTER', 'UNDO'}

    state: bpy.props.BoolProperty(default=True)

    @classmethod
    def poll(cls, context):
        o = context.active_object
        return o is not None and _trail_modifier(o) is not None

    def execute(self, context):
        obj = context.active_object
        mod = _trail_modifier(obj)
        ids = _socket_ids(mod.node_group)
        sid = ids.get("Trail Active")
        if not sid:
            self.report({'ERROR'}, "No 'Trail Active' input on this node group.")
            return {'CANCELLED'}

        _set(mod, ids, "Trail Active", self.state)
        path = 'modifiers["%s"].properties.inputs.%s.value' % (mod.name, sid)
        frame = context.scene.frame_current
        try:
            obj.keyframe_insert(path, frame=frame)
        except Exception:
            try:
                obj.keyframe_insert('["%s"]' % sid, frame=frame)
            except Exception as e:
                self.report({'ERROR'}, "Could not keyframe: %s" % e)
                return {'CANCELLED'}

        _make_constant(obj)
        self.report({'INFO'}, "Trail %s at frame %d"
                    % ("ON" if self.state else "OFF", frame))
        return {'FINISHED'}


def _make_constant(obj):
    """On/off should step, not blend."""
    ad = obj.animation_data
    if not ad or not ad.action:
        return
    curves = []
    act = ad.action
    if hasattr(act, "layers"):                       # Blender 4.4+ slotted actions
        for layer in act.layers:
            for strip in layer.strips:
                for cb in getattr(strip, "channelbags", []):
                    curves.extend(cb.fcurves)
    if hasattr(act, "fcurves"):
        curves.extend(act.fcurves)
    for fc in curves:
        if "Trail Active" in fc.data_path or "inputs." in fc.data_path:
            for k in fc.keyframe_points:
                k.interpolation = 'CONSTANT'


def _trail_modifier(obj):
    for m in obj.modifiers:
        if m.type == 'NODES' and m.node_group and m.node_group.name.startswith(GROUP_NAME):
            return m
    return None


# =============================================================================
#  UI
# =============================================================================

class SWORDTRAIL_PT_panel(bpy.types.Panel):
    bl_label = "Sword Trail"
    bl_idname = "SWORDTRAIL_PT_panel"
    bl_space_type = 'VIEW_3D'
    bl_region_type = 'UI'
    bl_category = "Sword Trail"

    def draw(self, context):
        layout = self.layout
        obj = context.active_object

        if obj is None or obj.type != 'MESH':
            layout.label(text="Select a blade mesh", icon='INFO')
            return

        mod = _trail_modifier(obj)

        col = layout.column()
        col.prop(context.scene, "swordtrail_material", text="")
        col.scale_y = 1.4
        col.operator("swordtrail.add", icon='ADD',
                     text="Add Sword Trail" if mod is None else "Reconfigure")

        if mod is None:
            box = layout.box()
            box.scale_y = 0.8
            box.label(text="Select your blade mesh and click Add.", icon='INFO')
            box.label(text="Blade ends are detected for you.")
            return

        layout.separator()
        col = layout.column(align=True)
        col.label(text="Animate the slash:")
        row = col.row(align=True)
        row.operator("swordtrail.key", text="Slash Start", icon='REC').state = True
        row.operator("swordtrail.key", text="Slash End", icon='SNAP_FACE').state = False

        layout.separator()
        col = layout.column(align=True)
        col.label(text="Customise the look:")
        col.operator("swordtrail.edit_material", icon='MATERIAL')

        layout.separator()
        layout.operator("swordtrail.redetect", icon='FILE_REFRESH')

        ids = _socket_ids(mod.node_group)
        box = layout.box()
        box.scale_y = 0.8
        box.label(text="Detected", icon='CHECKMARK')
        col = box.column(align=True)
        col.label(text="Blade verts: %s / %s / %s"
                  % (_get(mod, ids, "Blade Base Index", "?"),
                     _get(mod, ids, "Blade Mid Index", "?"),
                     _get(mod, ids, "Blade Tip Index", "?")))
        curve = _get(mod, ids, "Blade Curve", 0.0) or 0.0
        col.label(text="Shape: %s" % ("curved" if curve > 0 else "straight"))
        col.label(text="Tune Timing / Shape / Look in the modifier.")


def _material_items(self, context):
    items = []
    for mn in MATERIALS:
        label = MATERIAL_LABELS.get(mn, mn.replace("TrailMat_", ""))
        if mn in bpy.data.materials:
            items.append((mn, label, "Use the %s material for the trail ribbon" % label))
    if not items:
        items = [(m, MATERIAL_LABELS.get(m, m.replace("TrailMat_", "")),
                  "Appended when you click Add Sword Trail") for m in MATERIALS]
    return items


classes = (
    SWORDTRAIL_OT_add,
    SWORDTRAIL_OT_redetect,
    SWORDTRAIL_OT_edit_material,
    SWORDTRAIL_OT_key,
    SWORDTRAIL_PT_panel,
)


def register():
    for c in classes:
        bpy.utils.register_class(c)
    bpy.types.Scene.swordtrail_material = bpy.props.EnumProperty(
        name="Material", description="Material for the trail ribbon",
        items=_material_items)


def unregister():
    for c in reversed(classes):
        bpy.utils.unregister_class(c)
    if hasattr(bpy.types.Scene, "swordtrail_material"):
        del bpy.types.Scene.swordtrail_material


if __name__ == "__main__":
    register()
