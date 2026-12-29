import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import test from "node:test";

import { launcher, reserve, sandbox } from "./lunarc.fixture.js";

const live = {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 to start two isolated Rojo servers",
	timeout: 80000,
};

test("offline rehearsal isolates project, tools and SSH, then reports all stages without local identifiers", live, (t) => {
	const { file, write, read, ok } = sandbox(t);
	const fake = '#!/bin/sh\necho used >> "' + file("executed") + '"\nexit 73\n';
	for (const tool of ["ssh", "studio-mcp", "vinegar", "tuxblox", "rojo", "lune", "luau-lsp"]) {
		write("outside/bin/" + tool, fake, 0o755);
	}
	write("private game/lunarc.toml", "this project cannot load");
	write("private game/tests/sample.test.luau", 'require("@lune/fs").writeFile("unexpected", "ran")');
	fs.mkdirSync(file("local temp"));
	const env = {
		HOME: file("home"), XDG_CONFIG_HOME: file("settings"),
		PATH: file("outside/bin") + ":" + process.env.PATH,
		LUNARC_ROJO: file("outside/bin/rojo"), LUNARC_BIN: file("outside/bin/lune"),
		LUNARC_LUAU_TYPES: file("no-such-types"), TMPDIR: file("local temp"),
	};
	const raw = ok(["rehearse", "--json"], { env, cwd: file("private game"), timeout: 70000 });
	const result = JSON.parse(raw);
	assert(result.ok && result.code === 0 && result.durationMs > 0);
	assert.deepEqual(result.simulated, ["studioMcp", "ssh"]);
	assert.deepEqual(result.steps.map(s => s.id),
		["isolate", "tools", "project", "verify", "mcp", "rojo", "hold", "recover", "disconnect", "cleanup"]);
	assert(result.steps.every(s => s.ok && s.durationMs >= 0));
	assert.doesNotMatch(raw, /private game|home|127\.0\.0\.1|invalid|outside|lunarc Linux|\/tmp/);
	assert.deepEqual(fs.readdirSync(file("local temp")), []);
	assert(!fs.existsSync(file("executed")));
	assert(!fs.existsSync(file("private game/unexpected")));
	assert(!fs.existsSync(file("settings")));
	assert.equal(read("private game/lunarc.toml"), "this project cannot load");
});

test("an interrupted rehearsal cleans up its entire process group, temporary profile and listening ports", live, async (t) => {
	const { file, dir } = sandbox(t);
	const child = spawn(launcher, ["rehearse"], {
		cwd: dir, env: { ...process.env, TMPDIR: dir }, stdio: ["ignore", "pipe", "pipe"],
	});
	const ended = once(child, "exit");
	let output = "";
	let ports;
	let servers = [];
	const children = pid => {
		const result = spawnSync("ps", ["--ppid", String(pid), "-o", "pid=,comm="], { encoding: "utf8" });
		return [...(result.stdout || "").matchAll(/^\s*(\d+)\s+([^\s]+)$/gm)].map(([, id, command]) => ({ id, command }));
	};
	child.stderr.on("data", (data) => { output += data.toString(); });
	child.stdout.on("data", (data) => {
		output += data.toString();
		if (!ports && output.includes("Provocar un error")) {
			const folder = fs.readdirSync(dir).find(name => name.startsWith("lunarc-rehearsal-"));
			const text = fs.readFileSync(file(folder, "demo", "lunarc.toml"), "utf8");
			ports = Array.from(text.matchAll(/port = (\d+)/g), m => Number(m[1]));
			servers = children(child.pid).flatMap(proc => children(proc.id)).filter(proc => proc.command === "rojo").map(proc => proc.id);
			child.kill("SIGINT");
		}
	});
	try {
		const [status] = await ended;
		assert.equal(status, 130, output);
		assert.equal(ports?.length, 2, output);
		assert.equal(servers.length, 2, output);
		for (const pid of servers) assert(!fs.existsSync("/proc/" + pid), "Unreaped Rojo process " + pid);
		for (const port of ports) (await reserve(port)).close();
		assert.deepEqual(fs.readdirSync(dir), []);
	} finally {
		if (child.exitCode === null) child.kill("SIGINT");
	}
});

test("a failed rehearsal still returns private JSON when its temporary directory cannot be created", (t) => {
	const { file, cli } = sandbox(t);
	const result = cli(["rehearse", "--json"], { env: { TMPDIR: file("missing/private-dir") } });
	assert.equal(result.status, 1, result.stderr);
	const report = JSON.parse(result.stdout);
	assert(!report.ok && !report.steps[0].ok);
	assert.equal(report.steps[0].id, "isolate");
	assert.doesNotMatch(result.stdout + result.stderr, /missing|private-dir|lunarc Linux/);
});
