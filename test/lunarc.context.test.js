import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

const fromStdin = ["context", "--from", "-", "--json"];

test("context reads only the manifest and limits scope to one map, including from subfolders", (t) => {
	const { file, write, ok, cli } = sandbox(t);
	ok(["new", "islas", "--language", "luau", "--template", "multiplace", "--name", "Río 🏝", "--yes"]);
	write("islas/src/shared/secret.luau", "print('PRIVATE_SOURCE')");
	write("islas/tests/untrusted.test.luau", "error('DO NOT RUN')");
	write("forbidden", `#!/bin/sh\ntouch '${file("called")}'\nexit 1\n`, 0o755);
	const env = { LUNARC_BIN: file("forbidden"), LUNARC_ROJO: file("forbidden"), LUNARC_BLENDER: file("forbidden") };
	const text = ok(["context", "islas", "--place", "game"], { env });
	assert.match(text, /Luau.*mapas=2/);
	assert.match(text, /Río 🏝/);
	assert.match(text, /game · game\/server → ServerScriptService\.Game/);
	assert.doesNotMatch(text, /PRIVATE_SOURCE|lobby|DO NOT RUN|127\.0\.0\.1|34872/);
	assert.ok(!text.includes(file("islas")));
	const report = JSON.parse(ok(["context", "--json"], { cwd: file("islas/src/shared"), env }));
	assert.equal(report.inputBytes, fs.statSync(file("islas/lunarc.toml")).size);
	assert.equal(report.kind, "project");
	assert.ok(report.items.some((item) => item.includes("lobby")));
	assert.equal(report.omitted, 0);
	assert.equal(cli(["context", "islas", "--place", "other"]).status, 2);
	assert.equal(cli(["context", "islas", "--from", "-"]).status, 2);
	assert.notEqual(cli(["context", "--from", "-", "--place", "game"]).status, 0);
	assert.ok(!fs.existsSync(file("called")));
});

test("pipe and file reports keep failures, seeds and counts but omit raw tool logs and messages", (t) => {
	const { ok, cli, write, file } = sandbox(t);
	ok(["new", "ruta", "--language", "luau", "--template", "tutorial", "--yes"]);
	write("ruta/tests/semilla.test.luau", 'if require("@lune/process").env.LUNARC_SEED == "7" then error("PRIVATE_TEST_LOG") end');
	const run = cli(["test", "ruta", "--seed", "6", "--repeat", "4", "--fail-fast", "--json"], { timeout: 25000 });
	assert.equal(run.status, 1, run.stderr);
	assert.match(run.stdout, /PRIVATE_TEST_LOG/);
	const input = run.stdout;
	const compact = cli(fromStdin, { input });
	assert.equal(compact.status, 1, compact.stderr);
	const result = JSON.parse(compact.stdout);
	assert.equal(result.kind, "test");
	assert.equal(result.inputBytes, Buffer.byteLength(input));
	assert.equal(result.ok, false);
	assert.equal(result.items.length, 1);
	assert.match(result.summary, /fallos=1 · parada anticipada/);
	assert.match(result.items[0], /código=\d+ seed=7 intento=2 · tests\/semilla.test.luau/);
	assert.doesNotMatch(compact.stdout, /PRIVATE_TEST_LOG|durationMs|stack/);
	write("pruebas.json", input);
	assert.equal(cli(["context", "--from", "pruebas.json", "--json"]).stdout, compact.stdout);
	const verify = JSON.parse(ok(["verify", "ruta", "--skip-tests", "--json"], { timeout: 30000 }));
	const summary = ok(fromStdin, { input: JSON.stringify(verify) });
	assert.match(summary, /pruebas=omitidas/);
	assert.match(summary, /scripts=3/);
	assert.ok(!summary.includes(file("ruta")));
	const doctor = ok(["doctor", "ruta", "--json"]);
	assert.equal(JSON.parse(ok(fromStdin, { input: doctor })).kind, "doctor");
});

