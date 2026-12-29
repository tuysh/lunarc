import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import net from "node:net";
import test from "node:test";
import { setTimeout as delay } from "node:timers/promises";

import { launcher, sandbox } from "./lunarc.fixture.js";

test("the wizard offers native Luau without calling npm or Sloptor and packages distinct places", (t) => {
	const { cli, ok, file, read, write } = sandbox(t);
	const env = { LUNARC_BIN: file("missing"), PATH: file("bin") + ":" + process.env.PATH };
	write("bin/npm", "#!/bin/sh\ntouch ran-npm\nexit 1\n", 0o755);
	const name = 'Dos "mundos" 🪐';
	const result = cli(["new", "los dos", "--interactive"], { env, input: name + "\n2\nluau\nnone\n" });
	assert.equal(result.status, 0, result.stderr);
	assert.match(result.stderr, /lenguaje/);
	assert.doesNotMatch(result.stderr, /Instalar las dependencias/);
	assert.doesNotMatch(result.stdout + read("los dos/README.md"), /npm install/);
	const opts = { cwd: file("los dos"), env };
	assert.match(read("los dos/src/shared/config.luau"), /projectName/);
	const doctor = JSON.parse(ok(["doctor", "--json"], opts));
	assert(doctor.ok);
	assert(!doctor.checks.some(({ id }) => ["node", "npm", "packages", "sloptor"].includes(id)));
	const check = JSON.parse(ok(["check", "--json"], opts));
	assert(check.ok);
	assert.equal(check.files, 5);
	assert.deepEqual(check.diagnostics, []);
	ok(["build"], opts);
	for (const alias of ["game", "lobby"]) {
		const path = "dist/" + alias + ".rbxlx";
		const xml = read("los dos", path);
		assert(xml.includes("Servidor de " + alias));
		assert(!xml.includes("Servidor de " + (alias === "lobby" ? "game" : "lobby")));
		assert(!xml.includes("rbxts_include"));
		assert.match(xml, /class="LocalScript"/);
		assert.match(xml, /class="ModuleScript"/);
		assert.match(xml, /class="Script"/);
		ok(["compare", path, path], opts);
	}
	for (const path of ["ran-npm", "node_modules", "package.json", "tsconfig.json", "out", "include"]) {
		assert(!fs.existsSync(file("los dos", path)));
	}
});

test("native builds check syntax without evaluating sources and keep the previous place on failure", (t) => {
	const { ok, cli, file, read, write } = sandbox(t);
	const cwd = file("game");
	ok(["new", "game", "--language", "luau", "--yes"]);
	write("game/src/shared/side effect.luau", 'require("@lune/fs").writeFile("executed", "bad")\nreturn {}\n');
	ok(["build"], { cwd });
	const before = read("game/dist/main.rbxlx");
	write("game/src/shared/another.lua", "local x = 1\nlocal = 9\n");
	write("game/src/shared/bad.luau", "if true then\n");
	write("game/src/shared/api.d.luau", "declare thing: number\n");
	const failing = cli(["check", "--json"], { cwd });
	assert.equal(failing.status, 1, failing.stderr);
	const report = JSON.parse(failing.stdout);
	assert.equal(report.ok, false);
	assert.deepEqual(report.diagnostics.map((d) => d.file), ["src/shared/another.lua", "src/shared/bad.luau"]);
	assert.equal(report.diagnostics[0].line, 2);
	assert.equal(report.diagnostics[0].code, "LuauSyntax");
	assert.equal(cli(["build"], { cwd }).status, 1);
	assert.equal(read("game/dist/main.rbxlx"), before);
	assert(!fs.existsSync(file("game/executed")));
	assert.deepEqual(fs.readdirSync(cwd).filter((s) => s.startsWith(".lunarc")), []);
});

