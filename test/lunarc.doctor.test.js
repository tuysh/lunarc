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
