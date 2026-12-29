import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { sandbox } from "./lunarc.fixture.js";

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
