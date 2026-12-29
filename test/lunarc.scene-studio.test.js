import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { launcher, sandbox } from "./lunarc.fixture.js";

const local = path => fileURLToPath(new URL(path, import.meta.url));
const target = ["--studio-id", "window-1", "--project", "game"];
const placement = ["place", "Banco", "--on", "Plaza", "--beside", "Camino", "--side", "right", "--gap", "1",
	"--face", "Fuente", "--copy", "Banco Este", "--find-free"];

function gateway(t) {
	const box = sandbox(t);
	const { file, cli, read, write, ok } = box;
	const env = {
		HOME: file("home"), XDG_CONFIG_HOME: file("settings"), XDG_DATA_HOME: file("data"),
		STUDIO_PLACE: file("Scene.rbxlx"), STUDIO_EVENTS: file("events"), STUDIO_QUERY: file("script"),
		STUDIO_TRACE: file("calls"), STUDIO_FAILURE: file("error"),
		STUDIO_LUNE: local("../target/lunarc/bin/lune"), STUDIO_MOCK: local("lunarc.scene-studio.luau"),
	};
	write("studio-mcp", fs.readFileSync(local("lunarc.scene-gateway.cjs")), 0o755);
	ok(["new", "game", "--language", "luau", "--yes"], { env });
	ok(["mcp", "setup", "game", "--mcp", "tuxblox", "--gateway", file("studio-mcp"), "--yes"], { env });
	ok(["scene", "demo", "-o", env.STUDIO_PLACE], { env });
	const invoke = (args, mode = "", status = 0, options = {}) => {
		write("events", "");
		const result = cli(["scene", ...args], { ...options, env: { ...env, ROBLOX_API_KEY: "SECRET-KEY", STUDIO_MODE: mode }, timeout: 30000 });
		assert.equal(result.status, status, result.stderr + result.stdout + (fs.existsSync(file("error")) ? read("error") : ""));
		assert.doesNotMatch(result.stdout + result.stderr, /SECRET-/);
		return result;
	};
	const request = (args, mode, status) => JSON.parse(invoke([...args, ...target, "--json"], mode, status).stdout);
	const events = () => read("events").trim().split("\n").filter(Boolean).map(line => JSON.parse(line));
	const calls = () => JSON.parse(read("calls"));
	return { ...box, invoke, request, events, calls };
}

