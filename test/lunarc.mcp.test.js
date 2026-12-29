import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import http from "node:http";
import test from "node:test";

import { availablePair, eventually, launcher, sandbox } from "./lunarc.fixture.js";

const request = '{"jsonrpc":"2.0","id":1,"method":"initialize"}\n';

function studio(t) {
	const { file, cli, ok, read, write, dir } = sandbox(t);
	const env = {
		HOME: file("home"), XDG_CONFIG_HOME: file("settings"), XDG_DATA_HOME: file("local data"),
		PATH: file("bin") + ":" + process.env.PATH, RECORD: file("events"), TUXBLOX_ROOT: "",
	};
	const stub = `#!/usr/bin/env node
const fs = require("node:fs");
fs.appendFileSync(process.env.RECORD, JSON.stringify(process.argv.slice(1))+"\\n");
process.stdout.write(fs.readFileSync(0));
process.exitCode = Number(process.env.STUB_CODE) || 0;
`;
	const fake = (path) => write(path, stub, 0o755);
	const events = () => read("events").trim().split("\n").map((s) => JSON.parse(s));
	const options = (opts) => ({ ...opts, env: { ...env, ...opts?.env } });
	return {
		dir, env, fake, file, read, write, events,
		ok: (args, opts) => ok(args, options(opts)), cli: (args, opts) => cli(args, options(opts)),
	};
}

test("the wizard offers all Studio options, keeps the SSH destination local and does not launch anything", (t) => {
	const { file, cli, read, fake, ok } = studio(t);
	fake("bin/ssh");
	const result = cli(["new", "Islas", "--interactive", "--no-install"], {
		input: "Viaje\n2\n1\n4\nsetter@mi-equipo\n1\n2\n",
	});
	assert.equal(result.status, 0, result.stderr);
	assert.match(result.stderr, /Vinegar.*\n.*TuxBlox.*\n.*SSH/);
	const config = read("Islas/.codex/config.toml");
	assert.match(config, /\[mcp_servers.roblox-studio\]/);
	assert.match(config, /"mcp", "run"/);
	assert(!config.includes("setter"));
	assert(!read("Islas/lunarc.toml").includes("mi-equipo"));
	const settings = file("settings/lunarc/studio");
	const files = fs.readdirSync(settings);
	assert.equal(files.length, 1);
	assert.match(read("settings/lunarc/studio", files[0]), /setter@mi-equipo/);
	assert.equal(fs.statSync(file("settings/lunarc/studio", files[0])).mode & 0o077, 0);
	const status = JSON.parse(ok(["mcp", "status", "Islas", "--json"]));
	assert.equal(status.provider, "remote");
	assert.equal(status.ready, true);
	assert(!fs.existsSync(file("events")));
});

test("native and Flatpak Vinegar use their own deployments, not a hardcoded Wine version", (t) => {
	const { fake, file, write, ok, events } = studio(t);
	fake("bin/vinegar");
	fake("bin/flatpak");
	const flat = "home/.var/app/org.vinegarhq.Vinegar/data/vinegar/deployment/StudioMCP.exe";
	const native = "local data/vinegar/deployment/StudioMCP.exe";
	write(flat, "");
	write(native, "");
	ok(["new", "Mapa", "--mcp", "vinegar", "--client", "vscode", "--yes"]);
	const config = JSON.parse(ok(["mcp", "config", "Mapa", "--format", "vscode"]));
	assert.equal(config.servers["roblox-studio"].type, "stdio");
	assert.equal(ok(["mcp", "run", "Mapa"], { input: request }), request);
	ok(["mcp", "setup", "Mapa", "--mcp", "vinegar", "--vinegar", "flatpak", "--yes"]);
	assert.equal(ok(["mcp", "run", "Mapa"], { input: request }), request);
	fs.unlinkSync(file(native));
	const old = "local data/vinegar/versions/version-123/StudioMCP.exe";
	write(old, "");
	ok(["mcp", "setup", "Mapa", "--mcp", "vinegar", "--vinegar", "native"]);
	ok(["mcp", "run", "Mapa"]);
	assert.deepEqual(events(), [
		[file("bin/vinegar"), "exec", file(native)],
		[file("bin/flatpak"), "run", "org.vinegarhq.Vinegar", "exec", file(flat)],
		[file("bin/vinegar"), "exec", file(old)],
	]);
});

