// Run after ./lunarc setup. These stand-ins record exactly what the two native tools receive.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";

const root = path.join(import.meta.dirname, "..");
const launcher = path.join(root, "lunarc");
const example = fs.readFileSync(path.join(root, "lunarc.example.toml"), "utf8");

function fixture(t) {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "lunarc manifest "));
	t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
	const write = (name, text) => fs.writeFileSync(path.join(dir, name), text, { mode: 0o755 });
	const read = (name) => fs.readFileSync(path.join(dir, name), "utf8");
	const exists = (name) => fs.existsSync(path.join(dir, name));
	const cli = (args, env = {}) => spawnSync(launcher, args, {
		cwd: dir, encoding: "utf8", timeout: 10000,
		env: { ...process.env, LUNARC_BIN: path.join(dir, "compiler.cjs"), LUNARC_ROJO: path.join(dir, "rojo.cjs"), ...env },
	});
	const log = () => read("events").trim().split("\n").map((line) => JSON.parse(line));
	const clean = () => assert.deepEqual(fs.readdirSync(dir).filter((s) => s.startsWith(".lunarc")), []);
	const stub = `#!/usr/bin/env node
const fs = require("node:fs");
const args = process.argv.slice(2);
const tool = require("node:path").basename(process.argv[1], ".cjs");
const json = (path) => JSON.parse(fs.readFileSync(path, "utf8"));
const event = { tool, args, config: json(args[1]), threads: process.env.RAYON_NUM_THREADS };
if(args.includes("--rojo")) event.mapping = json(args[args.indexOf("--rojo")+1]);
fs.appendFileSync("events", JSON.stringify(event)+"\\n");
if (tool === "compiler") process.exit(Number(process.env.FAIL_COMPILER ?? 0));
if (args[0] === "build") {
	const output = args.at(-1);
	fs.writeFileSync(output, "ok");
	if (process.env.PEERS) {
		const peers = JSON.parse(process.env.PEERS);
		const end = Date.now()+2000;
		while(!peers.every(path=>fs.existsSync(path))) {
			if(Date.now()>end) process.exit(9);
			Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,10);
		}
	}
}
process.exit(Number(process.env.FAIL_ROJO ?? 0));
`;
	write("compiler.cjs", stub);
	write("rojo.cjs", stub);
	return { dir, write, read, exists, cli, log, clean };
}

test("init imports arbitrary filenames, skips the shared default project and never overwrites", (t) => {
	const { dir, write, read, cli, log } = fixture(t);
	for (const name of ["default", "ice", "tower"]) write(name + ".project.json", "{}");
	write("tsconfig.json", '{"compilerOptions":{"incremental":false}}');
	assert.equal(cli(["init", dir]).status, 0);
	const config = read("lunarc.toml");
	assert.match(config, /\[rojo.ice\]/);
	assert.doesNotMatch(config, /rojo.default/);
	assert.notEqual(cli(["init"]).status, 0);
	assert.equal(read("lunarc.toml"), config);
	assert.match(cli(["list"]).stdout, /tower.*34873/);
	assert.deepEqual(JSON.parse(cli(["list", "--json"]).stdout).places[1], {
		alias: "tower", output: "tower.rbxlx", address: "127.0.0.1", port: 34873,
	});
	assert.equal(cli(["build", dir, "tower"]).status, 0);
	const [compiler, rojo] = log();
	assert.deepEqual(compiler.args, ["build", "tsconfig.json"]);
	assert.deepEqual(rojo.args, ["build", "tower.project.json", "-o", "tower.rbxlx"]);
});

