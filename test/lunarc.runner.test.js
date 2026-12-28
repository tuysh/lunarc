import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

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
	assert.match(ok(["test", "--filter", "happy path"], { cwd }), /éxito/);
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