test("TuxBlox default and explicit gateways preserve stdio, exit code, arguments and working directory independence", (t) => {
	const { fake, file, cli, ok, read, env, events } = studio(t);
	const custom = "Tools with spaces/studio-mcp";
	fake("home/.tuxblox/studio-mcp");
	fake(custom);
	ok(["new", "Mapa de café", "--yes", "--mcp", "tuxblox", "--client", "claude"]);
	const entry = JSON.parse(read("Mapa de café/.mcp.json")).mcpServers["roblox-studio"];
	assert.equal(entry.command, launcher);
	assert.deepEqual(entry.args, ["mcp", "run", file("Mapa de café")]);
	const result = spawnSync(entry.command, entry.args, {
		env: { ...process.env, ...env, STUB_CODE: "27" }, encoding: "utf8", timeout: 5000, input: request,
	});
	assert.equal(result.status, 27, result.stderr);
	assert.equal(result.stdout, request);
	ok(["mcp", "setup", "Mapa de café", "--mcp", "tuxblox", "--gateway", file(custom)]);
	assert.equal(ok(entry.args, { input: request }), request);
	assert.deepEqual(events(), [[file("home/.tuxblox/studio-mcp")], [file(custom)]]);
	ok(["mcp", "setup", "Mapa de café", "--mcp", "none"]);
	assert.equal(JSON.parse(ok(["mcp", "status", "Mapa de café", "--json"])).enabled, false);
	assert.notEqual(cli(entry.args).status, 0);
	assert.equal(events().length, 2);
});

test("TuxBlox finds AppImage and Flatpak gateways, honors the configured root and never falls back from --gateway", (t) => {
	const { fake, file, ok, cli, events } = studio(t);
	const flat = "home/.var/app/net.tuxblox.TuxBlox/data/tuxblox/studio-mcp";
	const image = "home/.local/share/tuxblox/studio-mcp";
	const xdg = "local data/tuxblox/studio-mcp";
	const custom = "custom/install";
	ok(["new", "Test", "--yes", "--mcp", "tuxblox"]);
	for (const location of [flat, image, xdg]) {
		fake(location);
		assert.equal(ok(["mcp", "run", "Test"], { input: request }), request);
	}
	fake(custom + "/studio-mcp");
	const env = { TUXBLOX_ROOT: file(custom) };
	ok(["mcp", "run", "Test"], { env });
	assert.match(cli(["mcp", "run", "Test"], { env: { TUXBLOX_ROOT: "relative" } }).stderr, /absoluta/);
	ok(["mcp", "setup", "Test", "--mcp", "tuxblox", "--gateway", file("missing"), "--yes"]);
	assert.notEqual(cli(["mcp", "run", "Test"], { env }).status, 0);
	assert.deepEqual(events(), [flat, image, xdg, custom + "/studio-mcp"].map((name) => [file(name)]));
});

test("SSH uses a fixed remote command, no PTY or secrets, and does not reuse a multiplexed client", (t) => {
	const { fake, file, ok, cli, events } = studio(t);
	fake("bin/ssh");
	ok(["new", "Islas", "--template", "multiplace", "--mcp", "remote", "--host", "maria@studio",
		"--ssh-port", "2222", "--port", "40041", "--yes"]);
	assert.equal(ok(["mcp", "run", "Islas"], { input: request }), request);
	const [mcp] = events();
	assert.equal(mcp[0], file("bin/ssh"));
	assert(mcp.includes("-T") && mcp.includes("BatchMode=yes") && mcp.includes("ClearAllForwardings=yes"));
	assert(mcp.includes("2222"));
	assert.deepEqual(mcp.slice(-3), ["--", "maria@studio", 'cmd.exe /d /c call "%LOCALAPPDATA%\\Roblox\\mcp.bat"']);
	assert(!mcp.includes("-R") && !mcp.includes("-n"));
	assert(mcp.includes("ControlPath=none") && mcp.includes("ForkAfterAuthentication=no"));
	assert.notEqual(cli(["tunnel", "Islas", "--place", "bad"]).status, 0);
	assert.notEqual(cli(["tunnel", "Islas", "--port", "3456"]).status, 0);
	assert.notEqual(cli(["tunnel", "Islas", "--host", "bad;uname"]).status, 0);
	assert.notEqual(cli(["tunnel", "Islas", "--ssh-port", "3123"]).status, 0);
	assert.equal(events().length, 1);
});

