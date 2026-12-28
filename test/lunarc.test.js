import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import test from "node:test";
import { spawnSync } from "node:child_process";

import { checks, isolated, median, outputs, snapshot, validate } from "../scripts/lunarc/project.js";
import { edit } from "../scripts/lunarc/watch.js";

function fixture(t) {
	const root = fs.mkdtempSync(path.join(os.tmpdir(), "lunarc-test-"));
	t.after(() => fs.rmSync(root, { recursive: true, force: true }));
	const project = path.join(root, "game with spaces");
	fs.mkdirSync(path.join(project, "src"), { recursive: true });
	fs.mkdirSync(path.join(project, "out"));
	fs.writeFileSync(path.join(project, "tsconfig.json"), "{}");
	fs.writeFileSync(path.join(project, "src", "main.ts"), "before");
	fs.writeFileSync(path.join(project, "out", "main.luau"), "old");
	return { root, project, spec: { inputs: ["src", "tsconfig.json"], places: [], outDir: "out" } };
}

test("medians use both central observations for ten runs", () => {
	assert.equal(median([7, 9, 4, 6, 2, 1, 3, 5, 10, 8]), 5.5);
	assert.equal(median([4, 1, 2]), 2);
});

test("edits only affect the fresh copy and a failing trial is cleaned up", async (t) => {
	const { root, project, spec } = fixture(t);
	const source = path.join(root, "source");
	const trial = path.join(root, "trial");
	snapshot(project, source, spec);
	await assert.rejects(isolated(source, trial, (dir) => {
		assert.ok(!fs.existsSync(path.join(dir, "out")));
		const change = edit(dir, { source: "src/main.ts", from: "before", to: "after" });
		fs.writeFileSync(change.path, change.next);
		throw new Error("trial failed");
	}), /trial failed/);
	assert.ok(!fs.existsSync(trial));
	for (const dir of [source, project]) assert.equal(fs.readFileSync(path.join(dir, "src/main.ts"), "utf8"), "before");
	assert.equal(fs.readFileSync(path.join(project, "out/main.luau"), "utf8"), "old");
});

test("a pre-existing destination is never removed by trial cleanup", async (t) => {
	const { root, project, spec } = fixture(t);
	const source = path.join(root, "source");
	snapshot(project, source, spec);
	await assert.rejects(isolated(source, project, () => assert.fail("ran in the original")), { code: "EEXIST" });
	assert.equal(fs.readFileSync(path.join(project, "out/main.luau"), "utf8"), "old");
});

test("rejects external inputs, stale build products and ambiguous replacements", (t) => {
	const { root, project, spec } = fixture(t);
	assert.throws(() => snapshot(project, path.join(root, "dirty"), { ...spec, inputs: ["out"] }), /salida previa/);
	fs.symlinkSync("../../outside", path.join(project, "src/link"));
	fs.writeFileSync(path.join(root, "outside"), "outside");
	assert.throws(() => snapshot(project, path.join(root, "linked"), spec), /Enlace externo/);
	assert.throws(() => edit(project, { source: "src/link", from: "outside", to: "changed" }), /fuera/);
	assert.throws(() => edit(project, { source: "src/main.ts", from: "e", to: "x" }), /única/);
});

test("checks run individually without npm lifecycle scripts and cannot silently replace Luau", (t) => {
	const { project, spec } = fixture(t);
	const scripts = {
		test: "npm run build && npm run check",
		precheck: "rbxtsc",
		check: "node check.mjs",
		world: "lune run tools/a && lune run tools/b 2 0",
	};
	fs.writeFileSync(path.join(project, "package.json"), JSON.stringify({ scripts }));
	assert.throws(() => checks(project, ["test"]), /sin recompilar/);
	assert.deepEqual(checks(project, ["check", "world"]), [
		["node", "check.mjs"], ["lune", "run", "tools/a"], ["lune", "run", "tools/b", "2", "0"],
	]);
	fs.writeFileSync(path.join(project, "check.mjs"), 'import fs from "node:fs"; fs.writeFileSync("out/main.luau", "new");');
	assert.throws(() => validate(project, spec, checks(project, ["check"])), /cambiaron/);
});

test("only the compiler banner is ignored for the source comparison", (t) => {
	const { project, spec } = fixture(t);
	const file = path.join(project, "out/main.luau");
	fs.writeFileSync(file, "-- Compiled with roblox-ts v3.0.0\nreturn 1");
	const first = outputs(project, spec, true);
	fs.writeFileSync(file, "-- Compiled with sloptor v3.0.3\nreturn 1");
	assert.deepEqual(outputs(project, spec, true), first);
	fs.writeFileSync(file, "-- Compiled with sloptor v3.0.3\nreturn 2");
	assert.notDeepEqual(outputs(project, spec, true), first);
});

test("build validates every place before touching the project and propagates compiler failures", (t) => {
	const { root, project } = fixture(t);
	const bin = path.join(root, "compiler");
	fs.writeFileSync(bin, "#!/bin/sh\ntouch started\nexit 17\n", { mode: 0o755 });
	fs.writeFileSync(path.join(project, "one.project.json"), "{}");
	const build = (...places) => spawnSync(path.join(import.meta.dirname, "../lunarc"), ["build", project, ...places], {
		env: { ...process.env, LUNARC_BIN: bin },
	});
	assert.equal(build("one", "missing").status, 2);
	assert.ok(!fs.existsSync(path.join(project, "started")));
	assert.equal(build("one").status, 17);
	assert.ok(fs.existsSync(path.join(project, "started")));
});

test("compare checks script paths, classes, execution flags and syntax without running the scripts", (t) => {
	const bin = path.join(import.meta.dirname, "../target/lunarc/bin/lune");
	if (!fs.existsSync(bin) && spawnSync("lune", ["--version"]).status !== 0) {
		return t.skip("requires Lune (./lunarc setup)");
	}
	const { project } = fixture(t);
	const original = `<roblox version="4"><Item class="Script" referent="R1"><Properties>
		<string name="Name">Server</string><bool name="Disabled">false</bool>
		<ProtectedString name="Source">error("do not run")</ProtectedString>
	</Properties></Item></roblox>`;
	fs.writeFileSync(path.join(project, "ref.rbxlx"), original);
	const compare = (xml) => {
		fs.writeFileSync(path.join(project, "test place.rbxlx"), xml);
		return spawnSync(path.join(import.meta.dirname, "../lunarc"), ["compare", "ref.rbxlx", "test place.rbxlx"], {
			cwd: project,
			encoding: "utf8",
		});
	};
	assert.equal(compare(original.replace("do not run", "different code")).status, 0);
	for (const candidate of [
		original.replace("Server", "Client"),
		original.replace('"Script"', '"LocalScript"'),
		original.replace("false", "true"),
	]) {
		const result = compare(candidate);
		assert.notEqual(result.status, 0);
		assert.match(result.stderr, /Diferencia en los scripts/);
	}
	const broken = compare(original.replace('error("do not run")', "local ="));
	assert.notEqual(broken.status, 0);
	assert.match(broken.stderr, /syntax error/);
});
