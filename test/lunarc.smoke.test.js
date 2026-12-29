import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { once } from "node:events";
import fs from "node:fs";
import { createInterface } from "node:readline";
import { setTimeout as delay } from "node:timers/promises";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { eventually, launcher, sandbox } from "./lunarc.fixture.js";

const sim = fileURLToPath(new URL("lunarc.smoke.luau", import.meta.url));
const lune = fileURLToPath(new URL("../target/lunarc/bin/lune", import.meta.url));
const sha = path => createHash("sha256").update(fs.readFileSync(path)).digest("hex");
const paths = ["--expect-server", "Workspace/TresMareas/Linterna", "--expect-client", "PlayerGui/Rumbo/Bitacora"];
const folder = "Prueba de arranque";
const meta = { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} };
const call = (id, args = {}) => JSON.stringify({ jsonrpc: "2.0", id, method: "tools/call",
	params: { _meta: meta, name: "lunarc_smoke", arguments: args } }) + "\n";

function sample(t, binary = false) {
	const api = sandbox(t);
	const { file, ok, read, write, cli } = api;
	const cwd = file("Juego");
	ok(["new", "Juego", "--language", "luau", "--yes"]);
	let config = read("Juego/lunarc.toml") + "\n[publish.test]\nplaces = { main = 701 }\n";
	if (binary) config = config.replace("main.rbxlx", "main.rbxl");
	write("Juego/lunarc.toml", config);
	ok(["build"], { cwd });
	const ext = binary ? ".rbxl" : ".rbxlx";
	const original = file("Juego/dist/main" + ext);
	const copy = file("Juego", folder, "Play" + ext);
	const run = (args, status = 0, options = {}) => {
		const result = cli(["smoke", ...args, "--json"], { cwd, ...options });
		assert.equal(result.status, status, result.stderr + result.stdout);
		return JSON.parse(result.stdout);
	};
	const prepare = (name = folder, ...flags) => run(["prepare", "-o", name, ...paths, ...flags]);
	const simulate = mode => {
		const result = spawnSync(lune,
			["run", sim, copy, mode], { cwd, encoding: "utf8", timeout: 10000 });
		assert.equal(result.status, 0, result.stderr);
		assert.doesNotMatch(result.stdout, /Private text/);
		return result.stdout;
	};
	const check = (input, status = 1) => run(["check", folder, "--file", "-"], status, { input });
	return { ...api, cwd, original, copy, run, prepare, simulate, check };
}

test("Play instruments both XML and binary copies and verifies a complete handshake from the packed observers", t => {
	for (const binary of [false, true]) {
		const { cwd, prepare, simulate, check, run, original, copy, ok } = sample(t, binary);
		const before = sha(original);
		const plan = prepare();
		assert.equal(plan.state, "prepared");
		assert.equal(plan.launchRequested, false);
		assert.equal(plan.file, copy);
		assert.equal(before, plan.trial.settings.sourceSha256);
		assert.equal(sha(copy), plan.trial.copySha256);
		assert.equal(sha(original), before);
		assert.notEqual(before, sha(copy));
		assert.equal(fs.statSync(copy).mode & 0o077, 0);
		const happy = simulate("happy");
		const good = check(happy, 0);
		assert.equal(good.state, "passed");
		assert.deepEqual([good.server, good.client, good.roundTrip, good.ok], ["ok", "ok", true, true]);
		assert.ok(good.serverPath && good.clientPath);
		assert.equal(check(happy.replaceAll("\n", "\r\n"), 0).seconds, 5);
		const again = prepare("Otra");
		assert.notEqual(again.trial.id, plan.trial.id);
		assert.equal(run(["check", "Otra", "--file", "-"], 1, { input: happy }).state, "incomplete");
		assert.ok(!JSON.parse(ok(["publish", "--env", "test", "--json"], { cwd })).uploadAttempted);
		assert.equal(sha(original), before);
	}
});