test("tunnels require live Rojo maps and can target another SSH host without enabling MCP", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 for live Rojo tests",
	timeout: 30000,
}, async (t) => {
	const { fake, file, ok, cli, events } = studio(t);
	fake("bin/ssh");
	const port = await availablePair();
	ok(["new", "Islas", "--template", "multiplace", "--language", "luau", "--mcp", "remote", "--host", "maria@studio",
		"--ssh-port", "2222", "--port", String(port), "--yes"]);
	assert.match(cli(["tunnel", "Islas"]).stderr, /No hay Rojo/);
	const proc = spawn(launcher, ["serve"], { cwd: file("Islas"), stdio: ["ignore", "pipe", "pipe"] });
	const exited = once(proc, "exit");
	let log = "";
	for (const stream of [proc.stdout, proc.stderr]) stream.on("data", (data) => { log += data.toString(); });
	try {
		await eventually(() => (log.match(/Rojo server listening/g) ?? []).length === 2, () => log);
		const report = JSON.parse(ok(["doctor", "Islas", "--live", "--strict", "--json"]));
		assert.equal(report.checks.filter((c) => c.status === "ok" && c.id.endsWith(".server")).length, 2);
		assert.match(cli(["tunnel", "Islas", "--place", "game", "--port", String(port)]).stderr, /Islas-lobby.*Islas-game/);
		ok(["tunnel", "Islas"]);
		ok(["tunnel", "Islas", "--place", "game", "--port", String(port + 1)]);
		ok(["mcp", "setup", "Islas", "--mcp", "none", "--yes"]);
		ok(["tunnel", "Islas", "--host", "estudio", "--ssh-port", "2200"]);
		assert.equal(JSON.parse(ok(["mcp", "status", "Islas", "--json"])).enabled, false);
	} finally {
		if (proc.exitCode === null) proc.kill("SIGINT");
		await exited;
	}
	const [all, one, standalone] = events();
	assert(all.includes("-N") && all.includes("-n") && all.includes("ExitOnForwardFailure=yes"));
	assert(all.includes("2222") && all.includes("ControlPath=none"));
	const forward = (p) => `127.0.0.1:${p}:127.0.0.1:${p}`;
	assert(all.includes(forward(port)) && all.includes(forward(port + 1)));
	assert.deepEqual(one.slice(-4), ["-R", forward(port + 1), "--", "maria@studio"]);
	assert(standalone.includes("2200") && standalone.at(-1) === "estudio");
	assert.equal(events().length, 3);
});

test("a different HTTP service never triggers a remote forward", async (t) => {
	const { dir, env, fake, file, ok } = studio(t);
	fake("bin/ssh");
	const requests = [];
	const server = http.createServer((req, res) => {
		requests.push([req.method, req.url]);
		res.end("not a Rojo server");
	}).listen(0, "127.0.0.1");
	t.after(() => server.close());
	await once(server, "listening");
	ok(["new", "Islas", "--language", "luau", "--port", String(server.address().port), "--yes"]);
	const proc = spawn(launcher, ["tunnel", "Islas", "--host", "estudio"], {
		cwd: dir, timeout: 5000, env: { ...process.env, ...env }, stdio: ["ignore", "ignore", "pipe"],
	});
	let error = "";
	proc.stderr.on("data", (s) => { error += s; });
	const [code] = await once(proc, "close");
	assert.equal(code, 2, error);
	assert.match(error, /no respondió como Rojo/);
	assert.deepEqual(requests, [["GET", "/api/rojo"]]);
	assert(!fs.existsSync(file("events")));
});

