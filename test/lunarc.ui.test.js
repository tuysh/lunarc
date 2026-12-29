import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { sandbox } from "./lunarc.fixture.js";

const sim = fileURLToPath(new URL("lunarc.ui.luau", import.meta.url));
const lune = fileURLToPath(new URL("../target/lunarc/bin/lune", import.meta.url));
const targets = ["Comprar", "Salir", "Puntos"].map((name) => "Mercado/Tienda/" + name);
const meta = {
	"io.modelcontextprotocol/protocolVersion": "2026-07-28",
	"io.modelcontextprotocol/clientCapabilities": {},
};

function example(t) {
	const api = sandbox(t);
	const { file, ok, cli } = api;
	ok(["ui", "probe", ...targets, "-o", "Medir.luau"]);
	const capture = (mode) => {
		const child = spawnSync(lune, ["run", sim, file("Medir.luau"), mode], { encoding: "utf8", timeout: 10000 });
		assert.equal(child.status, 0, child.stderr);
		assert.doesNotMatch(child.stdout, /PRIVATE_NEVER_READ/);
		return child.stdout;
	};
	const check = (input, status = 0, ...flags) => {
		const result = cli(["ui", "check", "-", "--json", ...flags], { input });
		assert.equal(result.status, status, result.stdout + result.stderr);
		return JSON.parse(result.stdout);
	};
	return { ...api, capture, check };
}

test("the UI probe converts Core UI coordinates once and identifies the 12 px mobile regression", (t) => {
	const { capture, check, read, write, ok, cli, file } = example(t);
	for (const mode of ["live", "edit", "server"]) assert.equal(capture(mode), "");
	const desktop = capture("desktop"),
		mobile = capture("over");
	// Non-probe messages, including chat, must never be copied into the reports.
	const input = desktop + "message PRIVATE_NEVER_READ\n" + mobile.replace("\n", "\r\n");
	const report = check(input, 1, "--min-screens", "2", "-o", "Panel");
	assert.equal(report.state, "review");
	assert.deepEqual(report.summary, { controls: 3, issues: 2, screens: 2, sizes: 2 });
	assert.deepEqual(report.views[1].screen, [851, 392]);
	assert.deepEqual(report.views[1].safe, [59, 58, 733, 313]);
	assert.deepEqual(report.views[1].controls[0].bounds, [724, 67, 80, 46]);
	assert.deepEqual(
		report.issues.map((i) => [i.screen, i.control, i.code, i.edges]),
		["unsafe", "clip"].map((code) => [2, "C1", code, [0, 0, 12, 0]]),
	);
	assert.deepEqual(JSON.parse(read("Panel/ui.json")), report);
	assert(!read("Panel/Comparar.html").includes("PRIVATE_NEVER_READ"));
	const summary = cli(["context", "--from", "Panel/ui.json", "--focus", "C1", "--json"]);
	assert.equal(summary.status, 1);
	assert.match(summary.stdout, /derecha 12\.0 px/);
	assert.match(summary.stdout, /Comprar/);
	assert.doesNotMatch(summary.stdout, /Puntos|PRIVATE_NEVER_READ/);
	const hash = createHash("sha256").update(read("Panel/ui.json")).digest("hex");
	check(capture("desktop"), 2, "-o", "Panel");
	assert.equal(hash, createHash("sha256").update(read("Panel/ui.json")).digest("hex"));
	write("PC.log", desktop);
	write("Teléfono.json", JSON.stringify(report.views[1]));
	const corrected = capture("ok");
	write("Fijo.log", corrected);
	const terminal = cli(["ui", "check", "PC.log", "Teléfono.json"]);
	assert.equal(terminal.status, 1);
	assert.match(terminal.stdout, /C1 · Mercado\/Tienda\/Comprar/);
	assert.doesNotMatch(terminal.stdout, /Puntos|Salir/);
	assert.equal(JSON.parse(ok(["ui", "check", "PC.log", "Fijo.log", "--min-screens", "2", "--json"])).state, "clear");
	assert(!fs.existsSync(file("ui.json")));
});