test("the Studio bridge targets Edit, previews without mutation code, then verifies and records one placement", t => {
	const { request, calls, events, read, ok } = gateway(t);
	const initial = read("Scene.rbxlx");
	const listed = request(["list"], "script");
	assert.equal(listed.source, "studio");
	assert.equal(listed.items.length, 6);
	assert.deepEqual(events(), ["list_roblox_studios", "get_studio_state", "query"]);
	const preview = request([...placement, "--preview", "live.svg"]);
	assert.equal(preview.ok, true);
	assert.equal(preview.applied, false);
	assert.match(preview.confirmation, /^[a-f0-9]{64}$/);
	assert.equal(preview.revision, undefined);
	assert.equal(preview.boxes, undefined);
	assert.match(read("live.svg"), /Banco Este/);
	assert.doesNotMatch(read("script"), /TryBeginRecording|:PivotTo\(|:Clone\(/);
	const offline = JSON.parse(ok(["scene", ...placement, "--input", "Scene.rbxlx", "--json"]));
	assert.deepEqual(preview.after, offline.after);
	assert.notEqual(preview.confirmation, offline.confirmation);
	assert.equal(read("Scene.rbxlx"), initial);
	const applied = request([...placement, "--apply", "--confirm", preview.confirmation], "script");
	assert.equal(applied.ok, true);
	assert.equal(applied.applied, true);
	assert.equal(applied.history, "committed");
	assert.deepEqual(calls(), ["Begin", "PivotTo", "Commit"]);
	assert.deepEqual(events(), ["list_roblox_studios", "get_studio_state", "query", "commit"]);
	assert.notEqual(read("Scene.rbxlx"), initial);
	const copied = request(["list", "--find", "Este"]).items[0];
	assert.equal(copied.path, "Banco Este");
	assert.equal(copied.parts, 4);
	assert(!read("script").includes("Banco Este"));
	assert.equal(request(placement, "", 1).reason, "duplicate");
});

test("a live plan checks the window, Edit mode and schema, and treats instance names as data", t => {
	const { invoke, request, events, read } = gateway(t);
	const initial = read("Scene.rbxlx");
	const bad = (args, mode) => invoke(args, mode, 2).stderr;
	assert.match(bad(["list", "--studio-id", "missing", "--project", "game"]), /ventana|studio/i);
	assert.deepEqual(events(), ["list_roblox_studios"]);
	assert.match(bad(["list", ...target], "play"), /edición/i);
	assert.deepEqual(events(), ["list_roblox_studios", "get_studio_state"]);
	assert.match(bad(["list", ...target], "wrong-schema"), /datamodel_type/i);
	assert(!events().includes("query"));
	for (const mode of ["paused", "run", "outside"]) {
		const inactive = request([...placement, "--preview", "inactive.svg"], mode, 1);
		assert.equal(inactive.reason, "editOnly");
		assert.equal(inactive.confirmation, undefined);
		assert(!events().includes("commit"));
	}
	const blocked = request(placement.slice(0, -1), "", 1);
	assert.equal(blocked.reason, "collision");
	assert.deepEqual(blocked.blockers, ["Farola"]);
	for (const mode of ["untrusted-reply", "wrong-destination"]) {
		assert.match(bad([...placement, ...target], mode), /esperado/i);
		assert(!events().includes("commit"));
	}
	assert.deepEqual(request(["list", "--find", "zzz"]).items, []);
	const name = 'Árbol ]==] " .. error("no") .. " 🪴';
	const preview = request(placement.map(s => s === "Banco Este" ? name : s));
	assert.equal(preview.destination, name);
	assert(!read("script").includes(name));
	assert.equal(read("Scene.rbxlx"), initial);
});

test("a geometry change, missing permission or a failed edit cannot be acknowledged as applied", t => {
	const { request, events, calls, read, invoke } = gateway(t);
	const initial = read("Scene.rbxlx");
	const move = placement.slice(0, -3).concat("--find-free");
	const { confirmation } = request(move);
	const commit = [...move, "--apply", "--confirm", confirmation];
	const readonly = request(move, "no-id");
	assert.equal(readonly.editable, false);
	assert.equal(readonly.confirmation, undefined);
	assert.match(invoke([...commit, ...target], "no-id", 2).stderr, /previsualizar/);
	assert(!events().includes("commit"));
	assert.match(invoke([...placement, "--apply", "--confirm", confirmation, ...target], "", 2).stderr, /cambiado/);
	assert(!events().includes("commit"));
	for (const [mode, reason, log] of [
		["changed", "stale", []],
		["no-history", "history", ["Begin"]],
		["pivot-failure", "cancelled", ["Begin", "PivotTo", "PivotTo", "Cancel"]],
		["failed-commit", "uncertain", ["Begin", "PivotTo", "Commit"]],
	]) {
		const error = request(commit, mode, 1);
		assert.equal(error.reason, reason);
		assert.equal(error.applied, false);
		assert.equal(error.confirmation, undefined);
		assert.deepEqual(calls(), log);
		assert.equal(events().filter(x => x === "commit").length, 1);
	}
	for (const mode of ["disconnect", "misleading"]) {
		assert.match(invoke([...commit, ...target], mode, 2).stderr, /historial antes de repetir/);
		assert.equal(events().filter(x => x === "commit").length, 1);
	}
	assert.equal(read("Scene.rbxlx"), initial);
	const result = request(commit);
	assert.equal(result.applied, true);
	assert.equal(result.destination, "Banco");
	assert.deepEqual(calls(), ["Begin", "PivotTo", "Commit"]);
	const center = request(["list", "--find", "Banco"]).items[0].center;
	assert(center.every((axis, i) => Math.abs(axis - result.after[i]) < 0.0001));
});

test("the agent binds one Studio window, separates preview from editing and consumes each confirmation once", t => {
	const { invoke, request, events, file, read } = gateway(t);
	const initial = read("Scene.rbxlx");
	const base = ["mcp", ...target];
	const authorized = [...base, "--allow-edit"];
	const specs = args => JSON.parse(invoke([...args, "--list"]).stdout);
	assert.equal(specs(base).length, 2);
	assert(specs(base).every(tool => tool.annotations.readOnlyHint && tool.annotations.openWorldHint));
	const editor = specs(authorized).at(-1);
	assert.equal(editor.name, "lunarc_scene_apply");
	assert(editor.annotations.openWorldHint && editor.annotations.destructiveHint && !editor.annotations.readOnlyHint);
	const config = JSON.parse(invoke([...authorized, "--config", "zed"]).stdout).context_servers["lunarc-scene"];
	assert.equal(config.command, fs.realpathSync(launcher));
	assert.deepEqual(config.args, ["scene", "mcp", "--studio-id", "window-1", "--project", file("game"), "--timeout", "30", "--allow-edit"]);
	invoke([...base, "--copies", ".", "--list"], "", 2);
	invoke(["mcp", "--input", "Scene.rbxlx", "--allow-edit", "--list"], "", 2);
	const { confirmation } = request(placement);
	const proposal = { object: "Banco", on: "Plaza", beside: "Camino", side: "right", gap: 1, face: "Fuente", copy: "Banco Este", findFree: true };
	const call = (id, name, args) => ({ jsonrpc: "2.0", id, method: "tools/call", params: { name, arguments: args,
		_meta: { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} },
	} });
	const plan = call(1, "lunarc_place", proposal);
	const apply = call(2, "lunarc_scene_apply", { confirmation });
	const run = (args, requests) => {
		const input = requests.map(obj => JSON.stringify(obj)).join("\n") + "\n";
		const result = invoke(args, "", 0, { input });
		assert(!result.stdout.includes(file()));
		return result.stdout.trim().split("\n").map(row => JSON.parse(row));
	};
	const [preview, denied, invalid] = run(base, [plan, apply, call(3, "lunarc_place", { ...proposal, studio_id: "other" })]);
	assert.equal(preview.result.structuredContent.editable, false);
	assert.equal(preview.result.structuredContent.confirmation, undefined);
	assert.equal(denied.error.code, -32602);
	assert.equal(invalid.error.code, -32602);
	assert.equal(read("Scene.rbxlx"), initial);
	const [proposalReply, applied, rejected] = run(authorized, [plan, apply, { ...apply, id: 4 }]);
	assert.equal(proposalReply.result.structuredContent.confirmation, confirmation);
	assert.equal(applied.result.structuredContent.applied, true);
	assert.equal(applied.result.structuredContent.history, "committed");
	assert.equal(rejected.result.isError, true);
	assert.equal(events().filter(x => x === "commit").length, 1);
	assert.notEqual(read("Scene.rbxlx"), initial);
});

test("the two Blender layers share one Studio recording and a failure in the second move restores both", t => {
	const { request, dir, calls, read } = gateway(t);
	const made = spawnSync(local("../target/lunarc/bin/lune"), ["run", local("lunarc.scene-groups.luau")], { cwd: dir, encoding: "utf8" });
	assert.equal(made.status, 0, made.stderr + made.stdout);
	const source = read("Scene.rbxlx");
	const first = ["place", "Maqueta/Casa", "--on", "Plaza", "--face", "Torre", "--front", "Maqueta/Casa/Puerta"];
	const [visual, physical] = request(["list", "--find", "Casa"]).items;
	assert.equal(visual.pairedWith, physical.path);
	assert.equal(request(first, "", 1).pairedWith, physical.path);
	const move = [...first, "--with", physical.path];
	const preview = request(move);
	assert.equal(preview.parts, 3);
	assert.equal(preview.with, physical.path);
	assert(Math.abs(preview.forward[2] + 1) < 0.001);
	const apply = [...move, "--apply", "--confirm", preview.confirmation];
	const error = request(apply, "second-failure", 1);
	assert.equal(error.reason, "cancelled");
	assert.deepEqual(calls(), ["Begin", "PivotTo", "PivotTo", "PivotTo", "PivotTo", "Cancel"]);
	assert.equal(read("Scene.rbxlx"), source);
	const done = request(apply);
	assert.equal(done.history, "committed");
	assert.deepEqual(calls(), ["Begin", "PivotTo", "PivotTo", "Commit"]);
	const [wall, collider] = request(["list", "--find", "Pared"]).items;
	wall.center.forEach((v, i) => assert(Math.abs(v - collider.center[i]) < 0.001));
});

test("Studio surfaces the same lost contacts and refuses the guarded placement before history", t => {
	const { request, read, events } = gateway(t);
	const args = ["place", "Farol", "--snap", "Farol/Base", "--to", "Farola/Arriba"];
	const initial = read("Scene.rbxlx");
	const warning = request(args);
	assert.equal(warning.contactCount, 1);
	assert.deepEqual(warning.lostContacts, ["Plaza"]);
	assert.equal(warning.applied, false);
	const guarded = request([...args, "--keep-contacts"], "", 1);
	assert.equal(guarded.reason, "lostContacts");
	assert.deepEqual(guarded.lostContacts, ["Plaza"]);
	assert.equal(guarded.confirmation, undefined);
	assert.deepEqual(events(), ["list_roblox_studios", "get_studio_state", "query"]);
	assert.equal(read("Scene.rbxlx"), initial);
});

test("a Studio row is one transaction, rolls back a half-attached row and validates every site", t => {
	const { request, calls, read, invoke } = gateway(t);
	const source = read("Scene.rbxlx");
	const base = ["place", "Banco", "--on", "Plaza", "--from", "Plaza/Inicio", "--to", "Plaza/Fin", "--copy", "Fila", "--face", "Fuente", "--count"];
	const row = [...base, "3"];
	for (const mode of ["untrusted-site", "missing-site", "wrong-site"]) {
		assert.match(invoke([...row, ...target], mode, 2).stderr, /esperado/i);
	}
	const blocked = request([...base, "5"], "", 1);
	assert.equal(blocked.failedIndex, 2);
	assert.equal(blocked.confirmation, undefined);
	assert.deepEqual(calls(), []);
	const preview = request([...row, "--preview", "Bancos.svg"]);
	assert.equal(preview.placements.length, 3);
	assert.match(read("Bancos.svg"), /Fila × 3/);
	const apply = [...row, "--apply", "--confirm", preview.confirmation];
	const fail = request(apply, "second-failure", 1);
	assert.equal(fail.reason, "cancelled");
	assert.deepEqual(calls(), ["Begin", "PivotTo", "PivotTo", "Cancel"]);
	assert.equal(read("Scene.rbxlx"), source);
	const placed = request(apply);
	assert.equal(placed.history, "committed");
	assert.deepEqual(placed.placements, preview.placements);
	assert.deepEqual(calls(), ["Begin", "PivotTo", "PivotTo", "PivotTo", "Commit"]);
	const list = request(["list", "--find", "Fila"]);
	assert.equal(list.items.length, 3);
	for (const [i, item] of list.items.entries()) {
		assert.equal(item.path, "Fila " + (i + 1));
		item.center.forEach((v, j) => assert(Math.abs(v - preview.placements[i].after[j]) < 0.001));
	}
	assert.equal(request(row, "", 1).reason, "duplicate");
	assert.deepEqual(calls(), []);
});
