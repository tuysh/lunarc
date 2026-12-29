import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";

import { cloud } from "./lunarc.cloud.fixture.js";
import { launcher } from "./lunarc.fixture.js";

const png = fs.readFileSync(new URL("../docs/assets/calibracion.png", import.meta.url));
const glb = fs.readFileSync(new URL("../docs/assets/calibracion.glb", import.meta.url));
const wav = Buffer.alloc(48);
wav.write("RIFF"); wav.writeUInt32LE(40, 4); wav.write("WAVEfmt ", 8);
wav.writeUInt32LE(16, 16); wav.writeUInt16LE(1, 20); wav.writeUInt16LE(1, 22);
wav.writeUInt32LE(44100, 24); wav.writeUInt32LE(88200, 28);
wav.writeUInt16LE(2, 32); wav.writeUInt16LE(16, 34); wav.write("data", 36); wav.writeUInt32LE(4, 40);

const cmd = ["assets", "Juego"];
const moduleFile = "Juego/src/shared/Assets.luau";
const inventory = "Juego/lunarc.assets.lock.json";
const settings = "Juego/lunarc.toml";
const offline = { env: { ROBLOX_API_KEY: "" } };
const apply = (plan, args = cmd) => [...args, "--apply", "--confirm", plan.confirmation];
const created = (id, assetType, op = "op-" + id) => ({
	data: { path: "operations/" + op, done: true, response: { assetId: id, assetType } },
});

function game(t, language = "luau") {
	const api = cloud(t);
	api.ok(["new", "Juego", "--language", language, "--yes", ...(language === "typescript" ? ["--install"] : [])],
		{ timeout: 120000 });
	const config = api.read(settings) + '\n[assets]\nowner = "group:777"\n';
	api.write(settings, config);
	return { ...api, config };
}