test("native imports keep every Rojo project, even default, and validate incompatible options", (t) => {
	const { write, read, file, ok, cli } = sandbox(t);
	const game = JSON.stringify({ name: "game", tree: { $className: "DataModel", ReplicatedStorage: { $path: "lib" } } });
	write("old/lib/util.luau", "return 1");
	for (const alias of ["default", "other"]) write("old/" + alias + ".project.json", game);
	ok(["init", "old", "--language", "luau", "--yes"]);
	assert.equal(read("old/default.project.json"), game);
	assert.equal(JSON.parse(ok(["list", "old", "--json"])).places.length, 2);
	ok(["build", "old"]);
	assert(fs.existsSync(file("old/default.rbxlx")));
	assert(fs.existsSync(file("old/other.rbxlx")));
	for (const args of [["--install"], ["--profile", "performance"]]) {
		assert.notEqual(cli(["new", "invalid", "--language", "luau", ...args]).status, 0);
		assert(!fs.existsSync(file("invalid")));
	}
	write("old/lunarc.toml", '[project]\nlanguage = "luau"\noutput = "out"\n');
	assert.match(cli(["check", "old"]).stderr, /project.output/);
	write("old/lunarc.toml", '[project]\nlanguage = "luau"\nsource = "linked"\n');
	fs.symlinkSync("..", file("old/linked"));
	assert.match(cli(["check", "old"]).stderr, /enlaces/);
});

test("import without Rojo recognizes conventional Luau folders and keeps private sources on the server", (t) => {
	const { write, ok, read } = sandbox(t);
	write("classic/src/server/private.server.luau", 'print("secret")');
	write("classic/src/client/start.client.luau", 'print("client")');
	write("classic/src/shared/util.luau", "return {}");
	ok(["init", "classic", "--language", "luau", "--yes"]);
	const manifest = read("classic/lunarc.toml");
	assert.match(manifest, /"ServerScriptService.Main" = "server"/);
	assert.match(manifest, /"ReplicatedStorage.Shared" = "shared"/);
	assert.match(manifest, /"StarterPlayer.StarterPlayerScripts.Main" = "client"/);
	ok(["build", "classic"]);
	write("other/src/private.luau", "return {}");
	ok(["init", "other", "--language", "luau", "--yes"]);
	assert.match(read("other/lunarc.toml"), /"ServerStorage.Source" = "\."/);
	assert.doesNotMatch(read("other/lunarc.toml"), /ReplicatedStorage/);
	ok(["build", "other"]);
});

test("native check --watch emits JSON events for edits, new directories, atomic saves and deletions", { timeout: 22000 }, async (t) => {
	const { file, ok, write } = sandbox(t);
	ok(["new", "game", "--language", "luau", "--yes"]);
	const proc = spawn(launcher, ["check", "--watch", "--json"], { cwd: file("game"), stdio: ["ignore", "pipe", "pipe"] });
	const exited = once(proc, "exit");
	let events = "";
	let errors = "";
	proc.stdout.on("data", (chunk) => { events += chunk; });
	proc.stderr.on("data", (chunk) => { errors += chunk; });
	const wait = async (condition) => {
		const deadline = Date.now() + 4500;
		while (Date.now() < deadline && proc.exitCode === null) {
			const lines = events.split("\n").slice(0, -1).map((s) => JSON.parse(s));
			if (condition(lines)) return;
			await delay(40);
		}
		assert.fail(errors + events);
	};
	try {
		await wait((lines) => lines.some((e) => e.event === "watching" && e.files === 3));
		write("game/src/deep/new/file.luau", "local = 1");
		await wait((lines) => lines.some((e) => e.event === "buildEnd" && !e.ok && e.files === 4));
		write("game/replacement", 'return "fixed"');
		fs.renameSync(file("game/replacement"), file("game/src/deep/new/file.luau"));
		await wait((lines) => lines.some((e) => e.event === "buildEnd" && e.ok && e.files === 4));
		fs.rmSync(file("game/src/deep"), { recursive: true });
		await wait((lines) => lines.filter((e) => e.event === "buildEnd" && e.ok && e.files === 3).length >= 2);
	} finally {
		if (proc.exitCode === null) proc.kill("SIGINT");
		assert.equal((await exited)[0], 130, errors + events);
	}
});

