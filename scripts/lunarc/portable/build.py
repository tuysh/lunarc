#!/usr/bin/env python3
"""Package Lunarc's Luau edition on Linux. Requires Python 3.11 and the musl target."""

import argparse
import gzip
import hashlib
import io
import json
import os
import re
import struct
import subprocess
import tarfile
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
MANIFEST = ROOT / "crates/lunarc/Cargo.toml"
VERSION = "v" + tomllib.loads(MANIFEST.read_text())["package"]["version"]
MACHINES = {"x86_64": 62, "aarch64": 183}
SCRIPTS = (
    "compare.luau",
    "containers.luau",
    "contract.luau",
    "inspect.luau",
    "inspect.html",
    "inventory.luau",
    "inventory-diff.luau",
    "review.luau",
)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def validate_elf(data, arch):
    """Check the target without executing a foreign binary."""
    if (
        len(data) < 64
        or data[:6] != b"\x7fELF\x02\x01"
        or struct.unpack_from("<H", data, 18)[0] != MACHINES[arch]
    ):
        raise ValueError(f"El gestor no es un ELF de Linux {arch}.")
    offset = struct.unpack_from("<Q", data, 32)[0]
    stride, count = struct.unpack_from("<HH", data, 54)
    if stride != 56 or not count or offset + stride * count > len(data):
        raise ValueError("Cabecera ELF incompleta.")
    for i in range(count):
        if struct.unpack_from("<I", data, offset + stride * i)[0] == 3:  # PT_INTERP
            raise ValueError(
                "El gestor requiere un cargador dinámico. Comprueba el objetivo musl."
            )


