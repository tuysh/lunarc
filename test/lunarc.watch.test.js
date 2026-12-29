import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import test from "node:test";
import { setTimeout as delay } from "node:timers/promises";

import { eventually, launcher, sandbox } from "./lunarc.fixture.js";

async function watching(cwd, args, run, env = {}) {
	const child = spawn(launcher, ["test", "--watch", "--json", ...args], {
		cwd, env: { ...process.env, ...env }, stdio: ["ignore", "pipe", "pipe"],
	});
	const ended = once(child, "exit");
	let stdout = "";
	let stderr = "";
	let count = 0;
	child.stdout.setEncoding("utf8").on("data", text => { stdout += text; });
	child.stderr.setEncoding("utf8").on("data", text => { stderr += text; });
	const reason = () => "watch ended or didn't rerun\n" + stderr + stdout;
	async function next() {
		await eventually(() => stdout.split("\n").length > count + 1 || child.exitCode !== null, reason);
		assert.equal(child.exitCode, null, reason());
		return JSON.parse(stdout.split("\n")[count++]);
	}
	async function quiet() {
		await delay(500);
		assert.equal(child.exitCode, null, reason());
		assert.equal(stdout.split("\n").length, count + 1, reason());
	}
	try {
		await run(next, quiet);
	} finally {
		child.kill("SIGINT");
		const fallback = setTimeout(() => child.kill("SIGKILL"), 4000);
		const [code] = await ended;
		clearTimeout(fallback);
		assert.equal(code, 130, reason());
	}
}

test("watch reruns the selected seeds on JSON edits, restores renamed roots and recovers after a bad manifest", async (t) => {
	const { file, read, write, ok, cli } = sandbox(t);
	ok(["new", "game", "--template", "tutorial", "--language", "luau", "--yes"]);
	const cwd = file("game/src/shared");
	const conflict = cli(["test", "--list", "--watch"], { cwd, timeout: 2000 });
	assert.equal(conflict.status, 2, conflict.stderr);
	assert.match(conflict.stderr, /--watch.*--list|--list.*--watch/);
	await watching(cwd, ["--filter", "replay", "--seed", "921", "--repeat", "2", "--fail-fast"], async (next, quiet) => {
		assert.deepEqual((await next()).tests.map(test => test.seed), [921, 922]);
		const recording = "game/tests/traces/ronda.json";
		const original = read(recording);
		write(recording, original.replace('"copies": 3', '"copies": 99'));
		const failed = await next();
		assert.equal(failed.failed, 1);
		assert(failed.stoppedEarly);
		assert.match(failed.tests[0].result.output, /evento 8.copies/);
		write("game/rename-me", original);
		fs.renameSync(file("game/rename-me"), file(recording));
		assert.equal((await next()).passed, 2);
		const manifest = read("game/lunarc.toml");
		write("game/lunarc.toml", "invalid");
		assert.match((await next()).error, /TOML|expected|parse/i);
		write("game/lunarc.toml", manifest);
		assert((await next()).ok);
		fs.renameSync(file("game/tests"), file("game/moved"));
		assert.match((await next()).error, /No hay carpeta tests/);
		fs.renameSync(file("game/moved"), file("game/tests"));
		assert((await next()).ok);
		const script = "game/src/shared/config.luau";
		const source = read(script);
		write(script, "if then");
		assert(!(await next()).ok);
		write(script, source);
		assert((await next()).ok);
		write("game/dist/ignored.rbxlx", "unused");
		write("game/.lunarc/sourcemap.json", "{}");
		await quiet();
	});
});

test("watch starts before the first test exists and coalesces rapid edits during a slow run", async (t) => {
	const { file, ok, write } = sandbox(t);
	ok(["new", "game", "--language", "luau", "--yes"]);
	const cwd = file("game");
	await watching(cwd, ["--filter", "slow"], async (next, quiet) => {
		assert.match((await next()).error, /No se encontraron pruebas/);
		write("game/tests/slow.test.luau", [
			'local fs = require("@lune/fs")',
			'local value = fs.readFile("src/input.txt")',
			'fs.writeFile("running", value)',
			'require("@lune/task").wait(0.45)',
			'print(value)',
		].join("\n"));
		write("game/src/input.txt", "original");
		await eventually(() => fs.existsSync(file("game/running")), () => "test did not start");
		for (let i = 0; i <= 40; i++) write("game/src/input.txt", "revision " + i);
		assert.match((await next()).tests[0].result.output, /original/);
		assert.match((await next()).tests[0].result.output, /revision 40/);
		await quiet();
	});
});

test("watch compiles TypeScript once per batch, survives a failed build and follows out with --no-compile", async (t) => {
	const { file, ok, write, read } = sandbox(t);
	ok(["new", "game", "--language", "typescript", "--yes"]);
	const cwd = file("game");
	const env = { LUNARC_BIN: file("compiler") };
	write("compiler", [
		"#!/bin/sh", "set -eu", "echo ran >> calls",
		"if grep -q broken src/shared/config.ts; then echo broken; exit 17; fi",
		"mkdir -p out/shared",
		`echo 'return { projectName = "valid" }' > out/shared/config.luau`,
	].join("\n"), 0o755);
	const input = "game/src/shared/config.ts";
	const original = read(input);
	await watching(cwd, ["--repeat", "2"], async (next, quiet) => {
		assert.equal((await next()).passed, 2);
		await quiet();
		write(input, "broken");
		const failure = await next();
		assert.equal(failure.compiler.code, 17);
		assert.equal(failure.tests.length, 0);
		write(input, original);
		assert.equal((await next()).passed, 2);
		await quiet();
		assert.equal(read("game/calls"), "ran\nran\nran\n");
		assert(!fs.existsSync(file("game/.lunarc-compiler.project.json")));
	}, env);
	fs.renameSync(file("game/out"), file("game/old"));
	await watching(cwd, ["--no-compile"], async (next, quiet) => {
		assert.equal((await next()).failed, 1);
		write(input, "broken");
		await quiet();
		fs.renameSync(file("game/old"), file("game/out"));
		assert.equal((await next()).passed, 1);
		write("game/out/shared/config.luau", "return {}");
		assert.equal((await next()).failed, 1);
		assert.equal(read("game/calls"), "ran\nran\nran\n");
	}, env);
});