test("invalid Studio flags fail before file creation, missing tools have actionable diagnostics", (t) => {
	const { cli, ok, file } = studio(t);
	for (const args of [
		["--mcp", "remote"], ["--mcp", "remote", "--host", "dev@-bad"],
		["--mcp", "remote", "--host", "user:secret@host"], ["--mcp", "remote", "--host", "host --bad"],
		["--mcp", "remote", "--host", "host", "--ssh-port", "0"],
		["--mcp", "vinegar", "--gateway", "/tmp/fake"], ["--mcp", "tuxblox", "--gateway", "relative path"],
		["--mcp", "none", "--host", "host"], ["--mcp", "other"], ["--client", "codex"],
	]) {
		assert.notEqual(cli(["new", "bad", "--yes", ...args]).status, 0, args.join(" "));
		assert(!fs.existsSync(file("bad")));
	}
	ok(["new", "fresh", "--yes", "--mcp", "tuxblox"]);
	const status = cli(["mcp", "status", "fresh", "--json"]);
	assert.equal(status.status, 1);
	assert.match(JSON.parse(status.stdout).message, /Copy MCP Gateway Location/);
	const run = cli(["mcp", "run", "fresh"]);
	assert.notEqual(run.status, 0);
	assert.equal(run.stdout, "");
	assert.match(run.stderr, /studio-mcp/);
});

test("import and reconfiguration never replace existing MCP client files or follow linked directories", (t) => {
	const { write, read, cli, ok, file } = studio(t);
	const existing = '{"mcpServers":{"mine":{"command":"yes"}}}';
	write("old/.mcp.json", existing);
	write("old/main.project.json", "{}");
	const imported = cli(["init", "old", "--mcp", "vinegar", "--client", "claude", "--yes"]);
	assert.equal(imported.status, 0, imported.stderr);
	assert.match(imported.stderr, /Se conserva/);
	assert.equal(read("old/.mcp.json"), existing);
	fs.mkdirSync(file("outside"));
	fs.symlinkSync(file("outside"), file("old/.cursor"));
	assert.notEqual(cli(["mcp", "setup", "old", "--mcp", "tuxblox", "--client", "cursor"]).status, 0);
	assert(!fs.existsSync(file("outside/mcp.json")));
	ok(["mcp", "setup", "old", "--mcp", "vinegar", "--client", "vscode"]);
	assert.equal(read("old/.vscode/mcp.json"), ok(["mcp", "config", "old", "--format", "vscode"]));
});

test("mcp test negotiates stdio, responds to ping and reads all tools without invoking any", (t) => {
	const { ok, cli, write, read } = studio(t);
	write("home/.tuxblox/studio-mcp", `#!/usr/bin/env node
const fs = require("node:fs");
const rl = require("node:readline").createInterface({input:process.stdin});
function send(message) { console.log(JSON.stringify({jsonrpc:"2.0", ...message})); }
rl.on("line", line => {
 const {id, method, params, result} = JSON.parse(line);
 fs.appendFileSync(process.env.RECORD, (method ?? "response") + "\\n");
 if (method === "initialize") {
  if (!params.clientInfo?.version || params.clientInfo.name !== "lunarc") process.exit(7);
  send({method: "ping", id:10});
 } else if (id === 10 && result) {
  send({id:1, result:{protocolVersion:"2024-11-05", capabilities:{tools:{}}, serverInfo:{name:"Studio test",version:"1.0"}}});
 } else if (method === "tools/list") {
  send({method:"notifications/tools/list_changed"});
  send({id, result:params.cursor === "two" ? {tools:[{name:"inspect"}]} : {nextCursor:"two", tools:[{name:"list_roblox_studios"}]}});
 } else if (method !== "notifications/initialized") process.exit(8);
});
`, 0o755);
	ok(["new", "world", "--mcp", "tuxblox", "--yes"]);
	const report = JSON.parse(ok(["mcp", "test", "world", "--json", "--timeout", "3"]));
	assert.equal(report.ok, true);
	assert.equal(report.result.server, "Studio test");
	assert.equal(report.result.protocol, "2024-11-05");
	assert.deepEqual(report.result.tools, ["list_roblox_studios", "inspect"]);
	assert.deepEqual(read("events").trim().split("\n"), [
		"initialize", "response", "notifications/initialized", "tools/list", "tools/list",
	]);
	ok(["mcp", "test", "world", "--require-tool", "inspect"]);
	const missing = cli(["mcp", "test", "world", "--require-tool", "list_roblox", "--json"]);
	assert.equal(missing.status, 1);
	const mismatch = JSON.parse(missing.stdout);
	assert.equal(mismatch.ok, false);
	assert.match(mismatch.error, /list_roblox/);
	assert.deepEqual(mismatch.result.tools, report.result.tools);
	assert(!read("events").includes("tools/call"));
});

