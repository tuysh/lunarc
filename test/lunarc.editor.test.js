import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";

import { launcher, sandbox } from "./lunarc.fixture.js";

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
	assert.deepEqual(tasks.filter(task => task.args.includes("--watch")).map(task => task.args), [
		["test", "--watch"],
		["sourcemap", "--place", "lobby", "--write", "--watch"],
		["sourcemap", "--place", "game", "--write", "--watch"],
	]);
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

test("Zed tasks use the checked place aliases and take the file and selection as data, outside the shell", (t) => {
	const { ok, file, read, write, cli } = sandbox(t);
	const project = "Café & puentes";
	const cwd = file(project);
	const options = { cwd };
	ok(["new", project, "--language", "luau", "--template", "multiplace", "--editor", "zed", "--yes"]);
	const proposal = JSON.parse(ok(["editor", "zed", "--print"], options));
	for (const [name, data] of Object.entries(proposal)) {
		assert.deepEqual(JSON.parse(read(project, name)), data);
		assert(!JSON.stringify(data).includes(cwd));
	}
	const settings = proposal[".zed/settings.json"];
	const server = settings.lsp["luau-lsp"];
	assert.deepEqual(server.binary, { path: "lunarc", arguments: ["lsp", "--stdio"] });
	assert.equal(server.settings.ext.fflags.sync, false);
	assert.equal(server.settings.ext.roblox.download_definitions, false);
	assert.equal(server.settings["luau-lsp"].types.robloxSecurityLevel, "None");
	const map = server.settings["luau-lsp"].sourcemap;
	assert.equal(map.autogenerate, false);
	assert.equal(map.sourcemapFile, ".lunarc/sourcemap.json");
	assert(settings.file_scan_inclusions.includes(map.sourcemapFile));
	const tasks = proposal[".zed/tasks.json"];
	const task = (key) => tasks.find(entry => entry.args[0] === key);
	for (const entry of tasks) {
		assert.equal(entry.cwd, "$ZED_WORKTREE_ROOT");
		assert.equal(entry.command, "lunarc");
		assert(entry.args.every(word => /^[\w.-]+$/.test(word)));
		assert(!entry.args.includes("--tunnel"));
	}
	assert.equal(new Set(tasks.map(entry => entry.label)).size, tasks.length);
	assert.equal(tasks.filter(entry => entry.args.includes("--safe-sync")).length, 2);
	assert.equal(task("why").env.LUNARC_EDITOR_FILE, "$ZED_FILE");
	assert.equal(task("trace").env.LUNARC_EDITOR_SELECTION, "$ZED_SELECTED_TEXT");
	const special = 'src/shared/$(touch intruso) "A B".luau';
	write(project + "/" + special, "return true\n");
	const active = file(project, special);
	const fromEditor = (key, env) => ok(task(key).args, { cwd, env });
	assert.match(fromEditor("why", { LUNARC_EDITOR_FILE: active }), /ReplicatedStorage\/Shared/);
	const trace = fromEditor("trace", { LUNARC_EDITOR_SELECTION: "$(touch intruso)\nServerScriptService.Game.main:5" });
	assert.match(trace, /src\/game\/server\/main\.server\.luau:5/);
	assert(!fs.existsSync(file(project, "intruso")));
	for (const key of ["why", "trace"]) {
		assert.notEqual(cli(task(key).args, options).status, 0);
		assert.notEqual(cli([...task(key).args, "extra"], options).status, 0);
	}
	assert(!fs.existsSync(file(project, ".lunarc")));
	for (const entry of tasks.filter(entry => entry.args[0] === "sourcemap" && !entry.args.includes("--watch"))) {
		ok(entry.args, options);
		assert.equal(JSON.parse(read(project, map.sourcemapFile)).name, project + "-" + entry.args[2]);
	}
});

