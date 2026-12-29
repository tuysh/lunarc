import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import path from "node:path";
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
		const health = JSON.parse(ok(["doctor", "--live", "--strict", "--json"], { cwd }));
		assert.equal(health.checks.find((row) => row.id === "session")?.status, "ok");
		assert.equal(health.warnings, 0);
		assert(JSON.parse(ok(["check", "--json"], { cwd })).ok);
		const output = () => read("islas/out/shared/config.luau");
		write("islas/src/shared/config.ts", 'export const projectName = "cambio";\n');
		await wait(() => output().includes("cambio"));
		write("islas/src/shared/config.ts", "export const projectName: string = 42;\n");
		await wait(() => log.includes("TS2322"));
		write("islas/src/shared/config.ts", 'export const projectName = "corregido";\n');
		await wait(() => output().includes("corregido"));
		const tests = session(cwd, ["test", "--watch", "--no-compile"]);
		try {
			await tests.wait(text => text.includes("OK · tests/config.test.luau"));
			write("islas/src/shared/config.ts", 'export const projectName = "";\n');
			await tests.wait(text => text.includes("ERROR · tests/config.test.luau"));
			write("islas/src/shared/config.ts", 'export const projectName = "restaurado";\n');
			await tests.wait(text => text.lastIndexOf("OK · tests/config.test.luau") > text.lastIndexOf("ERROR · tests/config.test.luau"));
			assert(output().includes("restaurado"));
		} finally {
			await tests.stop();
		}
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

