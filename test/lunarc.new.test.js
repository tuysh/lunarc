import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("new prompts for a name, folder and layout, accepts retries and never needs a TTY in CI", (t) => {
	const { file, cli, ok, read } = sandbox(t);
	const result = cli(["new", "--interactive", "--no-install"], { input: "Isla del Café\n\nwrong\n2\ntypescript\nnone\n" });
	assert.match(result.stderr, /MCP de Roblox Studio/);
	assert.equal(result.status, 0, result.stderr);
	assert.match(result.stderr, /Nombre del proyecto/);
	assert.match(result.stderr, /Elige una opción/);
	const dir = file("isla-del-cafe");
	const maps = JSON.parse(ok(["list", "--json"], { cwd: dir }));
	assert.equal(maps.name, "Isla del Café");
	assert.deepEqual(maps.places.map((p) => [p.alias, p.port]), [["lobby", 34872], ["game", 34873]]);
	assert.equal(JSON.parse(read("isla-del-cafe/package.json")).name, "isla-del-cafe");
	assert.match(read("isla-del-cafe/src/lobby/client/main.client.ts"), /\.\.\/\.\.\/shared\/config/);
	assert.match(read("isla-del-cafe/src/game/server/main.server.ts"), /SpawnLocation/);
	assert.match(read("isla-del-cafe/README.md"), /34873/);
	assert(!fs.existsSync(file("isla-del-cafe/node_modules")));
});

test("one-place template escapes names, accepts a blank repo and is safe to run twice", (t) => {
	const { file, ok, cli, read } = sandbox(t);
	const name = 'Aventura "Árbol" 🌳';
	fs.mkdirSync(file("game folder/.git"), { recursive: true });
	ok(["new", "game folder", "--name", name, "--port", "43001", "--profile", "low-memory", "--yes"]);
	const list = JSON.parse(ok(["list", "game folder", "--json"]));
	assert.equal(list.name, name);
	assert.equal(list.places[0].port, 43001);
	assert.match(read("game folder/lunarc.toml"), /low-memory/);
	assert.equal(read("game folder/src/shared/config.ts").trim(), `export const projectName = ${JSON.stringify(name)};`);
	const manifest = read("game folder/lunarc.toml");
	assert.notEqual(cli(["new", "game folder", "--yes"]).status, 0);
	assert.equal(read("game folder/lunarc.toml"), manifest);
	assert(fs.existsSync(file("game folder/.git")));
});

test("bad arguments, cancellation and existing files leave no partial scaffold", (t) => {
	const { file, cli, read, write } = sandbox(t);
	for (const args of [
		["--port", "0"], ["--template", "multiplace", "--port", "65535"],
		["--name", "   "], ["--name", "mal\nnombre"], ["--profile", "missing"], ["--template", "bad"],
		["--install", "--no-install"], ["--interactive"], ["--bad-flag"],
	]) {
		assert.notEqual(cli(["new", "missing", ...args]).status, 0, args.join(" "));
		assert(!fs.existsSync(file("missing")));
	}
	write("old/important", "untouched");
	assert.notEqual(cli(["new", "old"]).status, 0);
	assert.equal(read("old/important"), "untouched");
	fs.mkdirSync(file("other"));
	fs.symlinkSync("other", file("linked"));
	assert.notEqual(cli(["new", "linked"]).status, 0);
	assert.deepEqual(fs.readdirSync(file("other")), []);
});

test("init imports a named project and leaves existing configurations intact", (t) => {
	const { write, read, ok } = sandbox(t);
	write("old/game.project.json", "{}");
	write("old/tsconfig.json", "// JSONC\n{}");
	ok(["init", "--name", "Navío", "old", "--yes"]);
	assert.equal(JSON.parse(ok(["list", "old", "--json"])).name, "Navío");
	assert.equal(read("old/tsconfig.json"), "// JSONC\n{}");
	assert.equal(read("old/game.project.json"), "{}");
});

test("failed optional install preserves a complete project and explains how to retry", (t) => {
	const { write, cli, ok, read, file } = sandbox(t);
	write("bin/npm", '#!/bin/sh\nprintf "%s" "$*" > called\nexit 3\n', 0o755);
	const result = cli(["new", "later", "--install", "--yes"], { env: { PATH: file("bin") + ":" + process.env.PATH } });
	assert.notEqual(result.status, 0);
	assert.match(result.stderr, /npm install --ignore-scripts/);
	assert.match(read("later/called"), /^install --ignore-scripts/);
	assert.match(ok(["list", "later"]), /main/);
});

test("generated TypeScript compiles and packages isolated places using the installed tools", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 to install dependencies in a temporary project",
}, (t) => {
	const { ok, read, file } = sandbox(t);
	for (const template of ["game", "multiplace"]) {
		ok(["new", template, "--install", "--yes", "--template", template], { timeout: 120000 });
		const cwd = file(template);
		assert(JSON.parse(ok(["check", "--json"], { cwd })).ok);
		const tests = JSON.parse(ok(["test", "--json"], { cwd }));
		assert.equal(tests.passed, 1);
		assert.equal(tests.tests[0].file, "tests/config.test.luau");
		assert.match(ok(["test", "--no-compile"], { cwd }), /OK · tests\/config.test.luau/);
		const mounts = JSON.parse(ok(["why", "src/shared/config.ts", "--json"], { cwd })).mounts;
		assert.equal(mounts.length, template === "game" ? 1 : 2);
		assert.deepEqual(mounts[0].files, ["out/shared/config.luau"]);
		const map = JSON.parse(ok(["sourcemap", "--place", mounts[0].place, "--no-compile"], { cwd }));
		assert.equal(map.className, "DataModel");
		ok(["build"], { cwd });
		for (const map of JSON.parse(ok(["list", "--json"], { cwd })).places) {
			const xml = read(template, map.output);
			assert.match(xml, /class="LocalScript"/);
			assert.match(xml, /class="Script"/);
			assert.match(xml, /Servidor de /);
			if (template === "multiplace") {
				assert(!xml.includes(map.alias === "game" ? "Servidor de lobby" : "Servidor de game"));
			}
			ok(["compare", map.output, map.output], { cwd });
			const preview = JSON.parse(ok(["syncback", "--place", map.alias, "-i", map.output, "--json"], {
				cwd, env: { LUNARC_BIN: file("no-compiler") },
			}));
			assert(preview.dryRun && preview.typescript);
			assert.equal(preview.place, map.alias);
		}
	}
});

