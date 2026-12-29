import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("the wizard offers a guided first mission without changing the previous choices", (t) => {
	const { file, cli, read, ok } = sandbox(t);
	const input = "Islas del alba\n\n3\nluau\nnone\n";
	const result = cli(["new", "--interactive"], { input });
	assert.equal(result.status, 0, result.stderr);
	assert.match(result.stderr, /Mi primera misión/);
	assert.match(result.stdout, /Salta al puente naranja/);
	assert.match(read("islas-del-alba/README.md"), /distancia de 12/);
	assert.match(read("islas-del-alba/README.md"), /lunarc ui probe Mision\/Progreso/);
	assert.equal(JSON.parse(ok(["list", "--json"], { cwd: file("islas-del-alba") })).places.length, 1);
});

for (const language of ["luau", "typescript"]) {
	test("tutorial " + language + " checks jumps and individual progress in the packaged scripts", {
		skip: language === "typescript" && process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 to install dependencies",
	}, (t) => {
		const { file, ok, cli, read, write } = sandbox(t);
		const lua = language === "luau";
		const extension = lua ? "luau" : "ts";
		const cwd = file("game");
		const config = "game/src/shared/config." + extension;
		const args = ["new", "game", "--template", "tutorial", "--language", language, "--name", 'Islas "Nube" ⛅', "--yes"];
		if (!lua) args.push("--install");
		ok(args, { timeout: 120000 });
		assert.equal(read("game/README.md").includes("--safe-sync --with-types --with-tests"), lua);
		assert.match(read(config), /Islas \\"Nube\\" ⛅/);
		ok(["check"], { cwd });
		if (lua) ok(["analyze"], { cwd });
		const suite = JSON.parse(ok(["test", "--json"], { cwd }));
		assert.equal(suite.passed, 3);
		assert.match(suite.tests.find((item) => item.file.includes("replay")).result.output, /2 medallas/);
		write(config, read(config).replace("gap = 4", "gap = 6"));
		ok(["test"], { cwd });
		ok(["build"], { cwd });
		const packed = JSON.parse(ok(["inspect", "dist/main.rbxlx", "--json"], { cwd }));
		assert(packed.scripts.some((s) => s.className === "LocalScript"));
		assert(packed.scripts.some((s) => s.className === "Script"));
		assert(!packed.scripts.some(s => /timeline|replay/.test(JSON.stringify(s))));
		const contract = JSON.parse(ok(["contract", "--input", "dist/main.rbxlx", "--json"], { cwd }));
		assert.equal(contract.summary.rules, 3);
		assert.equal(contract.summary.sourceBytes, packed.summary.sourceBytes);
		assert.deepEqual(contract.issues, []);
		const lune = path.resolve(import.meta.dirname, "../target/lunarc/bin/lune");
		const fixture = path.join(import.meta.dirname, "lunarc.tutorial.luau");
		const simulation = spawnSync(lune, ["run", fixture], { cwd, encoding: "utf8", timeout: 10000 });
		assert.equal(simulation.status, 0, simulation.stderr + simulation.stdout);
		write(config, read(config).replace("gap = 6", "gap = 12"));
		const failed = cli(["test", "--json", "--filter", "route"], { cwd });
		assert.equal(failed.status, 1, failed.stderr);
		const report = JSON.parse(failed.stdout);
		assert.equal(report.failed, 1);
		assert.match(report.tests[0].result.output, /1 a 8 studs/);
	});
}

test("the tutorial replays the same delayed duplicate award by seed and describes its exact position", (t) => {
	const { ok, file, read, write, cli } = sandbox(t);
	ok(["new", "ronda", "--language", "luau", "--template", "tutorial", "--yes"]);
	const cwd = file("ronda/src/shared");
	const args = ["test", "--json", "--filter", "replay", "--seed", "921"];
	const result = JSON.parse(ok([...args, "--repeat", "3"], { cwd }));
	assert.equal(result.passed, 3);
	assert.equal(result.tests[0].file, "tests/replay.test.luau");
	assert.match(result.tests[0].result.output, /2 medallas · 1 mensaje descartado · 417 ms/);
	assert.match(result.tests[1].result.output, /403 ms/);
	const testFile = "ronda/tests/replay.test.luau";
	const healthy = read(testFile);
	write(testFile, healthy.replace(" and previous ~= 2", ""));
	const reproduce = () => {
		const failure = cli(args, { cwd });
		assert.equal(failure.status, 1, failure.stderr);
		return JSON.parse(failure.stdout).tests[0].result.output;
	};
	const first = reproduce();
	assert.match(first, /Medalla duplicada · Sol · evento 8 · copia 2 · 106 ms · semilla 921/);
	assert.equal(reproduce(), first);
	write(testFile, healthy);
	const recording = "ronda/tests/traces/ronda.json";
	const trace = JSON.parse(read(recording));
	trace.events[4].data.stage = 'require("@lune/fs").writeFile("executed", "bad")';
	write(recording, JSON.stringify(trace));
	ok(args, { cwd }); // This is the old session's message and must never reach the game.
	trace.events[4].delayMs = 0;
	trace.jitterMs = 0;
	write(recording, JSON.stringify(trace));
	assert.match(reproduce(), /Isla desconocida · Río · evento 5/);
	assert(!fs.existsSync(file("ronda/executed")));
});

test("the virtual clock orders ties, isolates copies, and rejects malformed rounds before expanding them", (t) => {
	const { ok, file, write } = sandbox(t);
	ok(["new", "round", "--language", "luau", "--template", "tutorial", "--yes"]);
	write("round/tests/check-clock.test.luau", `
local timeline = require("./support/timeline")
local trace = {
	version = 1,
	events = {
		{ atMs = 0, op = "connect", player = "A" },
		{ atMs = 1, op = "send", player = "A", copies = 2, data = { route = { 3 } } },
		{ atMs = 1, op = "disconnect", player = "A" },
	},
}
local queue = timeline(trace, 4294967295)
assert(#queue == 4 and queue[2].copy == 1 and queue[3].copy == 2)
assert(queue[2].op == "receive" and queue[4].op == "disconnect")
queue[2].data.route[1] = 0
assert(queue[3].data.route[1] == 3 and trace.events[2].data.route[1] == 3)
local function reject(field, value)
	local old = trace.events[2][field]
	trace.events[2][field] = value
	assert(not pcall(timeline, trace, 0), field)
	trace.events[2][field] = old
end
reject("atMs", 2)
reject("copies", 0)
reject("copies", 9)
reject("copies", 1.5)
reject("copies", false)
reject("delayMs", -1)
reject("op", "run")
reject("player", "B")
trace.events[2].delayMs = 7
assert(timeline(trace, 0)[3].op == "drop")
trace.jitterMs = 60001
assert(not pcall(timeline, trace, 0))
`);
	ok(["test", "--filter", "check-clock"], { cwd: file("round") });
});
