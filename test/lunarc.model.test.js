import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { sandbox } from "./lunarc.fixture.js";

function assertCleanRender(png) {
	assert.equal(png.subarray(1, 4).toString(), "PNG");
	const chunks = [];
	let offset = 8;
	while (offset < png.length) {
		const kind = png.toString("ascii", offset + 4, offset + 8);
		assert.ok(!["tEXt", "zTXt", "iTXt", "eXIf", "tIME"].includes(kind), kind);
		chunks.push(kind);
		offset += 12 + png.readUInt32BE(offset);
	}
	assert.equal(offset, png.length);
	assert.equal(chunks[0], "IHDR");
	assert.ok(chunks.includes("IDAT"));
	assert.equal(chunks.at(-1), "IEND");
}

test("model commands are optional, reject unexpected paths and protect existing files before starting Blender", (t) => {
	const { file, cli, ok, write, read } = sandbox(t);
	const env = { LUNARC_BLENDER: file("not installed") };
	assert.match(ok(["help", "model", "preview"], { env }), /--transparent/);
	assert.match(ok(["help", "model", "check"], { env }), /--max-triangles/);
	ok(["new", "game", "--language", "luau", "--yes"], { env });
	const doctor = cli(["model", "doctor", "--json"], { env });
	assert.equal(doctor.status, 1);
	assert.match(JSON.parse(doctor.stdout).error, /LUNARC_BLENDER/);
	write("already.blend", "my model");
	write("other.fbx", "my FBX");
	fs.symlinkSync("unknown.png", file("preview.png"));
	fs.mkdirSync(file("objects"));
	fs.symlinkSync("objects", file("linked"));
	for (const args of [
		["new", "already.blend"], ["new", "fake.glb"], ["new", "linked/model.blend"],
		["preview", "already.blend", "-o", "preview.png"], ["preview", "already.blend", "-o", "out.pdf"],
		["preview", "already.blend", "-o", "out.png", "--size", "45"],
		["check", "already.blend", "--max-triangles", "20001"],
		["check", "already.blend", "--max-triangles", "0"],
		["check", "absent.fbx"], ["check", "bad.svg"],
		["export", "already.blend", "-o", "other.fbx"], ["export", "already.blend", "-o", "new.blend"],
	]) {
		const result = cli(["model", ...args], { env });
		assert.notEqual(result.status, 0, args.join(" "));
		assert.doesNotMatch(result.stderr, /LUNARC_BLENDER/);
	}
	assert.equal(read("already.blend"), "my model");
	assert.equal(read("other.fbx"), "my FBX");
	assert.deepEqual(fs.readdirSync(file("objects")), []);
	assert.ok(!fs.existsSync(file("unknown.png")));
});

test("a failed Blender process or an output created during a render cannot replace user files", (t) => {
	const { file, cli, read, write } = sandbox(t);
	write("mock blender", `#!/usr/bin/env node
const fs = require("node:fs");
const args = process.argv.slice(2);
if (args[0] === "--version") {
  console.log("Blender 4.3.1");
  process.exit(0);
}
if (!args.includes("--factory-startup") || !args.includes("--disable-autoexec") || !args.includes("--offline-mode")) process.exit(5);
const config = JSON.parse(fs.readFileSync(args.at(-1)));
fs.writeFileSync(config.output,"staged");
fs.writeFileSync(process.env.RECORD, JSON.stringify([process.pid, process.cwd()]));
if (process.env.MODE === "race") {
  fs.writeFileSync("report.json",JSON.stringify({ok:true, blender:{version:"4.3"}}));
  fs.writeFileSync(process.env.DEST,"personal");
} else if (process.env.MODE === "wait") {
  setInterval(() => {}, 100);
} else {
  process.exit(3);
}
`, 0o755);
	for (const mode of ["failure", "wait", "race"]) {
		const env = { MODE: mode, LUNARC_BLENDER: file("mock blender"), DEST: file("asset.blend"), RECORD: file("record") };
		const result = cli(["model", "new", "asset.blend", "--json", "--timeout", "1"], { env });
		assert.equal(result.status, 1, result.stderr);
		assert.equal(JSON.parse(result.stdout).ok, false);
		const [pid, folder] = JSON.parse(read("record"));
		assert.throws(() => process.kill(pid, 0), { code: "ESRCH" });
		assert.ok(!fs.existsSync(folder));
		if (mode === "wait") assert.match(result.stdout, /timeout/);
		if (mode !== "race") assert.ok(!fs.existsSync(env.DEST));
	}
	assert.equal(read("asset.blend"), "personal");
});

const blender = process.env.LUNARC_BLENDER || "blender";
const available = spawnSync(blender, ["--version"], { encoding: "utf8", timeout: 15000 });
const skip = process.env.LUNARC_BLENDER_TESTS !== "1" && !/^Blender ([4-9]|[0-9]{2,})\./m.test(available.stdout ?? "")
	? "Requires Blender 4 or newer" : false;
const options = { timeout: 120000 };
// A comparison renders six frames on the CPU, including on shared CI machines.
const renderOptions = { timeout: 300000 };