test("mcp test handles interruption, malformed replies and timeouts without leaving its child running", (t) => {
	const { cli, ok, read, write } = studio(t);
	ok(["new", "world", "--mcp", "tuxblox", "--yes"]);
	for (const [behavior, expected] of [
		["process.exit(5);", /cerró/],
		["console.log('unexpected output');", /JSON-RPC/],
		['console.log(JSON.stringify({id:1,jsonrpc:"2.0",error:{code:-1,message:"no studio"}}));', /no studio/],
		["setInterval(() => {}, 200);", /Sin respuesta/],
	]) {
		write("home/.tuxblox/studio-mcp", `#!/usr/bin/env node
require("node:fs").writeFileSync(process.env.RECORD, String(process.pid));
${behavior}
`, 0o755);
		const result = cli(["mcp", "test", "world", "--timeout", "1", "--json"], { timeout: 5000 });
		assert.equal(result.status, 1, result.stderr);
		const report = JSON.parse(result.stdout);
		assert.equal(report.ok, false);
		assert.match(report.error, expected);
		assert.throws(() => process.kill(Number(read("events")), 0), { code: "ESRCH" });
	}
});

test("moved clients get an offline warning and a two-step, profile-aware repair", (t) => {
	const { file, cli, read, fake, ok } = studio(t);
	const formats = {
		codex: ".codex/config.toml", claude: ".mcp.json", vscode: ".vscode/mcp.json", cursor: ".cursor/mcp.json",
	};
	fake("bin/ssh");
	ok(["new", "Antes", "--language", "luau", "--yes"]);
	for (const name of Object.keys(formats)) {
		ok(["mcp", "setup", "Antes", "--mcp", "remote", "--host", "secret@private-pc", "--client", name, "--yes"]);
	}
	assert.equal(JSON.parse(ok(["mcp", "status", "Antes", "--check-clients", "--json"])).clients.length, 4);
	fs.renameSync(file("Antes"), file("Después 2"));
	const cwd = file("Después 2/src");
	const status = () => cli(["mcp", "status", "--json", "--check-clients"], { cwd });
	assert.equal(status().status, 1);
	const moved = JSON.parse(ok(["mcp", "status", "--json"], { cwd }));
	assert.equal(moved.enabled, false);
	assert.deepEqual(moved.clients, Object.entries(formats).map(([client, file]) =>
		({ client, file, state: "projectMoved", generated: true })));
	assert.doesNotMatch(JSON.stringify(moved), /Antes|Después|secret|private-pc|lunarc Linux/);
	assert.match(cli(["mcp", "repair", "--client", "codex", "--apply"], { cwd }).stderr, /mcp setup/);
	assert.equal(JSON.parse(ok(["doctor", "--share"], { cwd })).checks.filter(c => c.id === "mcp.client").length, 4);
	ok(["mcp", "setup", "--mcp", "remote", "--host", "nuevo", "--yes"], { cwd });
	for (const [name, path] of Object.entries(formats)) {
		const repair = ["mcp", "repair", "--client", name];
		assert.match(ok(repair, { cwd }), /Sin cambios/);
		assert.match(read("Después 2", path), /Antes/);
		assert.match(ok([...repair, "--apply"], { cwd }), /actualizadas/);
		assert.equal(read("Después 2", path), ok(["mcp", "config", "--format", name], { cwd }));
		assert.match(ok([...repair, "--apply"], { cwd }), /Rutas correctas/);
	}
	assert.equal(status().status, 0);
	assert(JSON.parse(status().stdout).clients.every(c => c.state === "current" && c.generated));
	ok(["mcp", "setup", "--mcp", "none", "--yes"], { cwd });
	assert(JSON.parse(status().stdout).clients.every(c => c.state === "disabled"));
	assert(!fs.existsSync(file("events")));
});

