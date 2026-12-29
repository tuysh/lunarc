import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import test from "node:test";

import { launcher, sandbox } from "./lunarc.fixture.js";

const game = "Islas & Mar";
const settings = ".zed/settings.json";
const tasks = ".zed/tasks.json";
const active = ".lunarc/sourcemap.json";
const privateValue = "PRIVATE-DO-NOT-PRINT";
const zed = ["--editor", "zed"];

function setup(t, ...options) {
	const box = sandbox(t);
	const { cli, ok, file } = box;
	ok(["new", game, "--language", "luau", "--yes", ...options]);
	const dir = file(game);
	const report = (status, args = [], env = {}) => {
		const result = cli(["editor", "status", game, "--json", ...args], { env });
		assert.equal(result.status, status, result.error ?? result.stderr + result.stdout);
		assert.equal(result.stderr, "");
		assert(!result.stdout.includes(dir));
		assert(!result.stdout.includes(privateValue));
		const data = JSON.parse(result.stdout);
		assert.equal(data.schemaVersion, 1);
		assert.equal(data.kind, "editor");
		assert.equal(data.ok, status === 0);
		return data;
	};
	return { ...box, dir, report };
}

test("status identifies the active place, ignores order and body edits but detects a changed instance tree", t => {
	const { cli, ok, read, file, write, dir, report } = setup(t, ...zed, "--template", "multiplace");
	const missing = report(1);
	assert.deepEqual(missing.profiles, { zed: { [settings]: "current", [tasks]: "current" } });
	assert.equal(missing.sourcemap.state, "missing");
	assert.deepEqual(missing.next, ["lunarc list"]);
	assert.deepEqual(report(1, ["--place", "lobby"]).next, ["lunarc sourcemap --place lobby --write"]);
	assert(!fs.existsSync(file(game, active)));
	assert.match(cli(["editor", "status", game, "--place", "missing"]).stderr, /missing/);
	ok(["sourcemap", game, "--place", "lobby", "--write"]);
	const raw = read(game, active);
	const wanted = report(1, ["--place", "game"]);
	assert.equal(wanted.sourcemap.state, "otherPlace");
	assert.equal(wanted.sourcemap.activePlace, "lobby");
	assert.equal(wanted.sourcemap.selectedPlace, "game");
	assert.deepEqual(wanted.next, ["lunarc sourcemap --place game --write"]);
	assert.equal(read(game, active), raw);
	const current = report(0);
	assert.equal(current.sourcemap.state, "current");
	assert.equal(current.sourcemap.activePlace, "lobby");
	assert.equal(current.sourcemap.savedScripts, current.sourcemap.expectedScripts);
	assert(current.sourcemap.savedScripts > 0);
	assert.deepEqual(current.next, []);
	assert.match(ok(["editor", "status"], { cwd: file(game, "src/shared") }), /Lugar guardado · lobby/);
	const map = JSON.parse(raw);
	map.children.reverse();
	write(game + "/" + active, JSON.stringify(map));
	write(game + "/src/shared/config.luau", "return { value = 5 }\n");
	write(game + "/src/game/server/otro.luau", "return true\n");
	write(game + "/src/lobby/shared/unused.luau", "return true\n");
	assert.deepEqual(report(0), current);
	write(game + "/src/lobby/server/útil.luau", "return true\n");
	const outdated = report(1);
	assert.equal(outdated.sourcemap.state, "stale");
	assert.equal(outdated.sourcemap.expectedScripts, outdated.sourcemap.savedScripts + 1);
	assert.deepEqual(outdated.next, ["lunarc sourcemap --place lobby"]);
	assert.equal(read(game, active), JSON.stringify(map));
	fs.unlinkSync(file(game, "src/lobby/server/útil.luau"));
	map.children[0].className = "Changed";
	write(game + "/" + active, JSON.stringify(map));
	assert.equal(report(1).sourcemap.state, "stale");
	map.children[0].className = JSON.parse(raw).children.at(-1).className;
	map.children.push(map.children[0]);
	write(game + "/" + active, JSON.stringify(map));
	assert.equal(report(1).sourcemap.state, "stale");
	assert.deepEqual(fs.readdirSync(dir).filter(f => f.startsWith(".lunarc-")), []);
});