test("real Blender creates three editable models, verifies GLB and FBX and renders on the CPU", { skip }, (t) => {
	const { file, cli, ok } = sandbox(t);
	const run = (...args) => JSON.parse(ok(["model", ...args, "--json"], options));
	const doctor = run("doctor");
	for (const field of ["fbx", "glb", "cycles"]) assert.equal(doctor.blender[field], true);
	for (const [template, format, palette] of [["lighthouse","glb","harbor"], ["bridge","fbx","alpine"], ["crate","glb","dusk"]]) {
		const input = template + " original.blend";
		const output = template + "." + format;
		const plan = run("new", input, "--template", template, "--palette", palette);
		assert.equal(plan.ok, true);
		assert.equal(plan.output, file(input));
		assert.ok(plan.meshCount >= 8);
		assert.deepEqual(plan.issues, []);
		assert.equal(plan.triangles, plan.meshes.reduce((n, m) => n + m.triangles, 0));
		assert.ok(plan.meshes.every(m => m.uvSets > 0 && m.materials === 1 && m.triangles > 0));
		const original = fs.readFileSync(file(input));
		const exported = run("export", input, "--strict", "--output", output);
		assert.equal(exported.ok, true);
		assert.equal(exported.reimport.triangles, plan.triangles);
		assert.equal(exported.reimport.meshCount, plan.meshCount);
		assert.ok(exported.reimport.bounds.size.every((v, i) => Math.abs(plan.bounds.size[i] - v) < 0.0001));
		assert.equal(exported.bytes, fs.statSync(file(output)).size);
		assert.deepEqual(fs.readFileSync(file(input)), original);
		const local = JSON.parse(ok(["mcp", "upload", output, "--json"]));
		assert.equal(local.model.bytes, exported.bytes);
		assert.equal(local.uploadAttempted, false);
	}
	const strict = cli(["model", "export", "bridge.fbx", "--max-triangles", "30", "-o", "bad.glb", "--json"], options);
	assert.equal(strict.status, 1);
	assert.ok(JSON.parse(strict.stdout).issues.some(i => i.code === "TRIANGLE_LIMIT"));
	assert.ok(!fs.existsSync(file("bad.glb")));
	const review = run("check", "lighthouse original.blend", "--collection", "Lighthouse");
	assert.ok(review.meshCount > 0);
	assert.equal(review.issues.length, 0);
	const preview = run("preview", "crate.glb", "-o", "caja.png", "--size", "192", "--samples", "2", "--transparent");
	const png = fs.readFileSync(file("caja.png"));
	assertCleanRender(png);
	assert.equal(png.readUInt32BE(16), 192);
	assert.equal(png.readUInt32BE(20), 192);
	assert.equal(png[25], 6);
	assert.equal(preview.bytes, png.length);
});

test("model check evaluates modifiers, excludes hidden objects and refuses lossy static exports", { skip }, (t) => {
	const { file, ok, cli } = sandbox(t);
	const fixture = new URL("./lunarc.model-fixture.py", import.meta.url);
	const create = spawnSync(blender, [
		"--background", "--factory-startup", "--disable-autoexec", "--python-exit-code", "2",
		"--python", fileURLToPath(fixture), "--", file("mixed.blend"),
	], { ...options, encoding:"utf8" });
	assert.equal(create.status, 0, create.stderr + create.stdout);
	const model = (kind, ...args) => ["model", kind, "mixed.blend", "--json", ...args];
	const report = JSON.parse(ok(model("check"), options));
	assert.deepEqual(report.meshes.map((mesh) => mesh.name), ["Animated", "Sheet", "Solid"]);
	assert.equal(report.meshes[2].triangles, 48);
	assert.equal(report.armatures, 1);
	for (const code of ["NO_UV", "OPEN_EDGES", "MIRRORED", "RIGGED"]) {
		assert.ok(report.issues.some(item => item.code === code), code);
	}
	const reject = cli(model("export", "-o", "flattened.glb"), options);
	assert.equal(reject.status, 1);
	assert.ok(JSON.parse(reject.stdout).issues.some(item => item.severity === "error" && item.code === "RIGGED"));
	assert.ok(!fs.existsSync(file("flattened.glb")));
	const strict = cli(model("check", "--collection", "Warnings", "--strict"), options);
	assert.equal(strict.status, 1);
	assert.equal(JSON.parse(strict.stdout).meshCount, 1);
	const exported = JSON.parse(ok(model("export", "-o", "prop.glb", "--collection", "Ready", "--strict"), options));
	assert.equal(exported.reimport.triangles, 48);
	assert.ok(fs.existsSync(file("prop.glb")));
});

test("map rejects invalid factors, non-Blender input and occupied destinations without launching Blender", (t) => {
	const { file, ok, cli, write, read } = sandbox(t);
	const env = { LUNARC_BLENDER: file("not installed") };
	const args = ["model", "map"];
	assert.match(ok(["help", ...args], { env }), /--studs-per-unit/);
	write("map.blend", "source");
	write("map.glb", "other");
	write("present/notes", "local changes");
	fs.symlinkSync(file("present"), file("alias"));
	fs.symlinkSync(file("absent"), file("link"));
	for (const flags of [
		["map.blend"], ["map.glb", "-o", "bad"], ["map.blend", "-o", "present"], ["map.blend", "-o", "alias/sub"],
		["map.blend", "-o", "link"], ["map.blend", "--dry-run", "--max-triangles", "20001"],
		...["0", "NaN", "inf", "1000001", "-1"].map((n) => ["map.blend", "--dry-run", "--studs-per-unit", n]),
		...["0", "32", "510", "4096"].map((n) => ["map.blend", "--dry-run", "--bake", n]),
	]) {
		const result = cli([...args, ...flags], { env });
		assert.notEqual(result.status, 0, flags.join(" "));
		assert.doesNotMatch(result.stderr, /LUNARC_BLENDER/);
	}
	assert.equal(read("present/notes"), "local changes");
	assert.ok(!fs.existsSync(file("absent")));
});