test("assets deduplicates by content, produces a typed Luau module and reuses renamed assets offline", t => {
	const { file, write, read, check, simulate, requests, ok, dir } = game(t);
	write('Juego/assets/texturas/Faro "A".png', png);
	write("Juego/assets/árbol/copia.PNG", png);
	write("Juego/assets/Mundo.glb", glb);
	write("Juego/assets/sonido.wav", wav);
	write("Juego/assets/README.md", "apuntes privados");
	write("Juego/assets/.reservado/otro.png", "private");
	const plan = check(cmd, 0, offline);
	assert.equal(plan.kind, "assets");
	assert.equal(plan.state, "planned");
	assert.equal(plan.owner, "group:777");
	assert.equal(plan.module.path, "src/shared/Assets.luau");
	assert.deepEqual(plan.ignored, ["README.md"]);
	assert.deepEqual(plan.summary, { files: 4, unique: 3, uploads: 3, cached: 0, pending: 0, blocked: 0 });
	assert.deepEqual(plan.items.find(g => g.kind === "Image").paths, ['texturas/Faro "A".png', "árbol/copia.PNG"]);
	assert.equal(check([...cmd, "--check"], 1).ok, false);
	assert.equal(check([...cmd, "--dry-run"]).confirmation, plan.confirmation);
	assert.ok(!fs.existsSync(file(inventory)) && !fs.existsSync(file(moduleFile)));
	assert.equal(check([...apply(plan), "--max-uploads", "2"], 2).state, "invalid");
	assert.equal(check(apply(plan), 2, offline).uploadAttempted, false);
	assert.deepEqual(requests(), []);
	const ids = { Image: "9007199254740993", Model: "70", Audio: "8" };
	simulate(...plan.items.map(g => created(ids[g.kind], g.kind)));
	const finished = check(apply(plan));
	assert.equal(finished.state, "synced");
	assert(finished.module.current);
	const calls = requests();
	assert.equal(calls.length, 3);
	for (const [i, call] of calls.entries()) {
		assert.equal(call.method, "POST");
		assert.equal(call.url, "https://apis.roblox.com/assets/v1/assets");
		assert.equal(call.sha256, plan.items[i].sha256);
		assert.deepEqual(call.metadata.creationContext, { creator: { groupId: "777" } });
		assert.equal(call.metadata.assetType, plan.items[i].kind);
		assert.equal(call.mime, { Image: "image/png", Audio: "audio/wav", Model: "model/gltf-binary" }[call.metadata.assetType]);
		assert(!fs.existsSync(call.temp));
	}
	const lock = read(inventory);
	assert.equal(JSON.parse(lock).owner, "group:777");
	assert(!lock.includes(dir));
	const module = read(moduleFile);
	assert.equal(module.split("rbxassetid://9007199254740993").length, 3);
	assert.match(module, /export type AssetPath/);
	const current = check([...cmd, "--check"], 0, offline);
	assert.equal(current.state, "current");
	assert.deepEqual(current.items, []);
	assert.equal(check([...cmd, "--all"]).items.length, 3);
	assert.equal(check(apply(current), 0, offline).state, "current");
	assert.equal(read(inventory), lock);
	assert.equal(read(moduleFile), module);
	assert.equal(check(apply(plan), 2).state, "invalid");
	assert.equal(requests().length, 3);
	fs.renameSync(file("Juego/assets/árbol/copia.PNG"), file("Juego/assets/Cielo.png"));
	fs.unlinkSync(file("Juego/assets/sonido.wav"));
	const moved = check(cmd, 0, offline);
	assert.equal(moved.summary.uploads, 0);
	assert.equal(moved.state, "planned");
	assert.equal(check([...apply(moved), "--max-uploads", "0"], 0, offline).state, "synced");
	assert.match(read(moduleFile), /Cielo\.png/);
	assert.doesNotMatch(read(moduleFile), /sonido|copia/);
	write("Juego/assets/otro.wav", wav);
	check(apply(check(cmd)), 0, offline);
	assert.match(read(moduleFile), /otro\.wav.*rbxassetid:\/\/8/);
	assert.equal(requests().length, 3);
	const base = path.resolve(path.dirname(launcher), "target/lunarc/bin");
	write("valid.luau", '--!strict\nlocal ids = require("./Juego/src/shared/Assets")\n' +
		'local function fetch(name: ids.AssetPath): string return ids[name] end\nprint(fetch("Cielo.png"))\n');
	write("typo.luau", '--!strict\nlocal ids = require("./Juego/src/shared/Assets")\nprint(ids["Celo.png"])\n');
	const run = (bin, ...args) => spawnSync(path.join(base, bin), args, { cwd: dir, encoding: "utf8" });
	const good = run("luau-lsp", "analyze", "--platform", "standard", "valid.luau", moduleFile);
	assert.equal(good.status, 0, good.stderr + good.stdout);
	const bad = run("luau-lsp", "analyze", "--platform", "standard", "typo.luau");
	assert.notEqual(bad.status, 0);
	assert.match(bad.stderr + bad.stdout, /Celo\.png/);
	assert.equal(run("lune", "run", "valid.luau").stdout.trim(), "rbxassetid://9007199254740993");
	ok(["build", "Juego"]);
});

test("assets persists pending receipts across failures, queries them by GET, and never publishes a partial module", t => {
	const { write, file, check, simulate, requests, read } = game(t);
	write("Juego/assets/Sol.png", png);
	simulate(created("1001", "Image"));
	check(apply(check(cmd)));
	const current = read(moduleFile);
	write("Juego/assets/Mar.glb", glb);
	const plan = check(cmd);
	assert.deepEqual(plan.items.map(g => g.kind), ["Model"]);
	const pending = { data: { path: "operations/op-X" } };
	simulate(pending, { exit: 28 });
	const result = check([...apply(plan), "--wait", "4"], 1);
	assert.equal(result.results[0].operation, "op-X");
	assert.equal(result.state, "unconfirmed");
	assert.equal(read(moduleFile), current);
	const next = check(cmd);
	assert.equal(next.summary.pending, 1);
	assert.equal(next.summary.uploads, 0);
	assert.equal(next.items[0].operation, "op-X");
	assert.equal(check([...cmd, "--resolve", next.items[0].sha256 + "=retry"], 2).state, "invalid");
	simulate(pending, created("2002", "Model", "op-X"));
	assert.equal(check(apply(next)).state, "pending");
	assert.equal(read(moduleFile), current);
	assert.equal(check([...apply(next), "--max-uploads", "0"]).state, "synced");
	assert.match(read(moduleFile), /Mar\.glb.*rbxassetid:\/\/2002/);
	assert.deepEqual(requests().map(c => c.method), ["POST", "POST", "GET", "GET", "GET"]);
	assert.equal(requests().at(-1).url, "https://apis.roblox.com/assets/v1/operations/op-X");
	fs.unlinkSync(file(moduleFile));
	assert.equal(check(apply(check(cmd)), 0, offline).state, "synced");
	assert.equal(requests().length, 5);
});

