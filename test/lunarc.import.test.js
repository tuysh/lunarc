import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("init --dry-run prints the exact manifest, warns about unmapped files and never saves Studio preferences", (t) => {
	const { cli, file, ok, write, read } = sandbox(t);
	const env = { XDG_CONFIG_HOME: file("config") };
	write("old/src/server/private.luau", "return 5");
	write("old/src/shared/common.luau", "return 9");
	write("old/src/no-mount/more.luau", "return 12");
	write("old/src/other.lua", "return 0");
	write("old/main.rbxlx", "an original Studio place");
	const args = ["init", "old", "--language", "luau", "--name", "Isla Verde", "--yes", "--mcp", "remote",
		"--host", "local-only", "--client", "vscode"];
	const before = fs.readdirSync(file("old"), { recursive: true });
	const preview = cli([...args, "--dry-run"], { env });
	assert.equal(preview.status, 0, preview.stderr);
	assert.match(preview.stderr, /Sin ruta de Rojo detectada · src\/no-mount/);
	assert.match(preview.stderr, /src\/other.lua/);
	assert.match(preview.stderr, /Se conserva main.rbxlx/);
	assert.match(preview.stdout, /"ServerScriptService.Main" = "server"/);
	assert.doesNotMatch(preview.stdout, /local-only|vscode|localhost/);
	assert(!fs.existsSync(file("config")));
	assert.deepEqual(fs.readdirSync(file("old"), { recursive: true }), before);
	ok(args, { env });
	assert.equal(preview.stdout, read("old/lunarc.toml"));
	assert(fs.existsSync(file("old/.vscode/mcp.json")));
	ok(["build", "old"], { env });
	assert.equal(read("old/main.rbxlx"), "an original Studio place");
	assert.match(read("old/main.lunarc-1.rbxlx"), /private/);
	assert(!read("old/main.lunarc-1.rbxlx").includes("return 12"));
});

test("preview recognizes nested Rojo paths and never chooses another map's default or a linked output", (t) => {
	const { cli, ok, write, read, file } = sandbox(t);
	const project = { name: "Puente", tree: { $className: "DataModel", ServerStorage: {
		Private: { $path: "src/system" }, Extra: { $path: { optional: "src/extra" } },
	} } };
	write("game/src/system/session.luau", "return true");
	write("game/src/extra/more.luau", "return false");
	write("game/src/unmapped/data.luau", "return {}");
	write("game/lobby.project.json", JSON.stringify(project));
	write("game/lobby.lunarc-1.project.json", JSON.stringify(project));
	write("game/lobby.rbxlx", "from Studio");
	fs.symlinkSync(file("external.rbxlx"), file("game/lobby.lunarc-2.rbxlx"));
	const args = ["init", "game", "--language", "luau", "--yes"];
	const preview = cli([...args, "--dry-run"]);
	assert.equal(preview.status, 0, preview.stderr);
	assert.match(preview.stdout, /lobby\.lunarc-3\.rbxlx/);
	assert.match(preview.stderr, /src\/unmapped/);
	assert.doesNotMatch(preview.stderr, /src\/(extra|system)/);
	ok(args);
	assert.equal(read("game/lunarc.toml"), preview.stdout);
	ok(["build", "game"]);
	assert.equal(read("game/lobby.rbxlx"), "from Studio");
	assert(fs.existsSync(file("game/lobby.lunarc-1.rbxlx")));
	assert(fs.existsSync(file("game/lobby.lunarc-3.rbxlx")));
	assert(!fs.existsSync(file("external.rbxlx")));
	assert.notEqual(cli([...args, "--dry-run"]).status, 0);
});

test("importing conventional TypeScript directories keeps server modules outside ReplicatedStorage", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 to compile TypeScript",
}, (t) => {
	const { file, ok, read } = sandbox(t);
	ok(["new", "old", "--yes", "--install"], { timeout: 90000 });
	fs.renameSync(file("old/lunarc.toml"), file("old/template.toml"));
	const args = ["init", "old", "--yes"];
	const preview = ok([...args, "--dry-run"]);
	assert.match(preview, /ServerScriptService.Main/);
	assert.doesNotMatch(preview, /ReplicatedStorage.TS/);
	ok(args);
	assert.equal(read("old/lunarc.toml"), preview);
	ok(["build", "old"]);
	const place = JSON.parse(ok(["inspect", "old/main.rbxlx", "--json"]));
	assert(place.scripts.some((s) => s.className === "Script" && s.container === "server"));
	assert(!place.scripts.some((s) => s.className === "Script" && s.container === "shared"));
});