function checkSavedCopies(sandboxed, lune, manifest) {
	const { file, ok, cli, dir, read, write } = sandboxed;
	const copies = spawnSync(lune, ["run", path.join(import.meta.dirname, "lunarc.map-copies.luau"), file("prueba"), dir],
		{ encoding: "utf8", ...options });
	assert.equal(copies.status, 0, copies.stderr + copies.stdout);
	const verify = (input, ...flags) => ["model", "verify", "prueba", "--input", input, "--json", ...flags];
	const fail = (input, ...flags) => {
		const result = cli(verify(input, ...flags));
		assert.equal(result.status, 1, result.stdout + result.stderr);
		assert.doesNotMatch(result.stdout + result.stderr, /SENTINEL_PRIVATE_SOURCE|@lune\/fs/);
		return JSON.parse(result.stdout);
	};
	const all = ["--scope", "all"];
	const markers = manifest.collisions + manifest.spawns;
	const expected = manifest.meshCount + markers;
	const sum = (name) => createHash("sha256").update(fs.readFileSync(file(name))).digest("hex");
	for (const ext of ["rbxl", "rbxlx", "rbxm", "rbxmx"]) {
		const name = "saved." + ext;
		const hash = sum(name);
		const result = JSON.parse(ok(verify(name, ...all)));
		assert.equal(result.comparison.expected, expected);
		assert.equal(result.comparison.checked, expected);
		assert.equal(result.comparison.failures, 0);
		assert.deepEqual(result.issues, []);
		assert.equal(sum(name), hash);
	}
	for (const name of ["prueba/Colisiones.rbxmx", "prueba/Maqueta.rbxlx"]) {
		const result = JSON.parse(ok(verify(name, "--scope", "markers")));
		assert.equal(result.comparison.checked, markers);
	}
	const partial = JSON.parse(ok(verify("saved.rbxl", "--zone", "Z001", "--root", "Costa")));
	assert.equal(partial.comparison.checked, manifest.zones[0].meshCount);
	assert.equal(partial.comparison.scope, "meshes");
	assert.equal(partial.comparison.zone, "Z001");
	assert.equal(fail("outside.rbxlx").issues[0].code, "MAP_UNEXPECTED");
	ok(verify("outside.rbxlx", "--root", "Costa"));
	assert.match(fail("ambiguous.rbxlx", "--root", "Costa").error, /único/);
	assert.match(fail("outside.rbxlx", "--root", "no existe").error, /único/);
	const missing = fail("prueba/Maqueta.rbxlx");
	const shifted = fail("translated.rbxm", ...all);
	const { meshes, markers: volumes } = shifted.comparison.transforms;
	assert.equal(meshes.count, manifest.meshCount);
	assert.equal(volumes.count, markers);
	assert.ok(Math.abs(meshes.scale - 2) < 0.0001);
	assert.equal(volumes.scale, 1);
	meshes.offset.forEach((n, i) => assert.ok(Math.abs(n - [-3, 2, 7][i]) < 0.001));
	volumes.offset.forEach((n, i) => assert.ok(Math.abs(n - [1, 2, 3][i]) < 0.001));
	assert.equal(fail("mixed.rbxm").comparison.transforms, undefined);
	assert.equal(missing.comparison.missing, manifest.meshCount);
	assert.equal(missing.issues.length, Math.min(50, manifest.meshCount));
	assert.equal(missing.comparison.omitted + missing.issues.length, manifest.meshCount);
	const faulty = ["MAP_SIZE", "MAP_CENTER", "MAP_ANCHORED", "MAP_MISSING", "MAP_DUPLICATE",
		"MAP_SPAWN", "MAP_ROTATION", "MAP_COLLIDE"];
	for (const file of ["wrong.rbxl", "wrong.rbxmx"]) {
		const result = fail(file, ...all);
		assert.deepEqual(result.issues.map(({ code }) => code).sort(), faulty.slice().sort());
		assert.equal(result.comparison.missing, 1);
		assert.equal(result.comparison.duplicates, 1);
		const context = cli(["context", "--from", "-"], { input: JSON.stringify(result) });
		assert.equal(context.status, 1);
		assert.ok(context.stdout.includes("montaje=" + (expected - 1) + "/" + expected));
		assert.match(context.stdout, /MAP_SPAWN · SPAWN_/);
		assert.doesNotMatch(context.stdout, /SENTINEL_PRIVATE_SOURCE|Insert Using Scene Position|[0-9a-f]{64}/);
		ok(verify(file, "--zone", "Z002", ...all));
	}
	// A substituted Command Bar file, even with a matching inventory, cannot change the offline verifier.
	const inventory = read("prueba/map.json");
	const original = read("prueba/Comprobar.luau");
	const forced = "error('never run the bundled command bar file')";
	const copy = JSON.parse(inventory);
	const script = copy.artifacts.find(({ path }) => path === "Comprobar.luau");
	script.bytes = Buffer.byteLength(forced);
	script.sha256 = createHash("sha256").update(forced).digest("hex");
	write("prueba/Comprobar.luau", forced);
	write("prueba/map.json", JSON.stringify(copy));
	ok(verify("saved.rbxl", ...all));
	write("prueba/map.json", inventory);
	write("prueba/Comprobar.luau", original);
	assert.ok(!fs.existsSync(path.join(dir, "executed")));
}

