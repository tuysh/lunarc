import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("map never silently keeps only the last --compare-mesh, even in a dry run", (t) => {
	const { cli, file, write } = sandbox(t);
	const source = "pair-lunarc.blend";
	write(source, "not opened");
	const env = { LUNARC_BLENDER: file("absent") };
	for (const args of [
		["--compare", "--compare-mesh", "A", "--compare-mesh", "B", "-o", "Entrega"],
		["--compare-mesh", "A", "--dry-run", "--compare-mesh", "B", "--json"],
		["--compare-mesh=A", "--compare-mesh=B", "-o", "Entrega"],
		["--compare-mesh", "A", "--compare-mesh=A", "--dry-run"],
		["--compare-mesh=Z001_0001", "--bake", "128", "--compare-mesh", "B", "-o", "Entrega"],
	]) {
		const result = cli(["model", "map", source, ...args], { env });
		assert.equal(result.status, 2, JSON.stringify([args, result.stderr, result.stdout]));
		assert.match(result.stderr, /--compare-mesh se repitió/);
		assert.doesNotMatch(result.stderr, /LUNARC_BLENDER|Instala Blender/);
		assert.equal(fs.existsSync(file("Entrega")), false);
	}
	const blank = cli(["model", "map", source, "--dry-run", "--compare-mesh", " "], { env });
	assert.equal(blank.status, 2);
	assert.match(blank.stderr, /--compare-mesh/);
	// Both valid selection modes must still reach Blender.
	for (const args of [["--compare"], ["--compare-mesh", "Pieza A"], ["--compare", "--compare-mesh=Z001_0002"]]) {
		const result = cli(["model", "map", source, "--dry-run", ...args], { env });
		assert.equal(result.status, 1, args.join(" "));
		assert.match(result.stderr, /LUNARC_BLENDER/);
	}
});

test("--compare-each validates a bounded list before launching Blender", (t) => {
	const { cli, file, ok, write } = sandbox(t);
	write("Dos.blend", "not opened");
	const env = { LUNARC_BLENDER: file("absent") };
	const args = ["model", "map", "Dos.blend"];
	assert.match(ok(["help", "model", "map"]), /--compare-each/);
	for (const flags of [
		["--compare-each", "A"],
		["--compare-each", "A", " A ", " "],
		["--compare-each", "A", "B", "A"],
		["--compare-each", "A", "B", "--compare-each", "C", "B"],
		["--compare-each", "A", "B", "--compare-mesh", "C"],
		["--compare-each", "A", "B", "C", "D", "E", "F", "G", "H", "I"],
	]) {
		const result = cli([...args, ...flags, "--dry-run"], { env });
		assert.equal(result.status, 2, JSON.stringify([flags, result.stderr, result.stdout]));
		assert.match(result.stderr, /--compare-each/);
		assert.doesNotMatch(result.stderr, /LUNARC_BLENDER|Instala Blender/);
	}
	const list = cli([...args, "--list-scenes", "--compare-each", "A", "B"], { env });
	assert.equal(list.status, 2);
	assert.match(list.stderr, /--list-scenes/);
	for (const flags of [
		["--compare-each", "A", "B"],
		["--compare", "--compare-each", "Pieza A", "Z001_0002", "--zones-only"],
		["--compare-each", "A", "B", "C", "D", "E", "F", "G", "H"],
	]) {
		const result = cli([...args, ...flags, "--dry-run"], { env });
		assert.equal(result.status, 1, JSON.stringify([flags, result.stderr]));
		assert.match(result.stderr, /LUNARC_BLENDER/);
	}
});

const blender = process.env.LUNARC_BLENDER || "blender";
const skip =
	process.env.LUNARC_BLENDER_TESTS !== "1" &&
	!/^Blender ([4-9]|[0-9]{2,})\./m.test(
		spawnSync(blender, ["--version"], { encoding: "utf8", timeout: 15000 }).stdout ?? "",
	)
		? "Requires Blender 4 or newer"
		: false;

