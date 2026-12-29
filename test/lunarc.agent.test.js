import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import { createInterface } from "node:readline";
import test from "node:test";

import { launcher, sandbox } from "./lunarc.fixture.js";

const version = "2026-07-28";
const meta = { "io.modelcontextprotocol/protocolVersion": version, "io.modelcontextprotocol/clientCapabilities": {} };
const rpc = (id, method, params) => ({ jsonrpc: "2.0", id, method, params });
const modern = (id, method, params = {}) => rpc(id, method, { _meta: meta, ...params });
const call = (id, name, args = {}) => modern(id, "tools/call", { name, arguments: args });
const text = frames => frames.map(f => typeof f === "string" ? f : JSON.stringify(f)).join("\n") + "\n";
const secret = "PRIVATE-NEVER-FOR-CHAT";
const game = "Área de prueba";
const base = ["agent", game];
const optIn = ["--map", "Costa", "--log", "Salida.log"];

function setup(t) {
	const world = sandbox(t);
	const { ok, cli, file, write, read } = world;
	ok(["new", game, "--language", "luau", "--yes"]);
	const env = { PATH: file("decoys") + ":" + process.env.PATH, LUNARC_ROJO: file("decoys/rojo"), ROBLOX_API_KEY: secret };
	for (const name of ["rojo", "curl", "lune", "blender"]) {
		write("decoys/" + name, "#!/bin/sh\ntouch '" + file("called") + "'\nexit 17\n", 0o755);
	}
	const run = (requests, args = []) => {
		const result = cli([...base, ...args], { input: text(requests), env, timeout: 60000 });
		assert.equal(result.status, 0, result.stderr + result.stdout);
		assert.equal(result.stderr, "");
		assert.ok(!result.stdout.includes(secret));
		assert.ok(!result.stdout.includes(world.dir));
		assert.ok(!fs.existsSync(file("called")));
		return result.stdout.trim().split("\n").filter(Boolean).map(s => JSON.parse(s));
	};
	write("Costa/map.json", JSON.stringify({
		ok: true, action: "map", schemaVersion: 1, dryRun: false, collisions: 1, spawns: 1, issues: [],
		meshCount: 1, triangles: 24, source: secret, visual: [{ view: "front", pixels: 200, color: 0.015, opacity: 0 }],
		zones: [{ id: "Z001", name: "Puerto", meshCount: 1, triangles: 24, file: "zonas/Z001.glb",
			studs: { size: [4, 4, 4] }, markers: [],
			meshes: [{ id: "Z001_0001", name: "Arco", triangles: 24, center: [0, 1, 0], size: [4, 4, 4] }] }],
	}));
	write("Salida.log", "");
	t.after(() => assert(!fs.existsSync(file("called"))));
	return { ...world, env, run, read };
}

function data(reply) {
	assert.equal(reply.result?.isError, false, JSON.stringify(reply));
	const result = reply.result;
	assert.equal(result.content.length, 1);
	assert.deepEqual(result.structuredContent, JSON.parse(result.content[0].text));
	return result.structuredContent;
}

test("agent emits per-client config with pinned absolute inputs and never writes client files", t => {
	const { ok, file, cli, env } = setup(t);
	const words = ["agent", file(game), "--map", file("Costa/map.json"), "--log", file("Salida.log"), "--max-bytes", "888"];
	for (const client of ["claude", "cursor", "vscode", "json", "codex", "zed"]) {
		const out = ok([...base, ...optIn, "--max-bytes", "888", "--config", client], { env });
		assert.ok(!out.includes(secret));
		assert.doesNotMatch(out, /roblox-studio|--apply|--confirm/);
		if (client === "codex") {
			assert.match(out, /\[mcp_servers\.lunarc\]/);
			for (const arg of words) assert.ok(out.includes(arg));
		} else {
			const config = JSON.parse(out);
			const server = (client === "vscode" ? config.servers : client === "zed" ? config.context_servers : config.mcpServers).lunarc;
			assert.deepEqual(server.args, words);
			assert.equal(server.command, fs.realpathSync(launcher));
			if (client === "vscode") assert.equal(server.type, "stdio");
		}
	}
	for (const key of [".vscode", ".codex", ".mcp.json", ".cursor", ".zed"]) assert(!fs.existsSync(file(game, key)));
	assert.equal(JSON.parse(ok([...base, "--list"])).length, 5);
	assert.equal(JSON.parse(ok([...base, "--list", ...optIn])).length, 7);
	fs.symlinkSync(file("Salida.log"), file("link"));
	for (const flags of [["--max-bytes", "99"], ["--config", "unknown"], ["--log", "link"], ["--map", "Salida.log"],
		["--log", "Costa"], ["--config", "claude", "--list"]]) {
		assert.equal(cli([...base, ...flags]).status, 2);
	}
});

