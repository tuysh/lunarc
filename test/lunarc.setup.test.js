import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";
import test from "node:test";

import { launcher, sandbox } from "./lunarc.fixture.js";

function installer(t) {
	const { file, write, read } = sandbox(t);
	const root = path.dirname(launcher);
	for (const name of ["lunarc", "scripts/lunarc/setup.sh", "crates/lunarc/src/studio/rojo.sha256"]) {
		write(name, fs.readFileSync(path.join(root, name)), 0o755);
	}
	for (const tool of ["bash", "cat", "realpath", "dirname", "uname", "sha256sum", "mktemp", "rm", "mkdir", "chmod", "mv", "ln", "cp"]) {
		fs.mkdirSync(file("tools"), { recursive: true });
		fs.symlinkSync("/usr/bin/" + tool, file("tools", tool));
	}
	const stub = (name, code) => write("tools/" + name, "#!/bin/sh\n" + code + "\n", 0o755);
	const env = { PATH: file("tools"), HOME: file("home") };
	const setup = (...args) => spawnSync(file("lunarc"), ["setup", ...args], {
		env, encoding: "utf8", timeout: 10000,
	});
	return { file, setup, stub, read, write, env };
}

function sloptorTools(stub) {
	stub("cmake", 'test "$1" = --version && echo "cmake version 3.18.0"');
	stub("make", "echo ran > executed; exit 5");
}

test("setup --check reports all missing prerequisites before starting a build or download", (t) => {
	const { file, setup, stub } = installer(t);
	const missing = setup("--check");
	assert.equal(missing.status, 1, missing.stderr);
	for (const name of ["rustc", "cargo", "cc", "curl", "unzip", "cmake", "make"]) assert(missing.stderr.includes("Falta " + name));
	for (const name of ["cc", "cargo", "curl", "unzip"]) stub(name, "echo ran > executed; exit 5");
	stub("rustc", "echo rustc 1.99.0");
	assert.match(setup("--check").stderr, /Rust 1.100/);
	stub("rustc", "echo rustc 1.100.0");
	assert.equal(setup("--check", "--luau-only").status, 0);
	assert.match(setup().stderr, /Falta cmake 3\.18/);
	sloptorTools(stub);
	const full = setup("--check", "--link");
	assert.equal(full.status, 0, full.stderr);
	assert.match(full.stdout, /npm/);
	const light = setup("--luau-only", "--check", "--link");
	assert.equal(light.status, 0, light.stderr);
	assert.doesNotMatch(light.stdout, /npm/);
	assert(!fs.existsSync(file("target")));
	assert(!fs.existsSync(file("executed")));
	assert(!fs.existsSync(file("home")));
});

test("only the full source build checks CMake, the selected generator and local overrides", (t) => {
	const { file, setup, stub, env } = installer(t);
	for (const name of ["cc", "cargo", "curl", "unzip", "distrobox"]) stub(name, "echo ran > executed; exit 5");
	stub("rustc", "echo rustc 1.100.0");
	stub("cmake", "echo cmake version 3.17.9");
	const old = setup("--check");
	assert.equal(old.status, 1);
	assert.match(old.stderr, /Falta cmake 3\.18/);
	assert.match(old.stderr, /--luau-only/);
	const box = setup("--check", "--distrobox", "rust");
	assert.equal(box.status, 0, box.stderr);
	assert.match(box.stdout, /CMake 3\.18/);
	assert.doesNotMatch(setup("--luau-only", "--check", "--distrobox", "rust").stdout, /CMake/);
	stub("mi cmake", 'echo "cmake version 4.0.1"; echo "CMake suite"');
	env.CMAKE = file("tools", "mi cmake");
	env.CMAKE_GENERATOR = "Ninja";
	const noNinja = setup("--check");
	assert.equal(noNinja.status, 1);
	assert.match(noNinja.stderr, /Falta ninja/);
	assert.doesNotMatch(noNinja.stderr, /Falta (cmake|make)/);
	stub("ninja", "echo ran > executed; exit 6");
	assert.equal(setup("--check").status, 0);
	stub("rustc", 'echo rustc 1.100.0; echo "host: aarch64-unknown-linux-gnu"');
	env.CMAKE_aarch64_unknown_linux_gnu = env.CMAKE;
	env.CMAKE_GENERATOR_aarch64_unknown_linux_gnu = env.CMAKE_GENERATOR;
	env.CMAKE = "cmake";
	env.CMAKE_GENERATOR = "Unix Makefiles";
	assert.equal(setup("--check").status, 0);
	stub("mi cmake", "echo ran > executed; exit 7");
	assert.equal(setup("--check", "--luau-only").status, 0);
	assert(!fs.existsSync(file("executed")));
	assert(!fs.existsSync(file("target")));
});

