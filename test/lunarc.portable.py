"""Run via test/lunarc.setup.test.js without a cross compiler or network access."""

import io
import json
import struct
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts/lunarc/portable"))
import build


def binary(arch, segment=1):
    # Small synthetic ELF header. Never executed.
    blob = bytearray(120)
    blob[:6] = b"\x7fELF\x02\x01"
    struct.pack_into("<H", blob, 18, build.MACHINES[arch])
    struct.pack_into("<Q", blob, 32, 64)
    struct.pack_into("<HH", blob, 54, 56, 1)
    struct.pack_into("<I", blob, 64, segment)
    return bytes(blob)


class Package(unittest.TestCase):
    def test_installation_guide_names_this_package(self):
        text = (build.ROOT / "docs/portatil.md").read_text()
        versions = [line for line in text.splitlines() if line.startswith("version=")]
        self.assertEqual(versions, ["version=" + build.VERSION])

    def test_validation(self):
        build.validate_elf(binary("aarch64"), "aarch64")
        for sample in (
            b"",
            binary("x86_64")[:-1],
            binary("x86_64", 3),
            binary("aarch64"),
        ):
            with self.assertRaises(ValueError):
                build.validate_elf(sample, "x86_64")

    def test_notices(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            path = root / "Cargo.toml"
            path.write_text('[package]\nname="test"\nversion="0.0.1"\nlicense="MIT"\n')
            with self.assertRaises(ValueError):
                build.notices([path], root)
            (root / "LICENSE").write_text("example license")
            (root / "NOTICE.md").write_text("example notice")
            lib = root / "share/doc/rust/COPYRIGHT-library.html"
            lib.parent.mkdir(parents=True)
            lib.write_text("library")
            result = build.notices([path], root)
            self.assertIn(b"example license", result["licenses/crates.txt"])
            self.assertIn(b"example notice", result["licenses/crates.txt"])
            self.assertEqual(result["licenses/rust-library.html"], b"library")

    def test_assembly(self):
        manager = binary("x86_64")
        with (
            patch.object(build, "cargo_build", return_value=(manager, set(), None)),
            patch.object(build, "notices", return_value={"licenses/test": b"test"}),
            tempfile.TemporaryDirectory(prefix="Lunarc con espacio ") as temp,
        ):
            dest = Path(temp)
            result = build.build(dest, "x86_64", True)
            product = Path(result["file"])
            second = build.build(dest / "again", "x86_64", True)
            self.assertEqual(result["sha256"], second["sha256"])
            self.assertEqual(result["sha256"], build.sha(product.read_bytes()))
            self.assertIn(result["sha256"], Path(str(product) + ".sha256").read_text())
            with self.assertRaises(FileExistsError):
                build.build(dest, "x86_64", True)
            with tarfile.open(fileobj=io.BytesIO(product.read_bytes())) as archive:
                data = {}
                for entry in archive:
                    self.assertTrue(entry.isfile())
                    self.assertFalse(entry.name.startswith("/"))
                    self.assertNotIn("..", Path(entry.name).parts)
                    prefix, path = entry.name.split("/", 1)
                    self.assertEqual(prefix + ".tar.gz", product.name)
                    self.assertNotIn(path, data)
                    mode = (
                        0o755 if path in ("lunarc", "target/fastrel/lunarc") else 0o644
                    )
                    self.assertEqual(entry.mode, mode)
                    data[path] = archive.extractfile(entry).read()
            self.assertEqual(data["target/fastrel/lunarc"], manager)
            self.assertEqual(
                json.loads(data["PORTABLE.json"])["managerSha256"], build.sha(manager)
            )
            stamp = f"portable=x86_64:{build.VERSION}:{build.sha(manager)}\n".encode()
            self.assertIn(stamp, data["scripts/lunarc/setup.sh"])
            self.assertIn("scripts/lunarc/contract.luau", data)
            self.assertIn("scripts/lunarc/inspect.html", data)
            self.assertIn("crates/lunarc/src/studio/rojo.sha256", data)
            self.assertEqual(
                [p for p in data if p.startswith("target/")], ["target/fastrel/lunarc"]
            )
            self.assertFalse(
                any(p.startswith((".git", ".agents", ".codex")) for p in data)
            )
            checksums = data.pop("SHA256SUMS").decode()
            self.assertEqual(
                checksums,
                "".join(
                    f"{build.sha(content)}  {p}\n"
                    for p, content in sorted(data.items())
                ),
            )


if __name__ == "__main__":
    unittest.main()