test("context fits exact UTF-8 budgets, keeps complete records and counts omitted issues", (t) => {
	const { cli } = sandbox(t);
	const checks = Array.from({ length: 200 }, (_, i) => ({
		id: `rojo.á🏝"${i}\n\u001b[0m.port`, status: i === 199 ? "error" : "warning", message: "NEVER_PRINT",
	}));
	const input = JSON.stringify({ ok: false, errors: 1, warnings: 199, checks });
	for (const n of [256, 257, 320, 555, 997, 1600, 4096, 65536]) {
		for (const json of [true, false]) {
			const args = ["context", "--from", "-", "--max-bytes", String(n)];
			if (json) args.push("--json");
			const out = cli(args, { input });
			assert.equal(out.status, 1, out.stderr);
			assert.ok(Buffer.byteLength(out.stdout) <= n);
			assert.doesNotMatch(out.stdout, /NEVER_PRINT|\u001b|�/);
			if (json) {
				const result = JSON.parse(out.stdout);
				assert.equal(result.items.length + result.omitted, checks.length);
				assert.match(result.items[0], /^error · .*199.*\.port$/);
				assert.ok(result.items.every((s) => !s.includes("\n") && s.endsWith(".port")));
				assert.equal(result.omitted > 0, n < 65536);
			} else {
				assert.match(out.stdout, /FALLO/);
				if (n < 65536) assert.match(out.stdout, /omitted=\d+$/m);
			}
		}
	}
});

test("context recognizes model, contract, inspect and MCP facts without printing raw fields", (t) => {
	const { cli } = sandbox(t);
	const privateInfo = "/home/name/DO_NOT_SHARE";
	const cases = [
		[{ ok: true, action: "check", meshCount: 2, triangles: 90, meshes: [{ name: "Faro", triangles: 80 }], issues: [
			{ severity: "warning", code: "NO_UV", object: "Tejado", message: privateInfo },
		], source: privateInfo }, /NO_UV.*Tejado.*mayor=80.*Faro/],
		[{ ok: false, summary: { violations: 4, rules: 5 }, issues: [
			{ kind: "class", path: ["Workspace", "Caja"], expected: privateInfo },
		] }, /class.*Caja.*"omitted":3/],
		[{ ok: false, summary: { scripts: 4, syntaxErrors: 1, sourceBytes: 100 }, scripts: [
			{ path: ["Workspace", "ScriptA"], syntaxOk: false, source: privateInfo },
		] }, /sintaxis.*ScriptA/],
		[{ ok: true, uploadAttempted: false, mode: "check", permissions: { read: "allowed", write: "allowed", uploadDirectories: "empty" },
			model: { file: privateInfo }, studio: privateInfo }, /acceso sin confirmar/],
		[{ ok: false, uploadAttempted: true, error: privateInfo }, /sin confirmar · no repetir/],
		[{ ok: false, code: 2, steps: [], skipTests: false, error: privateInfo }, /revisa error/],
		[{ ok: false, tests: [], compiler: { code: 124, output: privateInfo } }, /compilación fallida.*124/],
		[{ ok: false, code: 1, skipTests: false, steps: [
			{ kind: "test", code: 124, target: privateInfo, output: privateInfo },
		] }, /test código=124.*ruta externa/],
	];
	for (const [report, expected] of cases) {
		const result = cli(fromStdin, { input: JSON.stringify(report) });
		assert.equal(result.status, report.ok ? 0 : 1, result.stderr);
		assert.match(result.stdout, expected);
		assert.ok(!result.stdout.includes("DO_NOT_SHARE"));
		assert.equal(JSON.parse(result.stdout).ok, report.ok);
	}
});

test("context rejects malformed reports, unsafe file kinds and out-of-range limits", (t) => {
	const { file, write, cli } = sandbox(t);
	for (const input of ["", "not JSON", "null", "[]", '{"ok":true}', '{"ok":true,"steps":[],"code":1,"skipTests":false}',
		'{"ok":false,"tests":[],"passed":0,"failed":1,"stoppedEarly":false}', '{"ok":true,"checks":[],"errors":1,"warnings":0}']) {
		const result = cli(fromStdin, { input });
		assert.equal(result.status, 2);
		assert.equal(result.stdout, "");
	}
	write("large", "");
	fs.truncateSync(file("large"), 16 * 1024 * 1024 + 1);
	fs.symlinkSync(file("large"), file("link"));
	for (const name of ["large", "link", ".", "/dev/null"]) assert.equal(cli(["context", "--from", name]).status, 2);
	for (const size of ["255", "65537"]) assert.equal(cli([...fromStdin, "--max-bytes", size]).status, 2);
});