test("setup avoids clobbering a launcher and selects only the manager in lightweight mode", (t) => {
	const { file, setup, stub, write, read } = installer(t);
	sloptorTools(stub);
	for (const name of ["cc", "curl", "unzip"]) stub(name, "exit 7");
	stub("rustc", "echo rustc 1.100.1");
	stub("cargo", 'echo "$*" > build-args; exit 9');
	write("home/.local/bin/lunarc", "keep me");
	assert.equal(setup("--link").status, 1);
	assert.equal(read("home/.local/bin/lunarc"), "keep me");
	assert(!fs.existsSync(file("build-args")));
	assert.equal(setup("--luau-only").status, 9);
	assert.match(read("build-args"), /-p lunarc/);
	assert.doesNotMatch(read("build-args"), /rotor_cli/);
	assert.match(read("build-args"), /--no-default-features/);
	assert.equal(setup().status, 9);
	assert.match(read("build-args"), /-p rotor_cli/);
	assert.doesNotMatch(read("build-args"), /--no-default-features/);
});

test("new defaults to Luau on lightweight installs while TypeScript projects keep diagnostics", (t) => {
	const { ok, cli, file, read } = sandbox(t);
	const env = { LUNARC_BIN: file("missing"), LUNARC_LUAU_ONLY: "1" };
	ok(["new", "isla", "--yes"], { env });
	assert.match(read("isla/lunarc.toml"), /language = "luau"/);
	const system = JSON.parse(ok(["doctor", "--json"], { env }));
	assert.equal(system.ok, true);
	assert.equal(system.installation.portable, false);
	assert.equal(system.installation.luauDefault, true);
	fs.mkdirSync(file("copia"));
	ok(["init", "copia", "--yes"], { env });
	assert.match(read("copia/lunarc.toml"), /language = "luau"/);
	fs.mkdirSync(file("importado"));
	fs.writeFileSync(file("importado/tsconfig.json"), "{}");
	ok(["init", "importado", "--yes"], { env });
	assert.doesNotMatch(read("importado/lunarc.toml"), /language = "luau"/);
	ok(["new", "typescript", "--language", "typescript", "--yes"], { env });
	const report = JSON.parse(cli(["doctor", "typescript", "--json"], { env }).stdout);
	assert.match(report.checks.find((c) => c.id === "sloptor").message, /sin --luau-only/);
});

test("setup audits cached downloads without running them or trusting utilities in the managed bin directory", (t) => {
	const { file, setup, stub, write, read } = installer(t);
	const fake = '#!/bin/sh\necho ran > EXECUTED\necho Rojo 7.8.1\n';
	write("target/lunarc/bin/rojo", fake, 0o755);
	write("target/lunarc/bin/sha256sum", fake, 0o755);
	fs.symlinkSync(file("target/lunarc/bin/rojo"), file("target/lunarc/bin/lune"));
	for (const args of [["--verify"], ["--offline"], ["--check", "--offline"]]) {
		const result = setup(...args);
		assert.equal(result.status, 1, result.stderr);
		for (const name of ["bin/rojo", "bin/lune", "bin/luau-lsp", "Rojo.rbxm", "globalTypes.None.d.luau"]) {
			assert(result.stderr.includes(name), name);
		}
	}
	for (const cmd of ["cc", "cargo"]) stub(cmd, "exit 0");
	sloptorTools(stub);
	stub("rustc", "echo rustc 1.100.0");
	stub("curl", 'while [ "$1" != "-o" ]; do shift; done; echo invalid > "$2"');
	stub("unzip", "echo ran > EXECUTED");
	const rejected = setup();
	assert.equal(rejected.status, 1, rejected.stderr);
	assert.match(rejected.stderr, /SHA-256.*bin\/rojo/);
	assert.equal(read("target/lunarc/bin/rojo"), fake);
	assert(!fs.existsSync(file("EXECUTED")));
	assert.equal(setup("--tools-from").status, 2);
	assert.equal(setup("--verify", "--link").status, 2);
});