def cargo_build(target, offline):
    """Resolve the manager and notices from this build's artifacts, never from PATH."""
    env = dict(os.environ, CARGO_INCREMENTAL="0", CARGO_PROFILE_FASTREL_STRIP="symbols")
    if offline:
        env.update(CARGO_NET_OFFLINE="true", RUSTUP_AUTO_INSTALL="0")

    def rustc(*args):
        return subprocess.check_output(
            ["rustc", *args], cwd=ROOT, env=env, text=True
        ).strip()

    sysroot = Path(rustc("--print", "sysroot"))
    host = next(
        line.split(": ", 1)[1]
        for line in rustc("-vV").splitlines()
        if line.startswith("host: ")
    )
    key = "CARGO_TARGET_" + target.upper().replace("-", "_")
    linker = sysroot / "lib/rustlib" / host / "bin/rust-lld"
    if linker.is_file():
        env.setdefault(key + "_LINKER", str(linker))
    home = Path(env.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
    if not any(" " in str(path) for path in [home, ROOT]):
        env.setdefault(
            key + "_RUSTFLAGS",
            f"--remap-path-prefix={ROOT}=lunarc --remap-path-prefix={home}=cargo",
        )
    args = [
        "cargo",
        "build",
        "--locked",
        "-p",
        "lunarc",
        "--no-default-features",
        "--profile",
        "fastrel",
        "--target",
        target,
        "--message-format=json-render-diagnostics",
    ]
    output = subprocess.check_output(args, cwd=ROOT, env=env, text=True)
    binary = None
    dependencies = set()
    for row in output.splitlines():
        entry = json.loads(row)
        if entry["reason"] != "compiler-artifact":
            continue
        manifest = Path(entry["manifest_path"])
        if manifest == MANIFEST:
            if entry.get("executable") and entry["target"]["name"] == "lunarc":
                binary = Path(entry["executable"])
        else:
            dependencies.add(manifest)
    if not binary or not dependencies:
        raise ValueError("Falta el gestor o la lista de dependencias de Cargo.")
    return binary.read_bytes(), dependencies, sysroot


def notices(dependencies, sysroot):
    """Carry upstream license texts and notices for all compiled crates."""
    parts = {}
    for manifest in dependencies:
        meta = tomllib.loads(manifest.read_text())["package"]
        name = meta["name"]
        title = f"{name} {meta['version']} ({meta['license']})"
        files = [
            path
            for path in sorted(manifest.parent.iterdir())
            if path.is_file()
            and path.name.upper().startswith(
                ("LICENSE", "COPYING", "NOTICE", "COPYRIGHT", "UNLICENSE")
            )
        ]
        # The usage crates include the third-party notices but link to their own license.
        if name in {"usage-argv", "usage-derive", "usage-rs"}:
            files.append(HERE / "usage.txt")
        if not any(
            p.name.upper().startswith(("LICENSE", "COPYING", "UNLICENSE"))
            or p.name == "usage.txt"
            for p in files
        ):
            raise ValueError(f"Falta revisar la licencia de {title}.")
        content = [title, meta.get("repository", "")]
        for path in files:
            content += ["", path.name, path.read_text()]
        parts[title] = "\n".join(content)
    rust = sysroot / "share/doc/rust"
    return {
        "licenses/crates.txt": "\n\n".join(
            parts[key] for key in sorted(parts)
        ).encode(),
        "licenses/rust-library.html": (rust / "COPYRIGHT-library.html").read_bytes(),
        "licenses/musl.txt": (HERE / "musl.txt").read_bytes(),
    }


def collect(arch, offline):
    target = f"{arch}-unknown-linux-musl"
    binary, dependencies, sysroot = cargo_build(target, offline)
    validate_elf(binary, arch)
    setup = (ROOT / "scripts/lunarc/setup.sh").read_bytes()
    marker = b"\nportable=\n"
    if setup.count(marker) != 1 or not re.fullmatch(r"v\d+\.\d+\.\d+", VERSION):
        raise ValueError("Comprueba la versión y el instalador de Lunarc.")
    setup = setup.replace(
        marker, f"\nportable={arch}:{VERSION}:{sha(binary)}\n".encode()
    )
    manifest = {
        "schemaVersion": 1,
        "edition": "luau",
        "version": VERSION,
        "target": target,
        "managerSha256": sha(binary),
        "lockSha256": sha((ROOT / "Cargo.lock").read_bytes()),
    }
    payload = {
        "LICENSE": (ROOT / "LICENSE").read_bytes(),
        "LEEME.md": (HERE / "LEEME.md").read_bytes(),
        "PORTABLE.json": (json.dumps(manifest, indent=2) + "\n").encode(),
        "lunarc": (ROOT / "lunarc").read_bytes(),
        "scripts/lunarc/setup.sh": setup,
        "target/fastrel/lunarc": binary,
        "crates/lunarc/src/studio/rojo.sha256": (
            ROOT / "crates/lunarc/src/studio/rojo.sha256"
        ).read_bytes(),
        **notices(dependencies, sysroot),
    }
    for script in SCRIPTS:
        relative = f"scripts/lunarc/{script}"
        payload[relative] = (ROOT / relative).read_bytes()
    payload["SHA256SUMS"] = "".join(
        f"{sha(payload[p])}  {p}\n" for p in sorted(payload)
    ).encode()
    return payload


def archive(dest, prefix, payload):
    """Write fixed paths and file modes. Keep local projects, caches and settings out."""
    with gzip.GzipFile(filename="", fileobj=dest, mode="wb", mtime=0) as compressed:
        with tarfile.open(
            fileobj=compressed, mode="w|", format=tarfile.USTAR_FORMAT
        ) as out:
            for path, data in sorted(payload.items()):
                info = tarfile.TarInfo(f"{prefix}/{path}")
                info.mode = (
                    0o755 if path in ("lunarc", "target/fastrel/lunarc") else 0o644
                )
                info.size = len(data)
                out.addfile(info, io.BytesIO(data))


def build(out, arch, offline):
    prefix = f"lunarc-{VERSION}-linux-{arch}"
    dest = out / (prefix + ".tar.gz")
    check = out / (dest.name + ".sha256")
    if any(p.exists() or p.is_symlink() for p in (dest, check)):
        raise FileExistsError(f"Usa una carpeta de salida libre para {dest.name}.")
    payload = collect(arch, offline)
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=out) as stage:
        temp = Path(stage) / dest.name
        with temp.open("xb") as stream:
            archive(stream, prefix, payload)
        checksum = sha(temp.read_bytes())
        stamp = Path(stage) / check.name
        stamp.write_text(f"{checksum}  {dest.name}\n")
        os.link(temp, dest)
        os.link(stamp, check)
    return {
        "file": str(dest),
        "bytes": dest.stat().st_size,
        "sha256": checksum,
        "version": VERSION,
        "arch": arch,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--arch", required=True, choices=MACHINES)
    parser.add_argument("--out", type=Path, default=ROOT / "target/portable")
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    try:
        result = build(args.out, args.arch, args.offline)
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))
    print(json.dumps(result, ensure_ascii=False))


if __name__ == "__main__":
    main()