test("a lost POST response blocks retries until an explicit local reconciliation is reviewed", t => {
	const { file, write, check, simulate, requests, read } = game(t);
	write("Juego/assets/Plano.glb", glb);
	const plan = check(cmd);
	simulate({ exit: 28 });
	assert.equal(check(apply(plan), 1).state, "unconfirmed");
	assert(!fs.existsSync(file(moduleFile)));
	assert.equal(check(cmd, 1).state, "blocked");
	assert.equal(check(apply(plan), 1).state, "blocked");
	assert.equal(requests().length, 1);
	const prefix = [...cmd, "--resolve"];
	const digest = plan.items[0].sha256;
	const resolve = [...prefix, digest + "=98989"];
	const review = check(resolve, 0, offline);
	assert.equal(check(apply(review, [...prefix, digest + "=retry"]), 2).state, "invalid");
	assert.equal(check(apply(review, resolve), 0, offline).state, "resolved");
	assert.equal(check(resolve, 2).state, "invalid");
	assert.equal(check(apply(check(cmd)), 0, offline).state, "synced");
	assert.match(read(moduleFile), /rbxassetid:\/\/98989/);
	assert.equal(requests().length, 1);
	write("Juego/assets/otra.wav", wav);
	simulate({ status: 503, body: "error" });
	const second = check(cmd);
	check(apply(second), 1);
	const reset = [...prefix, second.items[0].sha256 + "=retry"];
	check(apply(check(reset), reset), 0, offline);
	assert.equal(check(cmd).summary.uploads, 1);
	assert.equal(requests().length, 2);
});

test("assets generates TypeScript compatible with Sloptor, with asset path type checking", {
	skip: process.env.LUNARC_E2E !== "1" && "enable LUNARC_E2E to install TypeScript dependencies",
}, t => {
	const { write, read, check, simulate, requests, config, ok, cli } = game(t, "typescript");
	write(settings, config.replace("group:777", "user:888") + 'directory = "media"\n');
	write("Juego/media/Faro.png", png);
	const plan = check(cmd);
	assert.equal(plan.module.path, "src/shared/Assets.ts");
	assert.equal(plan.directory, "media");
	simulate(created("1001", "Image"));
	check(apply(plan));
	assert.deepEqual(requests()[0].metadata.creationContext, { creator: { userId: "888" } });
	assert.match(read("Juego/src/shared/Assets.ts"), /"Faro.png": "rbxassetid:\/\/1001"/);
	const code = 'import { Assets, type AssetPath } from "./Assets";\n' +
		'export function texture(key: AssetPath): string { return Assets[key]; }\n' +
		'export const example = texture("Faro.png");\n';
	write("Juego/src/shared/useAssets.ts", code);
	ok(["check", "Juego"], { timeout: 60000 });
	ok(["build", "Juego"], { timeout: 60000 });
	write("Juego/src/shared/useAssets.ts", code.replace("Faro.png", "Fora.png"));
	const typo = cli(["check", "Juego"], { timeout: 60000 });
	assert.notEqual(typo.status, 0);
	assert.match(typo.stderr + typo.stdout, /Fora\.png/);
	assert.equal(requests().length, 1);
});