test("map exports the example island in world space and checks the real place and selection script in Lune", { skip }, (t) => {
	const example = sandbox(t);
	const { ok, read, file, cli, dir } = example;
	const input = "mi costa.blend";
	ok(["model", "new", input, "--template", "island", "--palette", "harbor"], options);
	const hash = (path) => createHash("sha256").update(fs.readFileSync(path)).digest("hex");
	const original = hash(file(input));
	const args = ["model", "map", input, "-o", "prueba", "--json", "--strict"];
	const preview = JSON.parse(ok([...args, "--dry-run"], options));
	assert.equal(preview.dryRun, true);
	assert.equal(preview.zones.length, 4);
	assert.equal(preview.axes.join(","), "X,Z,-Y");
	assert.ok(Math.abs(preview.studs.size[0] - 26 / 0.28) < 0.001);
	assert.equal(preview.spawns, 1);
	assert.ok(preview.collisions > 15);
	assert.equal(preview.reimport, undefined);
	assert.ok(!fs.existsSync(file("prueba")));
	const exported = JSON.parse(ok(args, options));
	assert.equal(exported.reimport.triangles, preview.triangles);
	assert.equal(exported.viewer, true);
	assert.equal(exported.zones.reduce((n, z) => n + z.triangles, 0), preview.triangles);
	assert.equal(exported.zones.reduce((n, z) => n + z.meshCount, 0), preview.meshCount);
	for (const zone of exported.zones) {
		assert.equal(zone.reimport.meshCount, zone.meshCount);
		assert.equal(zone.reimport.triangles, zone.triangles);
		assert.equal(read("prueba", zone.file).slice(0, 4), "glTF");
	}
	const json = read("prueba/map.json");
	const manifest = JSON.parse(json);
	assert.ok(!json.includes(dir));
	assert.ok(!("source" in manifest) && !("output" in manifest));
	assert.equal(manifest.artifacts.length, 10);
	let totalBytes = Buffer.byteLength(json);
	for (const artifact of manifest.artifacts) {
		const saved = file("prueba", artifact.path);
		assert.equal(fs.statSync(saved).size, artifact.bytes);
		assert.equal(hash(saved), artifact.sha256);
		totalBytes += artifact.bytes;
	}
	assert.equal(totalBytes, exported.bytes);
	const verified = JSON.parse(ok(["model", "verify", "prueba", "--sha256", hash(file("prueba/map.json")), "--json"]));
	assert.equal(verified.verifiedFiles, exported.artifacts.length);
	assert.match(read("prueba/IMPORTAR.md"), /Insert Using Scene Position/);
	assert.ok(!read("prueba/Vista.html").includes(dir));
	assert.match(ok(["context", "--from", "prueba/map.json"]), /map · mallas=/);
	const place = JSON.parse(ok(["inspect", "prueba/Maqueta.rbxlx", "--summary", "--json"], options));
	assert.equal(place.summary.scripts, 0);
	// Rotate one zone in a rehearsal copy. Never strand the physical
	// walkway at its old position or alter the checked Blender bundle.
	const location = ["--input", "prueba/Maqueta.rbxlx", "--json"];
	const bridge = "Maqueta/02 Puente";
	const peer = "Colisiones/02 Puente";
	const sourceHash = hash(file("prueba/Maqueta.rbxlx"));
	const zone = JSON.parse(ok(["scene", "list", ...location, "--find", "Puente"], options)).items;
	assert.equal(zone.find(obj => obj.path === bridge).pairedWith, peer);
	const single = ["scene", "place", bridge, ...location, "--turn", "90"];
	const blocked = cli(single, options);
	assert.equal(blocked.status, 1);
	assert.equal(JSON.parse(blocked.stdout).reason, "linkedZone");
	const pair = [...single, "--with", peer];
	const rotation = JSON.parse(ok(pair, options));
	assert.equal(rotation.contactCount, 2);
	assert.equal(rotation.lostCount, 2);
	assert.deepEqual(rotation.lostContacts.toSorted(), [
		"Colisiones/01 Partida/COL_Suelo_01 Partida_0", "Colisiones/03 Faro/COL_Suelo_03 Faro_0",
	]);
	const protect = cli([...pair, "--keep-contacts"], options);
	assert.equal(protect.status, 1);
	assert.equal(JSON.parse(protect.stdout).reason, "lostContacts");
	assert.equal(JSON.parse(protect.stdout).confirmation, undefined);
	const saved = JSON.parse(ok([...pair, "--apply", "--confirm", rotation.confirmation, "-o", "Ensayo.rbxlx"], options));
	assert.equal(saved.applied, true);
	assert.equal(saved.parts, zone.find(obj => obj.path === bridge).parts + zone.find(obj => obj.path === peer).parts);
	assert.equal(hash(file("prueba/Maqueta.rbxlx")), sourceHash);
	const lune = path.resolve(import.meta.dirname, "../target/lunarc/bin/lune");
	const run = spawnSync(fs.existsSync(lune) ? lune : "lune",
		["run", path.join(import.meta.dirname, "lunarc.map.luau"), file("prueba")], { encoding: "utf8", ...options });
	assert.equal(run.status, 0, run.stderr + run.stdout);
	assert.match(run.stdout, /read-only Studio checks/);
	checkSavedCopies(example, fs.existsSync(lune) ? lune : "lune", manifest);
	assert.equal(cli(args, options).status, 1);
	assert.equal(read("prueba/map.json"), json);
	assert.equal(hash(file(input)), original);
	assert.ok(!fs.readdirSync(dir).some((p) => p.startsWith(".lunarc-map-")));
});