test("context focuses on one Blender zone, mesh or collider without sharing unrelated names or source fields", (t) => {
	const { cli, ok } = sandbox(t);
	const size = [2, 3.5, 4];
	const center = [1.0019, -0.00001, -5.38];
	const zone = {
		id: "Z001", name: "Pórtico", meshCount: 1, triangles: 24, file: "zonas/Z001.glb", studs: { size },
		meshes: [{ id: "Z001_0001", name: "Arco", triangles: 24, center, size, pivot: [0, 0, 2] }],
		markers: [{ name: "COL_Suelo", class: "Part", center, size }],
	};
	const data = {
		ok: true, action: "map", schemaVersion: 1, source: "/home/private",
		zones: [zone, { id: "Z002", name: "Otra", meshes: [], markers: [{ name: "COL_PRIVATE" }] }],
	};
	const input = JSON.stringify(data);
	const focus = (...args) => [...fromStdin, "--focus", ...args];
	const result = (id) => ok(focus(id), { input });
	const region = result("Z001");
	assert.match(region, /Pórtico.*marcadores=1.*zonas\/Z001.glb.*Z001_0001.*Arco.*COL_Suelo/);
	assert.doesNotMatch(region, /private|Otra|COL_PRIVATE/);
	const piece = result("Z001_0001");
	assert.match(piece, /Arco.*centro=\(1.002,0,-5.38\).*tamaño=\(2,3.5,4\).*pivote=\(0,0,2\)/);
	assert.doesNotMatch(piece, /COL_|Otra/);
	const marker = result("COL_Suelo");
	assert.match(marker, /Part · COL_Suelo.*centro/);
	assert.doesNotMatch(marker, /Arco|pivote|Otra/);
	assert.ok(Buffer.byteLength(ok(focus("Z001", "--max-bytes", "256"), { input })) <= 256);
	assert.equal(cli(focus("Z003"), { input }).status, 2);
	assert.equal(cli(["context", "--focus", "Z001"]).status, 2);
	assert.equal(cli(focus("Z001"), { input: '{"ok":true,"action":"verify-map"}' }).status, 2);
	assert.equal(cli(focus("Z001"), { input: JSON.stringify({ ...data, zones: [zone, zone] }) }).status, 2);
	const changed = structuredClone(data);
	changed.zones[0].meshes[0].center = [5, 1];
	assert.equal(cli(focus("Z001_0001"), { input: JSON.stringify(changed) }).status, 2);
	assert.equal(cli(focus("Z001"), { input: JSON.stringify({ ...data, ok: false }) }).status, 1);
});

test("compact texture failures identify the Studio binding without copying IDs, messages or arbitrary fields", (t) => {
	const { cli } = sandbox(t);
	const run = (channel, code = "MAP_TEXTURE") => cli(fromStdin, {input: JSON.stringify({
		action:"verify-map", ok:false, files:7, verifiedFiles:7, meshCount:1, triangles:12,
		issues:[{code, severity:"error", channel, object:"Z003_0007", message:"PRIVATE rbxassetid://1234567"}],
		comparison:{expected:1, checked:1, missing:0, failures:1, omitted:0, textureChecks:4, textureFailures:1},
	})});
	for (const [channel, label] of [
		["normal","NormalMap"], ["metalness","MetalnessMap"], ["roughness","RoughnessMap"],
		["color","ColorMap o TextureID"], ["emissive","EmissiveMaskContent"], ["alpha","ColorMap y AlphaMode.Transparency"],
		[undefined, ""],
	]) {
		const code = channel === "alpha" ? "MAP_ALPHA" : "MAP_TEXTURE";
		const result = run(channel,code);
		assert.equal(result.status,1,result.stderr);
		const report = JSON.parse(result.stdout);
		assert.equal(report.items.at(-1),"error "+code+" · Z003_0007"+(label?" · "+label:""));
		assert.doesNotMatch(result.stdout,/PRIVATE|rbxassetid|1234567/);
	}
	for (const input of ["alpha", "PRIVATE", ["normal"], "normal\nPRIVATE"]) {
		const result = run(input);
		assert.equal(result.status,2);
		assert.doesNotMatch(result.stdout+result.stderr,/PRIVATE/);
	}
});

