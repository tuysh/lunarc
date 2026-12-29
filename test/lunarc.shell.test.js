import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";

import { launcher, sandbox } from "./lunarc.fixture.js";

test("help works without a project or compiler for every launcher command", (t) => {
	const { ok, cli, dir, file } = sandbox(t);
	const env = { LUNARC_BIN: file("absent") };
	const commands = ["setup", "completion", "list", "check", "compile", "watch", "build", "bench",
		"compare", "inspect", "dev", "serve", "new", "init", "test", "verify", "contract", "doctor", "rehearse", "syncback",
		"trace", "logs", "publish", "assets", "agent", "why", "analyze", "sourcemap", "editor", "lsp", "context", "skills", "skills search", "skills install",
		"scene", "scene demo", "scene list", "scene place", "scene mcp", "scene intent", "scene kit", "scene plugin",
		"lighting", "lighting kit", "lighting audit", "lighting pbr", "lighting probe", "lighting trial", "lighting diff", "lighting viewer", "profile", "profile probe", "profile diff",
		"editor status", "editor zed", "editor neovim", "editor vscode",
		"model", "model check", "model map", "model view", "tunnel", "mcp", "studio", "studio open",
		"ui", "ui probe", "ui devices", "ui sweep", "ui check", "smoke", "smoke prepare", "smoke check",
		"studio plugin", "mcp setup", "mcp status", "mcp run", "mcp config", "mcp repair", "mcp test"];
	for (const line of commands) {
		const words = line.split(" ");
		const help = ok(["help", ...words], { env });
		assert.match(help, /--help|--check/);
		assert.equal(help, ok([...words, "--help"], { env }));
	}
	assert.notEqual(cli(["help", "new", "by-mistake"]).status, 0);
	assert.notEqual(cli(["help", "studio", "--install"]).status, 0);
	assert.deepEqual(fs.readdirSync(dir), []);
});

test("Tab completes commands, enum flags and project maps without launching code", (t) => {
	const { file, dir, write, ok } = sandbox(t);
	ok(["new", "game", "--yes", "--language", "luau", "--template", "multiplace"]);
	write("do-not-run", "#!/bin/sh\ntouch '" + file("called") + "'\nexit 1\n", 0o755);
	const env = { LUNARC_BIN: file("do-not-run"), LUNARC_ROJO: file("do-not-run") };
	const game = file("game/src/lobby/server");
	// The Fish protocol can additionally ask the shell to complete local paths.
	const complete = (line, cwd = game) => ok(["__complete_word__", "--shell", "fish", "--line", "lunarc " + line],
		{ env, cwd }).split("\n").filter((line) => line && !line.startsWith("\x01")).map((item) => item.split("\t")[0]);
	assert.deepEqual(complete("ne"), ["new"]);
	for (const line of ["new --editor ", "init --editor ", "editor status --editor "]) {
		assert.deepEqual(complete(line), ["neovim", "vscode", "zed"]);
	}
	assert.deepEqual(complete("scene "), ["demo", "intent", "kit", "list", "mcp", "place", "plugin"]);
	assert.deepEqual(complete("lighting "), ["audit", "diff", "kit", "pbr", "probe", "trial", "viewer"]);
	assert(complete("lighting diff --reg").includes("--region"));
	assert(complete("lighting probe --sel").includes("--selection"));
	assert(complete("lighting pbr --fo").includes("--focus"));
	assert(complete("agent --pb").includes("--pbr"));
	assert(complete("agent --lig").includes("--lighting"));
	assert.deepEqual(complete("scene place --side "), ["back", "front", "left", "right"]);
	assert.deepEqual(complete("editor "), ["neovim", "nvim", "status", "vscode", "zed"]);
	assert(complete("lsp --ini").includes("--init-map"));
	assert.deepEqual(complete("ui check --min-"), ["--min-button", "--min-screens"]);
	assert(complete("ui probe --lab").includes("--label"));
	assert(complete("ui devices --ret").includes("--return"));
	assert(complete("ui sweep --tab").includes("--tablet"));
	assert(complete("agent --ui").includes("--ui"));
	assert(complete("dev --sou").includes("--sourcemap"));
	assert(complete("setup --off").includes("--offline"));
	assert(complete("setup --ver").includes("--verify"));
	assert.deepEqual(complete("agent --config "), ["claude", "codex", "cursor", "json", "vscode", "zed"]);
	assert(complete("assets --max").includes("--max-uploads"));
	assert(complete("inspect --ht").includes("--html"));
	assert(complete("help ").includes("inspect"));
	assert.deepEqual(complete("context --place "), ["game", "lobby"]);
	assert.deepEqual(complete("new --skills-pack "), ["all", "core", "design", "lean", "quality", "systems"]);
	assert.deepEqual(complete("new --mcp "), ["none", "remote", "tuxblox", "vinegar"]);
	assert.deepEqual(complete("new --template "), ["game", "multiplace", "tutorial"]);
	assert.deepEqual(complete("studio open --launcher tux"), ["tuxblox", "tuxblox-flatpak"]);
	assert.deepEqual(complete("dev "), ["game", "lobby"]);
	assert.deepEqual(complete("serve lo"), ["lobby"]);
	assert.deepEqual(complete("build game "), ["lobby"]);
	assert.deepEqual(complete("build game ", dir), ["game", "lobby"]);
	assert.deepEqual(complete("dev game ", dir), ["game", "lobby"]);
	for (const cmd of ["why", "trace", "logs", "publish", "smoke prepare", "editor status", "analyze", "contract", "syncback", "sourcemap", "studio open", "tunnel"]) {
		assert.deepEqual(complete(cmd + " --place "), ["game", "lobby"], cmd);
	}
	assert.deepEqual(complete("trace --project game --place ", dir), ["game", "lobby"]);
	assert.deepEqual(complete("trace --project missing --place "), []);
	write("game/lunarc.toml", '[rojo]\nparallel=true\n[rojo."bad$(touch called)"]\n[rojo.good]\n');
	assert.deepEqual(complete("dev "), ["good"]);
	write("game/lunarc.toml", "[unfinished");
	assert.deepEqual(complete("dev "), []);
	assert(!fs.existsSync(file("called")));
	assert(!fs.existsSync(file("game/dist")));
});