test("asset review catches stale plans, bad headers, external GLB data, links and unsafe module destinations before any POST", t => {
	const { file, write, config, read, check, requests } = game(t);
	const root = "Juego/assets/";
	const image = root + "Foto.png";
	write(image, png);
	const plan = check(cmd);
	const invalid = (args = cmd) => {
		const report = check(args, 2);
		assert.equal(report.uploadAttempted, false);
		assert.equal(report.state, "invalid");
	};
	for (const text of [
		config.split("[assets]")[0], config.replace("777", "0"), config.replace("777", "77a"),
		config + 'key = "private"\n', config + 'directory = "../otra"\n',
		config + 'module = "Arbitrary.luau"\n', config + 'module = "src/shared/Main.server.luau"\n',
		config + 'module = "src/shared/Assets.ts"\n', config + 'module = "src/shared/init.luau"\n',
		config + 'module = "src/../../Out.luau"\n',
	]) {
		write(settings, text);
		invalid();
	}
	write(settings, config.replace("777", "778"));
	invalid(apply(plan));
	write(settings, config);
	write(root + "extra.wav", wav);
	invalid(apply(plan));
	fs.unlinkSync(file(root + "extra.wav"));
	for (const [name, data] of [
		[image, Buffer.from("not an image")],
		[image, Buffer.from(png).fill(255, 16, 20)],
		[root + "fake.jpg", png], [root + "invalid.wav", png], [root + "fake.fbx", wav],
		[root + "invalid.glb", glb.subarray(0, 128)], [root + "a\nb.png", png],
	]) {
		write(name, data);
		invalid();
		fs.unlinkSync(file(name));
		if (name === image) write(image, png);
	}
	const json = Buffer.from(JSON.stringify({ asset: { version: "2.0" }, meshes: [{}],
		images: [{ uri: "../need.png" }] }) + "  ");
	const external = Buffer.concat([glb.subarray(0, 20), json]);
	external.writeUInt32LE(external.length, 8);
	external.writeUInt32LE(json.length, 12);
	write(root + "external.glb", external);
	invalid();
	fs.unlinkSync(file(root + "external.glb"));
	fs.truncateSync(file(image), 20000001);
	invalid();
	write(image, png);
	write("outside", "preserve");
	for (const name of [inventory, moduleFile, root + "link", root + "alias.png"]) {
		fs.symlinkSync(file("outside"), file(name));
		invalid();
		fs.unlinkSync(file(name));
	}
	assert.equal(spawnSync("mkfifo", [file(moduleFile)]).status, 0);
	invalid();
	fs.unlinkSync(file(moduleFile));
	fs.symlinkSync(file("Juego/src/shared"), file("Juego/src/linked"));
	write(settings, config + 'module = "src/linked/Chosen.luau"\n');
	invalid();
	write(settings, config);
	write(moduleFile, "-- hand written\n");
	invalid();
	assert.equal(read(moduleFile), "-- hand written\n");
	assert.equal(read("outside"), "preserve");
	assert.deepEqual(requests(), []);
	assert(!fs.existsSync(file(inventory)));
});

test("assets guards the original module, detects edits in flight and checks owner, lock and response", t => {
	const { write, file, read, check, simulate, requests, config } = game(t);
	const name = "Juego/assets/Faro.png";
	write(name, png);
	const plan = check(cmd);
	simulate({ ...created("999", "Image"), replace: file(name) });
	const result = check(apply(plan), 1);
	assert.equal(result.state, "interrupted");
	assert.equal(requests()[0].sha256, plan.items[0].sha256);
	assert.equal(result.results[0].assetId, "999");
	assert(!fs.existsSync(file(moduleFile)));
	write(name, png);
	assert.equal(check(apply(check(cmd)), 0, offline).state, "synced");
	const actual = read(moduleFile);
	const lock = read(inventory);
	write(settings, config.replace("group:777", "user:777"));
	assert.match(check(cmd, 2).error, /propietario/);
	write(settings, config);
	write(moduleFile, actual + "-- local edits");
	assert.match(check(cmd, 2).error, /conserva/);
	assert.equal(read(moduleFile), actual + "-- local edits");
	write(moduleFile, actual);
	for (const tampered of [lock.replace('"999"', '"1;bad"'), lock.replace('"Image"', '"Model"'),
		lock.replace(plan.items[0].sha256, "bad"), '{"bad":']) {
		write(inventory, tampered);
		assert.equal(check(cmd, 2).state, "invalid");
	}
	write(inventory, lock);
	write("Juego/assets/Sonido.wav", wav);
	const receipt = (assetType, creator) => ({ data: { path: "operations/new", done: true,
		response: { path: "assets/51", assetType, creationContext: { creator } } } });
	simulate(receipt("Audio", { userId: "777" }), receipt("Image", { groupId: "777" }),
		receipt("Audio", { groupId: "777", userId: "777" }), receipt("Audio", { groupId: 777 }));
	for (const expected of ["mismatch", "mismatch", "invalidReceipt"]) {
		const stopped = check(apply(check(cmd)), 1);
		assert.equal(stopped.results[0].failure.code, expected);
		assert.equal(read(moduleFile), actual);
	}
	assert.equal(check(apply(check(cmd))).state, "synced");
	assert.match(read(moduleFile), /Sonido.wav.*rbxassetid:\/\/51/);
	assert.deepEqual(requests().map(x => x.method), ["POST", "POST", "GET", "GET", "GET"]);
});