test("a verified tools directory can populate another installation offline, including relative paths with spaces", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 to check the installed assets",
}, (t) => {
	const { file, setup, stub, write, read } = installer(t);
	const assets = ["bin/rojo", "bin/lune", "bin/luau-lsp", "Rojo.rbxm", "globalTypes.None.d.luau"];
	for (const name of assets) {
		const dest = file("cache local", name);
		fs.mkdirSync(path.dirname(dest), { recursive: true });
		fs.copyFileSync(path.join(path.dirname(launcher), "target/lunarc", name), dest);
		fs.chmodSync(dest, 0o600);
	}
	const from = ["--tools-from", file("cache local")];
	assert.equal(setup("--verify", ...from).status, 0);
	assert(!fs.existsSync(file("target")));
	stub("cc", "exit 0");
	stub("rustc", "echo rustc 1.100.1");
	stub("cargo", [
		'echo "$CARGO_NET_OFFLINE $RUSTUP_AUTO_INSTALL $*" >> cargo-args',
		"mkdir -p target/fastrel",
		"printf '#!/bin/sh\\necho lunarc-test\\n' > target/fastrel/lunarc",
		"chmod +x target/fastrel/lunarc",
	].join("\n"));
	const cwd = file("working folder");
	fs.mkdirSync(cwd);
	const execute = (...args) => spawnSync(file("lunarc"), ["setup", ...args], {
		cwd, env: { ...process.env, PATH: file("tools"), HOME: file("home") }, encoding: "utf8", timeout: 10000,
	});
	const options = ["--offline", "--luau-only", "--link", "--tools-from", "../cache local"];
	assert.equal(execute(...options, "--check").status, 0);
	assert(!fs.existsSync(file("target")));
	const install = execute(...options);
	assert.equal(install.status, 0, install.stderr + install.stdout);
	assert.match(read("cargo-args"), /^true 0 build .*--offline/);
	assert.equal(fs.realpathSync(file("home/.local/bin/lunarc")), file("lunarc"));
	for (const asset of assets) {
		assert(fs.readFileSync(file("cache local", asset)).equals(fs.readFileSync(file("target/lunarc", asset))));
	}
	assert.equal(execute("--verify").status, 0);
	assert.equal(execute("--luau-only", "--offline").status, 0);
	const saved = read("cargo-args");
	write("target/lunarc/bin/lune", "#!/bin/sh\necho ran > EXECUTED\n");
	assert.equal(execute("--offline").status, 1);
	assert.equal(read("cargo-args"), saved);
	assert(!fs.existsSync(file("EXECUTED")));
	assert.equal(execute(...options).status, 0);
	assert.equal(execute("--verify").status, 0);
	assert(!fs.existsSync(file("EXECUTED")));
});

test("a portable manager checks its own architecture and hash before a download or execution", (t) => {
	const { file, setup, stub, write, read } = installer(t);
	const original = read("scripts/lunarc/setup.sh");
	const manager = "#!/bin/sh\necho started > EXECUTED\necho lunarc-test\n";
	const digest = createHash("sha256").update(manager).digest("hex");
	const arch = process.arch === "arm64" ? "aarch64" : "x86_64";
	const prepare = value => write("scripts/lunarc/setup.sh", original.replace("\nportable=\n",
		"\nportable=" + value + ":v0.0.0:" + digest + "\n"));
	for (const name of ["curl", "unzip"]) stub(name, "echo " + name + " > EXECUTED; exit 13");
	write("target/fastrel/lunarc", manager, 0o755);
	prepare("unknown");
	assert.match(setup().stderr, /variante para Linux/);
	prepare(arch);
	const help = setup("--help");
	assert.match(help.stdout, /portátil para Luau/);
	assert.doesNotMatch(help.stdout, /Cargo|distrobox/);
	const check = setup("--check", "--link");
	assert.equal(check.status, 0, check.stderr);
	assert.match(check.stdout, /Luau portátil/);
	assert.doesNotMatch(check.stdout, /cargo|rustc|npm/i);
	assert.equal(setup("--distrobox", "dev").status, 2);
	assert(!fs.existsSync(file("home")));
	fs.renameSync(file("target/fastrel/lunarc"), file("saved"));
	fs.symlinkSync(file("saved"), file("target/fastrel/lunarc"));
	assert.match(setup().stderr, /huella del paquete/);
	fs.unlinkSync(file("target/fastrel/lunarc"));
	write("target/fastrel/lunarc", manager + "# altered", 0o755);
	for (const flags of [[], ["--verify"], ["--check"], ["--offline", "--link"]]) {
		assert.match(setup(...flags).stderr, /huella del paquete/);
	}
	assert(!fs.existsSync(file("EXECUTED")));
	assert(!fs.existsSync(file("target/lunarc")));
});

test("portable archive validation, notices and deterministic packaging run without a cross compiler", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 for Python 3.11+ packaging tests",
}, () => {
	const script = path.join(import.meta.dirname, "lunarc.portable.py");
	const result = spawnSync("python3", ["-B", script], { encoding: "utf8", timeout: 20000 });
	assert.equal(result.status, 0, String(result.error ?? "") + result.stdout + result.stderr);
});