test(
	"issue 2 · one GLB per zone, three views per selected mesh, one manifest for verification and MCP",
	{ skip },
	(t) => {
		const { cli, ok, file, read } = sandbox(t);
		const name = "pair-lunarc.blend";
		const setup = [
			"import bpy, sys",
			"bpy.ops.wm.read_factory_settings(use_empty=True)",
			"for i, name in enumerate(('A', 'B')):",
			"    bpy.ops.mesh.primitive_cube_add(location=(3*i, 0, 0))",
			"    bpy.context.object.name = name",
			"bpy.ops.wm.save_as_mainfile(filepath=sys.argv[-1])",
		].join("\n");
		const opts = { timeout: 450000 };
		const child = spawnSync(
			blender,
			[
				"-b",
				"--factory-startup",
				"--disable-autoexec",
				"--python-exit-code",
				"2",
				"--python-expr",
				setup,
				"--",
				file(name),
			],
			{ encoding: "utf8", ...opts },
		);
		assert.equal(child.status, 0, child.stderr + child.stdout);
		const hash = () =>
			createHash("sha256")
				.update(fs.readFileSync(file(name)))
				.digest("hex");
		const before = hash();
		const start = ["model", "map", name, "--timeout", "420"];
		const batch = [...start, "--compare-each", "B", "Z001_0001", "--zones-only"];
		const plan = JSON.parse(ok([...batch, "--dry-run", "--json"], opts));
		const expected = [
			{ id: "Z001_0002", name: "B" },
			{ id: "Z001_0001", name: "A" },
		];
		assert.deepEqual(plan.visualComparisons, expected);
		assert.equal(plan.visual, undefined);
		assert.match(ok(["context", "--from", "-"], { input: JSON.stringify(plan) }), /selección=Z001_0002, Z001_0001/);
		for (const [piece, reason] of [
			["Z001_0001", /repetida/],
			["C", /única malla visible/],
		]) {
			const result = cli([...start, "--compare-each", "A", piece, "-o", "Entrega"], opts);
			assert.equal(result.status, 1, result.stderr);
			assert.match(result.stderr + result.stdout, reason);
			assert.equal(fs.existsSync(file("Entrega")), false);
		}
		const summary = ok([...batch, "-o", "Entrega"], opts);
		assert.match(summary, /Z001_0002, Z001_0001/);
		assert.equal((summary.match(/ · color /g) ?? []).length, 6);
		const report = JSON.parse(read("Entrega/map.json"));
		assert.equal(report.ok, true);
		assert.equal(report.visual, undefined);
		assert.equal(report.visualFocus, undefined);
		assert.equal(report.triangles, 24);
		assert.equal(report.artifacts.filter((a) => a.path.endsWith(".glb")).length, 1);
		const html = read("Entrega/Comparar.html");
		const { pieces } = JSON.parse(
			html.match(/<script id="frames" type="application\/json">([\s\S]*?)<\/script>/)[1],
		);
		for (const rows of [pieces, report.visualComparisons]) {
			assert.deepEqual(
				rows.map(({ id, name }) => ({ id, name })),
				expected,
			);
			for (const { views } of rows) {
				assert.deepEqual(
					views.map((v) => v.view),
					["iso", "reverse", "top"],
				);
				assert.ok(views.every((v) => v.pixels > 0));
			}
			assert.notDeepEqual(rows[0].views[0].studioCamera.cframe, rows[1].views[0].studioCamera.cframe);
		}
		assert.ok(pieces.every((p) => p.views.every((v) => v.original && v.returned && v.command)));
		const verification = JSON.parse(
			ok(["model", "verify", "Entrega", "--max-color-error", "1", "--max-opacity-error", "1", "--json"]),
		);
		assert.deepEqual(
			verification.visualCheck.meshes.map((m) => m.mesh),
			expected.map((p) => p.id),
		);
		ok(["new", "Muelle", "--language", "luau", "--yes"]);
		const input =
			JSON.stringify({
				jsonrpc: "2.0",
				id: 1,
				method: "tools/call",
				params: {
					name: "lunarc_map",
					arguments: { focus: "Z001_0001" },
					_meta: {
						"io.modelcontextprotocol/protocolVersion": "2026-07-28",
						"io.modelcontextprotocol/clientCapabilities": {},
					},
				},
			}) + "\n";
		const response = JSON.parse(
			ok(["agent", "Muelle", "--map", "Entrega/map.json"], { input, env: { LUNARC_BLENDER: file("absent") } }),
		).result;
		assert.match(response.content[0].text, /top · diferencia color/);
		assert.doesNotMatch(response.content[0].text, /Z001_0002|base64|pair-lunarc/);
		assert.equal(hash(), before);
	},
);
