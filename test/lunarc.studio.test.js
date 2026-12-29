import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";

import { availablePair, eventually, launcher, reserve, sandbox } from "./lunarc.fixture.js";

function desktop(t) {
	const fixture = sandbox(t);
	const { file } = fixture;
	const env = {
		HOME: file("home"), XDG_DATA_HOME: file("data"), XDG_CONFIG_HOME: file("cfg"),
		PATH: file("bin") + ":" + process.env.PATH, TUXBLOX_ROOT: "",
	};
	return { ...fixture, env };
}

test("plugin discovery only reads known folders, verifies the release and explicitly installs once", (t) => {
	const { cli, file, ok, env } = desktop(t);
	const dirs = [
		file("data/vinegar/appdata/Roblox/Plugins"),
		file("home/.var/app/org.vinegarhq.Vinegar/data/vinegar/appdata/Roblox/Plugins"),
		file("home/.tuxblox/RobloxStudio/Plugins"),
		file("data/tuxblox/RobloxStudio/Plugins"),
		file("home/.var/app/net.tuxblox.TuxBlox/data/tuxblox/RobloxStudio/Plugins"),
	];
	for (const dir of dirs) fs.mkdirSync(dir, { recursive: true });
	const args = ["studio", "plugin", "--json"];
	const plugin = JSON.parse(ok(args, { env }));
	assert.deepEqual(plugin.directories, dirs.slice().sort());
	assert.equal(plugin.state, "available");
	assert.equal(createHash("sha256").update(fs.readFileSync(plugin.source)).digest("hex"), plugin.sha256);
	assert.notEqual(cli([...args, "--install"], { env }).status, 0);
	const select = [...args, "--dir", dirs[0]];
	assert.equal(JSON.parse(ok(select, { env })).state, "missing");
	for (const dir of dirs) assert.deepEqual(fs.readdirSync(dir), []);
	const installed = JSON.parse(ok([...select, "--install"], { env }));
	assert.equal(installed.state, "installed");
	assert.deepEqual(fs.readFileSync(installed.destination), fs.readFileSync(plugin.source));
	const identity = fs.statSync(installed.destination).ino;
	ok([...select, "--install"], { env });
	assert.equal(fs.statSync(installed.destination).ino, identity);
	for (const dir of dirs.slice(1)) assert.deepEqual(fs.readdirSync(dir), []);
});

test("plugin installation refuses duplicate, managed and linked plugins and cannot replace user files", (t) => {
	const { file, env, cli, read, write } = desktop(t);
	const install = (dir) => cli(["studio", "plugin", "--install", "--dir", file(dir), "--json"], { env });
	for (const name of ["Rojo.rbxm", "RojoManagedPlugin.rbxm", "ROJO-old.RBXMX"]) {
		write(name + " folder/" + name, "my plugin");
		const res = install(name + " folder");
		assert.equal(res.status, 1, res.stderr);
		assert.equal(JSON.parse(res.stdout).state, "conflict");
		assert.deepEqual(fs.readdirSync(file(name + " folder")), [name]);
		assert.equal(read(name + " folder/" + name), "my plugin");
	}
	fs.mkdirSync(file("outside"));
	fs.symlinkSync(file("outside"), file("link"));
	assert.equal(install("link").status, 2);
	assert.deepEqual(fs.readdirSync(file("outside")), []);
	fs.mkdirSync(file("Plugins"));
	fs.symlinkSync(file("outside/test"), file("Plugins/Rojo.rbxm"));
	assert.equal(install("Plugins").status, 1);
	assert(!fs.existsSync(file("outside/test")));
});

test("a corrupted cached plugin cannot be installed", (t) => {
	const { file, env, write } = desktop(t);
	const root = path.dirname(launcher);
	const manager = "target/fastrel/lunarc";
	fs.mkdirSync(file("target/fastrel"), { recursive: true });
	fs.copyFileSync(path.join(root, manager), file(manager));
	fs.chmodSync(file(manager), 0o755);
	write("target/lunarc/Rojo.rbxm", "not the pinned plugin");
	fs.mkdirSync(file("Plugins"));
	const result = spawnSync(file(manager), ["studio", "plugin", "--dir", file("Plugins"), "--install"], {
		env: { ...process.env, ...env }, encoding: "utf8", timeout: 5000,
	});
	assert.equal(result.status, 2);
	assert.match(result.stderr, /SHA-256/);
	assert.deepEqual(fs.readdirSync(file("Plugins")), []);
});