test("check uses project options beside a live build without creating outputs", (t) => {
	const { cli, log, write, read, exists } = fixture(t);
	write("lunarc.toml", example);
	write(".lunarc.tsconfig.json", "dev session");
	const result = cli(["check", "--json"], { FAIL_COMPILER: "7" });
	assert.equal(result.status, 7);
	const [check] = log();
	assert.equal(check.args[0], "check");
	assert.equal(check.args.at(-1), "--json");
	assert.equal(check.mapping, undefined);
	assert.equal(check.config.compilerOptions.strict, true);
	assert.equal(check.threads, "4");
	assert.equal(read(".lunarc.tsconfig.json"), "dev session");
	assert(!exists(check.args[1]));
	assert(!exists("mapas"));
});

test("a linked launcher finds its own tools and version outside the repo", (t) => {
	const { dir } = fixture(t);
	const link = path.join(dir, "linked lunarc");
	fs.symlinkSync(launcher, link);
	const result = spawnSync(link, ["--version"], { cwd: dir, encoding: "utf8" });
	const manifest = fs.readFileSync(path.join(root, "crates/lunarc/Cargo.toml"), "utf8");
	assert.equal(result.status, 0);
	assert.equal(result.stdout.trim(), "lunarc " + manifest.match(/^version = "(.+)"/m)[1]);
});

test("the example builds all maps in parallel with a single compilation and isolated Rojo trees", (t) => {
	const { cli, log, write, clean, exists } = fixture(t);
	write("lunarc.toml", example);
	const result = cli(["build"], { PEERS: JSON.stringify(["mapas/Puerto.rbxlx", "mapas/Isla.rbxlx"]) });
	assert.equal(result.status, 0, result.stderr);
	const [compiler, ...maps] = log();
	assert.equal(compiler.tool, "compiler");
	assert.equal(compiler.threads, "4");
	assert.equal(compiler.args[compiler.args.indexOf("--checkers") + 1], "4");
	assert.equal(compiler.config.compilerOptions.incremental, true);
	assert.equal(compiler.config.compilerOptions.rootDir, "src");
	assert.equal(compiler.config.compilerOptions.outDir, "out");
	assert.equal(compiler.mapping.tree.ReplicatedStorage.Shared.$path, "out/shared");
	assert.deepEqual(Object.keys(compiler.mapping.tree.ServerScriptService).sort(), ["Isla", "Puerto"]);
	assert.equal(maps.length, 2);
	for (const map of maps) {
		assert.equal(map.tool, "rojo");
		const name = path.basename(map.args.at(-1), ".rbxlx");
		assert.deepEqual(Object.keys(map.config.tree.ServerScriptService), [name]);
	}
	assert(!exists("tsconfig.json"));
	clean();
});

test("existing TypeScript config, sequential ordering, aliases, custom outputs and port precedence", (t) => {
	const { cli, log, read, write, clean } = fixture(t);
	const config = '{"compilerOptions":{"strict":true,"incremental":true}}';
	write("base.json", config);
	write("shared.project.json", "{}");
	write("forest.project.json", "{}");
	write("fort.project.json", "{}");
	write("lunarc.toml", `[project]
name = "camino"
tsconfig = "base.json"
source = "code"
output = "modules"
[compiler]
profile = "low-memory"
incremental = false
rojo = "shared.project.json"
[rojo]
parallel = false
[rojo.rio]
project = "forest.project.json"
output = "dist/lugar uno.rbxlx"
port = 40100
[rojo.fort]
`);
	assert.equal(cli(["build", "fort", "rio"]).status, 0);
	assert.equal(cli(["serve", "rio"]).status, 0);
	assert.equal(cli(["serve", "rio", "40101"]).status, 0);
	assert.equal(cli(["compile"]).status, 0);
	assert.equal(cli(["watch", "--use-polling"]).status, 0);
	const events = log();
	assert.equal(events.length, 7);
	assert.equal(events[0].threads, "1");
	assert.equal(events[0].config.extends, "./base.json");
	assert.deepEqual(events[0].config.include, ["code"]);
	assert.equal(events[0].config.compilerOptions.outDir, "modules");
	assert.equal(events[0].config.compilerOptions.incremental, false);
	assert.deepEqual(events[1].args, ["build", "fort.project.json", "-o", "fort.rbxlx"]);
	assert.deepEqual(events[2].args, ["build", "forest.project.json", "-o", "dist/lugar uno.rbxlx"]);
	assert.deepEqual(events[3].args, ["serve", "forest.project.json", "--address", "127.0.0.1", "--port", "40100"]);
	assert.equal(events[4].args.at(-1), "40101");
	assert.deepEqual(events[6].args.slice(-2), ["--watch", "--use-polling"]);
	assert.equal(read("base.json"), config);
	clean();
});