test("Git skips the disposable Play files without hiding user files or editing project rules", t => {
	for (const binary of [false, true]) {
		const { cwd, copy, prepare, read, write } = sample(t, binary);
		const git = (...args) => execFileSync("git", args, { cwd, encoding: "utf8" });
		git("init", "-q");
		const before = read("Juego/.gitignore");
		prepare();
		fs.writeFileSync(copy + ".lock", "");
		const visible = () => git("ls-files", "--others", "--exclude-standard", "-z", "--", folder);
		assert.equal(visible(), "");
		write("Juego/" + folder + "/notas.md", "Probar con mando");
		assert.equal(visible(), folder + "/notas.md\0");
		assert.equal(read("Juego/.gitignore"), before);
	}
});

test("the actual probes distinguish errors, missing and ambiguous instances, timeouts, conflicts and non-Play contexts", t => {
	const { prepare, simulate, check } = sample(t);
	prepare();
	for (const [mode, server, client] of [
		["server-error", "error", "ok"], ["client-error", "ok", "error"],
		["missing", "missing", "ok"], ["ambiguous", "ok", "ambiguous"],
	]) {
		const report = check(simulate(mode));
		assert.deepEqual([report.state, report.ok, report.server, report.client], ["failed", false, server, client]);
	}
	for (const [mode, state] of [
		["drop", "timeout"], ["alone", "timeout"], ["two", "conflict"], ["wrong", "conflict"],
		["fleeting", "conflict"], ["left", "conflict"],
		["edit", "incomplete"], ["live", "incomplete"],
	]) {
		const log = simulate(mode);
		if (state === "incomplete") assert.equal(log, "");
		const report = check(log);
		assert.equal(report.state, state);
		assert.equal(report.roundTrip, false);
		assert.equal(report.ok, false);
	}
});

test("no empty log, forged ordering, duplicate session, stale build or altered copy can stand in for a complete Play", t => {
	const { prepare, simulate, check, copy, original, file } = sample(t);
	prepare();
	const full = simulate("happy");
	const [start, ready, result] = full.trimEnd().split("\n");
	const different = result.replace("11111111", "22222222");
	for (const partial of ["", "Everything OK\n", start + "\n", full.trimEnd(), "X" + start + "\n"]) {
		assert.equal(check(partial).state, "incomplete");
	}
	for (const invalid of [[start, result], [ready, result], [start, ready, different], [start, ready, ready, result],
		[result], [start, ready, result, start], [start, ready, result + "/extra"]]) {
		assert.equal(check(invalid.join("\n") + "\n").state, "invalid");
	}
	assert.equal(check(full + full).state, "invalid");
	const packageBytes = fs.readFileSync(original);
	fs.appendFileSync(original, "\n");
	assert.equal(check(full, 2).state, "invalid");
	fs.writeFileSync(original, packageBytes);
	const receipt = file("Juego", folder, "smoke.json");
	const saved = fs.readFileSync(receipt, "utf8");
	fs.writeFileSync(receipt, saved.replace("Workspace/TresMareas", "Workspace/other"));
	assert.equal(check(full, 2).state, "invalid");
	fs.writeFileSync(receipt, saved);
	fs.appendFileSync(copy, "\n");
	assert.equal(check(full, 2).state, "invalid");
});

