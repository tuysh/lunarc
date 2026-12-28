import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";

import { launcher, sandbox } from "./lunarc.fixture.js";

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