test("compiler and packaging failures propagate and cleanup only removes generated inputs", (t) => {
	const { cli, write, read, clean, log } = fixture(t);
	write("lunarc.toml", example);
	assert.equal(cli(["build"], { FAIL_COMPILER: "17" }).status, 17);
	assert.equal(log().length, 1);
	clean();
	assert.equal(cli(["build", "isla"], { FAIL_ROJO: "10" }).status, 10);
	clean();
	write(".lunarc.tsconfig.json", "owned by another session");
	assert.notEqual(cli(["build"]).status, 0);
	assert.equal(read(".lunarc.tsconfig.json"), "owned by another session");
});

test("invalid configurations and unknown maps fail before compilation", (t) => {
	const { cli, exists, write, clean } = fixture(t);
	for (const [config, expected] of [
		[example.replace("34873", "34872"), /Puerto/],
		[example.replace("mapas/Isla", ".\/mapas/Puerto"), /Salida duplicada/],
		[example.replace("mapas/Isla", "../Isla"), /relativa/],
		[example.replace("threads = 4", "threads = 0"), /threads/],
		[example.replace("balanced", "unknown"), /unknown/],
		[example.replace("parallel = true", 'parallel = "true"'), /parallel/],
		[example.replace('output = "out"', 'output = "src"'), /separadas/],
		[example.replace("34873", "65536"), /65536/],
		[example.replace("port = 34873", "prrt = 34873"), /prrt/],
		[example.replace('"shared"', '"wrong"'), /Rutas distintas/],
		["[rojo.test]", /test.project.json/],
		["[project", /TOML/],
	]) {
		write("lunarc.toml", config);
		const result = cli(["build"]);
		assert.notEqual(result.status, 0, config);
		assert.match(result.stderr, expected);
		clean();
	}
	write("lunarc.toml", example);
	assert.match(cli(["build", "puerto", "missing"]).stderr, /desconocido/);
	assert.match(cli(["build", "isla", "isla"]).stderr, /repetido/);
	assert.match(cli(["serve", "isla", "0"]).stderr, /65535/);
	assert(!exists("events"));
});

test("native check reads a custom config, reports diagnostics and never emits Luau", (t) => {
	if (!fs.existsSync(path.join(root, "target/fastrel/sloptor"))) return t.skip("requires ./lunarc setup");
	const { dir, write, exists, clean } = fixture(t);
	const check = () => spawnSync(launcher, ["check", dir, "--json"], { encoding: "utf8", timeout: 10000 });
	write("lunarc.toml", '[project]\ntsconfig = "types.json"\nsource = "code"\noutput = "generated"\n');
	write("types.json", '{"compilerOptions":{"strict":true,"target":"ESNext"}}');
	fs.mkdirSync(path.join(dir, "code"));
	write("code/start.ts", "const n: number = 'no';");
	const bad = check();
	assert.equal(bad.status, 1, bad.stderr);
	assert.equal(JSON.parse(bad.stdout).diagnostics[0].code, "TS2322");
	write("code/start.ts", "const n: number = 1;");
	const good = check();
	assert.equal(good.status, 0, good.stderr);
	assert.equal(JSON.parse(good.stdout).ok, true);
	assert(!exists("tsconfig.json"));
	assert(!exists("generated"));
	clean();
});