test("agent handles both MCP generations, bounded framing and notifications without invoking tools", t => {
	const { run } = setup(t);
	const messages = [
		"{", "a".repeat(300000), null, rpc(1, "ping"), rpc(2, "tools/list"),
		rpc("inicio", "initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "client", version: "3" } }),
		rpc(3, "tools/list"), rpc(undefined, "notifications/initialized"), rpc(undefined, "tools/call", { name: "lunarc_project" }),
		rpc(4, "tools/list"), rpc("s", "tools/call", { name: "lunarc_project" }), rpc(5, "tools/not-found"),
		modern(6, "server/discover"), modern(7, "tools/list"),
		modern(8, "tools/list", { _meta: { ...meta, "io.modelcontextprotocol/protocolVersion": "unknown" } }),
		modern(9, "tools/list", { _meta: { "io.modelcontextprotocol/protocolVersion": version } }),
		rpc(false, "ping"), rpc(10, "ping"),
	];
	const output = run(messages);
	assert.equal(output.length, messages.length - 2);
	assert.deepEqual(output.slice(0, 3).map(r => r.error.code), [-32700, -32600, -32600]);
	assert.deepEqual(output[3], { jsonrpc: "2.0", id: 1, result: {} });
	assert.equal(output[4].error.code, -32602);
	assert.equal(output[5].result.protocolVersion, "2025-06-18");
	assert.equal(output[5].id, "inicio");
	assert.equal(output[6].error.code, -32602);
	assert.equal(output[7].result.tools.length, 5);
	assert.equal(data(output[8]).kind, "project");
	assert.equal(output[9].error.code, -32601);
	assert.ok(output[10].result.supportedVersions.includes(version));
	assert.equal(output[10].result._meta["io.modelcontextprotocol/serverInfo"].name, "lunarc");
	assert.deepEqual(output[11].result.tools, output[7].result.tools);
	assert.equal(output[11].result.resultType, "complete");
	assert.equal(output[12].error.code, -32022);
	assert.equal(output[13].error.code, -32602);
	assert.equal(output[14].error.code, -32600);
	assert.deepEqual(output[15].result, {});
});

test("agent rejects paths, commands and network options, and exposes only bundled skill references", t => {
	const { file, run, write } = setup(t);
	write(game + "/.agents/skills/lunarc-blender-map/SKILL.md", secret);
	const names = ["lunarc_project","lunarc_assets","lunarc_publish","lunarc_skill_search","lunarc_skill","lunarc_map","lunarc_logs"];
	const [list] = run([modern(1, "tools/list")], optIn);
	assert.deepEqual(list.result.tools.map(t => t.name).sort(), [...names].sort());
	for (const spec of list.result.tools) {
		assert.equal(spec.inputSchema.additionalProperties, false);
		assert.equal(spec.annotations.readOnlyHint, true);
		assert.equal(spec.annotations.openWorldHint, false);
	}
	const attempts = names.map(name => call(1, name, { project: "..", file: "elsewhere", messages: true, apply: true }));
	for (const [name, args] of [
		["lunarc_upload", {}], ["run", {command: "whoami"}], ["lunarc_assets", { wait: 3 }],
		["lunarc_publish", {environment:"test", operation:"123"}], ["lunarc_publish", {}],
		["lunarc_project", {editor:"../../bad"}], ["lunarc_project", {place: 0}], ["lunarc_logs", {level: "all"}],
		["lunarc_map", {focus: "a\nb"}], ["lunarc_skill_search", {query:"a".repeat(129)}],
	]) attempts.push(call(2, name, args));
	for (const msg of run(attempts, optIn)) assert.equal(msg.error.code, -32602);
	for (const msg of run([call(3, "lunarc_map"), call(4, "lunarc_logs")])) assert.equal(msg.error.code, -32602);
	const [search, guide, more, wrong, badFile, missing] = run([
		call(5,"lunarc_skill_search",{query:"mapa de Blender a Roblox Studio"}),
		call(6,"lunarc_skill",{name:"lunarc-blender-map"}),
		call(7,"lunarc_skill",{name:"lunarc-blender-map",reference:"materiales"}),
		call(8,"lunarc_skill",{name:"lunarc-dev",reference:"materiales"}),
		call(9,"lunarc_skill",{name:"../../other"}), call(10,"lunarc_assets"),
	]);
	assert.equal(data(search).skills[0].name,"lunarc-blender-map");
	assert.ok(data(search).skills.length <= 4);
	assert.deepEqual(data(guide).references,["materiales","formas","studio"]);
	assert.match(data(more).text, /base|color/i);
	for (const reply of [wrong, badFile, missing]) assert.equal(reply.result.isError,true);
	assert(!fs.existsSync(file(game, "lunarc.assets.lock.json")));
});

test("agent reviews a build and assets without sending data, leaking names, or following program overrides", t => {
	const { ok, run, write, read, file } = setup(t);
	const config = game + "/lunarc.toml";
	write(config, read(config) + '\n[publish.staging]\nplaces = { main = 987654321 }\n' +
		'[publish.production]\nmode = "publish"\nplaces = { main = 987654321 }\n[assets]\nowner = "user:876543219"\n');
	const png = fs.readFileSync(new URL("../docs/assets/calibracion.png", import.meta.url));
	for (const dir of ["a", "b"]) write(game + "/assets/" + dir + "/" + secret + ".png", png);
	ok(["build", game], { timeout: 30000 });
	const build = game + "/dist/main.rbxlx";
	write(build, read(build).replace("</roblox>", '<Item class="SurfaceAppearance" referent="mat"><Properties/></Item></roblox>'));
	const before = fs.readdirSync(file(game), { recursive: true }).sort();
	const [project, resources, review, invalid, place] = run([
		call(1, "lunarc_project"), call(2, "lunarc_assets"), call(3, "lunarc_publish", { environment: "staging" }),
		call(4, "lunarc_publish", { environment: "--operation" }), call(5, "lunarc_project", { place:"../bad" }),
	]);
	assert.deepEqual(data(project).environments.names, ["production", "staging"]);
	assert.equal(data(project).assetsConfigured, true);
	assert.equal(data(project).mapBound, false);
	assert.equal(data(resources).counts.files, 2);
	assert.equal(data(resources).newByKind.Image, 1);
	assert.equal(data(resources).moduleCurrent, false);
	assert.equal(data(review).mode, "save");
	assert.equal(data(review).sharedTargets, 1);
	assert.deepEqual(data(review).studioOnly, { SurfaceAppearance: 1 });
	assert.equal(data(review).state, "planned");
	assert.equal(invalid.result.isError, true);
	assert.equal(place.result.isError, true);
	assert.doesNotMatch(JSON.stringify([project, resources, review]), /987654321|876543219|confirmation|sha256|ROBLOX_API_KEY/);
	assert.deepEqual(fs.readdirSync(file(game), { recursive: true }).sort(), before);
	fs.unlinkSync(file(build));
	const [missing] = run([call(6, "lunarc_publish", { environment: "staging" })]);
	assert.ok(missing.result.isError);
	assert(!fs.existsSync(file(build)));
});

test("a client can focus a Blender delivery or request only new complete log frames, even after restart", t => {
	const { file, write, run } = setup(t);
	const log = (message, channel = "Output") =>
		"2026-02-09T12:33:24.440Z,19.4403,ff07,6 [FLog::" + channel + "] " + message + "\n";
	const trace = line => log("Info: Script 'ServerScriptService.Main.main', Line " + line + " - function " + secret);
	const prefix = log("Error: " + secret, "Error") + log("Info: Stack Begin");
	const folder = "Salida.log";
	const stack = prefix + trace(6) + log("Info: Stack End");
	write(folder, stack.repeat(200) + prefix);
	const [overview, zone, piece, logs] = run([
		call(1, "lunarc_map"), call(2, "lunarc_map", { focus: "Z001" }), call(3, "lunarc_map", { focus: "Z001_0001" }),
		call(4, "lunarc_logs", { level: "error" }),
	], optIn);
	assert.deepEqual(data(overview).zones.ids, ["Z001"]);
	assert.match(JSON.stringify(data(overview)), /color=1.50%/);
	assert.match(JSON.stringify(data(zone)), /Puerto/);
	assert.match(JSON.stringify(data(piece)), /Arco.*centro=/);
	const first = data(logs);
	assert.equal(first.frames, 200);
	assert.equal(first.reset, false);
	assert.equal(first.items.length, 1);
	assert.match(first.items[0], /200× error .*main.server.luau:6/);
	assert.ok(JSON.stringify(first).length < 650);
	const next = cursor => data(run([call(5, "lunarc_logs", { level: "error",cursor })], optIn)[0]);
	fs.appendFileSync(file(folder), trace(2).trimEnd());
	const incomplete = next(first.nextCursor);
	assert.equal(incomplete.incompleteLine, true);
	assert.equal(incomplete.frames, 0);
	assert.equal(incomplete.nextCursor, first.nextCursor);
	fs.appendFileSync(file(folder), "\n" + log("Info: Stack End"));
	const newLine = next(incomplete.nextCursor);
	assert.equal(newLine.frames, 1);
	assert.deepEqual(newLine.items.length, 1);
	assert.match(newLine.items[0], /1× error .*main.server.luau:2/);
	assert.equal(next(newLine.nextCursor).frames, 0);
	fs.renameSync(file(folder), file("old"));
	write(folder, stack);
	const rotated = next(newLine.nextCursor);
	assert.equal(rotated.reset, true);
	assert.equal(rotated.frames, 1);
	write(folder, prefix + trace(5) + log("Info: Stack End"));
	const replaced = next(rotated.nextCursor);
	assert.ok(replaced.reset);
	assert.match(replaced.items[0], /main.server.luau:5/);
	const [bad] = run([call(6, "lunarc_logs", { cursor: "../outside" })], optIn);
	assert.ok(bad.result.isError);
});

test("a live MCP session rereads the selected files and refuses a link substituted during a session", { timeout: 30000 }, async t => {
	const { dir, file, write, env } = setup(t);
	const child = spawn(launcher, [...base, ...optIn], { cwd: dir, env: { ...process.env, ...env }, stdio: ["pipe","pipe","pipe"] });
	t.after(() => { if (child.exitCode === null) child.kill(); });
	const stream = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
	async function request(msg) {
		child.stdin.write(text([msg]));
		const row = await stream.next();
		assert.equal(row.done, false);
		assert.ok(!row.value.includes(secret));
		return JSON.parse(row.value);
	}
	assert.equal(data(await request(call(1, "lunarc_project"))).logBound, true);
	const map = file("Costa/map.json");
	const log = file("Salida.log");
	write("outside", secret);
	for (const target of [map, log, file(game,"lunarc.toml")]) {
		fs.unlinkSync(target);
		fs.symlinkSync(file("outside"), target);
	}
	for (const [i, name] of ["lunarc_map", "lunarc_logs", "lunarc_project", "lunarc_assets"].entries()) {
		assert.ok((await request(call(i + 2, name))).result.isError);
	}
	const done = once(child, "close");
	child.stdin.end();
	assert.deepEqual(await done, [0, null]);
});

test("the wizard can offer local MCP after the optional skills, without conflating the two permissions", t => {
	const { cli, ok, file, read } = sandbox(t);
	const env = { XDG_CONFIG_HOME: file("private") };
	const options = ["--name", "Puerto", "--language", "luau", "--template", "game", "--interactive", "--mcp", "none"];
	const demo = ["new", "Islas", ...options];
	const preview = cli([...demo, "--dry-run"], { input: "\nsí\ncursor\n", env });
	assert.equal(preview.status, 0, preview.stderr);
	assert.match(preview.stderr, /skills[\s\S]*MCP local de Lunarc[\s\S]*\.cursor\/mcp\.json/);
	assert(!fs.existsSync(file("Islas")));
	ok(demo, { input: "\nsí\ncursor\n", env });
	assert.equal(read("Islas/.cursor/mcp.json"), ok(["agent", "Islas", "--config", "cursor"], { env }));
	assert(!fs.existsSync(file("Islas/.cursor/skills")));
	assert(!fs.existsSync(file("private")));
	ok(["new", "Guías", ...options], { input: "lean\ncodex\n", env });
	assert(fs.existsSync(file("Guías/.agents/skills/lunarc-context")));
	assert(!fs.existsSync(file("Guías/.codex/config.toml")));
	assert.notEqual(cli(["new", "Incompleto", "--yes", "--with-agent"], { env }).status, 0);
	assert(!fs.existsSync(file("Incompleto")));
	const both = ["new", "Con Studio", "--name", "Doble", "--template", "game", "--language", "luau",
		"--interactive", "--mcp", "vinegar", "--no-skills"];
	ok(both, { input: "vscode\nsí\n", env });
	const entries = JSON.parse(read("Con Studio/.vscode/mcp.json")).servers;
	for (const name of ["lunarc", "roblox-studio"]) assert.equal(entries[name].type, "stdio");
	assert.deepEqual(entries.lunarc.args, ["agent", file("Con Studio")]);
	assert.deepEqual(entries["roblox-studio"].args, ["mcp", "run", file("Con Studio")]);
});

test("local and paired MCP configs survive a move with consent, while edited configs remain intact", t => {
	const { file, read, write, ok, cli } = sandbox(t);
	const env = { XDG_CONFIG_HOME: file("private") };
	const formats = { codex: ".codex/config.toml", claude: ".mcp.json", cursor: ".cursor/mcp.json", vscode: ".vscode/mcp.json" };
	for (const paired of [false, true]) {
		const old = paired ? "Viejo con Studio" : "Viejo";
		const after = paired ? "Mudanza con Studio" : "Mudanza";
		const flags = paired ? ["--mcp", "remote", "--host", "yo@secreto"] : ["--mcp", "none"];
		const options = ["--yes", "--with-agent", ...flags];
		if (paired) {
			write(old + "/src/server/test.server.luau", 'print("ok")');
			ok(["init", old, "--language", "luau", ...options, "--client", "codex"], { env });
		} else {
			ok(["new", old, "--language", "luau", "--with-agent", "--yes", "--client", "codex"], { env });
		}
		for (const client of ["claude", "cursor", "vscode"]) {
			ok(["mcp", "setup", old, ...options, "--client", client], { env });
		}
		const audit = (name, code) => {
			const result = cli(["mcp", "status", name, "--json", "--check-clients"], { env });
			assert.equal(result.status, code, result.stderr + result.stdout);
			const report = JSON.parse(result.stdout);
			assert.equal(report.clients.length, 4);
			for (const c of report.clients) {
				assert.equal(c.servers, paired ? "both" : "local");
				assert.equal(c.generated, true);
				assert.equal(c.state, code ? "projectMoved" : "current");
			}
		};
		audit(old, 0);
		fs.renameSync(file(old), file(after));
		audit(after, 1);
		if (paired) {
			const fail = cli(["mcp", "repair", after, "--client", "codex", "--apply"], { env });
			assert.match(fail.stderr, /mcp setup/);
			ok(["mcp", "setup", after, "--mcp", "remote", "--host", "nuevo", "--yes"], { env });
		}
		for (const [client, path] of Object.entries(formats)) {
			const prev = read(after, path);
			assert.doesNotMatch(prev, /secreto|--log|--map|ROBLOX/);
			const args = ["mcp", "repair", after, "--client", client];
			assert.match(ok(args, { env }), /Sin cambios/);
			assert.equal(read(after, path), prev);
			ok([...args, "--apply"], { env });
			assert.equal(read(after, path), prev.replaceAll(old, after));
			assert.equal(read(after, path).split(after).length - 1, paired ? 2 : 1);
		}
		audit(after, 0);
		const path = after + "/.mcp.json";
		const original = read(path);
		if (paired) {
			const split = JSON.parse(original);
			split.mcpServers.lunarc.args[1] = file(old);
			const modified = JSON.stringify(split);
			write(path, modified);
			const check = cli(["mcp", "status", after, "--json", "--check-clients"], { env });
			assert.equal(check.status, 1);
			const item = JSON.parse(check.stdout).clients.find(c => c.client === "claude");
			assert.equal(item.state, "projectMoved");
			assert.equal(item.generated, false);
			assert.notEqual(cli(["mcp", "repair", after, "--client", "claude", "--apply"], { env }).status, 0);
			assert.equal(read(path), modified);
		}
		const custom = "// " + secret + "\n" + original.replaceAll(after, old);
		write(path, custom);
		const blocked = cli(["mcp", "repair", after, "--client", "claude", "--apply"], { env });
		assert.notEqual(blocked.status, 0);
		assert(!blocked.stderr.includes(secret));
		assert.match(blocked.stderr, /lunarc agent --config claude/);
		const preserved = cli(["mcp", "setup", after, ...options, "--client", "claude"], { env });
		assert.equal(preserved.status, 0);
		assert.match(preserved.stderr, /Se conserva.*lunarc agent --config claude/);
		assert.equal(read(path), custom);
	}
});

test("an MCP log cursor survives a full 1000-line window and signals gaps without replaying stale traces", t => {
	const { run, file, write } = setup(t);
	const path = file("Salida.log");
	const line = n => "Script 'ServerScriptService.Main.main', Line " + n + "\n";
	const query = (cursor, place) => data(run([call(1,"lunarc_logs", { cursor, place })], optIn)[0]);
	write("Salida.log", secret.repeat(9) + "\n" + line(3));
	const first = query();
	assert.equal(first.frames, 1);
	assert.equal(first.trimmed, false);
	fs.appendFileSync(path, "x\n".repeat(999) + line(4));
	const full = query(first.nextCursor);
	assert.equal(full.reset, false);
	assert.equal(full.trimmed, false);
	assert.equal(full.frames, 1);
	assert.match(full.items[0], /main.server.luau:4/);
	fs.appendFileSync(path, "x\n".repeat(999) + line(7));
	const idle = query(full.nextCursor);
	assert.equal(idle.reset, false);
	assert.equal(idle.frames, 1);
	assert.equal(query(idle.nextCursor).frames, 0);
	assert.equal(query(idle.nextCursor, "main").reset, true);
	fs.appendFileSync(path, line(3) + "x\n".repeat(1000) + line(8));
	const gap = query(idle.nextCursor);
	assert.equal(gap.reset, true);
	assert.equal(gap.trimmed, true);
	assert.equal(gap.frames, 1);
	assert.equal(query().trimmed, true);
	fs.appendFileSync(path, "x".repeat(2 * 1024 * 1024) + line(5) + line(9));
	const huge = query(gap.nextCursor);
	assert.equal(huge.reset, true);
	assert.equal(huge.frames, 1);
	assert.match(huge.items[0], /main.server.luau:9/);
});

test("lunarc_project can check a selected editor and place without reading settings into chat or accepting commands", t => {
	const { ok, run, file, write, read } = setup(t);
	const flags = ["--max-bytes", "512"];
	const inspect = (id, editor, place) => call(id, "lunarc_project", { editor, place });
	const [absent, invalid] = run([inspect(1, "zed", "main"), inspect(2, "zed", "elsewhere")], flags);
	assert.deepEqual(data(absent).files, { ".zed/settings.json": "missing", ".zed/tasks.json": "missing" });
	assert.equal(invalid.result.isError, true);
	assert(!fs.existsSync(file(game, ".zed")));
	assert(!fs.existsSync(file(game, ".lunarc/sourcemap.json")));
	ok(["editor", "zed", game]);
	ok(["sourcemap", game, "--write"]);
	const map = read(game, ".lunarc/sourcemap.json");
	write(game + "/.nvim.lua", "os.execute('touch called') -- " + secret);
	const settings = JSON.parse(read(game, ".zed/settings.json"));
	settings.other = secret;
	write(game + "/.zed/settings.json", JSON.stringify(settings));
	const [good, custom] = run([inspect(1, "zed", "main"), inspect(2, "neovim")], flags).map(data);
	assert.equal(good.ok, true);
	assert.equal(good.files[".zed/settings.json"], "compatible");
	assert.deepEqual(good.tools, { server: "luau-lsp", serverFound: true, rojo: true, robloxTypes: true });
	assert.equal(good.sourcemap.activePlace, "main");
	assert.equal(good.sourcemap.state, "current");
	assert.equal(custom.ok, false);
	assert.equal(custom.files[".nvim.lua"], "custom");
	assert(!fs.existsSync(file(game, "called")));
	write(game + "/src/shared/demo.luau", "return 1\n");
	const stale = data(run([inspect(1, "zed")], flags)[0]);
	assert.equal(stale.sourcemap.state, "stale");
	assert.equal(stale.sourcemap.expectedScripts, stale.sourcemap.savedScripts + 1);
	assert.equal(read(game, ".lunarc/sourcemap.json"), map);
	const long = "j".repeat(114);
	write(game + "/lunarc.toml", read(game, "lunarc.toml").replaceAll("[rojo.main", "[rojo." + long));
	ok(["sourcemap", game, "--write"]);
	const compact = data(run([inspect(1, "zed", long)], flags)[0]);
	assert.equal(compact.truncated, true);
	assert.equal(compact.sourcemap.state, "current");
	for (const result of [good, custom, stale, compact]) assert(Buffer.byteLength(JSON.stringify(result)) <= 512);
});
