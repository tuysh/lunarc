import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

const sha = (input) => createHash("sha256").update(input).digest("hex");

function delivery(t) {
	const project = sandbox(t);
	const { cli, file, ok, read, write } = project;
	const data = {
		schemaVersion: 1, action: "map", ok: true, dryRun: false, zonesOnly: true, viewer: false,
		file: null, meshCount: 2, triangles: 24, spawns: 0, collisions: 0,
		zones: ["Z001", "Z002"].map((id) => ({
			id, name: "Zona " + id, file: "zonas/" + id + ".glb", meshCount: 1, triangles: 12, markers: [],
			meshes: [{ id: id + "_0001", center: [1, 2, 3], size: [4, 5, 6], triangles: 12 }],
		})),
		artifacts: ["Maqueta.rbxlx", "Comprobar.luau", "IMPORTAR.md", "zonas/Z001.glb", "zonas/Z002.glb"].map((path) => {
			// Integrity checks treat every artifact as opaque bytes. Never run or open them as programs.
			const input = path === "Comprobar.luau" ? "error('this script must never run')" : "datos " + path;
			write("Costa/" + path, input);
			return { path, bytes: Buffer.byteLength(input), sha256: sha(input) };
		}),
	};
	const save = (manifest) => write("Costa/map.json", JSON.stringify(manifest));
	save(data);
	const args = ["model", "verify", "Costa"];
	const env = { LUNARC_BLENDER: file("missing blender") };
	const bad = (...flags) => {
		const result = cli([...args, ...flags, "--json"], { env });
		assert.equal(result.status, 1, result.stderr + result.stdout);
		const report = JSON.parse(result.stdout);
		assert.equal(report.ok, false);
		return report;
	};
	return { args, bad, data, env, file, ok, read, save, write, cli };
}

test("model verify pins the portable inventory and detects missing, truncated and altered files in one pass", (t) => {
	const { args, bad, data, env, file, ok, read, write, cli } = delivery(t);
	assert.match(ok(["help", "model", "verify"]), /--sha256/);
	const original = read("Costa/map.json");
	const hash = sha(original);
	const result = JSON.parse(ok([...args, "--json", "--sha256", hash.toUpperCase()], { env }));
	assert.equal(result.manifestSha256, hash);
	assert.equal(result.verifiedFiles, data.artifacts.length);
	assert.equal(result.ok, true);
	assert.match(ok(args, { env }), /5\/5 archivos verificados/);
	assert.match(ok(["context", "--from", "-"], { input: JSON.stringify(result) }), /archivos=5\/5/);
	assert.match(bad("--sha256", "f".repeat(64)).error, /SHA-256/);
	fs.unlinkSync(file("Costa/zonas/Z002.glb"));
	write("Costa/zonas/Z001.glb", "datos zonas/Z002.glb");
	write("Costa/IMPORTAR.md", "x");
	const failed = bad();
	assert.equal(failed.verifiedFiles, 2);
	assert.deepEqual(failed.issues.map(({ code }) => code), ["MAP_BYTES", "MAP_SHA256", "MAP_FILE"]);
	const context = cli(["context", "--from", "-"], { input: JSON.stringify(failed) });
	assert.equal(context.status, 1);
	assert.match(context.stdout, /MAP_SHA256 · zonas\/Z001.glb/);
	assert.doesNotMatch(context.stdout, /huella|[a-f0-9]{64}/);
	assert.equal(read("Costa/map.json"), original);
});