test("commands find the closest game from a subfolder, stop at Git boundaries and honor explicit paths", (t) => {
	const { file, ok, cli, read, write } = sandbox(t);
	const env = { XDG_CONFIG_HOME: file("settings") };
	ok(["new", "outer", "--language", "luau", "--mcp", "remote", "--host", "studio", "--yes"], { env });
	const nested = { cwd: file("outer/src/shared"), env };
	assert.equal(JSON.parse(ok(["list", "--json"], nested)).name, "outer");
	assert(JSON.parse(ok(["check", "--json"], nested)).ok);
	assert.equal(JSON.parse(ok(["mcp", "status", "--json"], nested)).provider, "remote");
	assert(JSON.parse(ok(["doctor", "--json"], nested)).checks.some((check) => check.id === "project"));
	ok(["build", "main"], nested);
	assert.match(read("outer/dist/main.rbxlx"), /Servidor de main/);
	ok(["new", "outer/inner", "--language", "luau", "--yes"], { env });
	const inner = { cwd: file("outer/inner/src/server"), env };
	assert.equal(JSON.parse(ok(["list", "--json"], inner)).name, "inner");
	assert.equal(JSON.parse(ok(["list", "../../..", "--json"], inner)).name, "outer");
	write("outer/inner/src/.git", "gitdir: elsewhere");
	assert.match(cli(["list"], inner).stderr, /Falta lunarc.toml/);
	assert.match(cli(["mcp", "status"], inner).stderr, /Falta lunarc.toml/);
	assert(!JSON.parse(ok(["doctor", "--json"], inner)).checks.some((check) => check.id === "project"));
});

test("new --dry-run previews the exact manifest and file names for every template without side effects", (t) => {
	const { dir, file, cli, read, write, ok } = sandbox(t);
	const env = {
		HOME: file("home"), XDG_CONFIG_HOME: file("profile"), PATH: file("bin") + ":" + process.env.PATH,
	};
	for (const tool of ["npm", "ssh", "vinegar"]) {
		write("bin/" + tool, '#!/bin/sh\necho called > "$HOME/../executed"\nexit 12\n', 0o755);
	}
	fs.mkdirSync(file("home"));
	for (const template of ["tutorial", "multiplace", "game"]) {
		for (const language of ["luau", "typescript"]) {
			const folder = "Proyecto " + template + " " + language;
			const args = [
				"new", folder, "--yes", "--template", template, "--language", language, "--port", "40001",
				"--name", "Viaje de Sol", "--editor", "vscode", "--mcp", "remote", "--client", "vscode",
				"--host", "dev@studio.invalid",
			];
			const state = fs.readdirSync(dir, { recursive: true }).sort();
			const extra = language === "typescript" ? ["--install"] : [];
			const plan = cli([...args, "--dry-run", ...extra], { env });
			assert.equal(plan.status, 0, plan.stderr);
			assert.deepEqual(fs.readdirSync(dir, { recursive: true }).sort(), state);
			assert.match(plan.stderr, /Vista previa.*MCP · remote/);
			assert.doesNotMatch(plan.stderr + plan.stdout, /studio\.invalid/);
			assert.equal(plan.stderr.includes("npm install"), language === "typescript");
			const names = [...plan.stderr.matchAll(/^  Archivo · (.+)$/gm)].map(([, path]) => path).sort();
			assert(names.includes(".vscode/mcp.json") && names.includes(".vscode/tasks.json"));
			const created = ok(args, { env });
			assert.match(created, /lunarc dev --build --tunnel/);
			assert.equal(read(folder, "lunarc.toml"), plan.stdout);
			assert.deepEqual(fs.readdirSync(file(folder), { recursive: true })
				.filter(p => fs.statSync(file(folder, p)).isFile()).sort(), names);
			assert(!fs.existsSync(file("executed")));
			assert.notEqual(cli([...args, "--dry-run"], { env }).status, 0);
		}
	}
});

test("new --dry-run keeps a blank checkout untouched and validates invalid ports and Studio options", t => {
	const { file, cli } = sandbox(t);
	fs.mkdirSync(file("blank/.git"), { recursive: true });
	const args = ["new", "blank", "--yes", "--dry-run", "--template", "multiplace"];
	for (const options of [["--port", "65535"], ["--mcp", "remote"], ["--client", "codex"]]) {
		const result = cli([...args, ...options]);
		assert.equal(result.status, 2);
		assert.equal(result.stdout, "");
	}
	assert.equal(cli(args).status, 0);
	assert.deepEqual(fs.readdirSync(file("blank")), [".git"]);
});