test("Neovim and Zed profiles are opt-in on new and init and never overwrite executable settings or traverse links", (t) => {
	const { ok, file, cli, write, read } = sandbox(t);
	for (const [profile, generated] of [["neovim", ".nvim.lua"], ["zed", ".zed/settings.json"]]) {
		const args = ["new", profile, "--language", "luau", "--editor", profile, "--yes"];
		const preview = cli([...args, "--dry-run"]);
		assert.equal(preview.status, 0, preview.stderr);
		assert(preview.stderr.includes(generated));
		assert(!fs.existsSync(file(profile)));
		ok(args);
		assert.equal(preview.stdout, read(profile, "lunarc.toml"));
		const files = JSON.parse(ok(["editor", profile, profile, "--print"]));
		const value = files[generated];
		assert(!JSON.stringify(value).includes(file(profile)));
		if (profile === "neovim") {
			assert.equal(read(profile, generated), value);
			assert.equal(JSON.parse(ok(["editor", "nvim", profile, "--print"]))[generated], value);
			assert(value.includes('"--init-map"'));
			assert(!value.includes("set exrc"));
		} else {
			assert.deepEqual(value.lsp["luau-lsp"].binary.arguments, ["lsp", "--stdio", "--init-map"]);
		}
		write(profile + "/" + generated, "mi configuración");
		const second = cli(["editor", profile, profile]);
		assert.equal(second.status, 0);
		assert(second.stderr.includes("editor " + profile + " --print"));
		assert.equal(read(profile, generated), "mi configuración");
		const old = profile + " importado";
		write(old + "/src/server/ready.server.luau", "return true");
		const init = ["init", old, "--language", "luau", "--editor", profile, "--yes"];
		const plan = cli([...init, "--dry-run"]);
		assert(plan.stderr.includes(generated));
		assert(!fs.existsSync(file(old, generated)));
		ok(init);
		assert.equal(plan.stdout, read(old, "lunarc.toml"));
		assert(fs.existsSync(file(old, generated)));
	}
	ok(["new", "existing", "--language", "luau", "--yes"]);
	fs.symlinkSync(file("missing"), file("existing/.nvim.lua"));
	ok(["editor", "neovim", "existing"]);
	assert(!fs.existsSync(file("missing")));
	assert(fs.lstatSync(file("existing/.nvim.lua")).isSymbolicLink());
	write("import/src/module.lua", "return 42");
	fs.symlinkSync(file("existing"), file("import/.zed"));
	assert.notEqual(cli(["init", "import", "--editor", "zed", "--yes"]).status, 0);
	assert(!fs.existsSync(file("import/lunarc.toml")));
	assert(!fs.existsSync(file("existing/settings.json")));
	assert.notEqual(cli(["new", "both", "--yes", "--no-editor", "--editor", "zed"]).status, 0);
});

test("the last editor prompt tolerates EOF and never implies MCP, package installs or agent consent", (t) => {
	const { ok, cli, file, read } = sandbox(t);
	const choices = ["--name", "Isla", "--language", "luau", "--template", "game",
		"--mcp", "none", "--no-skills", "--interactive"];
	for (const name of ["old", "skip", "zed", "neovim"]) {
		const input = { old: "", skip: "no\n", zed: "no\nbad\nZED\n", neovim: "no\nnvim\n" }[name];
		const run = cli(["new", name, ...choices, ...(name === "skip" ? ["--no-editor"] : [])], { input });
		assert.equal(run.status, 0, run.stderr);
		assert.equal(run.stderr.includes("¿Preparar un editor"), name !== "skip");
		assert.equal(fs.existsSync(file(name, ".zed")), name === "zed");
		assert.equal(fs.existsSync(file(name, ".nvim.lua")), name === "neovim");
		for (const dir of [".codex", ".vscode", ".agents", "node_modules"]) assert(!fs.existsSync(file(name, dir)));
	}
	ok(["new", "ts", "--editor", "zed", "--language", "typescript", "--yes"]);
	const settings = JSON.parse(read("ts/.zed/settings.json"));
	assert.equal(settings.lsp.sloptor.initialization_options.typeErrors, false);
	assert.deepEqual(settings.lsp.sloptor.binary.arguments, ["lsp", "--stdio"]);
	assert(!read("ts/.zed/tasks.json").includes("--safe-sync"));
	assert(!read("ts/.zed/tasks.json").includes("analyze"));
	assert(read("ts/.zed/tasks.json").includes("--no-compile"));
});

test("real Neovim jumps into the selected place after an atomic map replacement without restarting LSP", {
	skip: !process.env.LUNARC_NVIM && "set LUNARC_NVIM=nvim (0.11 or newer)",
	timeout: 60000,
}, (t) => {
	const { file, ok, read, write } = sandbox(t);
	const root = "Islas & café";
	ok(["new", root, "--editor", "neovim", "--template", "multiplace", "--language", "luau", "--yes"]);
	let manifest = read(root, "lunarc.toml");
	for (const alias of ["lobby", "game"]) {
		const section = "[rojo." + alias + ".paths]";
		manifest = manifest.replace(section, section + '\n"ReplicatedStorage.Place" = "' + alias + '/shared"');
		write(root + "/src/" + alias + "/shared/mode.luau", 'return { name = "' + alias + '" }\n');
	}
	write(root + "/lunarc.toml", manifest);
	write("outside.luau", "return {}\n");
	write(root + "/src/shared/reader.luau", "--!strict\nlocal mode = require(game.ReplicatedStorage.Place.mode)\n" +
		"local location: Vector3 = Vector3.new(1, 2, 3)\nprint(mode.name, location)\nreturn mode\n");
	ok(["sourcemap", root, "--write", "--place", "lobby"]);
	const result = spawnSync(process.env.LUNARC_NVIM, ["--headless", "-u", "NONE", "-i", "NONE", "-n",
		"src/shared/reader.luau", "-c", "lua dofile(vim.env.LUNARC_NVIM_CASE)"], {
		cwd: file(root), timeout: 50000, encoding: "utf8",
		env: {
			...process.env, HOME: file("home"), XDG_CONFIG_HOME: file("config"), XDG_DATA_HOME: file("data"),
			XDG_STATE_HOME: file("state"), XDG_CACHE_HOME: file("cache"), PATH: path.dirname(launcher) + ":" + process.env.PATH,
			LUNARC_NVIM_CASE: path.resolve(import.meta.dirname, "lunarc.nvim.lua"),
		},
	});
	assert.equal(result.status, 0, [result.error, result.stdout, result.stderr].join("\n"));
});
