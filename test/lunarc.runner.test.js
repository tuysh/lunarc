import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import test from "node:test";

import { eventually, launcher, sandbox } from "./lunarc.fixture.js";

test("test lists without running any code and supports sorting, filtering, isolated failures and JSON", (t) => {
	const { ok, cli, write, file } = sandbox(t);
	ok(["new", "isla", "--language", "luau", "--yes"]);
	const cwd = file("isla/src/server");
	const sideEffect = 'require("@lune/fs").writeFile("executed", "bad")';
	write("isla/tests/deep/errors.test.lua", 'print("hola")\nerror("diagnóstico")');
	write("isla/tests/deep/happy path.test.luau", 'print("éxito")');
	write("isla/tests/helper.luau", sideEffect);
	write("isla/outside.test.luau", sideEffect);
	fs.symlinkSync("../outside.test.luau", file("isla/tests/linked.test.luau"));
	fs.symlinkSync("..", file("isla/tests/cycle"));
	const listed = JSON.parse(ok(["test", "--list", "--json"], { cwd }));
	assert.deepEqual(listed.files, [
		"tests/config.test.luau", "tests/deep/errors.test.lua", "tests/deep/happy path.test.luau",
	]);
	const one = ok(["test", "--filter", "happy path"], { cwd });
	assert.match(one, /éxito/);
	assert.match(one, /Pruebas · 1 correcta · 0 fallidas/);
	assert.match(cli(["test", "--filter", "errors"], { cwd }).stdout, /Pruebas · 0 correctas · 1 fallida\s*$/);
	const all = cli(["test", "--json"], { cwd });
	assert.equal(all.status, 1, all.stderr);
	const report = JSON.parse(all.stdout);
	assert.equal(report.ok, false);
	assert.equal(report.passed, 2);
	assert.equal(report.failed, 1);
	assert.equal(report.tests[1].ok, false);
	assert.match(report.tests[1].result.output, /diagnóstico/);
	assert.match(report.tests[2].result.output, /éxito/);
	assert(!fs.existsSync(file("isla/executed")));
	assert.match(cli(["test", "--filter", "missing"], { cwd }).stderr, /No se encontraron pruebas/);
});

test("test enforces per-file timeouts, limits JSON logs and continues to later files", (t) => {
	const { ok, cli, write, file } = sandbox(t);
	ok(["new", "game", "--language", "luau", "--yes"]);
	const cwd = file("game");
	write("game/tests/blocked.test.luau", 'require("@lune/task").wait(60)');
	write("game/tests/log.test.luau", 'print(string.rep("x", 128 * 1024))');
	const result = cli(["test", "--timeout", "1", "--json"], { cwd, timeout: 6000 });
	assert.equal(result.status, 1, result.stderr);
	const report = JSON.parse(result.stdout);
	assert.equal(report.failed, 1);
	assert.equal(report.passed, 2);
	assert.equal(report.tests[0].result.code, 124);
	assert(report.tests[2].result.output.length < 66000);
	assert.match(report.tests[2].result.output, /\[\.\.\.\]$/);
});

const linux = { skip: process.platform !== "linux" };
const longTest = 'require("@lune/process").exec("/bin/sh", { "-c", "echo $$ > helper.pid; exec /bin/sleep 10" })';
function assertReaped(pid) {
	assert.match(pid, /^[1-9]\d*$/);
	assert(!fs.existsSync("/proc/" + pid), "Helper process survived its test file · " + pid);
}

test("test and verify both reap Lune helpers on timeout and preserve the test status", linux, (t) => {
	const { ok, file, read, write, cli } = sandbox(t);
	ok(["new", "game", "--language", "luau", "--yes"]);
	const cwd = file("game");
	write("game/tests/aux.test.luau", longTest);
	for (const action of ["test", "verify"]) {
		const result = cli([action, "--timeout", "1", "--json"], { cwd, timeout: 30000 });
		assert.equal(result.status, 1, result.stderr + result.stdout);
		const report = JSON.parse(result.stdout);
		const files = action === "test" ? report.tests.map(t => t.result) : report.steps.filter(s => s.kind === "test");
		assert.deepEqual(files.map(f => f.code), [124, 0]);
		assertReaped(read("game/helper.pid").trim());
		fs.unlinkSync(file("game/helper.pid"));
	}
});

test("interrupting a running watch test reaps only that test's process group", linux, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	ok(["new", "game", "--language", "luau", "--yes"]);
	write("game/tests/aux.test.luau", longTest);
	const sibling = spawn("/bin/sleep", ["30"]);
	const stopped = once(sibling, "exit");
	const watch = spawn(launcher, ["test", "--watch", "--timeout", "0"], { cwd: file("game") });
	const ended = once(watch, "exit");
	try {
		await eventually(() => fs.existsSync(file("game/helper.pid")) && read("game/helper.pid").trim(),
			() => "Lune did not start its subprocess");
		const pid = read("game/helper.pid").trim();
		watch.kill("SIGINT");
		assert.equal((await ended)[0], 130);
		assertReaped(pid);
		assert.equal(sibling.exitCode, null);
		assert.equal(sibling.signalCode, null);
	} finally {
		if (watch.exitCode === null) watch.kill("SIGINT");
		sibling.kill();
		await Promise.all([ended, stopped]);
	}
});

