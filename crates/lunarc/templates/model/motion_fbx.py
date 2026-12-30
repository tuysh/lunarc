"""Keep native file paths out of a portable FBX. Runs only in the isolated Blender worker."""

from contextlib import contextmanager
from pathlib import PurePosixPath


def _set_string(node, index, text):
    # Let Blender's own encoder handle the length prefix and offsets.
    slot = type(node)(b"")
    slot.add_string(text)
    node.props[index] = slot.props[0]


def _clean(node):
    if node.id == b"P" and len(node.props) >= 5:
        name = node.props[0][4:]
        if name.endswith(b"ApplicationNativeFile") or name in (b"DocumentUrl", b"SrcDocumentUrl"):
            _set_string(node, 4, b"")
        elif name == b"Path" and node.props[1][4:] in (b"KString", b"Url", b"URL"):
            _set_string(node, 4, b"")
    elif node.id in (b"Video", b"Texture"):
        relative = next((v.props[0][4:] for v in node.elems if v.id == b"RelativeFilename"), b"")
        path = PurePosixPath(relative.decode().replace("\\", "/"))
        if path.is_absolute() or ".." in path.parts or ":" in str(path):
            raise ValueError("Revisa las rutas relativas de las texturas del FBX.")
        for child in node.elems:
            if child.id in (b"FileName", b"Filename"):
                _set_string(child, 0, relative)
    for child in node.elems:
        _clean(child)


@contextmanager
def portable():
    # The stock exporter writes ApplicationNativeFile and absolute image
    # filenames even with embed_textures=True. Intercept its element tree
    # before serialization. Do not replace byte sequences in image data,
    # touch the Blender installation or install a persistent add-on.
    try:
        from io_scene_fbx import encode_bin
    except ImportError as exc:
        raise ValueError("Usa el exportador FBX de Blender o elige GLB.") from exc
    writer = encode_bin.write

    def write(filename, root, version):
        _clean(root)
        return writer(filename, root, version)

    encode_bin.write = write
    try:
        yield
    finally:
        encode_bin.write = writer