test("UI flags missing controls, hidden ancestors, clipping, text, touch size, disabled and overlapping buttons", (t) => {
	const { capture, check } = example(t);
	for (const [mode, codes] of [
		["missing", ["missing"]],
		["ambiguous", ["ambiguous"]],
		["rotated", ["rotated"]],
		["hidden", ["hidden"]],
		["clip", ["clip"]],
		["off", ["unsafe"]],
		["list", ["scroll"]],
		["disabled", ["disabled", "text"]],
		["collision", ["overlap"]],
	]) {
		const report = check(capture(mode), 1);
		assert.deepEqual([...new Set(report.issues.map((i) => i.code))], codes, mode);
		if (mode === "collision") assert.equal(report.issues[0].other, "C1");
		if (mode === "list") assert.deepEqual(report.views[0].controls[0].clip, [74, 67, 270, 90]);
	}
	assert.equal(check(capture("ok"), 1, "--min-button", "48").issues.filter((i) => i.code === "size").length, 2);
	assert.equal(check(capture("ok"), 1, "--min-screens", "3").issues[0].code, "coverage");
	const sameSize = capture("ok");
	assert.equal(
		check(sameSize + sameSize.replace('"label":""', '"label":"Otro"'), 1, "--min-screens", "2").summary.sizes,
		1,
	);
});

test("UI rejects mismatched, repeated, missing, oversized or malformed observations and unknown fields", (t) => {
	const { capture, check, cli, ok, read, file, write } = example(t);
	const first = capture("desktop"),
		second = capture("ok");
	for (const input of [
		"",
		"private\n",
		first + first,
		first + second.trimEnd().slice(0, -2),
		first + second.replace("Comprar", "Vender"),
		second.replace('"schema":', '"text":"PRIVATE_NEVER_READ","schema":'),
		second.replace('"safe":[59', '"safe":[-59'),
		second.replace("LunarcUI1", "LunarcUI2"),
		"LunarcUI1 " + " ".repeat(8) + "0".repeat(33000),
	]) {
		const failure = check(input, 2);
		assert(!failure.ok && failure.state === "invalid");
		assert.doesNotMatch(JSON.stringify(failure), /PRIVATE_NEVER_READ/);
	}
	for (const flags of [
		["--min-screens", "7"],
		["--min-button", "999"],
	])
		check(second, 2, ...flags);
	for (const paths of [
		["Mercado"],
		["../bad"],
		["PlayerGui/Menu"],
		["A//B"],
		[targets[0], targets[0]],
		["A/B\nC"],
		Array.from({ length: 13 }, (_, i) => "A/B" + i),
	])
		assert.equal(cli(["ui", "probe", ...paths]).status, 2);
	const original = read("Medir.luau");
	assert.equal(cli(["ui", "probe", targets[0], "-o", "Medir.luau"]).status, 2);
	assert.equal(read("Medir.luau"), original);
	write("Salida.log", first);
	fs.symlinkSync(file("Salida.log"), file("enlace.log"));
	assert.equal(cli(["ui", "check", "enlace.log"]).status, 2);
	assert.equal(cli(["ui", "check", "Salida.log", "-"]).status, 2);
	assert(ok(["ui", "probe", "Mercado/Precio en €", "--label", "Móvil"]).includes('local label = "Móvil"'));
});