test("successful files also close background helpers before the next test", linux, (t) => {
	const { ok, file, read, write } = sandbox(t);
	ok(["new", "game", "--language", "luau", "--yes"]);
	write("game/tests/aux.test.luau",
		'require("@lune/process").exec("/bin/sh", { "-c", "/bin/sleep 10 </dev/null >/dev/null 2>&1 & echo $! > helper.pid" })');
	const report = JSON.parse(ok(["test", "--json"], { cwd: file("game") }));
	assert.equal(report.passed, 2);
	assertReaped(read("game/helper.pid").trim());
});

test("test does not start tests when TypeScript compilation fails, skips the compiler only on request", (t) => {
	const { file, ok, write, cli } = sandbox(t);
	ok(["new", "game", "--yes"]);
	const cwd = file("game");
	const env = { LUNARC_BIN: file("compiler") };
	write("compiler", '#!/bin/sh\necho "compiler failed" >&2\ntouch ran-compiler\nexit 9\n', 0o755);
	write("game/tests/on demand.test.luau", 'require("@lune/fs").writeFile("executed", "ok")');
	ok(["test", "--list"], { cwd, env });
	assert(!fs.existsSync(file("game/ran-compiler")));
	const result = cli(["test", "--json"], { cwd, env });
	assert.equal(result.status, 9);
	const report = JSON.parse(result.stdout);
	assert.equal(report.ok, false);
	assert.deepEqual(report.tests, []);
	assert.match(report.compiler.output, /compiler failed/);
	assert(!fs.existsSync(file("game/executed")));
	assert(!fs.existsSync(file("game/.lunarc-compiler.project.json")));
	ok(["test", "--filter", "on demand", "--no-compile"], { cwd, env });
	assert(fs.existsSync(file("game/executed")));
});

test("test refuses a linked tests root and explains how to add tests to an imported game", (t) => {
	const { ok, cli, write, file } = sandbox(t);
	write("old/src/config.luau", "return {}");
	ok(["init", "old", "--language", "luau", "--yes"]);
	assert.match(cli(["test", "old"]).stderr, /Crea tests/);
	write("external/script.test.luau", "error('external')");
	fs.symlinkSync("../external", file("old/tests"));
	assert.match(cli(["test", "old"]).stderr, /enlaces/);
});

test("test replays a failing seed with the same random sequence and stops early on request", (t) => {
	const { cli, ok, write, file } = sandbox(t);
	ok(["new", "course", "--template", "tutorial", "--language", "luau", "--yes"]);
	const cwd = file("course");
	const body = [
		'local seed = tonumber(require("@lune/process").env.LUNARC_SEED)',
		'math.randomseed(seed)',
		'print(seed, math.random(), math.random())',
		'assert(seed ~= 922, "duplicate reward")',
	].join("\n");
	write("course/tests/reward.test.luau", body);
	const args = ["test", "--filter", "reward", "--seed", "921", "--repeat", "3"];
	const plan = JSON.parse(ok([...args, "--list", "--json"], { cwd }));
	assert.deepEqual(plan, { files: ["tests/reward.test.luau"], repeat: 3, seed: 921 });
	const execution = cli([...args, "--json"], { cwd });
	assert.equal(execution.status, 1, execution.stderr);
	const report = JSON.parse(execution.stdout);
	assert.equal(report.stoppedEarly, false);
	assert.equal(report.failed, 1);
	assert.equal(report.passed, 2);
	assert.deepEqual(report.tests.map((r) => [r.seed, r.iteration, r.ok]), [[921, 1, true], [922, 2, false], [923, 3, true]]);
	const replay = cli(["test", "--filter", "reward", "--seed", "922", "--json"], { cwd });
	assert.equal(replay.status, 1);
	assert.equal(JSON.parse(replay.stdout).tests[0].result.output, report.tests[1].result.output);
	const stop = JSON.parse(cli([...args, "--fail-fast", "--json"], { cwd }).stdout);
	assert(stop.stoppedEarly);
	assert.equal(stop.tests.length, 2);
	assert.match(cli([...args, "--fail-fast"], { cwd }).stderr, /lunarc test --seed 922/);
	const consecutive = JSON.parse(ok(["test", "--repeat", "2", "--filter", "route", "--json"], { cwd }));
	assert.deepEqual(consecutive.tests.map((r) => r.seed), [1, 2]);
});

test("test validates repeat counts before compiling and supports the full unsigned seed range", (t) => {
	const { ok, cli, file } = sandbox(t);
	ok(["new", "game", "--language", "luau", "--yes"]);
	const cwd = file("game");
	for (const seed of ["0", "4294967295"]) {
		const result = JSON.parse(ok(["test", "--seed", seed, "--json"], { cwd }));
		assert.equal(result.tests[0].seed, Number(seed));
	}
	for (const args of [["--repeat", "0"], ["--seed", "-1"], ["--seed", "4294967295", "--repeat", "2"]]) {
		assert.notEqual(cli(["test", ...args], { cwd }).status, 0);
	}
});
