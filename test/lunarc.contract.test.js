import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("verify enforces contracts on the actual Luau build, including renamed copies and per-place budgets", (t) => {
	const { file, ok, read, write, cli } = sandbox(t);
	ok(["new", "Islas", "--language", "luau", "--template", "multiplace", "--yes"]);
	const options = { cwd: file("Islas/src/lobby/server"), timeout: 30000 };
	const path = "Islas/lunarc.toml";
	const rules = `
[[contract.require]]
path = ["ReplicatedStorage", "Shared", "config"]
class = "ModuleScript"
[[contract.require]]
place = "game"
path = ["ServerScriptService", "Game", "Economía"]
class = "ModuleScript"
private = true
[[contract.forbid]]
place = "lobby"
path = ["ServerScriptService", "Game"]
[[contract.budget]]
place = "game"
max_bytes = 10240
max_shared_bytes = 4096
`;
	const config = read(path).replace("game.rbxlx", "game.rbxl") + rules;
	write(path, config);
	const secret = 'return { password = "SERVER-ONLY-TEST" }\n';
	const server = "Islas/src/game/server/Economía.luau";
	const shared = "Islas/src/shared/alias.luau";
	write(server, secret);
	write("Islas/dist/lobby.rbxlx", "original");
	const args = ["verify", "--json"];
	const result = JSON.parse(ok(args, options));
	const stages = result.steps.filter(s => s.kind === "contract");
	assert.deepEqual(stages.map(s => [s.target, s.summary.rules]), [["lobby", 2], ["game", 3]]);
	assert(stages.every(s => s.code === 0 && s.issues.length === 0 && s.summary.sharedBytes > 0));
	assert.equal(read("Islas/dist/lobby.rbxlx"), "original");
	assert(!fs.existsSync(file("Islas/dist/game.rbxl")));
	const failed = () => {
		const proc = cli(args, options);
		assert.equal(proc.status, 1, proc.stderr + proc.stdout);
		assert.doesNotMatch(proc.stdout + proc.stderr, /SERVER-ONLY-TEST/);
		const report = JSON.parse(proc.stdout);
		const last = report.steps.at(-1);
		assert.equal(last.kind, "contract");
		assert.equal(last.target, "game");
		assert.equal(last.code, 1);
		return last.issues;
	};
	write(shared, secret);
	const [copy] = failed();
	assert.deepEqual(copy, { section: "require", index: 2, path: ["ReplicatedStorage", "Shared", "alias"], kind: "privateCopy" });
	fs.unlinkSync(file(server));
	assert.equal(failed()[0].kind, "missing");
	fs.renameSync(file(shared), file(server));
	const { sourceBytes, sharedBytes } = stages[1].summary;
	const limits = (n) => config.replace("10240", String(sourceBytes - n)).replace("4096", String(sharedBytes - n));
	write(path, limits(1));
	const over = failed();
	assert.deepEqual(over.map(s => s.kind), ["maxBytes", "maxSharedBytes"]);
	assert.equal(over[1].actual, sharedBytes);
	assert.equal(over[1].expected, sharedBytes - 1);
	write(path, limits(0));
	ok(["build"], options);
	assert.notEqual(cli(["contract", "--input", "../../../dist/game.rbxl"], options).status, 0);
	const contract = ["contract", "--input", "../../../dist/game.rbxl", "--place", "game"];
	assert.deepEqual(JSON.parse(ok([...contract, "--json"], options)).summary, stages[1].summary);
	assert.match(ok(contract, options), /Contrato · game/);
});

function studioPlace() {
	let id = 0;
	const node = (type, name, children = "", properties = "") =>
		`<Item class="${type}" referent="R${id++}"><Properties><string name="Name">${name}</string>` +
		properties + "</Properties>" + children + "</Item>";
	const body = '<ProtectedString name="Source">error("NEVER-RUN-THIS")</ProtectedString>';
	const server = node("ServerScriptService", "ServerScriptService",
		node("Script", "boot", "", body + '<bool name="Disabled">true</bool>'));
	const folder = children => node("Folder", "Folder", children);
	const shared = node("ReplicatedStorage", "ReplicatedStorage",
		node("RemoteEvent", "Jump.v2/request") + folder("") + folder(node("RemoteEvent", "Extra")));
	const misleading = node("Folder", "ServerStorage", node("ModuleScript", "Private", "", body));
	return '<roblox version="4">' + server + shared + misleading + "</roblox>";
}

