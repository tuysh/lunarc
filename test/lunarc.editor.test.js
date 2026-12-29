import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("VS Code tasks are opt-in, portable, and use the selected place without a shell or an auto-start hook", (t) => {
	const { file, ok, read } = sandbox(t);
	ok(["new", "mi juego", "--template", "multiplace", "--language", "luau", "--yes"]);
	const cwd = file("mi juego");
	const files = JSON.parse(ok(["editor", "vscode", "--print"], { cwd }));
	assert(!fs.existsSync(file("mi juego/.vscode")));
	ok(["editor", "vscode", "mi juego"]);
	for (const [name, value] of Object.entries(files)) {
		assert.deepEqual(JSON.parse(read("mi juego", name)), value);
		assert(!JSON.stringify(value).includes(cwd));
	}
	const { tasks, version } = files[".vscode/tasks.json"];
	assert.equal(version, "2.0.0");
	assert.deepEqual(tasks.find(task => task.args.includes("--watch")).args, ["test", "--watch"]);
	assert.equal(tasks.filter(task => task.args.includes("--watch")).length, 1);
	assert(tasks.some((task) => task.args[0] === "verify"));
	assert.equal(files[".vscode/tasks.json"].inputs[0].id, "lunarcTrace");
	assert.deepEqual(tasks.find((task) => task.args[0] === "trace").args, ["trace", "--", "${input:lunarcTrace}"]);
	assert.deepEqual(tasks.filter(task => task.args[0] === "logs").map(task => task.args), [
		["logs", "--follow", "--frames-only", "--place", "lobby"],
		["logs", "--follow", "--frames-only", "--place", "game"],
	]);
	assert.equal(new Set(tasks.map((v) => v.label)).size, tasks.length);
	for (const task of tasks) {
		assert.equal(task.type, "process");
		assert.equal(task.command, "lunarc");
		assert.equal(task.options.cwd, "${workspaceFolder}");
		assert.equal(task.runOptions, undefined);
		assert(!task.args.includes("--tunnel"));
	}
	assert.deepEqual(tasks.filter((task) => task.args[0] === "dev").map((task) => task.args), [
		["dev", "lobby", "--build", "--sourcemap"],
		["dev", "lobby", "--build", "--sourcemap", "--safe-sync"],
		["dev", "game", "--build", "--sourcemap"],
		["dev", "game", "--build", "--sourcemap", "--safe-sync"],
	]);
	const settings = files[".vscode/settings.json"];
	assert.equal(settings["luau-lsp.sourcemap.autogenerate"], false);
	assert.equal(settings["luau-lsp.sourcemap.sourcemapFile"], ".lunarc/sourcemap.json");
	assert.equal(settings["luau-lsp.types.robloxSecurityLevel"], "None");
	assert(!settings["typescript.tsdk"]);
	assert.deepEqual(files[".vscode/extensions.json"].recommendations, ["JohnnyMorganz.luau-lsp", "evaera.vscode-rojo"]);
	const generation = tasks.find((task) => task.args[0] === "sourcemap");
	ok(generation.args, { cwd });
	assert.equal(JSON.parse(read("mi juego", settings["luau-lsp.sourcemap.sourcemapFile"])).name, "mi juego-lobby");
	const why = tasks.find((task) => task.args[0] === "why");
	const result = ok(why.args.map((arg) => arg === "${file}" ? file("mi juego/src/shared/config.luau") : arg), { cwd });
	assert.match(result, /ReplicatedStorage\/Shared\/config/);
});