test("open passes a single path to Vinegar, TuxBlox and the Flatpak file portal without interpreting the name", (t) => {
	const { cli, env, file, ok, write } = desktop(t);
	const folder = 'Una isla Á $(touch touched) "bonita"';
	const path = file(folder, "dist/main.rbxlx");
	const windows = "Z:" + path.replaceAll("/", "\\");
	const open = ["studio", "open", folder];
	const plan = (launcher) => JSON.parse(ok([...open, "--launcher", launcher, "--dry-run", "--json"], { env }));
	const stub = '#!/usr/bin/env node\nconsole.log(JSON.stringify(process.argv.slice(1)));\n';
	write("bin/vinegar", stub, 0o755);
	write("bin/flatpak", stub, 0o755);
	write("home/.tuxblox/TuxBloxLauncher", stub, 0o755);
	ok(["new", folder, "--language", "luau", "--yes"], { env });
	const initial = plan("tuxblox");
	assert.equal(initial.exists, false);
	assert.deepEqual(initial.args, ["--open-file", path]);
	assert(!fs.existsSync(file(folder, "dist")));
	assert.match(cli([...open, "--launcher", "tuxblox"], { env }).stderr, /lunarc build main/);
	ok(["build", folder], { env });
	assert.match(cli(open, { env }).stderr, /--launcher/);
	const run = (launcher) => JSON.parse(ok([...open, "--launcher", launcher], { env }));
	assert.deepEqual(run("vinegar"), [file("bin/vinegar"), "run", windows]);
	assert.deepEqual(run("tuxblox"), [file("home/.tuxblox/TuxBloxLauncher"), "--open-file", path]);
	assert.deepEqual(run("tuxblox-flatpak"), [
		file("bin/flatpak"), "run", "--file-forwarding", "net.tuxblox.TuxBlox", "--open-file", "@@", path, "@@",
	]);
	const flat = run("vinegar-flatpak");
	assert.deepEqual(flat.slice(0, 6), [
		file("bin/flatpak"), "run", "--file-forwarding", "--command=bash", "org.vinegarhq.Vinegar", "-c",
	]);
	assert.deepEqual(flat.slice(-3), ["@@", path, "@@"]);
	assert(!flat[6].includes(folder));
	// Execute the fixed conversion script with a simulated portal filename.
	const portal = "/run/user/1000/doc/abc/" + folder + ".rbxlx";
	const result = spawnSync("bash", ["-c", flat[6], "lunarc", portal], {
		cwd: file(folder), env: { ...process.env, ...env }, encoding: "utf8", timeout: 3000,
	});
	assert.equal(result.status, 0, result.stderr);
	assert.deepEqual(JSON.parse(result.stdout), [file("bin/vinegar"), "run", "Z:" + portal.replaceAll("/", "\\")]);
	assert(!fs.existsSync(file(folder, "touched")));
});

test("open respects the local Studio profile, requires a map and never executes remote commands", (t) => {
	const { env, ok, cli, write, file } = desktop(t);
	const stub = "#!/bin/sh\nexit 9\n";
	write("bin/ssh", "#!/bin/sh\ntouch ssh-started\nexit 7\n", 0o755);
	write("bin/vinegar", stub, 0o755);
	write("bin/flatpak", stub, 0o755);
	ok(["new", "game", "--yes", "--template", "multiplace", "--language", "luau", "--mcp", "vinegar", "--vinegar", "flatpak"], { env });
	const preview = ["studio", "open", "game", "--dry-run", "--json"];
	assert.match(cli(preview, { env }).stderr, /--place/);
	preview.push("--place", "lobby");
	assert.equal(JSON.parse(ok(preview, { env })).command, file("bin/flatpak"));
	write("data/tuxblox/studio-mcp", stub, 0o755);
	write("data/tuxblox/TuxBloxLauncher", stub, 0o755);
	write("home/.tuxblox/TuxBloxLauncher", stub, 0o755);
	ok(["mcp", "setup", "game", "--yes", "--mcp", "tuxblox"], { env });
	assert.equal(JSON.parse(ok(preview, { env })).command, file("data/tuxblox/TuxBloxLauncher"));
	ok(["mcp", "setup", "game", "--yes", "--mcp", "remote", "--host", "studio"], { env });
	assert.match(cli(preview, { env }).stderr, /remoto/);
	assert.equal(cli(["dev", "game", "--open", "--launcher", "vinegar"], { env }).status, 2);
	assert.equal(cli(["dev", "game", "lobby", "--open"], { env }).status, 2);
	assert(!fs.existsSync(file("game/ssh-started")));
	assert(!fs.existsSync(file("game/dist")));
});

test("dev --open builds once and starts an independent launcher only when real Rojo is reachable", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 for live Rojo tests",
	timeout: 24000,
}, async (t) => {
	const { cli, file, env, ok, read, write } = desktop(t);
	const port = await availablePair();
	ok(["new", "isla", "--language", "luau", "--port", String(port), "--yes"], { env });
	write("home/.tuxblox/TuxBloxLauncher", `#!/usr/bin/env node
const fs = require("node:fs");
setTimeout(() => process.exit(0), 10000);
fetch("http://127.0.0.1:${port}/api/rojo").then(async (res) => {
	const server = Buffer.from(await res.arrayBuffer()).includes("isla-main");
	// Announce readiness only once the waiting process can read a complete record.
	fs.writeFileSync("window.tmp", JSON.stringify({ server, pid: process.pid, place: fs.existsSync(process.argv[3]) }));
	fs.renameSync("window.tmp", "window.json");
});
`, 0o755);
	const args = ["dev", "--open", "--launcher", "tuxblox"];
	const cwd = file("isla");
	const source = "isla/src/shared/config.luau";
	const original = read(source);
	write(source, "local =");
	assert.notEqual(cli(args, { cwd, env }).status, 0);
	assert(!fs.existsSync(file("isla/window.json")));
	write(source, original);
	const child = spawn(launcher, args, {
		cwd, env: { ...process.env, ...env }, detached: true, stdio: ["ignore", "pipe", "pipe"],
	});
	const exited = once(child, "exit");
	let log = "";
	for (const stream of [child.stdout, child.stderr]) stream.on("data", (s) => { log += s; });
	let app;
	try {
		await eventually(() => fs.existsSync(file("isla/window.json")), () => log);
		app = JSON.parse(read("isla/window.json"));
		assert(app.server && app.place, log);
		process.kill(-child.pid, "SIGINT");
		assert.equal((await exited)[0], 130, log);
		assert(process.kill(app.pid, 0));
		(await reserve(port)).close();
	} finally {
		if (child.exitCode === null && child.signalCode === null) child.kill("SIGINT");
		await exited;
		if (app) process.kill(app.pid, "SIGTERM");
	}
});
