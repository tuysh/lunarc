import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import test from "node:test";

import { availablePair, eventually, launcher, sandbox } from "./lunarc.fixture.js";

const luau = `{
	// The directory name becomes the project name.
	"tree": {
		"$className": "DataModel",
		"ServerStorage": { "$path": "src", }, /* Keep me. */
	},
}`;

test("init supports JSONC with either extension and rejects duplicate aliases without writing", (t) => {
	const { ok, cli, write, file, read } = sandbox(t);
	write("old/src/hello.luau", "return true");
	write("old/default.project.jsonc", luau);
	write("old/default.project.json", luau);
	const args = ["init", "old", "--yes", "--language", "luau"];
	assert.match(cli(args).stderr, /comparten el mapa default/);
	assert(!fs.existsSync(file("old/lunarc.toml")));
	fs.renameSync(file("old/default.project.json"), file("old/night.project.json"));
	write("old/night.project.json", luau.replace('"tree"', '"name": "Night // Stars", "tree"'));
	const preview = cli([...args, "--dry-run"]);
	assert.equal(preview.status, 0, preview.stderr);
	assert.match(preview.stdout, /default\.project\.jsonc/);
	assert.match(preview.stdout, /night\.project\.json"/);
	assert.doesNotMatch(preview.stderr, /Revisa el árbol|Sin ruta/);
	ok(args);
	assert.equal(read("old/lunarc.toml"), preview.stdout);
	ok(["build", "old"]);
	assert.match(read("old/night.rbxlx"), /hello/);
	assert.match(read("old/default.rbxlx"), /hello/);
	const report = JSON.parse(ok(["doctor", "old", "--json"]));
	assert.equal(report.checks.filter((c) => c.status === "ok" && c.id.endsWith(".project")).length, 2);
	assert.equal(read("old/default.project.jsonc"), luau);
	write("old/default.project.jsonc", "{\n // missing tree\n");
	const bad = cli(["doctor", "old", "--json"]);
	assert.notEqual(bad.status, 0);
	assert.match(JSON.parse(bad.stdout).checks.find((c) => c.id === "rojo.default.project").message, /default\.project\.jsonc/);
});

test("live checks identify an unnamed default.project.jsonc by its folder", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 for live Rojo tests",
	timeout: 30000,
}, async (t) => {
	const { ok, write, file } = sandbox(t);
	write("islas/src/hello.luau", "return true");
	write("islas/default.project.jsonc", luau);
	write("islas/lunarc.toml", '[project]\nlanguage="luau"\n[rojo.default]\nport=' + await availablePair() + "\n");
	const cwd = file("islas");
	const proc = spawn(launcher, ["dev"], { cwd, stdio: ["ignore", "pipe", "pipe"] });
	const exited = once(proc, "exit");
	let log = "";
	for (const stream of [proc.stdout, proc.stderr]) stream.on("data", (data) => { log += data; });
	try {
		await eventually(() => log.includes("Rojo server listening") || proc.exitCode !== null, () => log);
		assert.equal(proc.exitCode, null, log);
		const report = JSON.parse(ok(["doctor", "--live", "--json"], { cwd }));
		const live = report.checks.find((c) => c.id === "rojo.default.server");
		assert.equal(live.status, "ok", live.message);
	} finally {
		if (proc.exitCode === null) proc.kill("SIGINT");
		await exited;
	}
});

test("TypeScript resolves JSONC via a strict sibling, preserving original paths and files", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 to compile TypeScript",
}, (t) => {
	const { ok, cli, read, write, file } = sandbox(t);
	ok(["new", "game", "--yes", "--install"], { timeout: 90000 });
	fs.renameSync(file("game/lunarc.toml"), file("game/template.toml"));
	const project = `{
		"name": "Islas", // Sloptor requires strict JSON
		"tree": {
			"$className": "DataModel",
			"ReplicatedStorage": {
				"Shared": { "$path": "out/shared" },
				"rbxts_include": {
					"$path": "include",
					"node_modules": { "$className": "Folder", "@rbxts": { "$path": "node_modules/@rbxts" } }
				},
			},
			"ServerScriptService": { "Main": { "$path": "out/server" } },
			"StarterPlayer": { "StarterPlayerScripts": { "Main": { "$path": "out/client" } } },
		},
	}`;
	write("game/default.project.jsonc", project);
	write("game/island.project.json", project);
	ok(["init", "game", "--yes"]);
	assert.doesNotMatch(read("game/lunarc.toml"), /rojo.default/);
	ok(["build", "game"]);
	assert.match(read("game/island.rbxlx"), /Servidor de main/);
	assert.equal(read("game/default.project.jsonc"), project);
	assert(!fs.existsSync(file("game/.lunarc-compiler.project.json")));
	const nested = project.replaceAll('"$path": "', '"$path": "../');
	write("game/maps/place.project.jsonc", nested);
	fs.unlinkSync(file("game/default.project.jsonc"));
	write("game/lunarc.toml", '[rojo.main]\nproject = "maps/place.project.jsonc"\n');
	ok(["build", "game"]);
	assert.match(read("game/main.rbxlx"), /Servidor de main/);
	assert.equal(read("game/maps/place.project.jsonc"), nested);
	assert(!fs.existsSync(file("game/maps/.lunarc-compiler.project.json")));
	write("game/maps/.lunarc-compiler.project.json", "another process");
	assert.notEqual(cli(["build", "game"]).status, 0);
	assert.equal(read("game/maps/.lunarc-compiler.project.json"), "another process");
});
