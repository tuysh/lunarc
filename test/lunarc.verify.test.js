import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("verify checks all Luau places, reports totals, enforces budgets and preserves Studio files", (t) => {
	const { file, read, write, ok, cli } = sandbox(t);
	ok(["new", "world", "--language", "luau", "--template", "multiplace", "--yes"]);
	write("world/lunarc.toml", read("world/lunarc.toml").replace("game.rbxlx", "game.rbxl"));
	write("world/dist/lobby.rbxlx", "original");
	write("world/tests/path with spaces.test.luau", 'print("Hello")');
	const options = { cwd: file("world/src/shared"), timeout: 30000 };
	const args = ["verify", "--json"];
	const result = JSON.parse(ok(args, options));
	assert(result.ok && result.code === 0 && result.durationMs > 0);
	assert.equal(result.skipTests, false);
	assert.deepEqual(result.steps.map((s) => s.kind), [
		"check", "analyze", "analyze", "test", "test", "build", "inspect", "build", "inspect",
	]);
	assert(result.steps.every((s) => s.code === 0 && s.durationMs >= 0));
	assert.match(result.steps[4].output, /Hello/);
	const places = result.steps.filter((s) => s.kind === "inspect");
	assert.deepEqual(places.map((s) => s.target), ["lobby", "game"]);
	assert(places.every((s) => s.summary.scripts === 3 && s.summary.syntaxErrors === 0 && s.summary.sourceBytes > 0));
	const budget = cli([...args, "--max-bytes", "1"], options);
	assert.equal(budget.status, 1, budget.stderr);
	const failure = JSON.parse(budget.stdout);
	assert.equal(failure.ok, false);
	assert.equal(failure.maxBytes, 1);
	assert.equal(failure.steps.at(-1).kind, "inspect");
	assert.equal(failure.steps.at(-1).summary.sourceBytes, places[0].summary.sourceBytes);
	assert.equal(read("world/dist/lobby.rbxlx"), "original");
	assert(!fs.existsSync(file("world/dist/game.rbxl")));
	assert(!fs.readdirSync(file("world")).some((name) => name.startsWith(".lunarc-")));
});

test("verify reports missing tests and stops before packaging on type, syntax or test failures", (t) => {
	const { file, read, write, ok, cli } = sandbox(t);
	ok(["new", "game", "--language", "luau", "--yes"]);
	const args = ["verify", "game", "--json"];
	function failure(expected) {
		const result = cli(args, { timeout: 30000 });
		assert.equal(result.status, expected, result.stderr);
		const data = JSON.parse(result.stdout);
		assert(!data.ok && !data.steps.some((s) => s.kind === "build"));
		assert(!fs.existsSync(file("game/dist")));
		return data;
	}
	const client = "game/src/client/main.client.luau";
	const source = read(client);
	write(client, "if then\n");
	assert.equal(failure(1).steps.at(-1).kind, "check");
	write(client, '--!strict\nlocal name: string = 42\nprint(name)\n');
	const analysis = failure(1).steps.at(-1);
	assert.equal(analysis.kind, "analyze");
	assert.match(analysis.output, /TypeError/);
	write(client, source);
	write("game/tests/bad.test.lua", 'error("break here")');
	const tests = failure(1).steps.filter((s) => s.kind === "test");
	assert.equal(tests.length, 2);
	assert.match(tests[0].output, /break here/);
	assert.equal(tests[1].code, 0);
	fs.renameSync(file("game/tests"), file("game/not-tests"));
	assert.match(failure(2).error, /No hay carpeta tests/);
	const skip = JSON.parse(ok([...args, "--skip-tests"]));
	assert(skip.ok && skip.skipTests && !skip.steps.some((s) => s.kind === "test"));
	assert.match(ok(["verify", "game", "--skip-tests"]), /Verificación correcta · sin pruebas/);
	assert(!fs.existsSync(file("game/dist")));
});

test("verify builds TypeScript once for all places, and never runs tests after a type error", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 to compile TypeScript",
}, (t) => {
	const { file, ok, read, write, cli } = sandbox(t);
	ok(["new", "ts", "--template", "multiplace", "--install", "--yes"], { timeout: 120000 });
	assert.equal(JSON.parse(read("ts/package.json")).scripts.verify, "lunarc verify");
	const args = ["verify", "ts", "--json"];
	const options = { timeout: 30000 };
	const report = JSON.parse(ok(args, options));
	assert.deepEqual(report.steps.map((s) => s.kind), ["check", "compile", "test", "build", "inspect", "build", "inspect"]);
	assert(!fs.existsSync(file("ts/dist")));
	assert(fs.existsSync(file("ts/out/shared/config.luau")));
	write("ts/src/shared/config.ts", "export const projectName: string = 123;\n");
	write("ts/tests/fail.test.luau", 'require("@lune/fs").writeFile("unexpected", "ran")');
	const failed = cli(args, options);
	assert.notEqual(failed.status, 0, failed.stderr);
	const error = JSON.parse(failed.stdout);
	assert.equal(error.steps.length, 1);
	assert.equal(error.steps[0].kind, "check");
	assert.match(error.steps[0].output, /config\.ts/);
	assert(!fs.existsSync(file("ts/unexpected")));
	assert(!fs.existsSync(file("ts/.lunarc-compiler.project.json")));
});