test("map respects scene units, nested collections, world rotations and explicit marker dimensions", { skip }, (t) => {
	const { file, read, ok, cli, dir } = sandbox(t);
	const make = spawnSync(blender, ["-b", "--factory-startup", "--disable-autoexec", "--python-exit-code", "4",
		"--python", path.join(import.meta.dirname, "lunarc.map.py"), "--", dir], { encoding: "utf8", ...options });
	assert.equal(make.status, 0, make.stderr + make.stdout);
	const args = ["model", "map"];
	const flags = ["--collection", "Mundo", "--json", "-o", "zonas", "--zones-only"];
	const report = JSON.parse(ok([...args, "world.blend", ...flags], options));
	assert.ok(Math.abs(report.studsPerUnit - 0.01 / 0.28) < 0.00001);
	assert.equal(report.file, null);
	assert.equal(report.meshCount, 2);
	assert.ok(!fs.existsSync(file("zonas/Mapa.glb")));
	assert.deepEqual(report.zones.map((z) => z.name), ["Plaza", "Portón"]);
	assert.ok(report.zones.every((z) => z.reimport.meshCount === 1));
	assert.doesNotMatch(read("zonas/Comprobar.luau"), /Muro|<\/script>/);
	assert.doesNotMatch(read("zonas/Vista.html"), /Muro <\/script>/);
	const one = JSON.parse(ok([...args, "world.blend", "--collection", "Portón", "--studs-per-unit", "1",
		"--json", "-o", "single"], options));
	assert.equal(one.zones.length, 1);
	assert.equal(one.zones[0].file, "Mapa.glb");
	for (const output of ["zonas", "single"]) ok(["model", "verify", output]);
	assert.ok(!fs.existsSync(file("single/zonas")));
	const part = one.zones[0].meshes[0];
	const col = one.zones[0].markers[0];
	const near = (xyz, expected) => xyz.forEach((value, i) => assert.ok(Math.abs(value - expected[i]) < 0.0001, xyz));
	near(part.center, [20, 60, -50]);
	near(part.size, [4, 2, 6]);
	near(col.center, part.center);
	near(col.size, [6, 2, 4]);
	near(one.reimport.bounds.size, [4 * 0.28, 6 * 0.28, 2 * 0.28]);
	for (const [input, error] of [["duplicate", /dos zonas/], ["bad-marker", /Cube/], ["moving", /RIGGED/]]) {
		const result = cli([...args, input + ".blend", "--json", "--collection", "Mundo", "-o", "bad"], options);
		assert.equal(result.status, 1, result.stderr);
		assert.match(result.stdout, error);
		assert.ok(!JSON.parse(result.stdout).ok);
		assert.ok(!fs.existsSync(file("bad")));
	}
});

test("map publishes a complete folder atomically, preserving even a newly created empty directory", { skip: process.platform !== "linux" }, (t) => {
	const { file, cli, write, dir } = sandbox(t);
	write("input.blend", "trusted fixture");
	write("stub", `#!/usr/bin/env node
const fs = require("node:fs");
if (process.argv[2] === "--version") {
	console.log("Blender 4.3.2");
	process.exit(0);
}
const job = JSON.parse(fs.readFileSync(process.argv.at(-1)));
fs.mkdirSync(job.output);
fs.writeFileSync(job.output + "/Maqueta.rbxlx", "<roblox version='4'/>");
fs.writeFileSync(job.output + "/Mapa.glb", "mock geometry");
fs.mkdirSync(process.env.DEST);
fs.writeFileSync(process.env.RECORD, String(fs.statSync(process.env.DEST).ino));
fs.writeFileSync("report.json", JSON.stringify({ok:true, blender:{version:"4.3"}, file:"Mapa.glb",
	studs:{size:[1,1,1]}, collisions:0, spawns:0, zones:[{file:"Mapa.glb", name:"zone", meshes:[]}] }));
`, 0o755);
	const env = { LUNARC_BLENDER: file("stub"), DEST: file("new"), RECORD: file("record") };
	const run = cli(["model", "map", "input.blend", "-o", env.DEST, "--json"], { env });
	assert.equal(run.status, 1, run.stderr);
	assert.equal(JSON.parse(run.stdout).ok, false);
	assert.equal(fs.statSync(env.DEST).ino, Number(fs.readFileSync(env.RECORD, "utf8")));
	assert.deepEqual(fs.readdirSync(env.DEST), []);
	assert.ok(!fs.readdirSync(dir).some((name) => name.startsWith(".lunarc-map-")));
});

