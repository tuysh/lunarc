import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { sandbox } from "./lunarc.fixture.js";

const local = (p) => fileURLToPath(new URL(p, import.meta.url));
const tool = (name) => local("../target/lunarc/bin/" + name);
const diff = ["profile", "diff"];
const flags = ["profile", "probe", "--scene", "Puente", "--setup", "Linux.7", "--frames", "60", "--warmup", "10"];
const demo = [...diff, "--example"];
const marker = "LunarcPerf1 ";
const capture = (file, side, mode = "normal", prefix = "11111111") => {
	const result = spawnSync(tool("lune"), ["run", local("lunarc.profile.luau"), file, side, mode, prefix], {
		encoding: "utf8",
		timeout: 20000,
	});
	assert.equal(result.status, 0, result.stderr + result.stdout);
	return result.stdout.trim();
};

function fixture(t) {
	const box = sandbox(t);
	const { ok, cli, file } = box;
	const generate = (side, name, ...more) => {
		ok([...flags, "--side", side, "--build", name, ...more, "-o", name + ".luau"]);
		return file(name + ".luau");
	};
	const run = (args, status = 0, input = "") => {
		const r = cli([...diff, ...args, "--json"], { input });
		assert.equal(r.status, status, r.stderr + r.stdout);
		assert.equal(r.stderr, "");
		return JSON.parse(r.stdout);
	};
	return { ...box, generate, run };
}