test("a read-only MCP client can only review the pre-bound Play copy and never obtains log text, paths or identifiers", async t => {
	const { cwd, ok, cli, file, write, prepare, simulate } = sample(t);
	const plan = prepare();
	prepare("Nueva");
	const output = file("Juego/Play.log");
	write("Juego/Play.log", "PRIVATE_MESSAGE\n");
	const flags = ["agent", "--log", "Play.log", "--smoke", folder];
	assert.equal(cli(["agent", "--smoke", folder, "--list"], { cwd }).status, 2);
	const specs = JSON.parse(ok([...flags, "--list"], { cwd }));
	const tool = specs.find(entry => entry.name === "lunarc_smoke");
	assert.ok(tool.annotations.readOnlyHint);
	assert.equal(tool.inputSchema.additionalProperties, false);
	assert.deepEqual(Object.keys(tool.inputSchema.properties), ["cursor"]);
	assert.ok(!JSON.parse(ok(["agent", "--log", "Play.log", "--list"], { cwd })).some(entry => entry.name === tool.name));
	const config = JSON.parse(ok([...flags, "--config", "json"], { cwd }));
	assert.deepEqual(config.mcpServers.lunarc.args.slice(-4), ["--log", output, "--smoke", folder]);

	const child = spawn(launcher, flags, { cwd, timeout: 20000 });
	t.after(() => child.kill());
	const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
	const send = async (id, args) => {
		child.stdin.write(call(id, args));
		const text = (await lines.next()).value;
		assert.doesNotMatch(text, /PRIVATE_MESSAGE|LunarcSmoke1|Linterna|Bitacora/);
		assert.ok(!text.includes(cwd) && !text.includes(plan.trial.id));
		return JSON.parse(text);
	};
	const first = await send(1);
	assert.equal(first.result.structuredContent.state, "incomplete");
	const body = simulate("happy");
	fs.appendFileSync(output, body);
	const second = await send(2);
	assert.equal(second.result.structuredContent.state, "passed");
	assert.equal(second.result.structuredContent.ok, true);
	for (const arg of [{ apply: "yes" }, { file: "somewhere" }, { folder: "Nueva" }]) {
		const blocked = await send(3, arg);
		assert.ok(blocked.error || blocked.result?.isError);
	}
	fs.renameSync(file("Juego", folder), file("Juego/Old"));
	fs.renameSync(file("Juego/Nueva"), file("Juego", folder));
	assert.equal((await send(4)).result.isError, true);
	const exit = once(child, "exit");
	child.stdin.end();
	assert.equal((await exit)[0], 0);
});

test("smoke refuses nested probes and publication even if a test copy is moved over the original", t => {
	const { cli, run, cwd, file, prepare, original, copy } = sample(t);
	for (const args of [
		["-o", "../escape"], ["-o", "dist"], ["-o", "src/nested"], ["-o", "Trial", "--seconds", "31"],
		["-o", "Trial", "--expect-server", "PlayerGui/Screen"], ["-o", "Trial", "--expect-server", "Workspace/../Item"],
		["-o", "Trial", "--expect-client", "ServerStorage/Hidden"], ["-o", "Trial", "--expect-client", "PlayerGui//Panel"],
		["-o", "Trial", "--expect-client", "PlayerGui/Line\nBreak"], ["-o", "Trial", "--place", "missing"],
	]) {
		assert.equal(run(["prepare", ...args], 2).state, "invalid");
	}
	assert.ok(!fs.existsSync(file("Juego/Trial")));
	const plan = prepare();
	assert.equal(run(["prepare", "-o", folder], 2).state, "invalid");
	assert.equal(sha(copy), plan.trial.copySha256);
	fs.copyFileSync(copy, original);
	const publication = cli(["publish", "--env", "test", "--json"], { cwd });
	assert.notEqual(publication.status, 0);
	const status = JSON.parse(publication.stdout);
	assert.match(status.error, /observadores/);
	assert.equal(status.uploadAttempted, false);
	assert.equal(run(["prepare", "-o", "Again"], 2).state, "invalid");
	assert.ok(!fs.existsSync(file("Juego/Again")));
});

test("smoke can wait for a growing log, rejects partial lines and detects a changed artifact during the wait", async t => {
	const { cwd, file, prepare, simulate, original, run, ok } = sample(t);
	const trial = prepare();
	const log = file("Juego/Test.log");
	const body = simulate("happy");
	function follow() {
		const child = spawn(launcher, ["smoke", "check", folder, "--file", log, "--wait", "6", "--json"], { cwd, timeout: 10000 });
		t.after(() => child.kill());
		let out = "";
		child.stdout.on("data", chunk => { out += chunk; });
		return once(child, "close").then(([status]) => ({ status, report: JSON.parse(out) }));
	}
	const result = follow();
	await delay(250);
	fs.writeFileSync(log, body.trimEnd());
	await delay(500);
	assert.equal(run(["check", folder, "--file", log], 1).state, "incomplete");
	fs.appendFileSync(log, "\n");
	const done = await result;
	assert.equal(done.status, 0);
	assert.equal(done.report.state, "passed");
	for (const value of [trial, done.report]) {
		const digest = ok(["context", "--from", "-"], { cwd, input: JSON.stringify(value) });
		assert.match(digest, /smoke/);
		assert.ok(!digest.includes(trial.trial.id) && !digest.includes(cwd));
	}
	fs.writeFileSync(log, "");
	const stale = follow();
	await delay(350);
	fs.appendFileSync(original, "\n");
	fs.writeFileSync(log, body);
	const fail = await stale;
	assert.equal(fail.status, 2);
	assert.equal(fail.report.state, "invalid");
});