test("map catches procedural channels, extra UVs and several materials before writing any GLB", { skip }, (t) => {
	const { dir, file, ok, cli } = sandbox(t);
	const make = spawnSync(blender, ["-b", "--factory-startup", "--disable-autoexec", "--python-exit-code", "4",
		"--python", path.join(import.meta.dirname, "lunarc.fidelity.py"), "--", dir], { encoding: "utf8", ...options });
	assert.equal(make.status, 0, make.stderr + make.stdout);
	const args = (model, ...rest) => ["model", "map", model + ".blend", "--json", ...rest];
	for (const [model, why] of [
		["checker", /color/], ["partial", /rugosidad/], ["two", /materiales/], ["uv", /conjuntos UV/],
	]) {
		const result = cli(args(model, "-o", "must-not-exist"), options);
		assert.equal(result.status, 1, result.stdout + result.stderr);
		const data = JSON.parse(result.stdout);
		assert.equal(data.appearance.requiresBake, 1);
		assert.match(data.issues.find((issue) => issue.code === "MAP_BAKE_REQUIRED").message, why);
		assert.ok(!fs.existsSync(file("must-not-exist")));
	}
	for (const [model, required] of [["checker", ["color"]], ["two", ["color", "roughness", "metalness", "normal"]]]) {
		const original = fs.readFileSync(file(model + ".blend"));
		const compare = model === "checker" ? ["--compare"] : [];
		const data = JSON.parse(ok(args(model, "--bake", "256", "--strict", "-o", model, ...compare), compare.length ? renderOptions : options));
		assert.equal(data.appearance.baked, 1);
		assert.deepEqual(data.meshes[0].appearance.baked, required);
		assert.deepEqual(fs.readFileSync(file(model + ".blend")), original);
		const glb = fs.readFileSync(file(model, "Mapa.glb"));
		const doc = JSON.parse(glb.subarray(20, 20 + glb.readUInt32LE(12)));
		assert.equal(doc.materials.length, 1);
		assert.equal(doc.meshes[0].primitives.length, 1);
		assert.deepEqual(Object.keys(doc.meshes[0].primitives[0].attributes).filter((k) => k.startsWith("TEXCOORD_")), ["TEXCOORD_0"]);
		assert.ok(doc.images.every((image) => image.uri === undefined && Number.isInteger(image.bufferView)));
		assert.ok(doc.materials[0].pbrMetallicRoughness.baseColorTexture);
		if (compare.length) {
			assert.deepEqual(data.visual.map(({ view }) => view), ["iso", "reverse", "top"]);
			assert.ok(data.visual.every(({ detail }) => detail.size === 48 && detail.error > 0 && detail.error <= 1));
			ok(["model", "verify", model, "--max-color-error", "7", "--max-detail-error", "100"]);
			const tight = cli(["model", "verify", model, "--max-detail-error", "0", "--json"]);
			assert.equal(tight.status, 1);
			assert.equal(JSON.parse(tight.stdout).issues[0].code, "MAP_DETAIL_ERROR");
			assert.ok(data.visual.every(({ color, opacity, pixels }) => color < 0.07 && opacity < 0.01 && pixels > 50000));
			const html = fs.readFileSync(file(model, "Comparar.html"), "utf8");
			assert.ok(!html.includes(dir));
			const script = html.match(/<script>([\s\S]*?)<\/script>/)[1];
			assert.ok(html.includes("script-src 'sha256-" + createHash("sha256").update(script).digest("base64") + "'"));
			assert.equal((html.match(/iVBORw0KGgo/g) || []).length, 6);
			const frames = JSON.parse(html.match(/<script id="frames" type="application\/json">([\s\S]*?)<\/script>/)[1]);
			assert.equal(frames.length, 3);
			for (const frame of frames) {
				assertCleanRender(Buffer.from(frame.original, "base64"));
				assertCleanRender(Buffer.from(frame.returned, "base64"));
			}
			assert.match(html, /Añadir captura de Studio/);
			assert.match(html, /Encuadrar en Studio/);
			assert.ok(data.visual.every(({ studioCamera }) =>
				studioCamera.span > 0 && studioCamera.cframe.length === 12 && studioCamera.focus.length === 3));
			const lune = path.resolve(import.meta.dirname, "../target/lunarc/bin/lune");
			const camera = spawnSync(fs.existsSync(lune) ? lune : "lune",
				["run", path.join(import.meta.dirname, "lunarc.camera.luau"), file(model, "Comparar.html")],
				{ encoding: "utf8", ...options });
			assert.equal(camera.status, 0, camera.stderr + camera.stdout);
			ok(["model", "verify", model]);
		}
		if (model === "two") {
			assert.ok(doc.materials[0].pbrMetallicRoughness.metallicRoughnessTexture);
			assert.ok(doc.materials[0].normalTexture);
			const attributes = doc.meshes[0].primitives[0].attributes;
			assert.equal(doc.accessors[attributes.TANGENT].type, "VEC4");
			assert.equal(doc.accessors[attributes.TANGENT].count, doc.accessors[attributes.POSITION].count);
		} else {
			assert.equal(doc.meshes[0].primitives[0].attributes.TANGENT, undefined);
		}
	}
	for (const model of ["pbr", "alpha"]) {
		const data = JSON.parse(ok(args(model, "-o", model, "--strict", "--bake", "128"), options));
		assert.equal(data.appearance.requiresBake, 0);
		assert.equal(data.appearance.baked, 0);
		assert.equal(data.channels.textureChannels, model === "pbr" ? 4 : 2);
		assert.equal(data.channels.embeddedImages, model === "pbr" ? 3 : 1);
		assert.deepEqual(data.meshes[0].appearance.channels,
			model === "pbr" ? ["color", "metalness", "normal", "roughness"] : ["alpha", "color"]);
		assert.deepEqual(data.zones[0].meshes[0].textureChannels, data.meshes[0].appearance.channels);
		const lune = path.resolve(import.meta.dirname, "../target/lunarc/bin/lune");
		const run = spawnSync(fs.existsSync(lune) ? lune : "lune",
			["run", path.join(import.meta.dirname, "lunarc.map-materials.luau"), file(model)],
			{encoding:"utf8", ...options});
		assert.equal(run.status, 0, run.stderr + run.stdout);
		const count = data.channels.textureChannels;
		for (const ext of ["rbxm", "rbxmx"]) {
			for (const [name, errors] of [["correct",0], ["fault",1], ["color-only",count-1], ["missing",count]]) {
				const cmd = ["model","verify",model,"--json","--input",file(model, name+"."+ext)];
				if (errors) ok(cmd, options);
				const saved = cli([...cmd,"--check-textures"],options);
				assert.equal(saved.status, errors ? 1 : 0, saved.stdout + saved.stderr);
				assert.doesNotMatch(saved.stdout, /123456789/);
				const check = JSON.parse(saved.stdout);
				assert.equal(check.comparison.textureChecks,count);
				assert.equal(check.comparison.textureFailures,errors);
				const summary = cli(["context","--from","-"], {input:saved.stdout});
				assert.equal(summary.status,saved.status);
				assert.match(summary.stdout, new RegExp("diferencias de textura="+errors));
				if (name === "fault") {
					assert.equal(check.issues[0].code,model==="pbr"?"MAP_TEXTURE":"MAP_ALPHA");
					assert.equal(check.issues[0].channel,model==="pbr"?"normal":"alpha");
					assert.match(summary.stdout,model==="pbr"?/NormalMap/:/ColorMap y AlphaMode\.Transparency/);
				}
				if (name === "missing") {
					assert.deepEqual(check.issues.map(issue=>issue.channel).sort(),data.meshes[0].appearance.channels);
					assert.doesNotMatch(summary.stdout,/rbxassetid|123456789/);
				}
			}
		}
	}
	ok(args("tint", "--bake", "128", "--strict", "-o", "tint"), options);
	for (const model of ["linear", "shared-linear"]) {
		const original = fs.readFileSync(file(model + ".blend"));
		const data = JSON.parse(ok(args(model, "--strict", "-o", model), options));
		assert.deepEqual(fs.readFileSync(file(model + ".blend")), original);
		assert.equal(data.appearance.requiresBake, 0);
		assert.equal(data.appearance.srgbMeshes, 1);
		assert.equal(data.appearance.textureChannels, model === "linear" ? 1 : 5);
		assert.deepEqual(data.meshes[0].appearance.toSRGB, model === "linear" ? ["color"] : ["color", "emissive"]);
		assert.equal(data.reimport.geometry.uvCorners, 36);
		assert.ok(data.reimport.geometry.maxUVError < 0.000001);
	}
	const direct = JSON.parse(ok(["model", "check", "linear.blend", "--json"], options));
	assert.ok(direct.issues.some(i => i.code === "MATERIAL_PORTABILITY" && i.message.includes("sRGB")));
	const unstable = cli(args("random", "--dry-run"), options);
	assert.equal(unstable.status, 1);
	const issues = JSON.parse(unstable.stdout).issues;
	assert.ok(issues.some(issue => issue.code === "MAP_SHADER" && issue.message.includes("Random")));
	assert.ok(!issues.some(issue => issue.code === "MAP_BAKE_REQUIRED"));
	const channels = spawnSync(blender, ["-b", "--factory-startup", "--disable-autoexec", "--python-exit-code", "4",
		"--python", path.join(import.meta.dirname, "lunarc.channels.py"), "--",
		path.resolve(import.meta.dirname, "../crates/lunarc/templates/model"), dir], { encoding: "utf8", ...options });
	assert.equal(channels.status, 0, channels.stderr + channels.stdout);
});