test("the actual Luau probe observes the declared side, discards warmup, waits until the end to print and respects Studio permissions", (t) => {
	const { generate, file, write, read, run } = fixture(t);
	const a = generate("client", "Antigua", "--runs", "3");
	const b = generate("client", "Nueva", "--return");
	const server = generate("server", "Calcula", "--return");
	const check = spawnSync(
		tool("luau-lsp"),
		["analyze", "--definitions=@roblox=" + local("../target/lunarc/globalTypes.None.d.luau"), a, b, server],
		{ cwd: file(), encoding: "utf8", timeout: 30000 },
	);
	assert.equal(check.status, 0, check.stderr + check.stdout);
	assert.doesNotMatch(check.stderr + check.stdout, /\.luau\(\d+,\d+\):/);
	assert.doesNotMatch(read("Antigua.luau"), /HttpGet|RequestAsync|PostAsync|GetAsync|loadstring|require\(/);
	const base = capture(a, "client");
	const candidate = capture(b, "client", "normal", "22222222");
	assert.equal(base.split("\n").length, 9);
	assert.equal(candidate.split("\n").length, 3);
	const both = `[FLog::Output] [Client] ${base.split("\n").join("\n[Client] ")}\n${candidate}\n`;
	write("ambas.log", both);
	const report = run(["ambas.log", "--base", "Antigua", "--candidate", "Nueva"]);
	assert.equal(report.samples.base.runs.length, 3);
	assert.equal(report.metric, "FrameTime");
	assert.deepEqual(report.samples.base.runs[0].mainUs, { p50: 15500, p95: 19000, peak: 19000 });
	assert.equal(report.physicsP95Us.candidate.median, 1900);
	assert.equal(report.mainP95Us.delta, 0);
	assert.deepEqual(report.samples.base.runs[0].memoryMilliMb, [320350, 320950]);
	const fresh = capture(server, "server");
	const extra = generate("server", "Lab");
	write("1.log", fresh);
	write("2.log", capture(extra, "server", "normal", "33333333"));
	const heartbeat = run(["1.log", "2.log"]);
	assert.equal(heartbeat.metric, "HeartbeatTime");
	assert.equal(heartbeat.mainP95Us.base.median, 9500);
	assert.equal(heartbeat.samples.conditions.width, 0);
	for (const mode of ["live", "paused", "edit", "forbidden", "unavailable", "viewport", "players"]) {
		assert.equal(capture(a, "client", mode), "");
	}
	assert.equal(capture(a, "server", "wrong"), "");
	assert.equal(capture(server, "client", "wrong"), "");
});

function captures(name, prefix, change = 0) {
	const data = [];
	for (let i = 0; i < 60; i++) data.push(i < 30 ? 10200 : i < 57 ? 16100 + change : 39900, 3500);
	return [0, 24, 48].map((offset) => ({
		conditions: {
			frames: 60,
			warmup: 0,
			side: "client",
			scene: "MAIN_SECRET",
			setup: "PC-SECRET",
			engine: "0.671.2.0",
			width: 1280,
			height: 720,
			players: 1,
		},
		build: name,
		run: prefix + "-c3f0-406d-b6b4-84cee6f130f0",
		memory: [395000, 398999],
		offset,
		us: data.slice(offset * 2, (offset + 24) * 2),
	}));
}
const base = captures("A", "bbbbbbbb");
const next = captures("B", "abcd1234", 2000);
const line = (item) => marker + JSON.stringify(item);
const log = [...base, ...next].map(line).join("\n") + "\n";
const fromInput = ["-", "--base", "A", "--candidate", "B"];

test("interleaved Studio logs use nearest rank p50 and p95, exact decimal gates and medians across runs", (t) => {
	const { run, write, ok, read, file, cli } = fixture(t);
	const mix = [
		"debug: SECRET_MESSAGE",
		"extra " + line(next[0]),
		"2025Z [FLog::Output] [Client] " + line(base[1]),
		...[next[2], base[0], next[1], next[0], base[2]].map(line),
		...captures("Otro", "33331111").map(line),
	].join("\r\n");
	const r = run(
		[...fromInput, "--max-regression-ms", "2.000", "--max-p95-ms", "18.1", "--max-physics-ms", "3.5"],
		0,
		mix,
	);
	assert.deepEqual(r.samples.base.runs[0].mainUs, { p50: 10200, p95: 16100, peak: 39900 });
	assert.deepEqual(r.mainP95Us.candidate, { min: 18100, median: 18100, max: 18100 });
	assert.equal(r.mainP95Us.delta, 2000);
	assert.equal(r.memoryEndMilliMb.base.median, 398999);
	assert.equal(r.example, false);
	assert.doesNotMatch(JSON.stringify(r), /SECRET_MESSAGE|abcd1234|Otro/);
	const strict = run(
		[
			...fromInput,
			"--min-runs",
			"2",
			"--max-regression-ms",
			"1.999",
			"--max-p95-ms",
			"18.099",
			"--max-physics-ms",
			"3.499",
			"-o",
			"Resultados",
		],
		1,
		log,
	);
	assert.deepEqual(strict.failures, ["minRuns", "maxRegressionMs", "maxP95Ms", "maxPhysicsMs"]);
	assert.deepEqual(JSON.parse(read("Resultados", "profile.json")), strict);
	assert.match(read("Resultados", "Comparar.html"), /Fuera de presupuesto/);
	const more = [0, 1001, 49000]
		.flatMap((x, i) => captures("B", "a000000" + i, x))
		.map(line)
		.join("\n");
	write("base", base.map(line).join("\n"));
	write("after", more);
	const three = run(["base", "after"]);
	assert.equal(three.mainP95Us.delta, 1001);
	assert.deepEqual(three.mainP95Us.candidate, { min: 16100, median: 17101, max: 65100 });
	const even = [1, 2]
		.flatMap((x, i) => captures("B", "b000000" + i, x))
		.map(line)
		.join("\n");
	write("even", even);
	assert.equal(run(["base", "even"]).mainP95Us.candidate.median, 16102);
	assert.equal(run(["after", "base", "--max-regression-ms", "0"]).mainP95Us.delta, -1001);
	const compact = cli(["context", "--from", "Resultados/profile.json", "--max-bytes", "512"]);
	assert.equal(compact.status, 1);
	const context = compact.stdout;
	assert(Buffer.byteLength(context) <= 512);
	assert.doesNotMatch(context, /SECRET|abcd1234|Resultados/);
	assert.match(context, /18,100/);
	assert(fs.statSync(file("Resultados", "Comparar.html")).size > 1000);
	assert.equal(cli([...diff, "base", "after", "-o", "Resultados"]).status, 2);
});

test("incomplete, forged, ambiguous or incompatible samples cannot silently produce a comparison", (t) => {
	const { cli, write, file } = fixture(t);
	const invalid = (input) => {
		const result = cli([...diff, ...fromInput, "--json"], { input });
		assert.equal(result.status, 2, result.stdout);
		assert.equal(result.stdout, "");
		assert.doesNotMatch(result.stderr, /SECRET|abcd1234/);
	};
	for (const broken of [
		"",
		marker,
		"LunarcPerf2 {}\n" + log,
		"LunarcPerf1 null\n" + log,
		line(next[0]) + "\n" + log,
		log.split("\n").slice(1).join("\n"),
		log.trimEnd().slice(0, -5),
		log.replace(marker, "[Server] " + marker),
		log.replaceAll("abcd1234", "BBBBBBBB"),
		log.replaceAll("abcd1234", "broken!!"),
		log.replaceAll('"offset":24', '"offset":23'),
		log.replaceAll('"offset":48', '"offset":18446744073709551615'),
		log.replaceAll('"us":[', '"us":[42,'),
		log.replaceAll('"us":[', '"bad":true,"us":['),
		log.replaceAll("10200,3500", "0,3500"),
		log.replaceAll("10200,3500", "-1,3500"),
		log.replaceAll("395000", "1111111111"),
		log.replace("395000", "398666"),
		log.replaceAll("MAIN_SECRET", "<img>"),
		log.replace("LunarcPerf1 ", "LunarcPerf1 " + " ".repeat(2048)),
	])
		invalid(broken);
	for (const mismatch of [
		{ scene: "Otro" },
		{ setup: "Linux" },
		{ engine: "2" },
		{ players: 2 },
		{ height: 800 },
		{ width: 320 },
		{ warmup: 20 },
		{ side: "server", width: 0, height: 0 },
		{ side: "console" },
		{ frames: 61 },
	]) {
		const altered = next.map((c) => ({ ...c, conditions: { ...c.conditions, ...mismatch } }));
		invalid([...base, ...altered].map(line).join("\n"));
	}
	write("Registro", log);
	write("Base", base.map(line).join("\n"));
	fs.symlinkSync(file("Base"), file("Enlace"));
	for (const args of [
		["Registro", "Base"],
		["Base", "Base"],
		["Enlace", "Base"],
		["Registro", "--base", "A"],
		["Registro", "--base", "A", "--candidate", "A"],
		["--example", "Registro"],
		["--example", "--max-regression-ms", "0.0001"],
		["--example", "--max-regression-ms", "0.1e2"],
		["--example", "--max-p95-ms", "60000.001"],
		["--example", "--min-runs", "0"],
		["--example", "--max-physics-ms", "-0.1"],
	]) {
		assert.notEqual(cli([...diff, ...args]).status, 0, args.join(" "));
	}
});

test("synthetic reports are labeled, bounded and available only to a configured agent with a validated profile", (t) => {
	const { ok, cli, write, file, run, read } = fixture(t);
	const demoRun = run(["--example", "--max-regression-ms", "2", "-o", "Simulado"], 1);
	assert.equal(demoRun.example, true);
	assert.equal(demoRun.mainP95Us.delta, 2500);
	assert.equal(demoRun.samples.candidate.runs.length, 3);
	const screen = read("Simulado", "Comparar.html");
	assert.match(screen, /Ejemplo simulado/);
	assert.match(screen, /default-src 'none'/);
	assert.doesNotMatch(screen, /<script|https?:\/\//);
	assert.match(ok(demo), /EJEMPLO/);
	ok(["new", "Juego", "--language", "luau", "--yes"]);
	assert(!JSON.parse(ok(["agent", "Juego", "--list"])).some((t) => t.name === "lunarc_profile"));
	const cmd = ["agent", "Juego", "--profile", "Simulado", "--max-bytes", "512"];
	const tool = JSON.parse(ok([...cmd, "--list"])).find((t) => t.name === "lunarc_profile");
	assert(tool.annotations.readOnlyHint && !tool.inputSchema.additionalProperties);
	const zed = JSON.parse(ok([...cmd, "--config", "zed"])).context_servers.lunarc;
	assert(zed.args.includes(file("Simulado/profile.json")));
	const call = (args = {}) =>
		JSON.parse(
			ok(cmd, {
				input:
					JSON.stringify({
						jsonrpc: "2.0",
						id: 1,
						method: "tools/call",
						params: {
							name: "lunarc_profile",
							arguments: args,
							_meta: {
								"io.modelcontextprotocol/protocolVersion": "2026-07-28",
								"io.modelcontextprotocol/clientCapabilities": {},
							},
						},
					}) + "\n",
			}),
		);
	const response = call().result;
	assert(!response.isError);
	assert.equal(response.structuredContent.example, true);
	assert.match(JSON.stringify(response), /2,500/);
	assert.doesNotMatch(JSON.stringify(response), /Puente|Prueba|Simulado|profile.json/);
	assert.equal(call({ file: "otro.json" }).error.code, -32602);
	const name = "Simulado/profile.json";
	for (const altered of [
		{ example: false },
		{ ok: true },
		{ failures: [] },
		{ mainP95Us: {} },
		{ metric: "Secret" },
		{ hidden: "Secret" },
	]) {
		const body = JSON.stringify({ ...demoRun, ...altered });
		write(name, body);
		assert.equal(call().result.isError, true);
		assert.notEqual(cli(["context", "--from", "-"], { input: body }).status, 0);
	}
	fs.unlinkSync(file(name));
	fs.symlinkSync(file("Simulado", "Comparar.html"), file(name));
	assert.equal(cli([...cmd, "--list"]).status, 2);
});

test("probe tags cannot add code, traces never overwrite existing scripts and client probes are scoped", (t) => {
	const { cli, ok, file, read } = fixture(t);
	const probe = [...flags, "--side", "client", "--build"];
	for (const label of ["a\nb", 'x";print(1)', "__bad/path", "<b>", "a".repeat(49)]) {
		assert.notEqual(cli([...probe, label]).status, 0);
	}
	const exact = ok([...probe, "__SIDE__"]);
	assert.match(exact, /"Puente", "Linux.7", "__SIDE__"/);
	for (const more of [
		["--runs", "10"],
		["--runs", "0"],
		["-o", "Notas.txt"],
	])
		assert.notEqual(cli([...probe, "abc", ...more]).status, 0);
	ok([...probe, "base", "-o", "Medir.luau"]);
	const before = read("Medir.luau");
	assert.equal(cli([...probe, "cambio", "-o", "Medir.luau"]).status, 2);
	assert.equal(read("Medir.luau"), before);
	fs.symlinkSync(file(), file("Link"));
	assert.equal(cli([...probe, "cambio", "-o", "Link/Medir.luau"]).status, 2);
	assert.equal(cli([...demo, "-o", "Link/Resultado"]).status, 2);
	assert(!fs.existsSync(file("Resultado")));
});