test("explicit local launch targets only the new copy and automatic Studio log discovery honors the chosen launcher", async t => {
	const { file, dir, write, run, simulate, copy, original } = sample(t);
	const env = { HOME: dir, XDG_DATA_HOME: file("share"), TUXBLOX_ROOT: file("Tux Blox"),
		RESULT: file("called"), ROBLOX_API_KEY: "LOCAL_KEY" };
	write("Tux Blox/TuxBloxLauncher", "#!/bin/sh\nif [ -n \"$ROBLOX_API_KEY\" ]; then exit 2; fi\nprintf '%s\\n' \"$@\" > \"$RESULT\"\n", 0o755);
	const plan = run(["prepare", "-o", folder, ...paths, "--open", "--launcher", "tuxblox"], 0, { env });
	assert.equal(plan.launchRequested, true);
	await eventually(() => fs.existsSync(env.RESULT) && fs.statSync(env.RESULT).size > 0, () => "launcher did not receive the file");
	assert.equal(fs.readFileSync(env.RESULT, "utf8"), "--open-file\n" + copy + "\n");
	assert.notEqual(original, copy);
	const full = simulate("happy");
	const bad = simulate("missing");
	write("Tux Blox/RobloxStudio/logs/1_Studio_Test.log", full);
	write("share/vinegar/appdata/Roblox/logs/2_Studio_Test.log", bad);
	assert.equal(run(["check", folder, "--launcher", "tuxblox"], 0, { env }).state, "passed");
	assert.equal(run(["check", folder, "--launcher", "vinegar"], 1, { env }).state, "failed");
	fs.symlinkSync(file("Tux Blox/RobloxStudio/logs/1_Studio_Test.log"), file("Juego/link.log"));
	assert.equal(run(["check", folder, "--file", "link.log"], 2).state, "invalid");
	assert.equal(run(["check", folder, "--wait", "181"], 2).state, "invalid");
});

test("the XML copy preserves every original byte including unknown terrain, CDATA and loading-screen settings", t => {
	const { prepare, original, copy, file, run } = sample(t);
	const scene = '<Item class="Workspace" referent="w"><Properties><string name="Name">Workspace</string></Properties>' +
		'<Item class="Terrain" referent="ter"><Properties><string name="Name">Terrain</string>' +
		'<AssetContentMap name="VoxelGridAssetContentMap">[{"key":"example","data":"Um9qbyBpcyBjb29sIQ=="}]</AssetContentMap>' +
		'</Properties></Item></Item>' +
		'<Item class="ReplicatedFirst" referent="first"><Properties><string name="Name">ReplicatedFirst</string></Properties>' +
		'<Item class="LocalScript" referent="intro"><Properties><string name="Name">Intro</string>' +
		'<string name="Source"><![CDATA[-- </Item> <Item class="ServerScriptService"> ©\nprint("carga")\n]]></string>' +
		'</Properties></Item></Item>';
	const bytes = fs.readFileSync(original, "utf8").replace("</roblox>", scene + "</roblox>");
	fs.writeFileSync(original, bytes);
	const { trial } = prepare();
	const text = fs.readFileSync(copy, "utf8");
	assert.ok(text.includes(scene));
	// The two observers are the only insertions when the destination services exist.
	const pattern = new RegExp('<Item class="(?:LocalScript|Script)" referent="LunarcSmoke_' + trial.id + '_(?:client|server)">[\\s\\S]*?</Item>', "g");
	assert.equal(text.match(pattern).length, 2);
	assert.equal(text.replace(pattern, ""), bytes);
	assert.equal(fs.readFileSync(original, "utf8"), bytes);
	// No script services in this scene. Add just the missing containers.
	const minimal = '<roblox version="4">' + scene + '</roblox>';
	fs.writeFileSync(original, minimal);
	prepare("Vacío");
	const other = fs.readFileSync(file("Juego/Vacío/Play.rbxlx"), "utf8");
	assert.ok(other.startsWith('<roblox version="4">' + scene));
	assert.ok(other.includes('class="StarterPlayerScripts"'));
	assert.ok(other.includes('class="ServerScriptService"'));
	assert.equal(fs.readFileSync(original, "utf8"), minimal);
	const two = minimal.replace("</roblox>", '<Item class="ServerScriptService" referent="s1"></Item>' +
		'<Item class="ServerScriptService" referent="s2"></Item></roblox>');
	fs.writeFileSync(original, two);
	assert.equal(run(["prepare", "-o", "Duplicado"], 2).state, "invalid");
	assert.ok(!fs.existsSync(file("Juego/Duplicado")));
});

