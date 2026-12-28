import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

function snapshot(dir) {
	return fs.readdirSync(dir, { recursive: true }).sort().map((name) => {
		const filename = path.join(dir, name);
		return [name, fs.statSync(filename).isFile() ? fs.readFileSync(filename) : null];
	});
}

test("syncback lists edits and removals for one place, without touching the project", (t) => {
	const { file, ok, write, read, cli } = sandbox(t);
	ok(["new", "world", "--language", "luau", "--template", "multiplace", "--yes"]);
	ok(["build", "world", "lobby"]);
	const args = ["syncback", "world", "--place", "lobby", "--input", "copia local.rbxlx"];
	const xml = read("world/dist/lobby.rbxlx");
	write("copia local.rbxlx", xml);
	assert.deepEqual(JSON.parse(ok([...args, "--json", "--fail-on-change"])), {
		base: ".", changed: false, dryRun: true, place: "lobby", typescript: false, writes: [], removals: [],
	});
	write("copia local.rbxlx", xml.replace('projectName = "world"', 'projectName = "edited"'));
	write("world/src/shared/delete me.luau", "return true\n");
	const before = snapshot(file("world"));
	const diff = cli([...args, "--json", "--fail-on-change"]);
	assert.equal(diff.status, 1, diff.stderr);
	assert.deepEqual(JSON.parse(diff.stdout), {
		base: ".", changed: true, dryRun: true, place: "lobby", typescript: false,
		writes: ["src/shared/config.luau"], removals: ["src/shared/delete me.luau"],
	});
	assert.match(ok(args), /Escrituras 1 · Eliminaciones 1 · Sin aplicar cambios/);
	for (const flag of ["--apply", "--yes", "--non-interactive"]) {
		assert.notEqual(cli([...args, flag]).status, 0);
	}
	assert.notEqual(cli(["syncback", "world", "-i", "copia local.rbxlx"]).status, 0);
	assert.notEqual(cli(["syncback", "world", "--place", "bad", "-i", "copia local.rbxlx"]).status, 0);
	assert.notEqual(cli(["syncback", "world", "--place", "lobby", "-i", "world/lunarc.toml"]).status, 0);
	assert.deepEqual(snapshot(file("world")), before);
});

test("syncback resolves --input from the caller and reports paths relative to a nested Rojo project", (t) => {
	const { file, ok, write, read } = sandbox(t);
	write("game/lunarc.toml", '[project]\nlanguage = "luau"\n[rojo.main]\nproject = "maps/game.project.json"\noutput = "dist/main.rbxlx"\n');
	write("game/maps/game.project.json", JSON.stringify({
		name: "nested", tree: { $className: "DataModel", ReplicatedStorage: { $path: "../src" } },
	}));
	write("game/src/style.luau", "return 1\n");
	ok(["build", "game"]);
	write("game/src/style.luau", "return 2\n");
	const before = snapshot(file("game"));
	const result = JSON.parse(ok(["syncback", "-i", "../dist/main.rbxlx", "--json"], { cwd: file("game/src") }));
	assert.equal(result.base, "maps");
	assert.equal(result.changed, true);
	assert.equal(result.writes.length, 1);
	assert.equal(path.resolve(file("game"), result.base, result.writes[0]), file("game/src/style.luau"));
	assert.match(read("game/src/style.luau"), /2/);
	assert.deepEqual(snapshot(file("game")), before);
});