test("the calibration template keeps its scale, compass, cutouts and PBR samples after import", { skip }, (t) => {
	const { file, ok } = sandbox(t);
	const input = "Patrón de prueba.blend";
	const created = JSON.parse(ok(["model", "new", input, "--template", "calibration", "--json"], options));
	assert.equal(created.template, "calibration");
	assert.deepEqual(created.issues, []);
	assert.equal(created.meshCount, 13);
	const before = fs.readFileSync(file(input));
	const data = JSON.parse(ok(["model", "map", input, "-o", "Referencia", "--strict", "--json"], options));
	assert.equal(data.appearance.requiresBake, 0);
	assert.equal(data.channels.embeddedImages, 4);
	assert.equal(data.channels.textureChannels, 6);
	const rounded = v => v.map(n => Number(n.toFixed(4)));
	assert.deepEqual(rounded(data.studs.size), [8, 2, 4]);
	assert.deepEqual(rounded(data.studs.center), [0, 1, 0]);
	const byName = name => data.zones[0].meshes.find(piece => piece.name === name);
	assert.deepEqual(rounded(byName("02 Cubo").size), [1, 1, 1]);
	assert.deepEqual(rounded(byName("09 Poste izquierdo").center), [-3, 1.25, -1]);
	assert.deepEqual(rounded(byName("10 Poste derecho").center), [3, 1.25, -1]);
	assert.deepEqual(byName("04 Brújula").textureChannels, ["color"]);
	assert.deepEqual(byName("05 Rejilla").textureChannels, ["alpha", "color"]);
	assert.deepEqual(byName("06 Relieve").textureChannels, ["metalness", "normal", "roughness"]);
	assert.equal(data.reimport.geometry.corners, data.triangles * 3);
	for (const glb of [file("Referencia", "Mapa.glb"), path.resolve(import.meta.dirname, "../docs/assets/calibracion.glb")]) {
		const result = spawnSync(blender, ["-b", "--factory-startup", "--disable-autoexec", "--python-exit-code", "4",
			"--python", path.join(import.meta.dirname, "lunarc.calibration.py"), "--", glb], { encoding: "utf8", ...options });
		assert.equal(result.status, 0, result.stderr + result.stdout);
		assert.match(result.stdout, /Calibration verified/);
	}
	ok(["model", "verify", "Referencia"]);
	assert.deepEqual(fs.readFileSync(file(input)), before);

	const variant = ok(["model", "new", "Esmalte.blend", "--template", "calibration", "--palette", "dusk", "--textured"], options);
	assert.match(variant, /6 studs entre postes/);
	const baked = JSON.parse(ok(["model", "map", "Esmalte.blend", "-o", "Esmalte", "--strict", "--bake", "256", "--json"], options));
	assert.equal(baked.appearance.baked, 1);
	assert.equal(baked.appearance.textureChannels, 9);
	assert.deepEqual(baked.meshes.filter(m => m.appearance.baked).map(m => m.name), ["01 Base"]);
});

