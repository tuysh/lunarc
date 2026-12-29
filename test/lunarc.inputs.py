"""An atlas must never replace a missing coordinate or a missing source image."""
import sys
from pathlib import Path

import bpy

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(sys.argv[-1]).resolve()))
import map_material

obj = bpy.context.object
mesh = obj.data
mesh.materials.clear()
mat = bpy.data.materials.new("Baldosa")
mat.use_nodes = True
mesh.materials.append(mat)
tree = mat.node_tree
bsdf = tree.nodes.get("Principled BSDF")
image = tree.nodes.new("ShaderNodeTexImage")


def expect(fragment=None):
    bpy.context.view_layer.update()
    _, errors, _ = map_material.inspect(obj, bpy.context.evaluated_depsgraph_get())
    if fragment is None:
        assert not errors, errors
    else:
        assert any(fragment in issue for issue in errors), (fragment, errors)


expect()  # Disconnected empty nodes have no effect on the surface.
tint = tree.nodes.new("ShaderNodeHueSaturation")
tree.links.new(image.outputs["Color"], tint.inputs["Color"])
tree.links.new(tint.outputs["Color"], bsdf.inputs["Base Color"])
expect("Falta la imagen")
image.image = bpy.data.images.new("Patrón", 16, 16)
expect()
tree.links.new(image.outputs["Alpha"], bsdf.inputs["Base Color"])
bpy.context.view_layer.update()
assert "un solo componente en color" in map_material.inspect(obj, bpy.context.evaluated_depsgraph_get())[0]["reasons"]
tree.links.new(tint.outputs["Color"], bsdf.inputs["Base Color"])
uv = tree.nodes.new("ShaderNodeUVMap")
uv.uv_map = "Borrada"
tree.links.new(uv.outputs["UV"], image.inputs["Vector"])
expect("Borrada")
uv.uv_map = mesh.uv_layers[0].name
expect()
tree.nodes.remove(uv)
mesh.uv_layers.remove(mesh.uv_layers[0])
mesh.update()
obj.update_tag(refresh={"DATA"})
expect("UV originales")
coord = tree.nodes.new("ShaderNodeTexCoord")
tree.links.new(coord.outputs["Generated"], image.inputs["Vector"])
expect()
tree.links.new(coord.outputs["UV"], image.inputs["Vector"])
expect("UV originales")

# An unused group input can reference a missing UV. Follow the actual output
# and its matching interface sockets, not every node in or near the group.
group = bpy.data.node_groups.new("Coord", "ShaderNodeTree")
for name in ("Activa", "Inactiva"):
    group.interface.new_socket(name=name, in_out="INPUT", socket_type="NodeSocketVector")
group.interface.new_socket(name="Final", in_out="OUTPUT", socket_type="NodeSocketVector")
incoming = group.nodes.new("NodeGroupInput")
outgoing = group.nodes.new("NodeGroupOutput")
group.links.new(incoming.outputs[0], outgoing.inputs[0])
router = tree.nodes.new("ShaderNodeGroup")
router.node_tree = group
tree.links.new(coord.outputs["Generated"], router.inputs[0])
tree.links.new(coord.outputs["UV"], router.inputs[1])
tree.links.new(router.outputs[0], image.inputs["Vector"])
expect()
group.links.new(incoming.outputs[1], outgoing.inputs[0])
expect("UV originales")
group.links.new(incoming.outputs[0], outgoing.inputs[0])
expect()

tree.links.new(coord.outputs["Reflection"], router.inputs[0])
expect("depende de la vista")
info = tree.nodes.new("ShaderNodeObjectInfo")
tree.links.new(info.outputs["Random"], router.inputs[0])
expect("Random")
tree.links.new(info.outputs["Color"], router.inputs[0])
expect()
attribute = tree.nodes.new("ShaderNodeAttribute")
attribute.attribute_type = "OBJECT"
tree.links.new(attribute.outputs["Color"], router.inputs[0])
expect("atributo")
tree.links.new(info.outputs["Object Index"], router.inputs[0])
expect()

second = tree.nodes.new("ShaderNodeOutputMaterial")
second.target = "CYCLES"
second.is_active_output = True
tree.links.new(tree.nodes.new("ShaderNodeBsdfPrincipled").outputs[0], second.inputs[0])
expect("salidas distintas")
print("Source images, nested coordinates and renderer output checks passed")
