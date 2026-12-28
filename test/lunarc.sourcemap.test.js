import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import test from "node:test";
import { setTimeout as delay } from "node:timers/promises";

import { launcher, sandbox } from "./lunarc.fixture.js";

test("sourcemap emits a portable Rojo tree without temporary paths and protects linked output directories", (t) => {
	const { cli, file, ok, read, write } = sandbox(t);
	ok(["new", "islas", "--language", "luau", "--template", "multiplace", "--yes"]);
	const cwd = file("islas");
	assert.match(cli(["sourcemap"], { cwd }).stderr, /--place/);
	const stdout = ok(["sourcemap", "--place", "lobby"], { cwd });
	assert(!stdout.includes(cwd) && !stdout.includes(".lunarc-"));
	assert(!fs.existsSync(file("islas/.lunarc")));
	const tree = JSON.parse(stdout);
	assert.equal(tree.name, "islas-lobby");
	assert.equal(tree.className, "DataModel");
	assert.deepEqual(tree.filePaths, ["lunarc.toml"]);
	assert(stdout.includes("src/lobby/client/main.client.luau"));
	assert(!stdout.includes("src/game/"));
	write("outside/sourcemap.json", "keep me");
	fs.symlinkSync(file("outside"), file("islas/.lunarc"));
	assert.match(cli(["sourcemap", "--write", "--place", "lobby"], { cwd }).stderr, /enlace/);
	fs.unlinkSync(file("islas/.lunarc"));
	fs.mkdirSync(file("islas/.lunarc"));
	fs.symlinkSync(file("outside/sourcemap.json"), file("islas/.lunarc/sourcemap.json"));
	assert.match(cli(["sourcemap", "--write", "--place", "lobby"], { cwd }).stderr, /enlace/);
	assert.equal(read("outside/sourcemap.json"), "keep me");
	assert.deepEqual(fs.readdirSync(cwd).filter((p) => p.startsWith(".lunarc-")), []);
});

test("why uses the actual mount tree for shared and private sources and maps instances back to files", (t) => {
	const { file, cli, ok, write } = sandbox(t);
	ok(["new", "islas", "--language", "luau", "--template", "multiplace", "--yes"]);
	const cwd = file("islas/src/shared");
	const mounts = (...args) => JSON.parse(ok(["why", ...args, "--json"], { cwd })).mounts;
	const shared = mounts("config.luau");
	assert.deepEqual(shared.map((m) => m.place), ["lobby", "game"]);
	assert.deepEqual(shared[0].path, ["ReplicatedStorage", "Shared", "config"]);
	assert.deepEqual(mounts("--instance", "game/ReplicatedStorage/Shared/config"), shared);
	const privateScript = mounts("../lobby/server/main.server.luau");
	assert.equal(privateScript.length, 1);
	assert.equal(privateScript[0].place, "lobby");
	assert.equal(privateScript[0].className, "Script");
	write("islas/src/shared/índice.v2.luau", "return 4");
	assert.deepEqual(mounts("--instance", "ReplicatedStorage/Shared/índice.v2", "--place", "game")[0].files,
		["src/shared/índice.v2.luau"]);
	const unused = cli(["why", "--project", "islas", "tests/config.test.luau", "--json"]);
	assert.equal(unused.status, 1);
	assert.deepEqual(JSON.parse(unused.stdout).mounts, []);
});

test("nested project paths are rebased to the game root for Luau Language Server", (t) => {
	const { file, ok, write } = sandbox(t);
	write("lunarc.toml", '[project]\nlanguage="luau"\n[rojo.main]\nproject="maps/main.project.json"\n');
	write("maps/main.project.json", JSON.stringify({
		name: "bosque", tree: { $className: "DataModel", ServerScriptService: { $path: "../src" } },
	}));
	write("src/entry.server.luau", 'print("ok")');
	const result = ok(["sourcemap"]);
	assert(result.includes("src/entry.server.luau"));
	assert(!result.includes("../"));
	assert(!result.includes(file("src")));
	assert.deepEqual(JSON.parse(result).filePaths, ["maps/main.project.json"]);
	ok(["analyze"], { timeout: 30000 });
});

test("Luau analysis uses each place's own DataModel, infers the shared module type and skips unmounted tests", (t) => {
	const { file, ok, cli, write, read } = sandbox(t);
	ok(["new", "islas", "--language", "luau", "--template", "multiplace", "--yes"]);
	const opts = { cwd: file("islas"), timeout: 30000 };
	write("islas/tests/not-mounted.test.luau", "local = 9");
	ok(["analyze"], opts);
	const game = "islas/src/game/client/main.client.luau";
	write(game, read(game) + "local _bad: number = config.projectName\n");
	ok(["check"], opts);
	ok(["analyze", "--place", "lobby"], opts);
	const failure = cli(["analyze", "--place", "game"], opts);
	assert.equal(failure.status, 1, failure.stderr);
	assert.match(failure.stderr, /main.client.luau.*TypeError:.*number.*string/);
	assert(!failure.stderr.includes("not-mounted"));
	assert.deepEqual(fs.readdirSync(opts.cwd).filter((p) => p.startsWith(".lunarc")), []);
	const missing = cli(["analyze"], { ...opts, env: { LUNARC_LUAU_TYPES: file("missing") } });
	assert.match(missing.stderr, /definiciones/);
});

test("sourcemap --watch --write updates atomically and closes its child when interrupted", { timeout: 18000 }, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	ok(["new", "isla", "--language", "luau", "--yes"]);
	const cwd = file("isla");
	const proc = spawn(launcher, ["sourcemap", "--watch", "--write"], { cwd, stdio: ["ignore", "pipe", "pipe"] });
	const exit = once(proc, "exit");
	let log = "";
	proc.stderr.on("data", (c) => { log += c; });
	const wait = async (value) => {
		const until = Date.now() + 6000;
		while (Date.now() < until && proc.exitCode === null) {
			if (fs.existsSync(file("isla/.lunarc/sourcemap.json"))) {
				const content = read("isla/.lunarc/sourcemap.json");
				assert.equal(JSON.parse(content).className, "DataModel");
				if (content.includes(value)) return;
			}
			await delay(40);
		}
		assert.fail(log);
	};
	try {
		await wait("src/shared/config.luau");
		write("isla/src/shared/added.luau", "return 3");
		await wait("src/shared/added.luau");
	} finally {
		if (proc.exitCode === null) proc.kill("SIGINT");
		assert.equal((await exit)[0], 130, log);
	}
	assert.deepEqual(fs.readdirSync(cwd).filter((p) => p.startsWith(".lunarc-")), []);
	assert.deepEqual(fs.readdirSync(file("isla/.lunarc")), ["sourcemap.json"]);
});