test("assets limits submissions, keeps earlier receipts after quota errors and accepts an empty directory", t => {
	const { write, file, check, requests, read, simulate, config } = game(t);
	write(settings, config + 'module = "src/shared/Media.luau"\n');
	fs.mkdirSync(file("Juego/assets"));
	const generated = "Juego/src/shared/Media.luau";
	const initial = check(cmd);
	assert.equal(initial.summary.files, 0);
	assert.equal(check(apply(initial), 0, offline).state, "synced");
	assert.match(read(generated), /AssetPath = never/);
	const before = read(generated);
	write("Juego/assets/mar.png", png);
	write("Juego/assets/olas.wav", wav);
	const first = check(cmd);
	assert.equal(first.summary.uploads, 2);
	simulate(created("43", first.items[0].kind), { status: 429, body: "private" });
	const stopped = check(apply(first), 1);
	assert.equal(stopped.state, "rejected");
	assert.equal(stopped.results[1].failure.status, 429);
	assert.equal(read(generated), before);
	const next = check(cmd);
	assert.equal(next.summary.uploads, 1);
	assert.equal(next.summary.cached, 1);
	simulate({ data: { path: "operations/x", done: true, error: { code: 9 } } });
	assert.equal(check(apply(next), 1).state, "rejected");
	simulate(created("45", next.items[0].kind));
	assert.equal(check([...apply(check(cmd)), "--max-uploads", "1"]).state, "synced");
	assert.equal(check([...cmd, "--check"]).state, "current");
	assert.deepEqual(requests().map(r => r.sha256), [first.items[0].sha256, ...Array(3).fill(next.items[0].sha256)]);
	assert.match(read(generated), /rbxassetid:\/\/43/);
	assert.match(read(generated), /rbxassetid:\/\/45/);
});

test("a pending-only plan can reconcile old operations after moving the sources without authorizing a new upload", t => {
	const { write, file, check, ok, simulate, requests } = game(t);
	const pic = "Juego/assets/Antigua.png";
	write(pic, png);
	simulate({ data: { path: "operations/op-x" } });
	check(apply(check(cmd)));
	const normal = check(cmd);
	const only = [...cmd, "--pending-only"];
	const review = check(only, 0, offline);
	assert.equal(review.pendingOnly, true);
	assert.equal(review.items[0].operation, "op-x");
	assert.notEqual(review.confirmation, normal.confirmation);
	assert.equal(check(apply(review), 2).state, "invalid");
	assert.equal(check(apply(normal, only), 2).state, "invalid");
	assert.equal(requests().length, 1);
	fs.unlinkSync(file(pic));
	write("Juego/assets/otra.wav", wav);
	assert.equal(check(cmd).summary.uploads, 1);
	fs.renameSync(file("Juego/assets"), file("Offline"));
	assert.deepEqual(check(only, 0, offline), review);
	simulate(created("515", "Image", "op-x"));
	const result = check(apply(review, only));
	assert.equal(result.state, "queried");
	assert.equal(result.uploadAttempted, false);
	assert.deepEqual(requests().map(c => c.method), ["POST", "GET"]);
	assert.match(ok(["context", "--from", "-"], { input: JSON.stringify(result) }), /Solo consultas/);
	assert.equal(check(only, 0, offline).items.length, 0);
	assert(!fs.existsSync(file(moduleFile)));
	write(pic, png);
	assert.equal(check(cmd).summary.cached, 1);
	assert.equal(check(apply(check(cmd)), 0, offline).state, "synced");
	assert.equal(requests().length, 2);
});