test("UI reports preserve literal log tags and escape names used in the offline HTML", (t) => {
	const { capture, check, read } = example(t);
	const logged = capture("desktop");
	const original = logged.slice(logged.indexOf("LunarcUI1 "));
	const name = "[FLog::Output] </script><script>alert(1)</script>";
	const modified = original.replace("Comprar", name);
	const report = check(modified, 0, "-o", "Informe");
	assert.equal(report.views[0].controls[0].path, "Mercado/Tienda/" + name);
	const html = read("Informe/Comparar.html");
	assert(!html.includes(name));
	assert(html.includes("\\u003c/script\\u003e\\u003cscript\\u003ealert(1)"));
	assert.equal(check("[Client] " + modified).summary.screens, 1);
	check(capture("ok") + modified.trimEnd().slice(0, -3), 2);
	check(modified.replace("LunarcUI1 ", "LunarcUI1"), 2);
	const broken = Buffer.from(modified);
	broken[broken.indexOf("alert")] = 0xff;
	check(broken, 2);
	assert.equal(check(Buffer.concat([Buffer.from([0xff, 0x0a]), Buffer.from(modified)])).summary.screens, 1);
});

test("agents can focus a UI review, never choose a file or trust fabricated findings", (t) => {
	const { capture, check, cli, ok, write, file } = example(t);
	const original = check(capture("desktop") + capture("over"), 1, "-o", "Revisión");
	ok(["new", "Juego", "--language", "luau", "--yes"]);
	assert(!JSON.parse(ok(["agent", "Juego", "--list"])).some((tool) => tool.name === "lunarc_ui"));
	const cmd = ["agent", "Juego", "--ui", "Revisión", "--max-bytes", "512"];
	const tools = JSON.parse(ok([...cmd, "--list"]));
	const tool = tools.find((tool) => tool.name === "lunarc_ui");
	assert(tool.annotations.readOnlyHint && !tool.inputSchema.additionalProperties);
	const settings = JSON.parse(ok([...cmd, "--config", "claude"]));
	assert(settings.mcpServers.lunarc.args.includes(file("Revisión/ui.json")));
	const messages = (name, args = {}) =>
		JSON.stringify({
			jsonrpc: "2.0",
			id: 9,
			method: "tools/call",
			params: { _meta: meta, name, arguments: args },
		}) + "\n";
	const query = (...args) => JSON.parse(ok(cmd, { input: messages(...args) }));
	assert.equal(query("lunarc_project").result.structuredContent.uiBound, true);
	assert.doesNotMatch(query("lunarc_ui").result.content[0].text, /Comprar|Salir|Puntos/);
	const got = query("lunarc_ui", { focus: "C1" }).result;
	assert(!got.isError && !got.structuredContent.ok);
	assert.equal(got.structuredContent.counts.sizes, 2);
	assert.match(got.content[0].text, /derecha 12\.0 px/);
	assert(!got.content[0].text.includes(file("")));
	assert(!got.content[0].text.includes("Salir"));
	assert.equal(query("lunarc_ui", { file: "secret" }).error.code, -32602);
	assert(query("lunarc_ui", { focus: "C9" }).result.isError);
	assert.equal(cli(["agent", "Juego", "--ui", "Revisión/Comparar.html", "--list"]).status, 2);
	original.issues[0].message = "PRIVATE_NEVER_READ";
	write("Revisión/ui.json", JSON.stringify(original));
	const denied = query("lunarc_ui").result;
	assert(denied.isError);
	assert.doesNotMatch(JSON.stringify(denied), /PRIVATE_NEVER_READ/);
	assert.equal(cli(["context", "--from", "Revisión/ui.json"]).status, 2);
});

test("small budgets put the actual defect ahead of clean screen dimensions", (t) => {
	const { ok, cli } = example(t);
	const run = cli(["ui", "check", "--example", "-o", "Pantallas"]);
	assert.equal(run.status, 1);
	const result = cli(["context", "--from", "Pantallas/ui.json", "--focus", "C6", "--json", "--max-bytes", "400"]);
	assert.equal(result.status, 1);
	assert(Buffer.byteLength(result.stdout) <= 400);
	const brief = JSON.parse(result.stdout);
	assert(brief.omitted > 0);
	assert.match(brief.items[0], /Móvil vertical.*C6.*TextFits/);
	assert.match(brief.items[1], /Puerto\/Puesto\/Descripción/);
	ok(["new", "Isla", "--language", "luau", "--yes"]);
	const args = ["agent", "Isla", "--ui", "Pantallas", "--max-bytes", "512"];
	const params = { _meta: meta, name: "lunarc_ui", arguments: { focus: "C6" } };
	const input = JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params }) + "\n";
	const answer = JSON.parse(ok(args, { input })).result.structuredContent;
	assert.equal(answer.items[0], brief.items[0]);
	assert.equal(answer.example, true);
});