test("map comparison summaries count failures already omitted by the verifier", (t) => {
	const { cli } = sandbox(t);
	const data = {
		action: "verify-map", ok: false, files: 9, verifiedFiles: 9, meshCount: 80, triangles: 105,
		issues: [{ code: "MAP_MISSING", severity: "error", object: "Z001_0002", message: "PRIVATE" }],
		comparison: { expected: 80, checked: 0, missing: 80, failures: 80, omitted: 79 },
	};
	const result = cli(fromStdin, { input: JSON.stringify(data) });
	assert.equal(result.status, 1, result.stderr);
	assert.match(result.stdout, /incidencias=80/);
	assert.doesNotMatch(result.stdout, /PRIVATE/);
	assert.equal(JSON.parse(result.stdout).omitted, 79);
	data.comparison.missing++;
	assert.equal(cli(fromStdin, { input: JSON.stringify(data) }).status, 2);
});

test("Open Cloud digests keep decision facts without target IDs, paths, API text, operations or confirmations", t => {
	const { cli } = sandbox(t);
	const secret = "private-data-12345";
	const digest = (data, expected = data.ok ? 0 : 1) => {
		const input = JSON.stringify({ confirmation: secret, owner: secret, error: secret, ...data });
		const result = cli([...fromStdin, "--max-bytes", "320"], { input });
		assert.equal(result.status, expected, result.stderr + result.stdout);
		assert.doesNotMatch(result.stdout + result.stderr, /private-data-12345|987654321/);
		assert.ok(Buffer.byteLength(result.stdout) <= 320);
		if (expected === 2) return;
		const { summary, items } = JSON.parse(result.stdout);
		return [summary, ...items].join(" ");
	};
	const publish = { kind: "publish", state: "planned", ok: true, uploadAttempted: false, rules: 2,
		target: { mode: "publish", place: secret, placeId: "987654321" }, file: { path: secret, bytes: 843 },
		studioOnly: { [secret]: 2, SurfaceAppearance: 1 } };
	const plan = digest(publish);
	assert.match(plan, /solo revisión/);
	assert.match(plan, /Solo Studio · instancias=3/);
	assert.match(digest({ ...publish, state: "pending", operation: secret }), /sin reenviar/);
	assert.match(digest({ ...publish, state: "published", revisionId: "987654321", operation: secret }), /confirmada/);
	const interrupted = { ...publish, state: "unconfirmed", uploadAttempted: true, ok: false, failure: { status: 403 } };
	assert.match(digest(interrupted), /no repetir.*HTTP 403/);
	digest({ ...publish, uploadAttempted: true }, 2);
	digest({ ...publish, state: "saved", operation: secret, revisionId: "123" }, 2);
	digest({ ...publish, state: secret }, 2);
	const summary = { files: 12, unique: 7, cached: 4, pending: 1, uploads: 2, blocked: 0 };
	const assets = { kind: "assets", state: "planned", ok: true, uploadAttempted: false,
		items: [{ paths: [secret], sha256: secret }], summary };
	assert.match(digest(assets), /plan.*únicos=7 subidas=2 en_caché=4/i);
	assert.match(digest({ ...assets, ok: false }), /solo revisión/);
	assert.match(digest({ ...assets, state: "rejected", ok: false, uploadAttempted: true,
		results: [{ state: "ready", assetId: "987654321" }, { state: "rejected", failure: { status: 429 } }] }),
		/listos=1.*HTTP 429/);
	assert.match(digest({ ...assets, state: "blocked", ok: false, summary: { ...summary, blocked: 1, uploads: 1 } }),
		/no repetir.*sin_confirmar=1/);
	digest({ ...assets, summary: { ...summary, uploads: 9 } }, 2);
	digest({ ...assets, state: "current", module: { current: true } }, 2);
	digest({ ...assets, state: secret }, 2);
});