test("GLB review checks the binary chunk and all material references, including unused and embedded images", t => {
	const { write, check, requests } = game(t);
	const name = "Juego/assets/Mapa.glb";
	const end = 20 + glb.readUInt32LE(12);
	const broken = Buffer.from(glb.subarray(0, end));
	broken.writeUInt32LE(broken.length, 8);
	const edit = mutate => {
		const doc = JSON.parse(glb.subarray(20, end));
		mutate(doc);
		const bytes = Buffer.from(JSON.stringify(doc));
		const json = Buffer.concat([bytes, Buffer.alloc((4 - bytes.length % 4) % 4, 32)]);
		const out = Buffer.concat([glb.subarray(0, 20), json, glb.subarray(end)]);
		out.writeUInt32LE(out.length, 8);
		out.writeUInt32LE(json.length, 12);
		return out;
	};
	for (const bytes of [
		broken, edit(doc => doc.buffers[0].byteLength++),
		edit(doc => doc.bufferViews[0].byteOffset = 9007199254740991),
		edit(doc => doc.images[0].bufferView = 99999),
		edit(doc => doc.bufferViews[doc.images[0].bufferView].byteLength -= 5),
		edit(doc => doc.images.push({ uri: "../outside.jpg" })),
		edit(doc => doc.textures[0].source = doc.images.length),
		edit(doc => doc.materials.push({ normalTexture: { index: doc.textures.length } })),
		edit(doc => doc.meshes[0].primitives[0].attributes.POSITION = 99999),
	]) {
		write(name, bytes);
		const plan = check(cmd, 2);
		assert.equal(plan.state, "invalid");
		assert.match(plan.error, /Mapa\.glb/);
	}
	for (const bytes of [glb, edit(doc => doc.images.push({ uri: "data:image/png;base64," + png.toString("base64") }))]) {
		write(name, bytes);
		assert.equal(check(cmd).summary.uploads, 1);
	}
	assert.deepEqual(requests(), []);
});

test("a map delivery never silently includes both the combined GLB and every zone", t => {
	const { file, config, write, check, simulate, requests, read } = game(t);
	const hashes = createHash("sha256").update(glb).digest("hex");
	const base = "Juego/assets/Isla/";
	const entries = ["Mapa.glb", "zonas/Z001.glb", "zonas/Z002.glb"];
	const artifacts = entries.map(path => ({ path, bytes: glb.length, sha256: hashes }));
	const manifest = base + "map.json";
	const deliver = () => write(manifest, JSON.stringify({ action: "map", ok: true, schemaVersion: 1, artifacts }));
	const select = mode => write(settings, config + 'map_mode = "' + mode + '"\n');
	for (const key of entries) write(base + key, glb);
	assert.match(check(cmd, 2).error, /map.json/);
	deliver();
	assert.match(check(cmd, 2).error, /map_mode/);
	select("combined");
	const full = check(cmd);
	assert.deepEqual(full.maps, [{ path: "Isla/map.json", mode: "combined", selected: 1, excluded: 2 }]);
	assert.deepEqual(full.items[0].paths, ["Isla/Mapa.glb"]);
	select("both");
	assert.equal(check(cmd).summary.files, 3);
	select("zones");
	const zones = check(cmd);
	assert.deepEqual(zones.items[0].paths, ["Isla/zonas/Z001.glb", "Isla/zonas/Z002.glb"]);
	assert.equal(check(apply(full), 2).state, "invalid");
	artifacts[2].sha256 = "0".repeat(64);
	deliver();
	assert.match(check(apply(zones), 2).error, /difiere/);
	artifacts[2].sha256 = hashes;
	deliver();
	fs.unlinkSync(file(base + entries[1]));
	assert.match(check(cmd, 2).error, /Falta/);
	write(base + entries[1], glb);
	assert.deepEqual(requests(), []);
	simulate(created("123", "Model"));
	assert.equal(check(apply(zones)).state, "synced");
	assert.equal(requests().length, 1);
	assert.doesNotMatch(read(moduleFile), /Mapa\.glb/);
	select("combined");
	const changed = check(cmd);
	assert.equal(changed.summary.uploads, 0);
	check(apply(changed), 0, offline);
	assert.match(read(moduleFile), /Mapa\.glb/);
	assert.doesNotMatch(read(moduleFile), /Z001\.glb/);
});