test("fractional coordinates and JS-normalized edge numbers survive review without accepting modified findings", (t) => {
	const { capture, check, cli } = example(t);
	const view = JSON.parse(capture("over").split("LunarcUI1 ")[1]);
	view.controls[0].bounds = [724.023592341267, 67.5263891459, 80.2382930107, 46.1301019];
	view.controls[1].bounds = [20.47342510986328, 17.34, 79.4, 47.88];
	const report = check(JSON.stringify(view), 1);
	const brief = () => cli(["context", "--from", "-", "--json"], { input: JSON.stringify(report) });
	assert.equal(brief().status, 1);
	assert(Math.abs(report.views[0].controls[0].bounds[0] - 724.023592341267) < 1 / 512);
	report.issues[0].edges[0] = 55;
	assert.equal(brief().status, 2);
});

test("the four-size UI example is labeled, has a CSP-pinned offline script and never mixes with real input", (t) => {
	const { cli, read, capture, check } = example(t);
	const run = cli(["ui", "check", "--example", "--json", "-o", "Pantallas"]);
	assert.equal(run.status, 1, run.stderr + run.stdout);
	const report = JSON.parse(run.stdout);
	assert.equal(report.example, true);
	assert.deepEqual(report.summary, { screens: 4, sizes: 4, controls: 7, issues: 2 });
	assert.deepEqual(
		report.issues.map((v) => [v.code, v.control]),
		[
			["unsafe", "C1"],
			["text", "C6"],
		],
	);
	const html = read("Pantallas/Comparar.html");
	assert(html.includes("Ejemplo simulado"));
	assert(!html.includes("__LUNARC_UI__"));
	const code = html.match(/<script>([\s\S]*?)<\/script>/)[1];
	const sri = createHash("sha256").update(code).digest("base64");
	assert(html.includes("script-src 'sha256-" + sri + "'"));
	assert(!code.includes("innerHTML"));
	const focus = cli(["context", "--from", "Pantallas/ui.json", "--focus", "C6"]);
	assert.equal(focus.status, 1);
	assert.match(focus.stdout, /UI simulada.*4 pantallas/);
	assert.match(focus.stdout, /TextFits/);
	assert.equal(cli(["ui", "check", "--example", "Salida.log"]).status, 2);
	check("LunarcUI1 " + JSON.stringify(report.views[0]) + "\n" + capture("ok"), 2);
});