test("model verify refuses untrusted paths, partial maps, duplicate IDs, inconsistent totals and extra inventory entries", (t) => {
	const { data, bad, save, file, write } = delivery(t);
	write("secret", "private");
	for (const change of [
		(d) => d.schemaVersion++,
		(d) => d.ok = false,
		(d) => d.dryRun = true,
		(d) => d.meshCount++,
		(d) => d.spawns++,
		(d) => d.zones[0].triangles++,
		(d) => d.zones[0].meshes[0].id = d.zones[1].meshes[0].id,
		(d) => d.zones[0].meshes[0].size[0] = -2,
		(d) => d.zones[0].meshes[0].textureChannels = ["color","color"],
		(d) => d.zones[0].meshes[0].textureChannels = ["normal","alpha"],
		(d) => d.zones[0].meshes[0].textureChannels = ["private"],
		(d) => d.zones[1].id = "Z001",
		(d) => d.zones[0].file = "../../secret",
		(d) => d.artifacts.pop(),
		(d) => d.artifacts.push(d.artifacts[0]),
		(d) => d.artifacts[0].path = "../secret",
		(d) => d.artifacts[0].path = file("secret"),
		(d) => d.artifacts[0].sha256 = "x".repeat(64),
		(d) => d.artifacts.push({ path: "../secret", bytes: 7, sha256: sha("private") }),
	]) {
		const copy = structuredClone(data);
		change(copy);
		save(copy);
		const error = bad().error;
		assert.match(error, /map.json/);
		assert.doesNotMatch(error, /secret|private/);
	}
	write("Costa/map.json", "{");
	assert.match(bad().error, /map.json/);
	fs.truncateSync(file("Costa/map.json"), 32 * 1024 * 1024 + 1);
	assert.match(bad().error, /32 MiB/);
});

test("model verify avoids following symbolic links and does not wait on a named pipe", (t) => {
	const { args, file, cli, bad } = delivery(t);
	fs.symlinkSync("Costa", file("alias"));
	assert.equal(cli([...args.slice(0, 2), "alias/"]).status, 1);
	for (const name of ["zonas", "Maqueta.rbxlx"]) {
		fs.renameSync(file("Costa", name), file(name));
		fs.symlinkSync(file(name), file("Costa", name));
	}
	assert.equal(spawnSync("mkfifo", [file("fifo")]).status, 0);
	fs.renameSync(file("fifo"), file("Costa/IMPORTAR.md"));
	const report = bad();
	assert.equal(report.verifiedFiles, 1);
	assert.ok(report.issues.every(({ code }) => code === "MAP_FILE"));
	fs.renameSync(file("Costa/map.json"), file("data.json"));
	fs.symlinkSync(file("data.json"), file("Costa/map.json"));
	assert.match(bad().error, /map.json/);
});

test("model verify validates the requested scope and input type even before Lune is started", (t) => {
	const { bad, write, file, args, cli } = delivery(t);
	assert.match(bad("--check-textures").error, /--input/);
	assert.match(bad("--input", "old.rbxl", "--check-textures").error, /canales por malla/);
	for (const flag of ["--scope", "--zone", "--root"]) {
		assert.match(bad(flag, flag === "--scope" ? "markers" : "Z001").error, /--input/);
	}
	assert.notEqual(cli([...args, "--scope", "invalid"]).status, 0);
	assert.match(bad("--input", "model.glb").error, /rbxl/);
	const copy = ["--input", "copy.rbxlx"];
	assert.match(bad(...copy, "--zone", "Z003").error, /Zona/);
	assert.match(bad(...copy, "--scope", "markers").error, /piezas/);
	assert.match(bad(...copy, "--root", " ").error, /nombre/);
	write("copy.rbxlx", "");
	assert.match(bad(...copy).error, /contenido/);
	fs.truncateSync(file("copy.rbxlx"), 512 * 1024 * 1024 + 1);
	assert.match(bad(...copy).error, /512 MiB/);
	fs.symlinkSync(file("copy.rbxlx"), file("link.rbxl"));
	assert.match(bad("--input", "link.rbxl").error, /enlaces/);
	write("copy.rbxlx", "private error text");
	assert.doesNotMatch(bad(...copy).error, /private/);
	write("Costa/Maqueta.rbxlx", "truncated");
	assert.equal(bad("--input", "missing.rbxl").issues[0].code, "MAP_BYTES");
});

