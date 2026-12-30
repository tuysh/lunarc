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
const motion = ["model", "motion"];
const opts = { timeout: 180000 };
const hash = (p) => createHash("sha256").update(fs.readFileSync(p)).digest("hex");

test("model motion refuses conflicting or ambiguous options before starting Blender", (t) => {
	const { ok, cli, file, write } = sandbox(t);
	const env = { LUNARC_BLENDER: file("absent") };
	write("Ave.blend", "preserve");
	write("Toma.glb", "original");
	const help = ok(["help", ...motion], { env });
	for (const flag of ["--loop", "--timeline", "--in-place", "--rig-only", "--frames", "--action", "--list"])
		assert.ok(help.includes(flag));
	for (const flags of [
		["--list", "-o", "Resultado.glb"],
		["--list", "--timeline"],
		["--timeline", "--action", "Caminar"],
		["--action", "Aleteo", "--action=Saludo"],
		[],
		["--frames", "0,0"],
		["--frames", "-1,20"],
		["--frames", "20,19"],
		["--frames", "2,1050041"],
		["--frames", "2.5,50"],
		["--action", " "],
		["--armature", " "],
		["--rig-only", "-o", "Clip.glb"],
		["--format", "glb", "-o", "Clip.fbx"],
	]) {
		const result = cli(
			[
				...motion,
				"Ave.blend",
				...flags,
				...(flags.length && !flags.some((v) => ["--list", "--timeline", "--action"].includes(v))
					? ["--action", "Aleteo"]
					: []),
			],
			{ env },
		);
		assert.notEqual(result.status, 0);
		assert.doesNotMatch(result.stderr, /LUNARC_BLENDER|Instala Blender/);
	}
	const existing = cli([...motion, "Ave.blend", "--action", "Aleteo", "-o", "Toma.glb"], { env });
	assert.match(existing.stderr, /Se conserva/);
	assert.equal(fs.readFileSync(file("Toma.glb"), "utf8"), "original");
	const invalid = cli([...motion, "Toma.glb", "--list"], { env });
	assert.match(invalid.stderr, /\.blend/);
	assert.equal(fs.existsSync(file("Resultado.glb")), false);
	assert.notEqual(cli(["model", "new", "Ave2.blend", "--template", "bird", "--textured"], { env }).status, 0);
});

function glb(file) {
	const bytes = fs.readFileSync(file);
	assert.equal(bytes.toString("ascii", 0, 4), "glTF");
	assert.equal(bytes.readUInt32LE(8), bytes.length);
	const data = JSON.parse(bytes.toString("utf8", 20, 20 + bytes.readUInt32LE(12)));
	assert.equal(data.animations.length, 1);
	assert.equal(data.skins.length, 1);
	assert.equal(data.skins[0].joints.length, 8);
	assert.equal(data.images.length, 1);
	assert.ok(Number.isInteger(data.images[0].bufferView));
	assert.ok(data.meshes[0].primitives.every((p) => Number.isInteger(p.attributes.WEIGHTS_0)));
	return data;
}