test("contract checks saved instances, ambiguous ancestors, classes, Disabled and real service classes without executing scripts", (t) => {
	const { file, ok, read, write, cli } = sandbox(t);
	ok(["new", "Demo", "--language", "luau", "--yes"]);
	write("Studio save.rbxlx", studioPlace());
	const args = ["contract", "Demo", "--input", "Studio save.rbxlx"];
	assert.match(cli(args).stderr, /Faltan reglas/);
	const base = read("Demo/lunarc.toml") + `
[[contract.require]]
path = ["ReplicatedStorage", "Jump.v2/request"]
class = "RemoteEvent"
[[contract.require]]
path = ["ServerScriptService", "boot"]
class = "Script"
enabled = false
private = true
`;
	write("Demo/lunarc.toml", base + `
[[contract.require]]
path = ["ReplicatedStorage", "Folder", "Extra"]
[[contract.require]]
path = ["ServerStorage", "Private"]
private = true
enabled = true
[[contract.forbid]]
path = ["ReplicatedStorage", "Folder", "Extra"]
`);
	const failed = cli([...args, "--json"]);
	assert.equal(failed.status, 1, failed.stderr);
	assert.doesNotMatch(failed.stdout + failed.stderr, /NEVER-RUN-THIS/);
	const result = JSON.parse(failed.stdout);
	assert.equal(result.summary.rules, 5);
	assert.equal(result.summary.violations, 5);
	assert.deepEqual(result.issues.map(i => i.kind), ["ambiguous", "notRunnable", "notPrivate", "forbidden", "privateCopy"]);
	write("Demo/lunarc.toml", base.replace("RemoteEvent", "RemoteFunction").replace("enabled = false", "enabled = true"));
	const { issues } = JSON.parse(cli([...args, "--json"]).stdout);
	assert.deepEqual(issues.map(i => i.kind), ["class", "enabled", "privateCopy"]);
	assert.equal(issues[1].actual, false);
	assert.equal(issues[1].expected, true);
	assert.equal(issues[0].actual, "RemoteEvent");
	assert.deepEqual(issues[0].path, ["ReplicatedStorage", "Jump.v2/request"]);
	const text = cli(args);
	assert.match(text.stdout, /desactivado/);
	assert.doesNotMatch(text.stdout + text.stderr, /NEVER-RUN-THIS/);
	write("Demo/lunarc.toml", base.replace("private = true", "private = false"));
	const saved = read("Studio save.rbxlx");
	assert(JSON.parse(ok([...args, "--json"])).ok);
	assert.equal(read("Studio save.rbxlx"), saved);
	assert(!fs.existsSync(file("Demo/dist")));
});

test("bad contract definitions fail before running tests and large failure lists stay valid JSON", (t) => {
	const { file, cli, ok, write, read } = sandbox(t);
	ok(["new", "Demo", "--language", "luau", "--yes"]);
	const base = read("Demo/lunarc.toml");
	const args = ["verify", "Demo", "--json"];
	write("Demo/tests/marker.test.luau", 'require("@lune/fs").writeFile("ran", "1")');
	for (const rule of [
		'[[contract.require]]\nplace = "typo"\npath = ["x"]',
		'[[contract.require]]\npath = []',
		'[[contract.forbid]]\npath = ["A",""]',
		'[[contract.require]]\npath = ["x"]\nclass = ""',
		'[[contract.budget]]\nmax_bytes = 9007199254740992',
		'[[contract.budget]]\nmax_byte = 100',
		'[[contract.budget]]',
	]) {
		write("Demo/lunarc.toml", base + "\n" + rule + "\n");
		const result = cli(args);
		assert.equal(result.status, 2, rule + result.stderr + result.stdout);
		assert.deepEqual(JSON.parse(result.stdout).steps, []);
		assert(!fs.existsSync(file("Demo/ran")));
	}
	write("Demo/lunarc.toml", base + ("\n[[contract.require]]\npath = [\"missing\"]\n").repeat(1200));
	const result = cli(args, { timeout: 30000 });
	assert.equal(result.status, 1, result.stderr + result.stdout.slice(0, 256));
	const report = JSON.parse(result.stdout).steps.at(-1);
	assert.equal(report.summary.violations, 1200);
	assert(report.summary.truncated && report.issues.length > 0 && report.issues.length < 1200);
});