test("a device sweep measures 3 or 4 layouts and never publishes partial output or replaces an active preset", (t) => {
	const { ok, cli, file, check, read } = example(t);
	const driver = fileURLToPath(new URL("lunarc.ui.simulator.luau", import.meta.url));
	const phone = 'Phone "7"';
	const tablet = "Pad grande";
	const base = ["ui", "sweep", "Mision/Progreso", "--phone", phone];
	const all = [...base, "--tablet", tablet];
	const run = (script, mode, api = "output") => {
		const command = spawnSync(lune, ["run", driver, file(script), mode, api], { encoding: "utf8", timeout: 10000 });
		assert.equal(command.status, 0, mode + " " + command.stderr);
		return command.stdout;
	};
	for (const api of ["output", "return"]) {
		const flags = api === "return" ? ["--return"] : [];
		const devices = "Lista-" + api + ".luau";
		const manual = "Control-" + api + ".luau";
		const script = "Todo-" + api + ".luau";
		ok(["ui", "devices", ...flags, "-o", devices]);
		assert.deepEqual(JSON.parse(run(devices, "devices", api)), [phone, tablet]);
		ok(["ui", "probe", "Mision/Progreso", ...flags, "-o", manual]);
		assert.equal(check(run(manual, "probe", api)).summary.screens, 1);
		assert(!read(manual).includes("SetDeviceAsync"));
		ok([...all, ...flags, "-o", script]);
		const report = check(run(script, "ok", api), 1, "--min-screens", "4");
		assert.deepEqual(
			report.views.map((v) => v.screen),
			[
				[1440, 900],
				[390, 844],
				[844, 390],
				[1024, 768],
			],
		);
		assert.deepEqual(
			report.issues.map((v) => [v.screen, v.code]),
			[[2, "text"]],
		);
		assert.equal(report.summary.sizes, 4);
		assert(!JSON.stringify(report).includes(tablet));
		const delayed = run(script, "late", api).trimEnd().split("\n");
		const actual = check(delayed.join("\n"), 1);
		assert.deepEqual(actual.views[3].screen, [1024, 768]);
		assert.deepEqual(
			actual.issues.map((v) => [v.screen, v.code]),
			[[4, "text"]],
		);
		assert.equal(actual.minScreens, 4);
		assert.deepEqual(
			actual.views.map((v) => v.sweep.index),
			[1, 2, 3, 4],
		);
		for (let n = 1; n < 4; n++) {
			const partial = check(delayed.slice(0, n).join("\n"), 1, "--min-screens", "1");
			assert.equal(partial.minScreens, 4);
			assert.deepEqual(
				partial.issues.map((v) => v.code),
				["coverage"],
			);
		}
		const next = structuredClone(actual.views[1]);
		const mix = () => check(delayed[0] + "\nLunarcUI1 " + JSON.stringify(next), 2);
		next.sweep.id = "a".repeat(32);
		mix();
		next.sweep.id = actual.views[0].sweep.id;
		next.sweep.index = 1;
		mix();
		next.sweep.index = 6;
		mix();
		delete next.sweep;
		mix();
	}
	ok(["new", "Juego", "--language", "luau", "--yes"]);
	const first = run("Todo-return.luau", "late", "return").split("\n")[0];
	const incomplete = check(first, 1, "-o", "Parcial");
	const params = { _meta: meta, name: "lunarc_ui", arguments: { focus: "C1" } };
	const input = JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params }) + "\n";
	const result = JSON.parse(ok(["agent", "Juego", "--ui", "Parcial"], { input })).result;
	assert(!result.isError && !result.structuredContent.ok);
	assert.match(result.structuredContent.items[0], /1 de 4/);
	assert(!result.content[0].text.includes(incomplete.views[0].sweep.id));
	incomplete.minScreens = 1;
	const forged = cli(["context", "--from", "-"], { input: JSON.stringify(incomplete) });
	assert.equal(forged.status, 2);
	for (const mode of [
		"live",
		"server",
		"edit",
		"absent",
		"unsupported",
		"active",
		"partial",
		"foreign",
		"refused",
		"unstable",
		"stuck",
		"restore",
	]) {
		assert.equal(run("Todo-output.luau", mode), "");
	}
	ok([...base, "-o", "Corto.luau"]);
	assert.equal(check(run("Corto.luau", "short"), 1, "--min-screens", "3").summary.sizes, 3);
	for (const args of [
		["ui", "sweep", "Mision/Progreso"],
		["ui", "sweep", "Mision/Progreso", "--phone", "default"],
		["ui", "sweep", "Mision/Progreso", "--phone", "Phone\nInjected"],
		[...base, "--tablet", phone],
		[...base, "-o", "Corto.luau"],
	])
		assert.equal(cli(args).status, 2, args.join(" "));
});