test(
	"the original bird keeps one isolated take, duration, hierarchy, texture and sampled skin in GLB and FBX",
	{ skip },
	(t) => {
		const { file, ok, cli, write } = sandbox(t);
		const src = "Martín pescador.blend";
		const make = JSON.parse(ok(["model", "new", src, "--template", "bird", "--palette", "dusk", "--json"], opts));
		assert.ok(make.ok);
		assert.equal(make.armatures, 1);
		const sha = hash(file(src));
		const run = (...args) => JSON.parse(ok([...motion, src, ...args, "--json"], opts));
		const list = run("--list");
		assert.equal(list.mode, "list");
		assert.equal(list.fps, 30);
		assert.deepEqual(
			list.clips.map((c) => c.name),
			["Aleteo", "Saludo"],
		);
		assert.equal(list.armatures[0].name, "Martin");
		assert.equal(list.armatures[0].bones, 8);
		assert.equal(list.armatures[0].active, "Aleteo");
		write("Lista.json", JSON.stringify(list));
		assert.match(ok(["context", "--from", "Lista.json"]), /Saludo/);
		const flags = ["--loop", "--in-place", "--strict"];
		const report = run("--armature", "Martin", "--action", "Aleteo", ...flags, "-o", "Uno.glb");
		const second = run("--action", "Saludo", ...flags, "-o", "Dos.glb");
		const fbx = run("--timeline", "--frames", "7,19", "--strict", "-o", "Parcial.fbx");
		const bones = run("--action", "Aleteo", ...flags, "--rig-only", "-o", "Huesos.fbx");
		assert.deepEqual(report.issues, []);
		assert.equal(report.rig.maxWeights, 1);
		assert.equal(report.rig.vertices > 1000, true);
		assert.equal(report.duration, 1);
		assert.equal(report.rig.joints.length, 8);
		assert.equal(report.sample.count, 61);
		assert.equal(report.sample.anchor, "Root");
		assert.ok(report.sample.path.verticalMm > 30 && report.sample.path.verticalMm < 40);
		assert.equal(report.sample.path.horizontalMm, 0);
		assert.equal(report.sample.closure.mm, 0);
		for (const [i, item] of [report, second].entries()) {
			const data = glb(file(["Uno.glb", "Dos.glb"][i]));
			assert.equal(data.animations[0].name, ["Aleteo", "Saludo"][i]);
			assert.equal(item.reimport.surfaceSamples, 9);
			assert.ok(item.reimport.surfaceMm < 0.01);
		}
		assert.equal(bones.rig.meshes, 0);
		assert.equal(bones.reimport.surfaceMm, null);
		assert.ok(bones.rigOnly);
		assert.equal(fbx.mode, "timeline");
		assert.equal(fbx.duration, 0.4);
		for (const item of [report, second, fbx, bones]) {
			assert.equal(item.ok, true);
			assert.equal(hash(item.output), item.sha256);
			const bytes = fs.readFileSync(item.output);
			assert.ok(!bytes.includes(Buffer.from(file(src))));
			assert.ok(!bytes.includes(Buffer.from("lunarc-model-")));
			assert.equal(item.take.images, item.rigOnly ? 0 : 1);
			assert.equal(bytes.includes(Buffer.from([0x89, 0x50, 0x4e, 0x47])), !item.rigOnly);
			assert.ok(item.reimport.restMm < 0.01);
			assert.ok(item.reimport.frames.mm < 0.01);
			assert.ok(item.reimport.between.degrees < 0.01);
			assert.equal(item.take.bones, 8);
			assert.equal(item.take.seconds, item.duration);
		}
		write("Vuelo.json", JSON.stringify(report));
		const focused = ok(["context", "--from", "Vuelo.json", "--focus", "J3"]);
		assert.match(focused, /J3.*Cabeza/);
		assert.match(focused, /Pecho/);
		assert.doesNotMatch(focused, /pescador|Uno.glb|workspace/);
		const bad = cli(
			[...motion, src, "--action", "Saludo", "--frames", "1,12", "--loop", "-o", "Fallo.glb", "--json"],
			opts,
		);
		assert.equal(bad.status, 1);
		assert.ok(JSON.parse(bad.stdout).issues.some((i) => i.code === "MOTION_LOOP"));
		assert.equal(fs.existsSync(file("Fallo.glb")), false);
		assert.equal(sha, hash(file(src)));
	},
);

test(
	"motion measures a returning root throughout the timeline and rejects invalid skins and target hierarchies",
	{ skip },
	(t) => {
		const { dir, ok, cli, file } = sandbox(t);
		ok(["model", "new", "Ave.blend", "--template", "bird"], opts);
		const made = spawnSync(
			blender,
			[
				"-b",
				"--factory-startup",
				"--disable-autoexec",
				"--python-exit-code",
				"2",
				"--python",
				path.join(import.meta.dirname, "lunarc.motion.py"),
				"--",
				dir,
			],
			{ encoding: "utf8", ...opts },
		);
		assert.equal(made.status, 0, made.stderr + made.stdout);
		const bad = (...args) => {
			const result = cli([...motion, ...args, "--json", "-o", "Ninguno.glb"], opts);
			assert.equal(result.status, 1, String(result.stdout).slice(0, 250));
			assert.ok(!fs.existsSync(file("Ninguno.glb")));
			return JSON.parse(result.stdout);
		};
		const source = "Mezcla.blend",
			before = hash(file(source));
		const mixed = bad(source, "--timeline", "--in-place", "--loop");
		assert.equal(mixed.ok, false);
		assert.equal(mixed.sample.path.endMm, 0);
		assert.ok(Math.abs(mixed.sample.path.horizontalMm - 112) < 0.01);
		assert.deepEqual(
			mixed.issues.map((i) => i.code),
			["MOTION_SLIDE"],
		);
		const isolated = JSON.parse(
			ok([...motion, source, "--action", "Aleteo", "--in-place", "--loop", "--strict", "--json"], opts),
		);
		assert.equal(isolated.sample.path.horizontalMm, 0);
		assert.ok(isolated.reimport.surfaceMm < 0.01);
		assert.equal(isolated.dryRun, true);
		assert.equal(isolated.output, undefined);
		assert.equal(hash(file(source)), before);
		const missing = bad("Rotos.blend", "--timeline");
		assert.match(missing.error, /--armature/);
		const broken = bad("Rotos.blend", "--action", "Aleteo", "--target", "r15", "--armature", "Martin");
		const problems = broken.issues.map((i) => i.code);
		for (const code of ["MOTION_R15", "MOTION_INFLUENCES", "MOTION_NO_WEIGHTS", "MOTION_SHAPES"])
			assert.ok(problems.includes(code), code + JSON.stringify(problems));
		assert.equal(broken.rig.maxWeights, 5);
		assert.equal(broken.take, undefined);
	},
);

