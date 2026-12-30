import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

const blender = process.env.LUNARC_BLENDER || "blender";
const skip =
	process.env.LUNARC_BLENDER_TESTS !== "1" &&
	!/^Blender ([4-9]|[0-9]{2,})\./m.test(
		spawnSync(blender, ["--version"], { encoding: "utf8", timeout: 15000 }).stdout ?? "",
	)
		? "Requires Blender 4 or newer"
		: false;
const map = ["model", "map"];
const opts = { timeout: 180000 };
const frame = ["--frame", "34", "--static-snapshot"];
const hash = (p) => createHash("sha256").update(fs.readFileSync(p)).digest("hex");

test("model map validates scene and frame options before launching Blender", (t) => {
	const { cli, ok, file, write } = sandbox(t);
	write("Uno.blend", "demo");
	const env = { LUNARC_BLENDER: file("absent") };
	const help = ok(["help", ...map], { env });
	for (const name of ["--scene", "--frame", "--static-snapshot", "--list-scenes"]) assert.ok(help.includes(name));
	for (const flags of [
		["--scene", " "],
		["--frame", "1048575"],
		["--frame", "-1048575"],
		["--list-scenes", "-o", "Destino"],
		["--list-scenes", "--frame", "2"],
	]) {
		const res = cli([...map, "Uno.blend", ...flags], { env });
		assert.equal(res.status, 2);
		assert.match(res.stderr, /--scene|fotograma|--list-scenes/);
		assert.doesNotMatch(res.stderr, /Instala Blender/);
	}
	assert.ok(!fs.existsSync(file("Destino")));
});

function files(t) {
	const box = sandbox(t);
	const child = spawnSync(
		blender,
		[
			"-b",
			"--factory-startup",
			"--disable-autoexec",
			"--python-exit-code",
			"2",
			"--python",
			path.join(import.meta.dirname, "lunarc.snapshot.py"),
			"--",
			box.dir,
		],
		{ encoding: "utf8", ...opts },
	);
	assert.equal(child.status, 0, child.stderr + child.stdout);
	return box;
}

test(
	"issue 1 · a snapshot can export frame 34 from a hidden saved cube while the ordinary map still protects animation",
	{ skip },
	(t) => {
		const { cli, ok, file, write, read } = files(t);
		const source = "Oculto.blend",
			original = hash(file(source));
		const args = [...map, source, "--json"];
		const fail = (...flags) => {
			const r = cli([...args, ...flags], opts);
			assert.equal(r.status, 1, r.stderr);
			return JSON.parse(r.stdout);
		};
		const empty = fail("--dry-run");
		assert.equal(empty.scene, "Scene");
		assert.equal(empty.frame, 1);
		assert.match(empty.error, /No hay mallas visibles/);
		assert.equal(empty.hiddenObjects, 1);
		assert.equal(empty.omittedObjects, 3);
		assert.equal(empty.meshCount, 0);
		assert.equal(empty.staticSnapshot, false);
		write("Vacio.json", JSON.stringify(empty));
		const emptyContext = cli(["context", "--from", "Vacio.json"]);
	assert.equal(emptyContext.status, 1);
	const brief = emptyContext.stdout;
		assert.match(brief, /MAP_EMPTY/);
		assert.match(brief, /fotograma=1/);
		assert.doesNotMatch(brief, /Oculto\.blend/);
		const unsafe = fail("--frame", "34", "-o", "Conservar");
		assert.equal(unsafe.triangles, 12);
		assert.ok(unsafe.issues.some((i) => i.code === "RIGGED" && i.severity === "error"));
		assert.ok(!fs.existsSync(file("Conservar")));
		const state = [...args, ...frame, "--strict"];
		const plan = JSON.parse(ok([...state, "--dry-run"], opts));
		const saved = JSON.parse(ok([...state, "-o", "Copia"], opts));
		const data = JSON.parse(read("Copia/map.json"));
		for (const result of [plan, saved, data]) {
			assert.equal(result.ok, true);
			assert.equal(result.frame, 34);
			assert.equal(result.staticSnapshot, true);
			assert.equal(result.hiddenObjects, 0);
			assert.equal(result.animatedObjects, 1);
			assert.equal(result.omittedObjects, 2);
			assert.equal(result.triangles, 12);
			assert.deepEqual(result.bounds, plan.bounds);
		}
		assert.equal(data.source, undefined);
		assert.equal(data.reimport.triangles, 12);
		const bytes = fs.readFileSync(file("Copia", "Mapa.glb"));
		const doc = JSON.parse(bytes.subarray(20, 20 + bytes.readUInt32LE(12)));
		assert.equal(doc.animations, undefined);
		assert.equal(doc.skins, undefined);
		assert.match(read("Copia/IMPORTAR.md"), /fotograma 34/);
		ok(["model", "verify", "Copia"]);
		assert.equal(hash(file(source)), original);
	},
);

