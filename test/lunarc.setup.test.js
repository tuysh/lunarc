import assert from "node:assert/strict";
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
	for (const tool of ["bash", "realpath", "dirname", "uname", "sha256sum", "mktemp", "rm", "mkdir", "chmod", "mv", "ln", "cp"]) {
		fs.mkdirSync(file("tools"), { recursive: true });
		fs.symlinkSync("/usr/bin/" + tool, file("tools", tool));
	}
	const stub = (name, code) => write("tools/" + name, "#!/bin/sh\n" + code + "\n", 0o755);
	const setup = (...args) => spawnSync(file("lunarc"), ["setup", ...args], {
		env: { ...process.env, PATH: file("tools"), HOME: file("home") }, encoding: "utf8", timeout: 10000,
	});
	return { file, setup, stub, read, write };
}

test("setup --check reports all missing prerequisites before starting a build or download", (t) => {
	const { file, setup, stub } = installer(t);
	const missing = setup("--check");
	assert.equal(missing.status, 1, missing.stderr);
	for (const name of ["rustc", "cargo", "cc", "curl", "unzip"]) assert(missing.stderr.includes("Falta " + name));
	for (const name of ["cc", "cargo", "curl", "unzip"]) stub(name, "echo ran > executed; exit 5");
	stub("rustc", "echo rustc 1.99.0");
	assert.match(setup("--check").stderr, /Rust 1.100/);
	stub("rustc", "echo rustc 1.100.0");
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

test("setup avoids clobbering a launcher and selects only the manager in lightweight mode", (t) => {
	const { file, setup, stub, write, read } = installer(t);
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
	assert.equal(JSON.parse(ok(["doctor", "--json"], { env })).ok, true);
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
