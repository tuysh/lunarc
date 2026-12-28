import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("inspect reads XML and binary Rojo places, groups scripts and traces a one-line edit to each map", (t) => {
	const { cli, file, ok, read, write } = sandbox(t);
	ok(["new", "islas", "--template", "multiplace", "--language", "luau", "--yes"]);
	const options = { cwd: file("islas") };
	write("islas/lunarc.toml", read("islas/lunarc.toml").replace("game.rbxlx", "game.rbxl"));
	const places = ["dist/game.rbxl", "dist/lobby.rbxlx"];
	ok(["build"], options);
	for (const name of places) {
		const { summary, scripts } = JSON.parse(ok(["inspect", name, "--json"], options));
		assert.equal(summary.scripts, 3);
		assert.equal(summary.sourceBytes, scripts.reduce((sum, entry) => sum + entry.sourceBytes, 0));
		assert.deepEqual(summary.byClass, { Script: 1, LocalScript: 1, ModuleScript: 1 });
		assert.equal(summary.byService.ServerScriptService.scripts, 1);
		const shared = JSON.parse(ok(["inspect", name, "--shared", "--json"], options));
		assert.equal(shared.scripts.length, 2);
		assert(shared.scripts.every((entry) => entry.container === "shared"));
		const limit = shared.summary.sourceBytes;
		ok(["inspect", name, "--shared", "--max-bytes", String(limit)], options);
		const failed = cli(["inspect", name, "--shared", "--max-bytes", String(limit - 1), "--json"], options);
		assert.equal(failed.status, 1);
		assert.equal(JSON.parse(failed.stdout).ok, false);
		fs.copyFileSync(file("islas", name), file("islas", name + ".original"));
	}
	const source = 'return { projectName = "never show this secret" }\n';
	write("islas/src/shared/config.luau", source);
	ok(["build"], options);
	for (const name of places) {
		const args = ["inspect", name, "--diff", name + ".original"];
		const text = ok(args, options);
		assert.match(text, /~ ReplicatedStorage\/Shared\/config/);
		const result = cli([...args, "--json", "--fail-on-change"], options);
		assert.equal(result.status, 1);
		assert.doesNotMatch(text + result.stdout + result.stderr, /never show this secret/);
		const { changes, summary } = JSON.parse(result.stdout);
		const brief = JSON.parse(ok([...args, "--summary", "--json"], options));
		assert.deepEqual(brief, { ok: true, summary });
		const textSummary = ok([...args, "--summary"], options);
		assert.match(textSummary, /1 cambio ·/);
		assert.doesNotMatch(textSummary, /ReplicatedStorage/);
		assert.equal(summary.changes, 1);
		const [change] = changes;
		assert.equal(change.kind, "modified");
		assert.deepEqual(change.fields, ["source"]);
		assert.deepEqual(change.after.path, ["ReplicatedStorage", "Shared", "config"]);
		assert.equal(change.after.sha256, createHash("sha256").update(source).digest("hex"));
		assert.equal(change.after.sourceBytes, Buffer.byteLength(source));
		assert.equal(summary.deltaBytes, change.after.sourceBytes - change.before.sourceBytes);
		ok(["compare", name, name + ".original"], options);
	}
});

function place(scripts) {
	return '<roblox version="4">' + scripts.map(([name, source, disabled = false, type = "Script"], i) =>
		`<Item class="${type}" referent="R${i}"><Properties><string name="Name">${name}</string>` +
		`<bool name="Disabled">${disabled}</bool><ProtectedString name="Source">${source}</ProtectedString>` +
		"</Properties></Item>").join("") + "</roblox>";
}

test("diff preserves duplicate siblings, dots and slashes and only infers moves from unique fingerprints", (t) => {
	const { ok, write } = sandbox(t);
	const before = [
		["a.b", "return 1"], ["a.b", "return 2"], ["a.b", "return 2"],
		["unique", "return 3"], ["old", "return 4"], ["copy", "return 4"],
		["enabled", "return 5"], ["class", "return 6"],
	];
	write("antes.rbxlx", place(before));
	const args = ["inspect", "ahora.rbxlx", "--diff", "antes.rbxlx", "--json"];
	write("ahora.rbxlx", place([...before].reverse()));
	assert.deepEqual(JSON.parse(ok([...args, "--fail-on-change"])).changes, []);
	const after = [
		["a.b", "return 1"], ["a.b", "return 7"], ["a.b", "return 2"],
		["a/slash", "return 3"], ["new", "return 4"], ["copy", "return 4"],
		["enabled", "return 5", true], ["class", "return 6", false, "LocalScript"],
	];
	write("ahora.rbxlx", place(after));
	const { changes, scripts } = JSON.parse(ok(args));
	assert.equal(scripts.length, 8);
	assert.equal(changes.length, 6);
	assert.equal(changes.filter((entry) => entry.kind === "modified").length, 3);
	assert.deepEqual(changes.find((c) => c.after?.path[0] === "a.b").fields, ["source"]);
	assert.deepEqual(changes.find((c) => c.after?.path[0] === "enabled").fields, ["disabled"]);
	assert.deepEqual(changes.find((c) => c.after?.path[0] === "class").fields, ["className"]);
	assert.deepEqual(changes.find((entry) => entry.kind === "moved").after.path, ["a/slash"]);
	assert.deepEqual(changes.find((entry) => entry.kind === "added").after.path, ["new"]);
	assert.deepEqual(changes.find((entry) => entry.kind === "removed").before.path, ["old"]);
});

test("inspect never executes source, never emits syntax snippets and handles empty selections and invalid input", (t) => {
	const { cli, ok, file, write } = sandbox(t);
	write("empty.rbxlx", place([]));
	const empty = JSON.parse(ok(["inspect", "empty.rbxlx", "--diff", "empty.rbxlx", "--json"]));
	assert.deepEqual(empty.scripts, []);
	assert.deepEqual(empty.changes, []);
	write("code.rbxlx", place([["Do not run", 'require("@lune/fs").writeFile("ran", "oops")']]));
	ok(["inspect", "code.rbxlx"]);
	assert(!fs.existsSync(file("ran")));
	write("bad.rbxlx", place([["Broken", 'local = "keep this secret"']]));
	const bad = cli(["inspect", "bad.rbxlx", "--json"]);
	assert.equal(bad.status, 1);
	assert.equal(JSON.parse(bad.stdout).summary.syntaxErrors, 1);
	assert.doesNotMatch(bad.stdout + bad.stderr, /keep this secret/);
	write("invalid.rbxlx", "not XML");
	for (const args of [
		[], ["invalid.rbxlx"], ["missing.rbxlx"], ["empty.rbxlx", "--fail-on-change"],
		["empty.rbxlx", "--max-bytes", "-4"], ["empty.rbxlx", "--diff"], ["empty.rbxlx", "--unused"],
	]) assert.equal(cli(["inspect", ...args]).status, 2);
});