test("visual limits check each camera and the worst local detail without launching Blender or Lune", (t) => {
	const { data, args, bad, save, ok, env, read, write, cli } = delivery(t);
	assert.match(bad("--max-color-error", "2").error, /--compare/);
	const original = "inert browser file";
	write("Costa/Comparar.html", original);
	data.artifacts.push({ path: "Comparar.html", bytes: original.length, sha256: sha(original) });
	data.visual = ["iso", "reverse", "top"].map((view, i) => ({
		view, pixels: 123456, color: [0.01, 0.02, 0.002][i], opacity: i === 0 ? 0.005 : 0,
		detail: { x: 8, y: 592, size: 48, error: [0.025, 0.024, 0.08][i] },
	}));
	data.visualFocus = { id: "Z002_0001", name: "PRIVATE" };
	save(data);
	const inventory = read("Costa/map.json");
	const verify = (...limits) => JSON.parse(ok([...args, ...limits, "--json"], { env }));
	assert.equal(verify().visualCheck, undefined);
	const flags = ["--max-color-error", "2", "--max-opacity-error", "0.5", "--max-detail-error", "8"];
	const result = verify(...flags);
	assert.equal(result.ok, true);
	assert.equal(result.visualCheck.mesh, "Z002_0001");
	assert.equal(result.visualCheck.failures, 0);
	assert.deepEqual(result.visualCheck.results.map((r) => [r.view, r.percent]), [["reverse", 2], ["iso", 0.5], ["top", 8]]);
	assert.match(ok([...args, ...flags]), /Máximo de detalle · top/);
	const failed = bad("--max-color-error", "1.5", "--max-opacity-error", "0", "--max-detail-error", "4");
	assert.equal(failed.visualCheck.failures, 3);
	assert.equal(failed.verifiedFiles, 6);
	assert.deepEqual(failed.issues.map(i => i.code), ["MAP_COLOR_ERROR", "MAP_OPACITY_ERROR", "MAP_DETAIL_ERROR"]);
	const context = cli(["context", "--from", "-"], { input: JSON.stringify(failed) });
	assert.equal(context.status, 1, context.stdout + context.stderr);
	assert.match(context.stdout, /incidencias=3/);
	assert.match(context.stdout, /detalle=8.000% \(top\)/);
	assert.doesNotMatch(context.stdout, /PRIVATE/);
	assert.match(bad("--max-opacity-error", "100.01").error, /porcentaje/);
	assert.match(bad("--max-detail-error", "NaN").error, /porcentaje/);
	assert.equal(read("Costa/map.json"), inventory);
	assert.equal(read("Costa/Comparar.html"), original);
	for (const change of [
		(d) => d.visual[1].view = "iso",
		(d) => d.visual.pop(),
		(d) => d.visual[0].color = -0.01,
		(d) => d.visual[0].opacity = 1.1,
		(d) => d.visual[1].detail.error = 1.001,
		(d) => d.visual[2].detail.y++,
		(d) => d.visual[1].detail.size = 0,
		(d) => d.visual[2].pixels = 0,
		(d) => d.visual[0].pixels = 640 * 640 + 1,
		(d) => d.visualFocus.id = "Z002_9999",
	]) {
		const altered = structuredClone(data);
		change(altered);
		save(altered);
		assert.match(bad(...flags).error, /map.json/);
	}
	for (const frame of data.visual) delete frame.detail;
	save(data);
	assert.ok(verify("--max-color-error", "2").ok);
	assert.match(bad("--max-detail-error", "3").error, /detalle/);
	data.visual[0] = { view: "iso", pixels: 0, color: null, opacity: null };
	save(data);
	assert.ok(verify().ok);
	const missing = bad("--max-color-error", "100");
	assert.equal(missing.issues[0].code, "MAP_EMPTY_VIEW");
	assert.equal(missing.visualCheck.failures, 1);
	write("Costa/Comparar.html", "lost");
	const corrupt = bad("--max-color-error", "2");
	assert.equal(corrupt.visualCheck, undefined);
	assert.equal(corrupt.issues[0].code, "MAP_BYTES");
});