test("status accepts extra JSONC preferences and tasks, warns about changed commands and never runs project code", t => {
	const { ok, cli, file, read, write, report } = setup(t);
	ok(["sourcemap", game, "--write"]);
	const absent = report(1);
	assert.deepEqual(absent.profiles, {});
	assert.deepEqual(absent.next, ["lunarc help editor"]);
	assert.deepEqual(report(1, zed).next, ["lunarc editor zed"]);
	assert.deepEqual(JSON.parse(ok(["editor", "--print", "zed", game])), JSON.parse(ok(["editor", "zed", game, "--print"])));
	assert.match(cli(["editor", "status", game, "--print"]).stderr, /--json/);
	for (const kind of ["zed", "nvim", "vscode"]) ok(["editor", kind, game]);
	const original = report(0);
	assert.deepEqual(Object.keys(original.profiles), ["neovim", "vscode", "zed"]);
	assert.equal(report(0, ["--editor", "nvim"]).profiles.neovim[".nvim.lua"], "current");
	const config = JSON.parse(read(game, settings));
	const list = JSON.parse(read(game, tasks));
	config.file_scan_inclusions.push(".extra");
	config.extra = privateValue;
	list.reverse();
	list.unshift({ label: "personal", command: "echo", args: [privateValue] });
	write(game + "/" + settings, "// Preference\n" + JSON.stringify(config).slice(0, -1) + ",}\n");
	write(game + "/" + tasks, JSON.stringify(list));
	assert.deepEqual(report(0, zed).profiles.zed, { [settings]: "compatible", [tasks]: "compatible" });
	const opts = JSON.parse(read(game, ".vscode/extensions.json"));
	opts.recommendations.push("someone.extra");
	write(game + "/.vscode/extensions.json", JSON.stringify(opts));
	assert.equal(report(0, ["--editor", "vscode"]).profiles.vscode[".vscode/extensions.json"], "compatible");
	list[1].args.push("extra");
	write(game + "/" + tasks, JSON.stringify(list));
	assert.equal(report(1, zed).profiles.zed[tasks], "custom");
	list[1].args.pop();
	list.push(list[1]);
	write(game + "/" + tasks, JSON.stringify(list));
	assert.equal(report(1, zed).profiles.zed[tasks], "custom");
	write(game + "/" + settings, "[".repeat(10000) + privateValue);
	write(game + "/.nvim.lua", 'os.execute("touch called") -- ' + privateValue);
	const custom = report(0); // The VS Code profile remains usable.
	assert.equal(custom.profiles.zed[settings], "invalid");
	assert.equal(custom.profiles.neovim[".nvim.lua"], "custom");
	assert.deepEqual(report(1, ["--editor", "neovim"]).next, ["lunarc editor neovim --print"]);
	const printed = cli(["editor", "status", game, "--editor", "neovim"]);
	assert.equal(printed.status, 1);
	assert(!printed.stdout.includes(privateValue));
	assert(!fs.existsSync(file(game, "called")));
	assert(!fs.existsSync(file("called")));
	assert.equal(read(game, tasks), JSON.stringify(list));
});

