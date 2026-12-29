import assert from "node:assert/strict";
import { once } from "node:events";
import fs from "node:fs";
import net from "node:net";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("doctor checks local tools without a project and diagnoses missing dependencies without running npm", (t) => {
	const { ok, cli, file, write } = sandbox(t);
	const system = JSON.parse(ok(["doctor", "--json"]));
	assert.equal(system.ok, true);
	assert(system.checks.some((c) => c.id === "sloptor"));
	assert(!system.checks.some((c) => c.id === "project"));
	const env = { XDG_CONFIG_HOME: file("settings"), HOME: file("my-home"), PATH: file("bin") + ":" + process.env.PATH };
	write("bin/npm", "#!/bin/sh\ntouch ran\n", 0o755);
	ok(["new", "demo", "--yes", "--mcp", "tuxblox"], { env });
	const report = cli(["doctor", "demo", "--json"], { env });
	assert.equal(report.status, 1, report.stderr);
	const { checks } = JSON.parse(report.stdout);
	assert.match(checks.find((c) => c.id === "packages").message, /npm install/);
	assert.equal(checks.find((c) => c.id === "mcp").status, "warning");
	assert(!fs.existsSync(file("demo/ran")));
	assert(!fs.existsSync(file("demo/out")));
	assert(!fs.existsSync(file("demo/node_modules")));
	for (const name of ["types", "compiler-types"]) write(`demo/node_modules/@rbxts/${name}/package.json`, "{}");
	assert.equal(cli(["doctor", "demo"], { env }).status, 0);
	assert.equal(cli(["doctor", "demo", "--strict"], { env }).status, 1);
});

test("doctor reports a bad manifest, missing binaries and ambiguous Rojo trees as structured errors", (t) => {
	const { cli, write, file } = sandbox(t);
	write("lunarc.toml", "[rojo.a]\nport = 30001");
	const missing = cli(["doctor", "--json"], { env: { LUNARC_BIN: file("missing-sloptor"), LUNARC_ROJO: file("missing-rojo") } });
	assert.equal(missing.status, 1);
	const result = JSON.parse(missing.stdout);
	assert.equal(result.errors, 3);
	assert.match(result.checks.find((c) => c.id === "project").message, /a.project.json/);
	write("lunarc.toml", '[rojo.a.paths]\n"ReplicatedStorage.Shared"="a"\n[rojo.b.paths]\n"ReplicatedStorage.Shared"="b"');
	const duplicate = cli(["doctor", "--json"]);
	assert.equal(duplicate.status, 1);
	assert.match(JSON.parse(duplicate.stdout).checks.find((c) => c.id === "rojo.tree").message, /Rutas distintas/);
	assert(!fs.existsSync(file(".lunarc-compiler.project.json")));
});

test("doctor --live keeps warnings for leftover compiler inputs and never follows their symlinks", (t) => {
	const { file, ok, cli, write, read } = sandbox(t);
	ok(["new", "demo", "--language", "typescript", "--yes"]);
	write("demo/.lunarc.tsconfig.json", "keep");
	fs.symlinkSync("missing", file("demo/.lunarc-compiler.project.json"));
	const result = cli(["doctor", "demo", "--live", "--json", "--strict"]);
	assert.equal(result.status, 1);
	const sessions = JSON.parse(result.stdout).checks.filter((row) => row.id === "session");
	assert.deepEqual(sessions.map((row) => row.status), ["warning", "warning"]);
	assert.equal(read("demo/.lunarc.tsconfig.json"), "keep");
	assert.equal(fs.readlinkSync(file("demo/.lunarc-compiler.project.json")), "missing");
});

test("a port conflict is reported before starting the compiler or writing temporary inputs", async (t) => {
	const server = net.createServer();
	t.after(() => server.close());
	server.listen(0, "127.0.0.1");
	await once(server, "listening");
	const { port } = server.address();
	const { file, cli, ok, write } = sandbox(t);
	ok(["new", "project", "--yes", "--port", String(port)]);
	write("compiler", "#!/bin/sh\ntouch started\n", 0o755);
	const env = { LUNARC_BIN: file("compiler") };
	const status = JSON.parse(cli(["doctor", "project", "--json"], { env }).stdout);
	assert.equal(status.checks.find((c) => c.id === "rojo.main.port").status, "warning");
	const dev = cli(["dev", "project"], { env });
	assert.equal(dev.status, 2);
	assert(dev.stderr.includes(`127.0.0.1:${port}`));
	assert.match(dev.stderr, /lunarc dev main OTRO_PUERTO/);
	assert(!fs.existsSync(file("project/started")));
	assert(!fs.existsSync(file("project/.lunarc-compiler.project.json")));
});

test("doctor --share emits only allowlisted facts, including on malformed manifests and missing dependencies", (t) => {
	const { file, ok, cli, write, read } = sandbox(t);
	const env = {
		HOME: file("sensitiveHome"), XDG_CONFIG_HOME: file("secretProfile"),
		LUNARC_ROJO: file("secretPath/rojo"),
	};
	ok(["new", "personal", "--name", "secretTitle", "--language", "luau", "--mcp", "remote",
		"--host", "myuser@private.internal", "--port", "49591", "--yes"], { env });
	write("personal/lunarc.toml", read("personal/lunarc.toml").replaceAll("main", "secretMap"));
	const run = (...flags) => {
		const result = cli(["doctor", "personal", "--share", ...flags], { env });
		assert.equal(result.status, 1);
		assert.doesNotMatch(result.stdout + result.stderr, /personal|secret|private|myuser|49591|sensitive|127\.0|\//);
		const share = JSON.parse(result.stdout);
		assert.equal(share.ok, false);
		assert(share.arch && share.version && share.os);
		for (const check of share.checks) assert.deepEqual(Object.keys(check).sort(), ["id", "status"]);
		return share;
	};
	const normal = cli(["doctor", "personal", "--json"], { env });
	assert.match(normal.stdout, /secretTitle/);
	assert.match(normal.stdout, /secretMap/);
	const summary = run("--json");
	assert.equal(summary.language, "luau");
	assert(summary.checks.some((c) => c.id === "rojo.1.port"));
	assert.equal(summary.errors, JSON.parse(normal.stdout).errors);
	assert(run("--live").checks.some((c) => c.id === "rojo.1.server"));
	write("personal/lunarc.toml", "[project]\nsecretBroken = 1");
	const invalid = run();
	assert.equal(invalid.language, null);
	assert(invalid.checks.some((c) => c.id === "project" && c.status === "error"));
});
