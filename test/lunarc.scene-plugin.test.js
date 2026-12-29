import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

const path = name => fileURLToPath(new URL(name, import.meta.url));
const tool = name => path("../target/lunarc/bin/" + name);
const plugin = ["scene", "plugin", "-o", "LunarcScene.lua"];
const intent = ["scene", "intent", "Banco", "--copy", "Banco Este", "--on", "Plaza", "--near", "Fuente", "--face", "Fuente"];

test("plugin and intent files are explicit, portable and cannot overwrite other files or embed arbitrary Luau", t => {
	const { file, cli, read, ok } = sandbox(t);
	const args = { object: "Banco", copy: "Banco Este", on: "Plaza", at: "Fuente", face: "Fuente", findFree: true };
	assert.deepEqual(JSON.parse(ok(intent)), args);
	assert.deepEqual(fs.readdirSync(file()), []);
	ok([...intent, "-o", "Banco.json"]);
	assert.deepEqual(JSON.parse(read("Banco.json")), args);
	assert.equal(cli([...intent, "-o", "Banco.json"]).status, 2);
	assert.equal(cli([...intent, "-o", "Banco.lua"]).status, 2);
	for (const problem of [["--apply"], ["--confirm", "0".repeat(64)], ["--input", "place.rbxlx"], ["--studio-id", "x"], ["--gap", "3"]]) {
		assert.notEqual(cli([...intent, ...problem]).status, 0);
	}
	const injection = 'Árbol \\ " } ; warn(42) --';
	const special = JSON.parse(ok(intent.map(arg => arg === "Banco Este" ? injection : arg)));
	assert.equal(special.copy, injection);
	ok(plugin);
	const src = read("LunarcScene.lua");
	assert.match(src, /CreateDockWidgetPluginGuiAsync/);
	assert.match(src, /TryBeginRecording/);
	assert.doesNotMatch(src, /(?:loadstring|require|GetAsync|PostAsync|RequestAsync|PublishAsync|SavePlaceAsync)\s*\(|__EXPECTED__|__REQUEST__|__REPLY__|-- LUNARC_/);
	assert(!src.includes(file()) && !src.includes(injection));
	assert.equal(cli(plugin).status, 2);
	assert.equal(cli(["scene", "plugin", "-o", "Place.rbxlx"]).status, 2);
	fs.mkdirSync(file("Private"));
	fs.symlinkSync(file("Private"), file("Link"));
	assert.equal(cli(["scene", "plugin", "-o", "Link/Unsafe.lua"]).status, 2);
	assert.deepEqual(fs.readdirSync(file("Private")), []);
	assert.equal(read("LunarcScene.lua"), src);
});

test("the generated plugin checks in Luau LSP and exercises review, selection, camera, stale input and a manual commit", t => {
	const { dir, file, read, ok } = sandbox(t);
	ok(plugin);
	ok([...intent, "-o", "Banco.json"]);
	ok(["scene", "demo", "-o", "Plaza.rbxlx"]);
	const checked = spawnSync(tool("luau-lsp"), ["analyze",
		"--definitions=@roblox=" + path("../target/lunarc/globalTypes.None.d.luau"), "LunarcScene.lua"],
		{ cwd: dir, encoding: "utf8", timeout: 30000 });
	assert.equal(checked.status, 0, checked.stderr + checked.stdout);
	assert.doesNotMatch(checked.stdout + checked.stderr, /LunarcScene\.lua\(\d+,\d+\):/);
	const result = spawnSync(tool("lune"), ["run", path("lunarc.scene-studio.luau")], {
		encoding: "utf8", cwd: dir, timeout: 20000, env: {
			...process.env, STUDIO_MODE: "panel", STUDIO_PLUGIN: "test", STUDIO_PLACE: file("Plaza.rbxlx"),
			STUDIO_FAILURE: file("plugin-error"), STUDIO_INTENT: file("Banco.json"), STUDIO_QUERY: file("LunarcScene.lua"),
		},
	});
	assert.equal(result.status, 0, result.stderr + result.stdout +
		(fs.existsSync(file("plugin-error")) ? read("plugin-error") : ""));
	assert.match(result.stdout, /plugin review, preview, validation and commit passed/);
});

test("the workshop is reproducible and its script-free places, exercises, plugin and checksums agree", t => {
	const { file, cli, ok, read } = sandbox(t);
	const kit = folder => ["scene", "kit", "-o", folder];
	const folder = "Mi taller";
	ok(kit(folder), { timeout: 30000 });
	ok(kit("Again"), { timeout: 30000 });
	assert.equal(read(folder, "SHA256SUMS"), read("Again", "SHA256SUMS"));
	const hashes = spawnSync("sha256sum", ["--check", "SHA256SUMS"], { cwd: file(folder), encoding: "utf8" });
	assert.equal(hashes.status, 0, hashes.stdout + hashes.stderr);
	assert.equal(hashes.stdout.trim().split("\n").length, 16);
	assert(!read(folder, "EMPIEZA.md").includes("__VERSION__"));
	for (const match of read(folder, "EMPIEZA.md").matchAll(/\]\(([^)]+)\)/g)) {
		if (!match[1].startsWith("https://")) assert(fs.statSync(file(folder, match[1])).isFile(), match[1]);
	}
	for (const [name, count] of [["Plaza.rbxlx", 1], ["ConBanco.rbxlx", 2], ["ConFila.rbxlx", 4]]) {
		assert.doesNotMatch(read(folder, name), /class="(?:Script|ModuleScript|LocalScript)"/);
		const list = JSON.parse(ok(["scene", "list", "--input", file(folder, name), "--find", "Banco", "--json"]));
		assert.equal(list.count, count);
	}
	assert.equal(JSON.parse(read(folder, "Fila.json")).count, 3);
	assert.match(read(folder, "Fila.svg"), /Banco Este × 3/);
	assert.deepEqual(JSON.parse(read(folder, "Banco.json")), { ...JSON.parse(read(folder, "Choque.json")), findFree: true });
	assert.match(read(folder, "Choque.svg"), /Farola/);
	assert.match(read(folder, "Banco.svg"), /Banco Este/);
	ok(plugin);
	assert.equal(read(folder, "LunarcScene.lua"), read("LunarcScene.lua"));
	assert.equal(cli(kit(folder)).status, 2);
	assert.equal(cli(kit("missing/Workshop")).status, 2);
	fs.symlinkSync(file("Again"), file("Alias"));
	assert.equal(cli(kit("Alias/New")).status, 2);
	assert(!fs.existsSync(file("Again", "New")));
	assert.equal(read(folder, "SHA256SUMS"), read("Again", "SHA256SUMS"));
});