test("the motion MCP only reads a bound JSON, selects one joint, and omits paths and free-form diagnostics", (t) => {
	const { ok, cli, file, write } = sandbox(t);
	ok(["new", "Puerto", "--language", "luau", "--yes"]);
	const env = { LUNARC_BLENDER: file("never-start") };
	const src = "Toma.json";
	const secret = "DO_NOT_RETURN";
	const report = {
		action: "motion",
		schemaVersion: 1,
		mode: "action",
		ok: false,
		clip: "Despegue",
		format: "fbx",
		dryRun: true,
		source: secret,
		fps: 30,
		start: 1,
		end: 31,
		duration: 1,
		rig: {
			name: "Ave",
			bones: 2,
			meshes: 1,
			maxWeights: 5,
			joints: [
				{ name: "Raíz", parent: null },
				{ name: "Ala", parent: "Raíz" },
			],
		},
		issues: [{ code: "MOTION_INFLUENCES", severity: "error", message: secret, object: secret }],
	};
	const tools = (flags) => JSON.parse(ok(["agent", "Puerto", "--list", ...flags], { env })).map((item) => item.name);
	const flags = ["--motion", src];
	write(src, JSON.stringify(report));
	assert.ok(!tools([]).includes("lunarc_motion"));
	assert.ok(tools(flags).includes("lunarc_motion"));
	const config = JSON.parse(ok(["agent", "Puerto", "--config", "zed", ...flags], { env }));
	assert.ok(config.context_servers.lunarc.args.includes(file(src)));
	const call = (args = {}, data = report) => {
		write(src, JSON.stringify(data));
		const input =
			JSON.stringify({
				jsonrpc: "2.0",
				id: 1,
				method: "tools/call",
				params: {
					name: "lunarc_motion",
					arguments: args,
					_meta: {
						"io.modelcontextprotocol/protocolVersion": "2026-07-28",
						"io.modelcontextprotocol/clientCapabilities": {},
					},
				},
			}) + "\n";
		const response = JSON.parse(ok(["agent", "Puerto", ...flags], { env, input }));
		assert.doesNotMatch(JSON.stringify(response), /DO_NOT_RETURN|never-start|\/workspace/);
		return response;
	};
	const focus = call({ focus: "J2" }).result;
	assert.equal(focus.structuredContent.ok, false);
	assert.match(focus.content[0].text, /J2.*Ala.*Raíz.*MOTION_INFLUENCES/);
	for (const id of ["J0", "J3", "Z001", "J01"]) assert.equal(call({ focus: id }).result.isError, true);
	assert.equal(call({}, { ...report, ok: true }).result.isError, true);
	assert.equal(call({}, { ...report, action: "map" }).result.isError, true);
	assert.equal(call({}, { ...report, rig: { ...report.rig, bones: 5 } }).result.isError, true);
	assert.equal(call({}, { ...report, start: 3, end: 1 }).result.isError, true);
	const forbidden = call({ source: "Ruta.blend" });
	assert.ok(forbidden.error || forbidden.result?.isError);
	fs.symlinkSync(file(src), file("link.json"));
	write("Otro.blend", JSON.stringify(report));
	for (const dest of ["link.json", "Otro.blend"])
		assert.notEqual(cli(["agent", "Puerto", "--motion", dest, "--list"], { env }).status, 0);
});