test("a textured workshop prop is editable and feeds the map, viewer and material recovery workflow", { skip }, (t) => {
	const {file, ok, cli, read} = sandbox(t);
	const created = JSON.parse(ok(["model", "new", "wood.blend", "--template", "crate", "--textured", "--json"], options));
	assert.equal(created.proceduralMeshes, 1);
	const original = fs.readFileSync(file("wood.blend"));
	const check = cli(["model", "export", "wood.blend", "--strict", "-o", "preview.glb", "--json"], options);
	assert.equal(check.status, 1);
	assert.match(check.stdout, /MATERIAL_PORTABILITY/);
	assert.ok(!fs.existsSync(file("preview.glb")));
	const args = ["model", "map", "wood.blend", "--json"];
	assert.match(cli([...args, "--dry-run"], options).stdout, /MAP_BAKE_REQUIRED/);
	const result = JSON.parse(ok([...args, "-o", "Wood", "--strict", "--bake", "256"], options));
	assert.equal(result.appearance.baked, 1);
	assert.equal(result.appearance.textureChannels, 3);
	const piece = result.zones[0].meshes.find(m => m.textureChannels.length);
	assert.deepEqual(piece.textureChannels, ["color", "normal", "roughness"]);
	const glb = fs.readFileSync(file("Wood", "Mapa.glb"));
	const model = JSON.parse(glb.subarray(20, 20 + glb.readUInt32LE(12)));
	assert.ok(model.meshes.length > 1);
	for (const {primitives: [p]} of model.meshes) {
		assert.equal("TANGENT" in p.attributes, !!model.materials[p.material]?.normalTexture);
	}
	const digest = ok(["context", "--from", "Wood/map.json", "--focus", piece.id]);
	assert.match(digest, /texturas=color, normal, roughness/);
	assert.match(read("Wood/Vista.html"), /Materiales para Studio/);
	ok(["model", "verify", "Wood"]);
	assert.deepEqual(fs.readFileSync(file("wood.blend")), original);
});

test("map detects shape changes at constant counts and preserves smooth normals with mirrored or skewed scale", { skip }, (t) => {
	const { dir, ok, file, cli } = sandbox(t);
	const fixture = (script, arg) => {
		const run = spawnSync(blender, ["-b", "--factory-startup", "--disable-autoexec", "--python-exit-code", "4",
			"--python", path.join(import.meta.dirname, script), "--", arg], { encoding: "utf8", ...options });
		assert.equal(run.status, 0, run.stderr + run.stdout);
	};
	fixture("lunarc.geometry.py", path.resolve(import.meta.dirname, "../crates/lunarc/templates/model"));
	fixture("lunarc.inputs.py", path.resolve(import.meta.dirname, "../crates/lunarc/templates/model"));
	fixture("lunarc.fidelity.py", dir);
	const optional = (name, ...extra) => ["model", "map", name + ".blend", "--json", "-o", name, ...extra];
	assert.match(cli(["model", "map", "curve.blend", "--dry-run", "--json"], options).stdout, /convert-curves/);
	assert.match(cli(optional("instances"), options).stdout, /realize-instances/);
	assert.ok(!fs.existsSync(file("instances")));
	const scene = fs.readFileSync(file("instances.blend"));
	const forest = JSON.parse(ok(optional("instances", "--realize-instances", "--strict"), options));
	assert.equal(forest.realizedInstances, 8);
	assert.equal(forest.triangles, 108);
	assert.equal(forest.reimport.geometry.corners, 324);
	assert.deepEqual(fs.readFileSync(file("instances.blend")), scene);
	assert.match(cli(optional("levels", "--strict"), options).stdout, /MAP_VIEWPORT/);
	assert.ok(!fs.existsSync(file("levels")));
	assert.match(cli(optional("nouv", "--bake", "256"), options).stdout, /MAP_SHADER/);
	assert.ok(!fs.existsSync(file("nouv")));
	assert.match(cli(optional("cutout", "--compare-mesh", "otra"), options).stdout, /única malla/);
	const mask = JSON.parse(ok(optional("cutout", "--bake", "256", "--compare-mesh", "Azulejo", "--zones-only"), renderOptions));
	assert.deepEqual(mask.visualFocus, { id: "Z001_0001", name: "Azulejo" });
	const narrow = JSON.parse(ok(["model", "verify", "cutout", "--max-opacity-error", "9", "--json"]));
	assert.equal(narrow.visualCheck.mesh, mask.visualFocus.id);
	assert.equal(mask.appearance.corners, mask.triangles * 3);
	assert.equal(mask.appearance.textureChannels, 2);
	assert.equal(mask.visual.length, 3);
	assert.ok(mask.visual.every((v) => v.color < 0.08 && v.opacity < 0.09), JSON.stringify(mask.visual));
	ok(["model", "verify", "cutout"]);
	const summary = ok(["context", "--from", "cutout/map.json"]);
	assert.match(summary, /comparación=Z001_0001 · Azulejo/);
	assert.match(summary, /horneadas=1\/1/);
	assert.match(summary, /canales de textura=2/);
	assert.match(summary, /iso · diferencia color=\d+\.\d\d% opacidad=/);
	for (const [asset, count] of [["curve", 1], ["text", 2]]) {
		const result = JSON.parse(ok(optional(asset, "--convert-curves"), options));
		assert.equal(result.convertedCurves, count);
		assert.equal(result.realizedInstances, 0);
		assert.equal(result.meshCount, count);
		assert.equal(result.reimport.geometry.corners, result.triangles * 3);
	}
	for (const model of ["warp", "mirrored"]) {
		const data = JSON.parse(ok(["model", "map", model + ".blend", "--json", "-o", model], options));
		const geometry = data.reimport.geometry;
		assert.equal(geometry.corners, data.triangles * 3);
		assert.equal(geometry.uvCorners, geometry.corners);
		assert.ok(geometry.maxPositionErrorMeters < 0.00001, model);
		assert.ok(geometry.maxNormalAngle < 0.1, model);
		assert.ok(geometry.maxUVError < 0.00001, model);
	}
});