test("status avoids links, special files and untrusted map paths and does not modify a bad map", t => {
	const { ok, file, write, read, report } = setup(t, ...zed);
	ok(["sourcemap", game, "--write"]);
	const path = game + "/" + active;
	const valid = read(path);
	const map = JSON.parse(valid);
	map.filePaths = ["../../" + privateValue];
	write(path, JSON.stringify(map));
	write("decoy", "#!/bin/sh\ntouch called\n", 0o755);
	assert.equal(report(1, zed, { LUNARC_ROJO: file("decoy") }).sourcemap.state, "unknown");
	assert(!fs.existsSync(file(game, "called")));
	assert.equal(read(path), JSON.stringify(map));
	write(path, "{");
	assert.equal(report(1).sourcemap.state, "invalid");
	assert.equal(read(path), "{");
	write(path, valid);
	const missing = report(1, [], { LUNARC_ROJO: file("absent"), LUNARC_LUAU_TYPES: file("decoy") });
	assert.equal(missing.tools.rojo, false);
	assert.equal(missing.tools.robloxTypes, false);
	assert.equal(missing.sourcemap.state, "unavailable");
	assert.deepEqual(missing.next, ["lunarc doctor"]);
	fs.unlinkSync(file(path));
	fs.symlinkSync(file("decoy"), file(path));
	write(game + "/" + tasks, " ".repeat(1024 * 1024 + 1));
	fs.unlinkSync(file(game, settings));
	assert.equal(spawnSync("mkfifo", [file(game, settings)]).status, 0);
	const blocked = report(1);
	assert.equal(blocked.sourcemap.state, "unreadable");
	assert.deepEqual(blocked.profiles.zed, { [settings]: "unreadable", [tasks]: "unreadable" });
	fs.renameSync(file(game, ".zed"), file("other"));
	fs.symlinkSync(file("other"), file(game, ".zed"));
	assert.deepEqual(report(1), blocked);
	assert.equal(read("decoy"), "#!/bin/sh\ntouch called\n");
});

test("aliases that share one external Rojo project require explicit selection", t => {
	const { ok, write, report } = setup(t);
	write(game + "/lunarc.toml", '[project]\nlanguage="luau"\n[rojo.a]\nproject="maps/x.project.json"\n[rojo.b]\nproject="maps/x.project.json"\n');
	write(game + "/maps/x.project.json", JSON.stringify({
		name: "Externo", tree: { $className: "DataModel", ServerScriptService: { $path: "../src" } },
	}));
	ok(["editor", "zed", game]);
	ok(["sourcemap", game, "--place", "a", "--write"]);
	const ambiguous = report(1).sourcemap;
	assert.equal(ambiguous.state, "ambiguous");
	assert.equal(ambiguous.activePlace, null);
	for (const alias of ["a", "b"]) {
		const resolved = report(0, ["--place", alias]).sourcemap;
		assert.equal(resolved.state, "current");
		assert.equal(resolved.activePlace, null);
		assert.equal(resolved.selectedPlace, alias);
	}
});

test("a TypeScript status request checks existing output and dependencies without invoking the compiler", t => {
	const { ok, cli, file, write } = sandbox(t);
	ok(["new", game, "--language", "typescript", "--yes", ...zed]);
	write("compiler", "#!/bin/sh\ntouch called\nexit 1\n", 0o755);
	const run = () => {
		const result = cli(["editor", "status", game, "--json"], { env: { LUNARC_BIN: file("compiler") } });
		assert.equal(result.status, 1, result.stderr);
		return JSON.parse(result.stdout);
	};
	const absent = run();
	assert.equal(absent.tools.server, "sloptor");
	assert.equal(absent.tools.serverFound, true);
	assert.equal(absent.tools.rbxtsPackages, false);
	assert.equal(absent.sourcemap.state, "missingOutput");
	assert(absent.next.includes("lunarc compile"));
	assert(!fs.existsSync(file(game, "out")));
	fs.mkdirSync(file(game, "node_modules/@rbxts"), { recursive: true });
	fs.mkdirSync(file(game, "out"));
	const missing = run();
	assert.equal(missing.tools.rbxtsPackages, true);
	assert.equal(missing.sourcemap.state, "missing");
	assert(!fs.existsSync(file(game, "called")));
	assert(!fs.existsSync(file("called")));
});

test("Zed context servers are independent snippets and never replace the settings file", t => {
	const { ok, file, read } = setup(t, ...zed);
	const before = read(game, settings);
	for (const [name, args, config] of [
		["roblox-studio", ["mcp", "run"], ["mcp", "config", "--format", "zed"]],
		["lunarc", ["agent"], ["agent", "--config", "zed"]],
	]) {
		const result = JSON.parse(ok([...config, game]));
		assert.deepEqual(result, { context_servers: { [name]: {
			command: fs.realpathSync(launcher), args: [...args, file(game)],
		} } });
	}
	assert.equal(read(game, settings), before);
	assert(!fs.existsSync(file(game, ".mcp.json")));
});