test("native watch reports a missing source tree and follows replacements of its parent", { timeout: 25000 }, async (t) => {
	const { file, write, read, ok } = sandbox(t);
	ok(["new", "isla", "--language", "luau", "--yes"]);
	fs.mkdirSync(file("isla/code"));
	fs.renameSync(file("isla/src"), file("isla/code/src"));
	write("isla/lunarc.toml", read("isla/lunarc.toml").replace('source = "src"', 'source = "code/src"'));
	const proc = spawn(launcher, ["watch", "--json"], { cwd: file("isla"), stdio: ["ignore", "pipe", "pipe"] });
	const exited = once(proc, "exit");
	let output = "";
	let errors = "";
	proc.stdout.on("data", (chunk) => { output += chunk; });
	proc.stderr.on("data", (chunk) => { errors += chunk; });
	const next = async (check) => {
		const deadline = Date.now() + 4500;
		while (Date.now() < deadline && proc.exitCode === null) {
			const end = output.indexOf("\n");
			if (end < 0) { await delay(30); continue; }
			const row = JSON.parse(output.slice(0, end));
			output = output.slice(end + 1);
			if (row.event === "buildEnd" && check(row)) return;
		}
		assert.fail(errors + output);
	};
	try {
		await next((row) => row.ok && row.files === 3);
		fs.renameSync(file("isla/code"), file("isla/previous"));
		await next((row) => !row.ok && row.diagnostics[0].code === "MissingSource");
		write("isla/previous/src/extra.luau", "local = 10");
		fs.renameSync(file("isla/previous"), file("isla/code"));
		await next((row) => !row.ok && row.files === 4 && row.diagnostics[0].file === "code/src/extra.luau");
		write("isla/code/src/extra.luau", "return 10");
		await next((row) => row.ok && row.files === 4);
	} finally {
		if (proc.exitCode === null) proc.kill("SIGINT");
		assert.equal((await exited)[0], 130, errors + output);
	}
});

test("native dev keeps Rojo online while correcting a syntax error and cleans up on Ctrl+C", { timeout: 18000 }, async (t) => {
	const { file, ok, write } = sandbox(t);
	const server = net.createServer().listen(0, "127.0.0.1");
	await once(server, "listening");
	const { port } = server.address();
	server.close();
	ok(["new", "game", "--language", "luau", "--yes", "--port", String(port)]);
	const proc = spawn(launcher, ["dev"], { cwd: file("game"), stdio: ["ignore", "pipe", "pipe"] });
	const exited = once(proc, "exit");
	let log = "";
	for (const stream of [proc.stdout, proc.stderr]) stream.on("data", (data) => { log += data; });
	const wait = async (check) => {
		const end = Date.now() + 4500;
		while (Date.now() < end && proc.exitCode === null) {
			if (check()) return;
			await delay(50);
		}
		assert.fail(log);
	};
	try {
		await wait(() => log.includes("Rojo server listening") && log.includes("Observando"));
		write("game/src/shared/config.luau", "local = 2");
		await wait(() => log.includes("LuauSyntax"));
		write("game/src/shared/config.luau", 'return { projectName = "ok" }');
		await wait(() => log.lastIndexOf("0 errores") > log.lastIndexOf("LuauSyntax"));
		const response = await fetch(`http://127.0.0.1:${port}/api/rojo`, { signal: AbortSignal.timeout(2500) });
		assert.equal(response.status, 200);
		await response.arrayBuffer();
	} finally {
		if (proc.exitCode === null) proc.kill("SIGINT");
		assert.equal((await exited)[0], 130, log);
	}
	assert.deepEqual(fs.readdirSync(file("game")).filter((p) => p.startsWith(".lunarc")), []);
	server.listen(port, "127.0.0.1");
	await once(server, "listening");
	server.close();
});
