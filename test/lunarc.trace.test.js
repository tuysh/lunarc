import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("trace follows runtime clones and shared modules without returning console messages", (t) => {
	const { file, ok, cli } = sandbox(t);
	ok(["new", "world", "--language", "luau", "--template", "multiplace", "--yes"]);
	const cwd = file("world/src/lobby/client");
	const input = [
		"19:31:02.310  Stack Begin",
		"19:31:02.311  Script 'Players.Privada.PlayerScripts.Lobby.main', Line 4 - function play - Client",
		"ReplicatedStorage.Shared.config:2: mensaje privado",
		"Script 'ServerScriptService.Lobby.main', Línea 6 - Studio",
		"Stack End",
	].join("\n");
	const text = ok(["trace", "--json"], { cwd, input });
	assert.doesNotMatch(text, /Privada|privado|function play/);
	const { frames, ok: found } = JSON.parse(text);
	assert(found);
	assert.deepEqual(frames.map((f) => f.row), [2, 3, 4]);
	assert(frames[0].fromPlayer);
	assert.deepEqual(frames[0].matches.map((m) => m.source), [
		{ file: "src/lobby/client/main.client.luau", line: 4, column: null },
	]);
	assert.deepEqual(frames[1].matches.map((m) => m.place), ["lobby", "game"]);
	assert.equal(frames[2].matches[0].source.file, "src/lobby/server/main.server.luau");
	const single = ok(["trace", "game/ReplicatedStorage/Shared/config:2:7", "--project", "world", "--place", "game"]);
	assert.match(single, /game · src\/shared\/config\.luau:2:7/);
	assert.doesNotMatch(single, /lobby/);
	const unknown = cli(["trace", "--json"], { cwd, input: input + "\nWorkspace.Unknown:7" });
	assert.equal(unknown.status, 1, unknown.stderr);
	assert.deepEqual(JSON.parse(unknown.stdout).frames.at(-1).matches, []);
	assert.equal(cli(["trace", "not an error"], { cwd }).status, 2);
	assert.equal(cli(["trace", "ServerScriptService.Main.main:2", "--place", "wrong"], { cwd }).status, 2);
});

test("dotted names return every candidate, a slash path disambiguates, and out-of-range lines are marked", (t) => {
	const { file, ok, write } = sandbox(t);
	ok(["new", "world", "--language", "luau", "--yes"]);
	write("world/src/shared/a.b.luau", "return 1\n");
	write("world/src/shared/a/b.luau", "return 2\n");
	const matches = (name) => JSON.parse(ok(["trace", name, "--json"], { cwd: file("world") })).frames[0].matches;
	const ambiguous = matches("ReplicatedStorage.Shared.a.b:1");
	assert.deepEqual(ambiguous.map((m) => m.source.file).sort(), ["src/shared/a.b.luau", "src/shared/a/b.luau"]);
	assert.equal(matches("ReplicatedStorage/Shared/a.b:1").length, 1);
	assert.equal(matches("ReplicatedStorage/Shared/a/b:1")[0].source.file, "src/shared/a/b.luau");
	assert.equal(matches("ReplicatedStorage/Shared/a/b:100")[0].reason, "missingLine");
});

test("trace decodes only local, current V3 sources on the exact generated line without recompiling", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 to compile TypeScript",
}, (t) => {
	const { file, ok, write, read } = sandbox(t);
	ok(["new", "ts", "--template", "tutorial", "--install", "--yes"], { timeout: 120000 });
	ok(["build", "ts"]);
	const source = "ts/src/server/main.server.ts";
	const luau = "ts/out/server/main.server.luau";
	const map = luau + ".map";
	const raw = JSON.parse(read(map));
	const original = read(source);
	const output = read(luau);
	const findLine = (text) => text.split("\n").findIndex((line) => line.includes("part.Anchored = true")) + 1;
	const line = findLine(output);
	assert(line > 0 && findLine(original) > 0);
	const options = { cwd: file("ts"), env: { LUNARC_BIN: file("does-not-exist") } };
	function locate(at = line) {
		const data = ok(["trace", "ServerScriptService.Main.main:" + at, "--json"], options);
		assert.doesNotMatch(data, /part.Anchored|sourcesContent|personal-info/);
		return JSON.parse(data).frames[0].matches[0];
	}
	const match = locate();
	const recorded = () => JSON.parse(ok(["logs", "--file", "-", "--json", "--level", "error"], {
		...options,
		input: '[FLog::Error] Error: [string "ServerScriptService.Main.main"]:' + line + ': fallo',
	})).events[0].matches[0];
	assert.deepEqual(recorded(), match);
	assert.equal(match.generated.file, "out/server/main.server.luau");
	assert.deepEqual(match.source, { file: "src/server/main.server.ts", line: findLine(original), column: 2 });
	assert.equal(match.reason, null);
	assert.equal(locate(1).reason, "unmapped");
	write(source, "// personal-info\n" + original);
	assert.equal(recorded().reason, "stale");
	assert.equal(locate().reason, "stale");
	assert.equal(locate().source, null);
	write(source, original);
	write("private.ts", "personal-info");
	write(map, JSON.stringify({ ...raw, sources: ["../../../private.ts"] }));
	assert.equal(locate().reason, "missingSource");
	write(map, JSON.stringify({ ...raw, mappings: "!" }));
	assert.equal(locate().reason, "invalidMap");
	write(map, "{}");
	assert.equal(locate().reason, "invalidMap");
	fs.unlinkSync(file(map));
	assert.equal(locate().reason, "missingMap");
	assert.equal(read(luau), output);
	assert(!fs.existsSync(file(map)));
	assert.doesNotMatch(read("ts/dist/main.rbxlx"), /sourcesContent|main\.server\.luau\.map/);
});