function session(cwd, args, env = {}, executable = launcher) {
	const child = spawn(executable, args, { cwd, env: { ...process.env, ...env }, stdio: ["ignore", "pipe", "pipe"] });
	const exited = once(child, "exit");
	let log = "";
	for (const stream of [child.stdout, child.stderr]) stream.on("data", (data) => { log += data.toString(); });
	return {
		wait: (check, timeout) => eventually(async () => {
			assert.equal(child.exitCode, null, log);
			return check(log);
		}, () => log, timeout),
		exitCode: () => child.exitCode,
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

test("dev retries a reset during startup and still checks which Rojo project answered", live, async (t) => {
	const { file, ok, read, write, cli } = sandbox(t);
	const port = await availablePair();
	ok(["new", "demo", "--language", "luau", "--port", String(port), "--yes"]);
	write("bin/startup.cjs", `#!/usr/bin/env node
const fs = require("node:fs");
const net = require("node:net");
// Tiny MessagePack map with four short strings as keys and a positive fixint.
const fields = { projectName: process.env.PROJECT_NAME, serverVersion: "7.8.1", protocolVersion: 4, sessionId: "test" };
const body = Buffer.concat([Buffer.of(0x84), ...Object.entries(fields).flat().map(v =>
	typeof v === "number" ? Buffer.of(v) : Buffer.concat([Buffer.of(0xa0 + Buffer.byteLength(v)), Buffer.from(v)]))]);
let count = 0;
net.createServer(socket => socket.once("data", () => {
	fs.writeFileSync("requests", String(++count));
	if (count === 1) return socket.resetAndDestroy();
	socket.write("HTTP/1.1 200 OK\\r\\nContent-Type: application/msgpack\\r\\nConnection: close\\r\\n\\r\\n");
	socket.end(body);
})).listen(Number(process.argv.at(-1)), "127.0.0.1");
`, 0o755);
	const env = { LUNARC_ROJO: file("bin/startup.cjs"), PROJECT_NAME: "otro-main" };
	const wrong = cli(["dev"], {cwd: file("demo"), env});
	assert.equal(wrong.status, 2, wrong.stderr);
	assert.match(wrong.stderr, /otro-main.*demo-main/);
	assert.doesNotMatch(wrong.stderr, /Conecta el plugin/);
	const proc = session(file("demo"), ["dev"], { ...env, PROJECT_NAME: "demo-main" });
	try {
		await proc.wait((log) => log.includes("Conecta el plugin"));
		assert.equal(read("demo/requests"), "2");
	} finally {
		await proc.stop();
	}
});

test("dev packages only the selected map, updates editor paths, and tears down its SSH child on Ctrl+C", live, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "isla", "--language", "luau", "--template", "multiplace", "--port", String(port), "--yes"]);
	write("bin/ssh", `#!/usr/bin/env node
const fs = require("node:fs");
fs.writeFileSync("ssh.json.part", JSON.stringify([process.pid, ...process.argv.slice(2)]));
fs.renameSync("ssh.json.part", "ssh.json");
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

async function rojoReader(port) {
	// Rojo 7.8 serializes the root ref as a 32-byte MessagePack str8.
	const get = async (endpoint) => {
		const response = await fetch("http://127.0.0.1:" + port + "/api/" + endpoint, { signal: AbortSignal.timeout(2500) });
		assert.equal(response.status, 200);
		return Buffer.from(await response.arrayBuffer()).toString("latin1");
	};
	const info = await get("rojo");
	const root = info.match(/rootInstanceId\xd9 ([0-9a-f]{32})/)?.[1];
	const session = info.match(/sessionId\xd9\$([0-9a-f-]{36})/)?.[1];
	assert(root && session, info);
	return async () => {
		const state = await get("read/" + root);
		assert(state.includes(session), "Rojo session changed");
		return state;
	};
}

test("safe sync keeps both real Rojo trees on the last valid snapshot and recovers without reconnecting", {
	...live, timeout: 65000,
}, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "islas", "--yes", "--language", "luau", "--template", "multiplace", "--port", String(port)]);
	const manifest = read("islas/lunarc.toml").replace("game.rbxlx", "game.rbxl") + `
[[contract.forbid]]
place = "game"
path = ["ReplicatedStorage", "Shared", "doNotShip"]
`;
	write("islas/lunarc.toml", manifest);
	const tmp = file("private tmp");
	fs.mkdirSync(tmp);
	const mod = "islas/src/shared/config.luau";
	const valid = version => 'return { projectName = "LUNARC_MARK_' + version + '" }\n';
	write(mod, valid(1));
	const dev = session(file("islas"), ["dev", "--safe-sync", "--build"], { TMPDIR: tmp });
	const initial = file("islas/dist/lobby.rbxlx");
	try {
		await dev.wait(log => log.includes("Conecta el plugin"));
		const readers = await Promise.all([port, port + 1].map(rojoReader));
		const served = async () => Promise.all(readers.map((reader) => reader()));
		const contains = async version => (await served()).every(s => s.includes("LUNARC_MARK_" + version));
		assert(await contains(1));
		assert(fs.existsSync(file("islas/dist/game.rbxl")));
		assert(fs.readFileSync(initial, "utf8").includes("LUNARC_MARK_1"));
		const folders = fs.readdirSync(tmp).filter(p => p.startsWith("lunarc-sync-"));
		assert.equal(folders.length, 1);
		const root = file("private tmp", folders[0]);
		assert.equal(fs.statSync(root).mode & 0o077, 0);

		// The other map must not receive the otherwise valid edit either.
		write(mod, valid(2));
		write("islas/src/game/server/broken.server.luau", 'if then\n');
		await dev.wait(log => log.includes("Rojo conserva la revisión 1"));
		assert.match(dev.log(), /src\/game\/server\/broken.server.luau:1:1/);
		assert(await contains(1));
		assert(!(await contains(2)));
		fs.unlinkSync(file("islas/src/game/server/broken.server.luau"));
		await dev.wait(() => contains(2));

		write(mod, valid(3));
		write("islas/src/shared/doNotShip.luau", 'return "MUST_NEVER_SYNC"\n');
		await dev.wait(log => log.includes("contract.forbid") && log.includes("Rojo conserva la revisión 2"));
		assert(await contains(2));
		assert((await served()).every(s => !s.includes("MUST_NEVER_SYNC")));
		fs.renameSync(file("islas/src/shared/doNotShip.luau"), file("islas/src/shared/new.luau"));
		write("islas/src/shared/new.luau", 'return "ADDED_AFTER_FIX"\n');
		await dev.wait(() => contains(3));
		assert((await served()).every(s => s.includes("ADDED_AFTER_FIX")));
		fs.unlinkSync(file("islas/src/shared/new.luau"));
		write(mod, valid(4));
		await dev.wait(() => contains(4));
		assert((await served()).every(s => !s.includes("ADDED_AFTER_FIX")));

		write("outside", 'return "NOT_FOR_ROJO"\n');
		fs.symlinkSync(file("outside"), file("islas/src/shared/link.luau"));
		write(mod, valid(5));
		await dev.wait(log => log.includes("no admite enlaces"));
		assert(await contains(4));
		assert((await served()).every(s => !s.includes("NOT_FOR_ROJO")));
		fs.unlinkSync(file("islas/src/shared/link.luau"));
		await dev.wait(() => contains(5));
		assert(fs.readdirSync(root, { withFileTypes: true }).filter(p => p.isDirectory()).length <= 2);
		assert.equal(read("islas/lunarc.toml"), manifest);
		assert.equal(read(mod), valid(5));
		assert(fs.readFileSync(initial, "utf8").includes("LUNARC_MARK_1"));
	} finally {
		await dev.stop();
	}
	assert.deepEqual(fs.readdirSync(tmp), []);
	assert.deepEqual(fs.readdirSync(file("islas")).filter(p => p.startsWith(".lunarc-")), []);
	for (const active of [port, port + 1]) (await reserve(active)).close();
});

test("safe sync never starts Rojo on initial syntax failures or external and nested source mounts", async (t) => {
	const { file, cli, read, write, ok } = sandbox(t);
	const port = await availablePair();
	const args = ["dev", "demo", "--safe-sync", "--build"];
	ok(["new", "demo", "--language", "luau", "--port", String(port), "--yes"]);
	const manifest = read("demo/lunarc.toml");
	write("demo/dist/main.rbxlx", "untouched");
	write("demo/src/shared/test.luau", "not valid!");
	const bad = cli(args);
	assert.equal(bad.status, 1, bad.stderr);
	assert.match(bad.stdout, /LuauSyntax/);
	fs.unlinkSync(file("demo/src/shared/test.luau"));
	write("demo/src/shared/default.project.jsonc", '{"tree":{"$path":"/outside"}}');
	assert.match(cli(args).stderr, /proyectos de Rojo anidados/);
	fs.unlinkSync(file("demo/src/shared/default.project.jsonc"));
	write("demo/main.project.json", '{"name":"demo","tree":{"$className":"DataModel"}}');
	write("demo/lunarc.toml", manifest.split("[rojo.main.paths]")[0]);
	assert.match(cli(args).stderr, /Luau y rutas/);
	write("demo/lunarc.toml", manifest.replace('language = "luau"', 'language = "typescript"'));
	assert.match(cli(args).stderr, /Luau y rutas/);
	write("demo/lunarc.toml", manifest.replace('source = "src"', 'source = "."'));
	assert.match(cli(args).stderr, /subcarpeta/);
	assert.equal(read("demo/dist/main.rbxlx"), "untouched");
	(await reserve(port)).close();
});

test("safe sync keeps editor paths stable on metadata errors, atomic saves, rapid drafts and source root replacement", {
	...live, timeout: 65000,
}, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "tutorial", "--yes", "--language", "luau", "--editor", "vscode", "--template", "tutorial", "--port", String(port)]);
	const cwd = file("tutorial");
	const manifest = read("tutorial/lunarc.toml").replace('"src"', '"mis scripts"');
	write("tutorial/lunarc.toml", manifest);
	const src = "tutorial/mis scripts";
	fs.renameSync(file("tutorial/src"), file(src));
	const tmp = file("tutorial/work tmp");
	fs.mkdirSync(tmp);
	const task = JSON.parse(read("tutorial/.vscode/tasks.json")).tasks.find(t => t.args.includes("--safe-sync"));
	write("tutorial/tests/opt-in.test.luau", 'require("@lune/fs").writeFile(' + JSON.stringify(file("executed")) + ', "ran")');
	const dev = session(cwd, task.args, { TMPDIR: tmp });
	const map = () => read("tutorial/.lunarc/sourcemap.json");
	try {
		await dev.wait(log => log.includes("Conecta el plugin"));
		const state = await rojoReader(port);
		const original = map();
		assert.match(original, /mis scripts\/shared\/config.luau/);
		assert.doesNotMatch(original, /lunarc-sync-|work tmp|map-0.project.json/);
		write(src + "/shared/config.meta.json", "{]");
		write(src + "/shared/new.luau", 'return "KEEP_DRAFT"\n');
		await dev.wait(log => log.includes("Rojo conserva la revisión 1"));
		assert.equal(map(), original);
		assert(!(await state()).includes("KEEP_DRAFT"));
		fs.unlinkSync(file(src + "/shared/config.meta.json"));
		await dev.wait(async () => (await state()).includes("KEEP_DRAFT"));
		assert.match(map(), /mis scripts\/shared\/new.luau/);
		for (let i = 0; i < 32; i++) {
			write("temp-file", i === 31 ? 'return "FINAL_DRAFT"\n' : "this will not parse\n");
			fs.renameSync(file("temp-file"), file(src + "/shared/new.luau"));
		}
		await dev.wait(async () => (await state()).includes("FINAL_DRAFT"));
		fs.cpSync(file(src), file("replacement"), { recursive: true });
		write("replacement/shared/new.luau", 'return "REPLACED_ROOT"\n');
		fs.renameSync(file(src), file("previous"));
		fs.renameSync(file("replacement"), file(src));
		await dev.wait(async () => (await state()).includes("REPLACED_ROOT"));
		write(src + "/shared/new.luau", 'return "STILL_WATCHING"\n');
		await dev.wait(async () => (await state()).includes("STILL_WATCHING"));
		assert(!fs.existsSync(file("executed")), "The default VS Code task ran project code");
		assert.doesNotMatch(map(), /lunarc-sync-|work tmp|map-0.project.json/);
	} finally {
		await dev.stop();
	}
	assert.deepEqual(fs.readdirSync(tmp), []);
	(await reserve(port)).close();
});

test("a newer save supersedes a snapshot while Rojo is still validating it", live, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "demo", "--yes", "--language", "luau", "--port", String(port)]);
	const mod = "demo/src/shared/config.luau";
	write(mod, 'return "ORIGINAL_CODE"\n');
	// Make the edit deterministic by performing it immediately before the real build.
	write("during build", `#!/usr/bin/env bash
set -eu
if [[ $1 == build && -f edit-pending ]]; then
    mv edit-pending src/shared/config.luau
fi
exec rojo "$@"
`, 0o755);
	const dev = session(file("demo"), ["dev", "--safe-sync"], { LUNARC_ROJO: file("during build") });
	try {
		await dev.wait(log => log.includes("Conecta el plugin"));
		const state = await rojoReader(port);
		write("demo/edit-pending", "if then\n");
		write(mod, 'return "OBSOLETE_CODE"\n');
		await dev.wait(log => log.includes("Rojo conserva la revisión 1"));
		assert.match(await state(), /ORIGINAL_CODE/);
		assert.doesNotMatch(await state(), /OBSOLETE_CODE/);
		assert.equal(read(mod), "if then\n");
		write(mod, 'return "FIXED_CODE"\n');
		await dev.wait(async () => (await state()).includes("FIXED_CODE"));
		assert.match(dev.log(), /revisión 2 validada/);
		assert(!fs.existsSync(file("demo/dist")));
	} finally {
		await dev.stop();
	}
});

test("safe sync runs trusted tests only on request and keeps the original place on initial failure", async (t) => {
	const { file, ok, cli, write, read } = sandbox(t);
	const port = await availablePair();
	ok(["new", "game", "--yes", "--language", "luau", "--port", String(port)]);
	const args = ["dev", "game", "--with-tests", "--build"];
	const marker = file("executed");
	write("game/tests/a.test.luau", 'require("@lune/fs").writeFile(' + JSON.stringify(marker) + ', "ran")\nerror("expected failure")');
	write("game/dist/main.rbxlx", "original");
	const missing = cli(args, { timeout: 2000 });
	assert.equal(missing.status, 2, missing.stderr);
	assert.match(missing.stderr, /--safe-sync/);
	assert(!fs.existsSync(marker));
	args.push("--safe-sync", "--sourcemap");
	const failed = cli(args);
	assert.equal(failed.status, 1, failed.stderr);
	assert.match(failed.stderr, /Prueba fallida · tests\/a.test.luau/);
	assert.match(failed.stderr, /expected failure/);
	assert.equal(read("executed"), "ran");
	fs.unlinkSync(marker);
	assert.equal(read("game/dist/main.rbxlx"), "original");
	assert(!fs.existsSync(file("game/.lunarc/sourcemap.json")));
	fs.symlinkSync(file("game/src"), file("game/tests/link"));
	assert.match(cli(args).stderr, /no admite enlaces/);
	fs.unlinkSync(file("game/tests/link"));
	fs.renameSync(file("game/tests"), file("original tests"));
	fs.symlinkSync(file("original tests"), file("game/tests"));
	assert.match(cli(args).stderr, /tests.*sin enlaces/);
	fs.unlinkSync(file("game/tests"));
	assert.match(cli(args).stderr, /requiere una carpeta tests/);
	fs.mkdirSync(file("game/tests"));
	assert.match(cli(args).stderr, /No se encontraron pruebas/);
	assert(!fs.existsSync(marker));
	write("game/tests/ok.test.luau", "assert(true)");
	write("game/lunarc.toml", read("game/lunarc.toml").replace("dist/main.rbxlx", "tests/main.rbxlx"));
	assert.match(cli(args).stderr, /fuera de tests/);
	assert(!fs.existsSync(file("game/tests/main.rbxlx")));
	(await reserve(port)).close();
});

test("only passing tutorial edits reach Rojo and fixing tests alone can unlock the held revision", {
	...live, timeout: 65000,
}, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "game", "--yes", "--language", "luau", "--template", "tutorial", "--port", String(port)]);
	const tmp = file("tmp");
	fs.mkdirSync(tmp);
	const config = "game/src/shared/config.luau";
	const original = read(config);
	const dev = session(file("game"), ["dev", "--safe-sync", "--with-tests", "--sourcemap", "--build"], { TMPDIR: tmp });
	try {
		await dev.wait(log => log.includes("Conecta el plugin"));
		const tree = await rojoReader(port);
		const initial = read("game/dist/main.rbxlx");
		const map = read("game/.lunarc/sourcemap.json");
		assert.match(await tree(), /gap = 4/);
		write(config, original.replace("gap = 4", "gap = 12"));
		await dev.wait(log => log.includes("Rojo conserva la revisión 1"));
		assert.match(dev.log(), /Prueba fallida · tests\/route.test.luau/);
		assert.match(dev.log(), /1 a 8 studs/);
		assert.match(await tree(), /gap = 4/);
		assert.equal(read("game/.lunarc/sourcemap.json"), map);
		const fixed = original.replace("gap = 4", "gap = 6");
		write(config, fixed);
		await dev.wait(async () => (await tree()).includes("gap = 6"));
		const test = "game/tests/zz.test.luau";
		write(test, 'error("prueba pendiente")');
		write("game/src/shared/pending.luau", 'return "LOCKED_MARKER"');
		await dev.wait(log => log.includes("Rojo conserva la revisión 2"));
		assert.match(dev.log(), /prueba pendiente/);
		assert.doesNotMatch(await tree(), /LOCKED_MARKER/);
		assert.doesNotMatch(read("game/.lunarc/sourcemap.json"), /pending.luau/);
		// A test may write relative files in its copy. Those writes must not be published.
		write(test, `local fs = require("@lune/fs")
fs.writeFile("src/shared/config.luau", 'return "UNVALIDATED"')
fs.writeFile("unexpected-file", "example")
`);
		await dev.wait(async () => (await tree()).includes("LOCKED_MARKER"));
		assert.match(await tree(), /gap = 6/);
		assert.doesNotMatch(await tree(), /UNVALIDATED/);
		assert.equal(read(config), fixed);
		assert(!fs.existsSync(file("game/unexpected-file")));
		assert.match(read("game/.lunarc/sourcemap.json"), /pending.luau/);
		fs.renameSync(file("game/tests"), file("moved tests"));
		write(config, original);
		await dev.wait(log => log.includes("Rojo conserva la revisión 3"));
		assert.match(await tree(), /gap = 6/);
		fs.renameSync(file("moved tests"), file("game/tests"));
		await dev.wait(async () => (await tree()).includes("gap = 4"));
		write(test, 'error("new root")');
		await dev.wait(log => log.includes("new root"));
		assert.equal(read("game/dist/main.rbxlx"), initial);
	} finally {
		await dev.stop();
	}
	assert.deepEqual(fs.readdirSync(tmp), []);
	(await reserve(port)).close();
});

function slowTest(marker) {
	return 'require("@lune/process").exec("/bin/sh", { "-c", ' +
		'"echo $$ > \\"$1\\"; exec /bin/sleep 25", "sh", ' + JSON.stringify(marker) + ' })';
}

function assertHelperStopped(pid) {
	assert.match(pid, /^[1-9]\d*$/);
	assert.throws(() => process.kill(Number(pid), 0), { code: "ESRCH" });
}

test("a slow revision yields to a newer save, then disconnecting SSH ends its successor", {
	...live, timeout: 45000,
}, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "lab", "--yes", "--language", "luau", "--port", String(port)]);
	const tmp = file("tmp");
	fs.mkdirSync(tmp);
	write("bin/ssh", `#!/usr/bin/env node
const fs = require("node:fs");
setInterval(() => { if (fs.existsSync("disconnect")) process.exit(41); }, 50);
`, 0o755);
	const dev = session(file("lab"), ["dev", "--safe-sync", "--with-tests", "--tunnel", "--host", "estudio"], {
		PATH: file("bin") + ":" + process.env.PATH, TMPDIR: tmp,
	});
	const test = "lab/tests/slow.test.luau";
	try {
		await dev.wait(log => log.includes("Conecta el plugin"));
		const tree = await rojoReader(port);
		write(test, slowTest(file("first.pid")));
		write("lab/src/shared/draft.luau", 'return "OBSOLETE"');
		await dev.wait(() => fs.existsSync(file("first.pid")));
		assert.doesNotMatch(await tree(), /OBSOLETE/);
		write("lab/src/shared/draft.luau", 'return "LATEST_CHANGE"');
		write(test, "assert(true)");
		await dev.wait(async () => (await tree()).includes("LATEST_CHANGE"));
		assert.match(dev.log(), /revisión 2 validada/);
		assert.doesNotMatch(dev.log(), /revisión 3 validada|Prueba fallida/);
		assertHelperStopped(read("first.pid").trim());
		write(test, slowTest(file("second.pid")));
		await dev.wait(() => fs.existsSync(file("second.pid")));
		write("lab/disconnect", "");
		await eventually(() => dev.exitCode() !== null, dev.log);
		assert.equal(dev.exitCode(), 41, dev.log());
		assert.match(dev.log(), /Terminó el túnel SSH/);
		assertHelperStopped(read("second.pid").trim());
	} finally {
		if (dev.exitCode() === null) await dev.stop();
	}
	assert.deepEqual(fs.readdirSync(tmp), []);
	(await reserve(port)).close();
});

test("the test gate respects nested Luau source paths and protects both maps with one test run", {
	...live, timeout: 45000,
}, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "lab", "--yes", "--language", "luau", "--template", "multiplace", "--port", String(port)]);
	fs.mkdirSync(file("lab/code"));
	fs.renameSync(file("lab/src"), file("lab/code/mis módulos"));
	write("lab/lunarc.toml", read("lab/lunarc.toml").replace('source = "src"', 'source = "code/mis módulos"'));
	fs.renameSync(file("lab/tests"), file("backup"));
	write("lab/tests/data/state", "valid");
	write("lab/tests/check.test.luau", `local fs = require("@lune/fs")
assert(fs.readFile("tests/data/state") == "valid", "datos incorrectos")
assert(require("../code/mis módulos/shared/config").projectName == "lab")
`);
	const dev = session(file("lab"), ["dev", "--safe-sync", "--with-tests"]);
	try {
		await dev.wait(log => log.includes("Conecta el plugin"));
		const trees = await Promise.all([port, port + 1].map(rojoReader));
		assert.equal(dev.log().match(/Pruebas de la revisión/g).length, 1);
		write("lab/tests/data/state", "invalid");
		write("lab/code/mis módulos/shared/new.luau", 'return "TWO_PLACES"');
		await dev.wait(log => log.includes("Rojo conserva la revisión 1"));
		assert.match(dev.log(), /datos incorrectos/);
		for (const state of trees) assert.doesNotMatch(await state(), /TWO_PLACES/);
		write("lab/tests/data/state", "valid");
		for (const state of trees) await dev.wait(async () => (await state()).includes("TWO_PLACES"));
		fs.renameSync(file("lab/code"), file("saved"));
		await dev.wait(log => log.includes("Rojo conserva la revisión 2"));
		fs.symlinkSync(file("saved"), file("lab/code"));
		await dev.wait(log => log.match(/Rojo conserva la revisión 2/g)?.length >= 2);
		for (const state of trees) assert.match(await state(), /TWO_PLACES/);
		fs.unlinkSync(file("lab/code"));
		fs.renameSync(file("saved"), file("lab/code"));
		await dev.wait(log => log.includes("revisión 3 validada"));
		write("lab/code/mis módulos/shared/new.luau", 'return "REATTACHED"');
		for (const state of trees) await dev.wait(async () => (await state()).includes("REATTACHED"));
	} finally {
		await dev.stop();
	}
});

test("guarded startup discards an obsolete trial before writing a place or serving any code", {
	...live, timeout: 40000,
}, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "lab", "--yes", "--language", "luau", "--port", String(port)]);
	write("lab/dist/main.rbxlx", "old place");
	write("lab/tests/start.test.luau", slowTest(file("start.pid")));
	write("lab/src/shared/draft.luau", 'return "OLD_DRAFT"');
	const dev = session(file("lab"), ["dev", "--safe-sync", "--with-tests", "--sourcemap", "--build"]);
	try {
		await dev.wait(() => fs.existsSync(file("start.pid")));
		assert.equal(read("lab/dist/main.rbxlx"), "old place");
		assert(!fs.existsSync(file("lab/.lunarc/sourcemap.json")));
		assert.doesNotMatch(dev.log(), /Rojo server listening/);
		write("lab/src/shared/draft.luau", 'return "FIRST_PUBLISH"');
		write("lab/tests/start.test.luau", "assert(true)");
		await dev.wait(log => log.includes("Conecta el plugin"));
		const state = await rojoReader(port);
		assert.match(await state(), /FIRST_PUBLISH/);
		assert.match(read("lab/dist/main.rbxlx"), /FIRST_PUBLISH/);
		assert.doesNotMatch(read("lab/dist/main.rbxlx"), /OLD_DRAFT/);
		assert.match(dev.log(), /revisión 1 validada/);
		assertHelperStopped(read("start.pid").trim());
	} finally {
		await dev.stop();
	}
	(await reserve(port)).close();
});

test("type protection reports actual source paths and validates every selected DataModel before tests", {
	...live, timeout: 80000,
}, async (t) => {
	const { file, ok, read, write, cli } = sandbox(t);
	const port = await availablePair();
	ok(["new", "islas", "--language", "luau", "--template", "multiplace", "--port", String(port), "--yes"]);
	const cwd = file("islas");
	const missing = cli(["dev", "--with-types"], { cwd, timeout: 2000 });
	assert.equal(missing.status, 2);
	assert.match(missing.stderr, /--safe-sync/);
	const game = "islas/src/game/client/main.client.luau";
	const original = read(game);
	const broken = original + "local _bad: number = config.projectName\n";
	write(game, broken);
	const options = ["dev", "--safe-sync", "--with-types", "--build"];
	const failure = cli(options, { cwd, timeout: 20000 });
	assert.equal(failure.status, 1, failure.stderr);
	assert.match(failure.stderr, /Luau LSP · lobby/);
	assert.match(failure.stderr, /Luau LSP · game/);
	assert(failure.stderr.includes(file(game)), failure.stderr);
	assert.match(failure.stderr, /TypeError:.*number.*string/);
	assert.doesNotMatch(failure.stderr, /lunarc-sync-/);
	assert(!fs.existsSync(file("islas/dist")));
	write(game, original);
	const dev = session(cwd, [...options, "--with-tests"]);
	try {
		// Each revision runs two LSP analyses before the tests. Give each gate
		// the same time as initial validation, including on a busy CI machine.
		const gate = check => dev.wait(check, 20000);
		await gate(log => log.includes("Conecta el plugin"));
		const trees = await Promise.all([port, port + 1].map(rojoReader));
		write(game, broken);
		write("islas/src/shared/echo.luau", 'return "VALID_AFTER_FIX"');
		await gate(log => log.includes("Rojo conserva la revisión 1"));
		assert.match(dev.log(), /TypeError/);
		assert.equal(dev.log().match(/Pruebas de la revisión/g).length, 1);
		for (const state of trees) assert.doesNotMatch(await state(), /VALID_AFTER_FIX/);
		write(game, original);
		for (const state of trees) await gate(async () => (await state()).includes("VALID_AFTER_FIX"));
		assert.equal(dev.log().match(/Pruebas de la revisión/g).length, 2);
	} finally {
		await dev.stop();
	}
	for (const p of [port, port + 1]) (await reserve(p)).close();
});

test("type protection follows .luaurc changes in nested projects and never runs tests implicitly", {
	...live, timeout: 60000,
}, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "isla", "--yes", "--language", "luau", "--port", String(port)]);
	fs.mkdirSync(file("isla/código"));
	fs.renameSync(file("isla/src"), file("isla/código/mi isla"));
	write("isla/lunarc.toml", read("isla/lunarc.toml").replace('source = "src"', 'source = "código/mi isla"'));
	const fileName = "isla/código/mi isla/shared/score.luau";
	write(fileName, 'local score: number = "test"\nreturn score\n');
	write("isla/código/.luaurc", '{"languageMode":"nocheck"}');
	write("isla/tests/disabled.test.luau", 'error("unexpected test")');
	const dev = session(file("isla"), ["dev", "--safe-sync", "--with-types", "--sourcemap"]);
	try {
		await dev.wait(log => log.includes("Conecta el plugin"));
		const tree = await rojoReader(port);
		assert.match(await tree(), /local score: number = "test"/);
		const map = read("isla/.lunarc/sourcemap.json");
		assert.match(map, /código\/mi isla\/shared\/score.luau/);
		assert.doesNotMatch(map, /lunarc-sync-|workspace\/código/);
		fs.unlinkSync(file("isla/código/.luaurc"));
		write("isla/.luaurc", '{"languageMode":"strict"}');
		await dev.wait(log => log.includes("Rojo conserva la revisión 1"));
		assert(dev.log().includes(file(fileName)), dev.log());
		assert.match(dev.log(), /TypeError/);
		assert.equal(map, read("isla/.lunarc/sourcemap.json"));
		write(fileName, "local score: number = 32\nreturn score\n");
		await dev.wait(async () => (await tree()).includes("local score: number = 32"));
		write("external", '{"languageMode":"nocheck"}');
		fs.symlinkSync(file("external"), file("isla/código/.luaurc"));
		await dev.wait(log => log.includes("configuración de Luau sin enlaces"));
		fs.unlinkSync(file("isla/código/.luaurc"));
		await dev.wait(log => log.includes("revisión 3 validada"));
		assert.doesNotMatch(dev.log(), /Pruebas de la revisión|unexpected test|lunarc-sync-/);
	} finally {
		await dev.stop();
	}
	(await reserve(port)).close();
});

test("unprotected Luau dev reaps a syntax check in flight on Ctrl+C and SSH loss", {
	...live, timeout: 30000,
}, async (t) => {
	const { file, read, ok, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "game", "--yes", "--language", "luau", "--port", String(port)]);
	const bin = "kit/target/lunarc/bin";
	write(bin + "/lune", "#!/bin/sh\necho $$ > syntax.pid\nexec /bin/sleep 25\n", 0o755);
	write(bin + "/ssh", `#!/usr/bin/env node
const fs = require("node:fs");
setInterval(() => { if (fs.existsSync("disconnect")) process.exit(41); }, 50);
`, 0o755);
	const kit = file("kit/lunarc");
	const root = path.dirname(launcher);
	fs.copyFileSync(launcher, kit);
	fs.symlinkSync(path.join(root, "target/fastrel"), file("kit/target/fastrel"));
	fs.symlinkSync(path.join(root, "target/lunarc/bin/rojo"), file(bin + "/rojo"));
	for (const remote of [false, true]) {
		const args = remote ? ["dev", "--tunnel", "--host", "estudio"] : ["dev"];
		const dev = session(file("game"), args, {}, kit);
		try {
			await dev.wait(log => log.includes("Conecta el plugin") && fs.existsSync(file("game/syntax.pid")));
			const pid = read("game/syntax.pid").trim();
			if (remote) {
				write("game/disconnect", "");
				await eventually(() => dev.exitCode() !== null, dev.log);
				assert.equal(dev.exitCode(), 41, dev.log());
			} else {
				await dev.stop();
			}
			assertHelperStopped(pid);
			fs.unlinkSync(file("game/syntax.pid"));
			(await reserve(port)).close();
		} finally {
			if (dev.exitCode() === null) await dev.stop();
		}
	}
});