test(
	"scene changes precede collection selection, node animation, modifier evaluation, markers and reference renders",
	{ skip },
	(t) => {
		const { file, read, write, cli, ok } = files(t);
		const source = "Puerto.blend",
			original = hash(file(source));
		const base = [...map, source, "--json"];
		const scenes = JSON.parse(ok([...base, "--list-scenes"], opts));
		assert.deepEqual(
			scenes.scenes.map((s) => [s.name, s.frame, s.active]),
			[
				["Exterior del puerto", 1, false],
				["Interior", 12, true],
			],
		);
		assert.deepEqual(scenes.scenes[0].markers, [{ frame: 34, name: "Puente abierto" }]);
		write("Escenas.json", JSON.stringify(scenes));
		assert.match(ok(["context", "--from", "Escenas.json"]), /Puente abierto/);
		const empty = cli([...base, "--dry-run", "--collection", "Paseo"], opts);
		assert.equal(empty.status, 1);
		const none = JSON.parse(empty.stdout);
		assert.equal(none.scene, "Interior");
		assert.equal(none.frame, 12);
		assert.equal(none.issues[0].code, "MAP_COLLECTION");
		const preview = JSON.parse(ok([...base, "--static-snapshot", "--dry-run"], opts));
		assert.equal(preview.scene, "Interior");
		assert.ok(preview.issues.some((i) => i.code === "RIGGED" && i.severity === "warning"));
		const args = [
			...base,
			"--scene",
			"Exterior del puerto",
			"--collection",
			"Paseo",
			...frame,
			"--studs-per-unit",
			"1",
			"--strict",
			"--bake",
			"128",
		];
		const dry = JSON.parse(ok([...args, "--dry-run"], opts));
		const plain = JSON.parse(ok([...args, "-o", "Simple"], opts));
		const out = JSON.parse(ok([...args, "--compare", "-o", "Exterior"], { timeout: 300000 }));
		for (const d of [dry, plain, out]) {
			assert.equal(d.scene, "Exterior del puerto");
			assert.equal(d.frame, 34);
			assert.equal(d.sourceObjects, 4);
			assert.equal(d.hiddenObjects, 1);
			assert.equal(d.omittedObjects, 2);
			assert.equal(d.meshCount, 1);
			assert.equal(d.triangles, 24);
			assert.equal(d.appearance.requiresBake, 1);
			assert.deepEqual(d.zones[0].meshes[0].center, [11.5, 3, 4]);
			assert.deepEqual(d.zones[0].markers[0].center, [10, 5, 4]);
		}
		assert.equal(dry.appearance.baked, 0);
		assert.equal(out.appearance.baked, 1);
		assert.equal(out.visual.length, 3);
		assert.ok(out.visual.every((v) => v.color < 0.05 && v.opacity < 0.01));
		const color = JSON.parse(ok(["lighting", "pbr", "Exterior/Mapa.glb", "--json"])).sample.pieces[0].surfaces[0]
			.readings.luminance;
		assert.ok(Math.abs(color.p50 - 0.64) < 0.015, JSON.stringify(color));
		// Without an initial dependency graph the first evaluation can silently
		// retain the saved material (Y=.04) only in the non-comparison path.
		const other = JSON.parse(ok(["lighting", "pbr", "Simple/Mapa.glb", "--json"])).sample.pieces[0].surfaces[0]
			.readings.luminance;
		assert.deepEqual(other, color);
		const glb = fs.readFileSync(file("Exterior/Mapa.glb"));
		const meta = JSON.parse(glb.subarray(20, 20 + glb.readUInt32LE(12)));
		assert.equal(meta.scenes.length, 1);
		assert.equal(meta.meshes.length, 1);
		assert.equal(meta.animations, undefined);
		assert.equal(meta.skins, undefined);
		assert.match(read("Exterior/IMPORTAR.md"), /Copia estática/);
		ok(["model", "verify", "Exterior"]);
		assert.equal(hash(file(source)), original);
	},
);

test("agents can read a bounded Blender scene list and selected instant without starting Blender", (t) => {
	const { ok, write, cli, file } = sandbox(t);
	ok(["new", "Puerto", "--language", "luau", "--yes"]);
	const catalog = {
		schemaVersion: 1,
		ok: true,
		action: "map-scenes",
		source: "HIDDEN",
		scenes: [
			{
				name: "Paseo",
				active: true,
				objects: 2,
				start: 1,
				end: 100,
				frame: 22,
				markers: [
					{ name: "Puerta", frame: 34 },
					{ name: "/privado/dato", frame: -5 },
				],
			},
		],
	};
	const report = {
		schemaVersion: 1,
		action: "map",
		ok: true,
		scene: "Exterior",
		frame: 34,
		sourceObjects: 3,
		omittedObjects: 2,
		hiddenObjects: 1,
		staticSnapshot: true,
		meshCount: 1,
		triangles: 12,
		collisions: 0,
		spawns: 0,
		issues: [],
		dryRun: true,
		source: "HIDDEN",
		zones: [{ id: "Z001", name: "Puente", meshes: [], markers: [], meshCount: 0, triangles: 0 }],
	};
	const request = (data, args = {}) => {
		write("bound.json", JSON.stringify(data));
		const input =
			JSON.stringify({
				jsonrpc: "2.0",
				id: 1,
				method: "tools/call",
				params: {
					name: "lunarc_map",
					arguments: args,
					_meta: {
						"io.modelcontextprotocol/protocolVersion": "2026-07-28",
						"io.modelcontextprotocol/clientCapabilities": {},
					},
				},
			}) + "\n";
		const response = JSON.parse(
			ok(["agent", "Puerto", "--map", "bound.json"], { input, env: { LUNARC_BLENDER: file("absent") } }),
		).result;
		assert.doesNotMatch(JSON.stringify(response), /HIDDEN|privado|dato[\\/]/);
		return response;
	};
	assert.match(request(catalog).content[0].text, /Puerta/);
	assert.equal(request(catalog, { focus: "Z001" }).isError, true);
	const info = request(report).content[0].text;
	assert.match(info, /Exterior.*fotograma=34.*omitidos=2/);
	assert.match(info, /vista previa/);
	assert.equal(request({ ...report, omittedObjects: 4 }).isError, true);
	assert.equal(request({ ...report, frame: "../HIDDEN" }).isError, true);
	assert.equal(request({ ...catalog, scenes: [{ ...catalog.scenes[0], start: 200 }] }).isError, true);
	assert.notEqual(cli(["context", "--from", "bound.json"]).status, 0);
});
