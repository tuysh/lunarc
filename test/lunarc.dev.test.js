import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import test from "node:test";

import { availablePair, eventually, launcher, reserve, sandbox } from "./lunarc.fixture.js";

test("real dev session serves distinct maps, recompiles edits, recovers from type errors and releases ports", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 for live Rojo tests",
	timeout: 150000,
}, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "islas", "--yes", "--template", "multiplace", "--port", String(port), "--install"], { timeout: 90000 });
	const cwd = file("islas");
	const proc = spawn(launcher, ["dev", "--build"], { cwd, stdio: ["ignore", "pipe", "pipe"] });
	const exited = once(proc, "exit");
	let log = "";
	for (const stream of [proc.stdout, proc.stderr]) stream.on("data", (data) => { log += data.toString(); });
	const wait = (check) => eventually(async () => {
		assert.equal(proc.exitCode, null, log);
		return check();
	}, () => log);
	try {
		await wait(() => log.includes("Watching") && (log.match(/Rojo server listening/g) ?? []).length === 2);
		assert.deepEqual(fs.readdirSync(file("islas/dist")).sort(), ["game.rbxlx", "lobby.rbxlx"]);
		for (const [i, name] of ["lobby", "game"].entries()) {
			const response = await fetch(`http://127.0.0.1:${port + i}/api/rojo`, { signal: AbortSignal.timeout(3000) });
			assert.equal(response.status, 200);
			assert(Buffer.from(await response.arrayBuffer()).includes(`islas-${name}`));
		}
		assert(JSON.parse(ok(["check", "--json"], { cwd })).ok);
		const output = () => read("islas/out/shared/config.luau");
		write("islas/src/shared/config.ts", 'export const projectName = "cambio";\n');
		await wait(() => output().includes("cambio"));
		write("islas/src/shared/config.ts", "export const projectName: string = 42;\n");
		await wait(() => log.includes("TS2322"));
		write("islas/src/shared/config.ts", 'export const projectName = "corregido";\n');
		await wait(() => output().includes("corregido"));
	} finally {
		if (proc.exitCode === null) proc.kill("SIGINT");
		const [code] = await exited;
		assert.equal(code, 130, log);
	}
	assert.deepEqual(fs.readdirSync(cwd).filter((p) => p.startsWith(".lunarc")), []);
	for (const p of [port, port + 1]) (await reserve(p)).close();
});

const live = {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 for live Rojo tests",
	timeout: 30000,
};

function session(cwd, args, env = {}) {
	const child = spawn(launcher, args, { cwd, env: { ...process.env, ...env }, stdio: ["ignore", "pipe", "pipe"] });
	const exited = once(child, "exit");
	let log = "";
	for (const stream of [child.stdout, child.stderr]) stream.on("data", (data) => { log += data.toString(); });
	return {
		wait: (check) => eventually(async () => {
			assert.equal(child.exitCode, null, log);
			return check(log);
		}, () => log),
		async stop() {
			if (child.exitCode === null) child.kill("SIGINT");
			assert.equal((await exited)[0], 130, log);
		},
		log: () => log,
	};
}

test("two dev sessions keep free ports and only remap occupied ones, without editing either manifest", live, async (t) => {
	const { file, ok, read } = sandbox(t);
	const port = await availablePair();
	ok(["new", "a", "--language", "luau", "--port", String(port), "--yes"]);
	ok(["new", "b", "--language", "luau", "--template", "multiplace", "--port", String(port), "--yes"]);
	const initial = ["a", "b"].map((name) => read(name, "lunarc.toml"));
	const first = session(file("a"), ["dev"]);
	let other;
	let replacement;
	try {
		await first.wait((log) => log.includes("Conecta el plugin"));
		other = session(file("b"), ["dev", "--auto-port", "--build"]);
		await other.wait((log) => log.includes("Conecta el plugin"));
		const log = other.log();
		replacement = Number(log.match(/Rojo · lobby → 127\.0\.0\.1:(\d+)/)?.[1]);
		assert(replacement > 0 && replacement !== port && replacement !== port + 1, log);
		assert(log.includes(`Rojo · game → 127.0.0.1:${port + 1}`), log);
		for (const [p, name] of [[port, "a-main"], [replacement, "b-lobby"], [port + 1, "b-game"]]) {
			const res = await fetch(`http://127.0.0.1:${p}/api/rojo`, { signal: AbortSignal.timeout(3000) });
			assert(Buffer.from(await res.arrayBuffer()).includes(name));
		}
		assert(!fs.existsSync(file("a/dist")));
		for (const name of ["lobby", "game"]) assert(log.includes(file(`b/dist/${name}.rbxlx`)));
	} finally {
		await Promise.all([first.stop(), other?.stop()]);
	}
	assert.deepEqual(["a", "b"].map((name) => read(name, "lunarc.toml")), initial);
	for (const p of [port, port + 1, replacement]) (await reserve(p)).close();
});