test("the Play cursor requires a new session and a later partial start suppresses an earlier success", t => {
	const { prepare, run, check, simulate, file, cwd, ok, cli } = sample(t);
	const plan = prepare();
	const body = simulate("happy");
	const next = body.replaceAll("11111111", "bbbbbbbb");
	const other = body.replaceAll(plan.trial.id, "a".repeat(32));
	const result = check(body, 0);
	assert.equal(result.place, "main");
	assert.equal(result.passed, true);
	assert.equal(plan.passed, false);
	assert.equal(plan.phase, "prepared");
	assert.match(result.nextCursor, /^[0-9a-f]{24}$/);
	const [start, ready] = body.split("\n");
	for (const [input, phase] of [["", "awaitingServer"], [start + "\n", "awaitingClient"],
		[start + "\n" + ready + "\n", "awaitingResult"], [body + next.split("\n")[0], "partialLine"]]) {
		const report = check(input);
		assert.equal(report.phase, phase);
		assert.equal(report.passed, false);
		const context = cli(["context", "--from", "-", "--json"], { cwd, input: JSON.stringify(report) });
		assert.equal(context.status, 1);
		const digest = JSON.parse(context.stdout);
		assert.ok(digest.summary.includes(phase));
	}
	assert.equal(check(other + body, 0).state, "passed");
	assert.equal(check(body + other).state, "superseded");
	assert.equal(check(body + next).state, "invalid");
	const args = ["check", folder, "--file", "-", "--cursor", result.nextCursor];
	assert.equal(run(args, 1, { input: body }).state, "incomplete");
	assert.equal(run(args, 1, { input: next }).phase, "cursorLost");
	assert.equal(run(args, 1, { input: body + body }).state, "invalid");
	const current = run(args, 0, { input: body + next });
	assert.notEqual(current.nextCursor, result.nextCursor);
	fs.writeFileSync(file("Juego/Play.log"), body + next);
	const rpc = JSON.parse(ok(["agent", "--log", "Play.log", "--smoke", folder], {
		cwd, input: call(1, { cursor: result.nextCursor }),
	}));
	assert.deepEqual(rpc.result.structuredContent, current);
});

test("MCP names the bound map in a multi-place game and never treats preparation as evidence of gameplay", t => {
	const { file, ok, write } = sandbox(t);
	ok(["new", "Juego", "--language", "luau", "--template", "multiplace", "--yes"]);
	const cwd = file("Juego");
	ok(["build"], { cwd });
	const plan = JSON.parse(ok(["smoke", "prepare", "--place", "lobby", "-o", "Vestíbulo", "--json"], { cwd }));
	const prefix = "LunarcSmoke1/" + plan.trial.id + "/" + "a".repeat(32) + "/";
	write("Juego/Play.log", ["start", "ready", "result/ok/ok"].map(s => prefix + s + "\n").join(""));
	const project = JSON.parse(call(1, { place: "game" }));
	project.params.name = "lunarc_project";
	const [brief, evidence] = ok(["agent", "--log", "Play.log", "--smoke", "Vestíbulo"], {
		cwd, input: JSON.stringify(project) + "\n" + call(2),
	}).trim().split("\n").map(s => JSON.parse(s).result.structuredContent);
	assert.equal(brief.smokePlace, "lobby");
	assert.equal(evidence.place, "lobby");
	assert.equal(evidence.serverPath, false);
	assert.equal(evidence.clientPath, false);
	assert.match(evidence.hint, /No se exigieron/);
});
