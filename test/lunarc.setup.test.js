import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";
import test from "node:test";

import { launcher, sandbox } from "./lunarc.fixture.js";

function installer(t) {
	const { file, write, read } = sandbox(t);
	const root = path.dirname(launcher);
	for (const name of ["lunarc", "scripts/lunarc/setup.sh"]) {
		write(name, fs.readFileSync(path.join(root, name)), 0o755);
	}
	for (const tool of ["bash", "realpath", "dirname", "uname", "sha256sum", "mktemp", "rm", "mkdir", "chmod", "mv", "ln"]) {
		fs.mkdirSync(file("tools"), { recursive: true });
		fs.symlinkSync("/usr/bin/" + tool, file("tools", tool));
	}
	const stub = (name, code) => write("tools/" + name, "#!/bin/sh\n" + code + "\n", 0o755);
	const setup = (...args) => spawnSync(file("lunarc"), ["setup", ...args], {
		env: { ...process.env, PATH: file("tools"), HOME: file("home") }, encoding: "utf8", timeout: 3000,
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