test("a relocated launcher can be repaired without running it or replacing custom JSONC or TOML", (t) => {
	const { file, cli, read, write, fake, ok } = studio(t);
	fake("bin/ssh");
	fake("antiguo/lunarc");
	ok(["new", "Demo", "--client", "vscode", "--mcp", "remote", "--host", "private", "--yes"]);
	const path = "Demo/.vscode/mcp.json";
	const expected = read(path);
	const old = expected.replace(launcher, file("antiguo/lunarc"));
	write(path, old);
	const status = () => JSON.parse(ok(["mcp", "status", "Demo", "--json"])).clients;
	const apply = name => cli(["mcp", "repair", "Demo", "--client", name, "--apply"]);
	assert.equal(status()[0].state, "launcherMoved");
	assert.equal(apply("vscode").status, 0);
	assert.equal(read(path), expected);
	const custom = "// mi-token\n" + old.replace('"type": "stdio"', '"type": "stdio",');
	write(path, custom);
	write("Demo/.codex/config.toml", "[mcp_servers.roblox-studio]\ncommand='lunarc'\nargs=['mcp','run']\n\n[mcp_servers.otro]\ncommand='secreto'");
	write("Demo/.cursor/mcp.json", JSON.stringify({ mcpServers: { "roblox-studio": { command: "/bin/otro", args: ["mcp", "run", "/secret"] } } }));
	write("Demo/.mcp.json", '{"mcpServers":{"otro":{"command":"secreto"}}}');
	const clients = status();
	assert.deepEqual(clients.map(c => c.state), ["external", "launcherMoved", "external"]);
	assert(clients.every(c => !c.generated));
	for (const client of ["codex", "vscode", "claude", "cursor"]) {
		const result = apply(client);
		assert.notEqual(result.status, 0);
		assert.doesNotMatch(result.stdout + result.stderr, /mi-token|secreto|antiguo|\/secret/);
	}
	assert.equal(read(path), custom);
	assert.match(read("Demo/.codex/config.toml"), /secreto/);
	assert(!fs.existsSync(file("events")));
});

test("MCP audits reject links, oversized, deeply nested, non-file and malformed settings without exposing data", (t) => {
	const { file, cli, read, write, ok } = studio(t);
	ok(["new", "Demo", "--yes", "--language", "luau"]);
	write("personal/mcp.json", "TOKENSECRETO");
	fs.symlinkSync(file("personal"), file("Demo/.vscode"));
	fs.symlinkSync(file("personal/mcp.json"), file("Demo/.mcp.json"));
	write("Demo/.codex/config.toml", "TOKENSECRETO = 'error");
	const path = "Demo/.cursor/mcp.json";
	write(path, "[".repeat(40000));
	const status = () => {
		const result = cli(["mcp", "status", "Demo", "--check-clients", "--json"]);
		assert.equal(result.status, 1);
		assert.doesNotMatch(result.stdout + result.stderr, /TOKENSECRETO|personal|lunarc Linux/);
		assert.deepEqual(JSON.parse(result.stdout).clients.map(c => c.state), ["unreadable", "linked", "linked", "unreadable"]);
	};
	status();
	write(path, " ".repeat(1024 * 1024) + "{}");
	status();
	fs.unlinkSync(file(path));
	fs.mkdirSync(file(path));
	status();
	for (const client of ["codex", "claude", "vscode", "cursor"]) {
		assert.notEqual(cli(["mcp", "repair", "Demo", "--client", client, "--apply"]).status, 0);
	}
	assert.equal(read("personal/mcp.json"), "TOKENSECRETO");
	assert.doesNotMatch(ok(["doctor", "Demo", "--share"]), /TOKENSECRETO|personal|lunarc Linux|Demo|codex|cursor/);
});

test("the wizard distinguishes local Studio gateways and SSH availability without executing them or changing its default", t => {
	const { file, fake, cli, write } = studio(t);
	const args = ["new", "--interactive", "--dry-run"];
	const input = "Islas\n\n1\nluau\n\n";
	const empty = cli(args, { input });
	assert.equal(empty.status, 0, empty.stderr);
	assert.match(empty.stderr, /Vinegar.*sin detectar/);
	assert.match(empty.stderr, /TuxBlox.*sin detectar/);
	fake("bin/ssh");
	fake("bin/vinegar");
	fake("home/.tuxblox/studio-mcp");
	write("local data/vinegar/deployment/StudioMCP.exe", "fixture");
	const found = cli(args, { input });
	assert.equal(found.status, 0, found.stderr);
	assert.match(found.stderr, /Vinegar.*StudioMCP.exe detectados/);
	assert.match(found.stderr, /TuxBlox.*studio-mcp detectado/);
	assert.match(found.stderr, /SSH.*cliente local detectado/);
	assert.match(found.stderr, /Vista previa · islas · MCP · none/);
	assert.equal(found.stdout, empty.stdout);
	for (const path of ["events", "settings", "islas"]) assert(!fs.existsSync(file(path)));
});