test("editor and MCP files are independent, existing settings and symlinks are preserved", (t) => {
	const { file, ok, cli, read, write } = sandbox(t);
	const env = { XDG_CONFIG_HOME: file("config") };
	ok(["new", "game", "--editor", "vscode", "--mcp", "remote", "--host", "estudio",
		"--client", "vscode", "--yes"], { env });
	const mcp = read("game/.vscode/mcp.json");
	const settings = JSON.parse(read("game/.vscode/settings.json"));
	assert.equal(settings["typescript.tsdk"], "node_modules/typescript/lib");
	const watches = JSON.parse(read("game/.vscode/tasks.json")).tasks.filter(task => task.args.includes("--watch"));
	assert.deepEqual(watches.map(task => task.args), [["test", "--watch"], ["test", "--watch", "--no-compile"]]);
	assert(!JSON.parse(read("game/.vscode/tasks.json")).tasks.some((task) => task.args.includes("analyze")));
	assert(!JSON.parse(read("game/.vscode/tasks.json")).tasks.some((task) => task.args.includes("--safe-sync")));
	write("game/.vscode/settings.json", "// my config");
	fs.unlinkSync(file("game/.vscode/tasks.json"));
	fs.symlinkSync(file("target"), file("game/.vscode/tasks.json"));
	const existing = cli(["editor", "vscode", "game"], { env });
	assert.equal(existing.status, 0);
	assert.match(existing.stderr, /--print/);
	assert.equal(read("game/.vscode/settings.json"), "// my config");
	assert.equal(read("game/.vscode/mcp.json"), mcp);
	assert(!fs.existsSync(file("target")));
	ok(["new", "old", "--yes"]);
	fs.mkdirSync(file("elsewhere"));
	fs.symlinkSync(file("elsewhere"), file("old/.vscode"));
	assert.notEqual(cli(["editor", "vscode", "old"]).status, 0);
	assert.deepEqual(fs.readdirSync(file("elsewhere")), []);
	assert.notEqual(cli(["new", "nope", "--editor", "missing", "--yes"]).status, 0);
	assert(!fs.existsSync(file("nope")));
});

function matchProblem(pattern, output) {
	const result = {};
	const lines = output.split(/\r?\n/);
	let next = 0;
	for (const { regexp, ...fields } of [pattern].flat()) {
		const re = new RegExp(regexp);
		const index = lines.findIndex((s, i) => i >= next && re.test(s));
		assert.notEqual(index, -1, output);
		if (next) assert.equal(index, next);
		next = index + 1;
		const groups = lines[index].match(re);
		for (const [name, n] of Object.entries(fields)) result[name] = groups[n];
	}
	return result;
}

test("VS Code problem matchers locate actual syntax errors, Luau type errors and Sloptor diagnostics", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 for toolchain diagnostics",
	timeout: 130000,
}, (t) => {
	const { ok, cli, read, file, write } = sandbox(t);
	for (const language of ["luau", "typescript"]) {
		const luau = language === "luau";
		ok(["new", language, "--language", language, "--editor", "vscode", "--yes", ...(luau ? [] : ["--install"])],
			{ timeout: 90000 });
		const { tasks } = JSON.parse(read(language, ".vscode/tasks.json"));
		const check = tasks.find((task) => task.args[0] === "check");
		const source = "src/shared/config." + (luau ? "luau" : "ts");
		const options = { cwd: file(language), env: check.options.env };
		write(language + "/" + source, luau ? "local = 2" : 'export const projectName: string = 42;\n');
		const res = cli(check.args, options);
		assert.notEqual(res.status, 0);
		const error = matchProblem(check.problemMatcher.pattern, res.stderr + res.stdout);
		assert.equal(error.file, source);
		assert.equal(error.line, "1");
		assert(Number(error.column) > 0 && error.message);
		assert.equal(error.code, luau ? "LuauSyntax" : "TS2322");
		if (!luau) continue;
		write(language + "/" + source, '--!strict\nlocal wrong: string = 7\nreturn { projectName = "ok" }\n');
		const analyze = tasks.find((task) => task.args[0] === "analyze");
		const bad = cli(analyze.args, options);
		assert.notEqual(bad.status, 0);
		const [types, lint] = analyze.problemMatcher.map((m) => matchProblem(m.pattern, bad.stderr + bad.stdout));
		assert.equal(types.file, file(language, source));
		assert.equal(types.line, "2");
		assert.equal(types.code, "TypeError");
		assert.equal(lint.code, "LocalUnused");
		assert.equal(lint.file, source);
	}
});