test("completion emits a working Bash function and never replaces a foreign file or symlink", (t) => {
	const { file, write, read, dir, ok, cli } = sandbox(t);
	const env = {
		PATH: path.dirname(launcher) + ":" + process.env.PATH, HOME: file("private home"),
		XDG_DATA_HOME: file("private data"), XDG_CONFIG_HOME: file("private config"),
		BASH_COMPLETION_USER_DIR: file("bash data"), ZDOTDIR: file("private zsh"),
	};
	for (const shell of ["bash", "zsh", "fish", "elvish", "nu", "pwsh"]) {
		assert.match(ok(["completion", shell], { env }), /__complete_word__/);
	}
	const proc = spawnSync("bash", ["--norc", "--noprofile", "-c", [
		"source <(lunarc completion bash)",
		'COMP_LINE="lunarc new --mcp vin"',
		"COMP_POINT=${#COMP_LINE}",
		"COMP_WORDS=(lunarc new --mcp vin)",
		"COMP_CWORD=3",
		"_usage_complete_lunarc",
		'printf "%s" "$COMPREPLY"',
	].join("\n")], { env: { ...process.env, ...env }, cwd: dir, encoding: "utf8", timeout: 5000 });
	assert.equal(proc.status, 0, proc.stderr);
	assert.equal(proc.stdout, "vinegar");
	const args = ["completion", "fish", "--install"];
	const dest = "private config/fish/completions/lunarc.fish";
	assert.match(ok(args, { env }), /Instalado/);
	assert.equal(read(dest), ok(["completion", "fish"], { env }));
	assert.match(ok(args, { env }), /Sin cambios/);
	write(dest, "my hand-written completion");
	assert.notEqual(cli(args, { env }).status, 0);
	assert.equal(read(dest), "my hand-written completion");
	fs.unlinkSync(file(dest));
	fs.symlinkSync(file("foreign"), file(dest));
	assert.notEqual(cli(args, { env }).status, 0);
	assert(fs.lstatSync(file(dest)).isSymbolicLink());
	assert(!fs.existsSync(file("foreign")));
	assert(!fs.existsSync(file("private config/fish/config.fish")));
});