test("dev packages only the selected map, updates editor paths, and tears down its SSH child on Ctrl+C", live, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "isla", "--language", "luau", "--template", "multiplace", "--port", String(port), "--yes"]);
	write("bin/ssh", `#!/usr/bin/env node
const fs = require("node:fs");
fs.writeFileSync("ssh.json", JSON.stringify([process.pid, ...process.argv.slice(2)]));
setInterval(() => {}, 1000);
`, 0o755);
	const proc = session(file("isla"), ["dev", "game", "--build", "--sourcemap", "--tunnel", "--host", "estudio"], {
		PATH: file("bin") + ":" + process.env.PATH,
	});
	const map = "isla/.lunarc/sourcemap.json";
	let pid;
	try {
		await proc.wait(() => fs.existsSync(file("isla/ssh.json")) && fs.existsSync(file(map)));
		const [child, ...args] = JSON.parse(read("isla/ssh.json"));
		pid = child;
		assert.deepEqual(args.slice(-4), ["-R", `127.0.0.1:${port + 1}:127.0.0.1:${port + 1}`, "--", "estudio"]);
		assert.equal(args.filter((s) => s === "-R").length, 1);
		assert.deepEqual(fs.readdirSync(file("isla/dist")), ["game.rbxlx"]);
		assert.equal(JSON.parse(read(map)).name, "isla-game");
		write("isla/src/shared/extra.luau", "return 8\n");
		await proc.wait(() => read(map).includes("src/shared/extra.luau"));
	} finally {
		await proc.stop();
	}
	assert.throws(() => process.kill(pid, 0), { code: "ESRCH" });
	assert.deepEqual(fs.readdirSync(file("isla")).filter((p) => p.startsWith(".lunarc")), [".lunarc"]);
	(await reserve(port + 1)).close();
});

test("SSH failure stops live Rojo and exits with the tunnel status, invalid builds never connect", live, async (t) => {
	const { file, ok, write, cli } = sandbox(t);
	const port = await availablePair();
	const env = { PATH: file("bin") + ":" + process.env.PATH, XDG_CONFIG_HOME: file("settings") };
	ok(["new", "isla", "--language", "luau", "--port", String(port), "--yes", "--mcp", "remote", "--host", "studio"], { env });
	write("bin/ssh", "#!/bin/sh\ntouch connected\nexit 27\n", 0o755);
	const options = { cwd: file("isla"), env };
	write("isla/src/shared/config.luau", "local = 2");
	assert.notEqual(cli(["dev", "--build", "--tunnel"], options).status, 0);
	assert(!fs.existsSync(file("isla/connected")));
	assert(!fs.existsSync(file("isla/dist")));
	const loss = cli(["serve", "--tunnel"], options);
	assert.equal(loss.status, 27, loss.stderr);
	assert.match(loss.stderr, /Terminó el túnel SSH/);
	assert(fs.existsSync(file("isla/connected")));
	assert.deepEqual(fs.readdirSync(file("isla")).filter((p) => p.startsWith(".lunarc")), []);
	(await reserve(port)).close();
});

test("live flags are validated before packaging and starting any session", (t) => {
	const { file, ok, cli } = sandbox(t);
	ok(["new", "islas", "--yes", "--language", "luau", "--template", "multiplace"]);
	for (const flags of [
		["dev", "--sourcemap", "--build"], ["serve", "--build"], ["dev", "--host", "equipo"],
		["dev", "lobby", "48888", "--auto-port"], ["dev", "--ssh-port", "1234", "--tunnel"],
		["dev", "--build", "--tunnel"], ["dev", "--tunnel", "--host", "bad host"],
	]) {
		const result = cli(flags, { cwd: file("islas"), env: { XDG_CONFIG_HOME: file("xdg") }, timeout: 1500 });
		assert.equal(result.status, 2, flags.join(" ") + "\n" + result.stderr);
	}
	assert(!fs.existsSync(file("islas/dist")));
});
