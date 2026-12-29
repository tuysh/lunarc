import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { crc32, deflateSync } from "node:zlib";

import { sandbox } from "./lunarc.fixture.js";

const local = (path) => fileURLToPath(new URL(path, import.meta.url));
const tool = (name) => local("../target/lunarc/bin/" + name);
const probe = ["lighting", "probe"];
const audit = ["lighting", "audit"];
const diff = ["lighting", "diff"];
const forbidden = /PRIVATE-|123456789|rbxassetid|CREDENTIAL|Script\.Source/;

function measured(t) {
	const box = sandbox(t);
	const { dir, ok } = box;
	const lune = (...args) => {
		const r = spawnSync(tool("lune"), ["run", local("lunarc.lighting.luau"), ...args], {
			cwd: dir,
			encoding: "utf8",
			timeout: 20000,
		});
		assert.equal(r.status, 0, r.stderr + r.stdout);
		assert.doesNotMatch(r.stdout, forbidden);
		return r.stdout.trim();
	};
	const check = (...args) => {
		const out = ok([...audit, ...args, "--json"]);
		assert.doesNotMatch(out, forbidden);
		const result = JSON.parse(out);
		assert.equal(result.kind, "lighting");
		assert.equal(result.action, "audit");
		return result;
	};
	return { ...box, lune, check };
}

test("place inspection reads XML and binary data, keeps asset IDs private and never executes game code", (t) => {
	const { lune, check, ok, read, write, file, cli } = measured(t);
	lune();
	const before = read("Luz.rbxlx");
	assert.match(before, /PRIVATE-GAME-CODE/);
	const args = ["--input", "Luz.rbxlx"];
	const report = check(...args, "-o", "Datos.json");
	assert.deepEqual(report, JSON.parse(read("Datos.json")));
	assert.deepEqual(report, check("--input", "Luz.rbxl"));
	assert.equal(read("Luz.rbxlx"), before);
	const { studio, camera, lighting, materials, sky } = report.sample;
	assert.equal(studio, false);
	assert.equal(camera, null);
	assert.equal(sky.exposure, 0.75);
	assert.equal(sky.hour, 12.5);
	assert.equal(lighting.bloom, 1);
	assert.equal(lighting.minThreshold, 0.95);
	assert.equal(lighting.corrections, 2);
	assert.equal(lighting.positiveBrightness, 1);
	assert.equal(lighting.positiveContrast, 2);
	assert.equal(materials.parts, 5);
	assert.equal(materials.reflective, 1);
	assert.equal(materials.plastic, 2);
	assert.equal(materials.whitePlastic, 1);
	assert.equal(materials.lights, 1);
	assert.equal(materials.neon, 1);
	assert.equal(materials.pbr, 1);
	assert.equal(materials.roughness, 1);
	assert.equal(materials.metalness, 0);
	assert.match(ok([...audit, ...args]), /Cámara sin medir/);
	assert.match(ok([...audit, ...args]), /Glare/);
	ok(["scene", "demo", "-o", "Maqueta.rbxlx"]);
	const mockup = check("--input", "Maqueta.rbxlx");
	assert.equal(mockup.sample.sky, null);
	assert.match(mockup.observations.join(" "), /no contiene Lighting/);
	fs.symlinkSync(file("Luz.rbxlx"), file("link.rbxlx"));
	write("broken.rbxl", "PRIVATE-GAME-CODE");
	for (const extra of [
		[],
		[...args, "--from", "Datos.json"],
		["--input", "link.rbxlx"],
		["--input", "broken.rbxl"],
		[...args, "-o", "Datos.json"],
		[...args, "-o", "other.lua"],
	]) {
		const r = cli([...audit, ...extra]);
		assert.equal(r.status, 2);
		assert.doesNotMatch(r.stderr + r.stdout, forbidden);
	}
	assert.deepEqual(JSON.parse(read("Datos.json")), report);
});

test("the inspectable probe separates camera and Lighting, deduplicates selected parts and rejects incomplete or forged captures", (t) => {
	const { lune, check, ok, cli, read, write, dir, file } = measured(t);
	ok([...probe, "-o", "Medir.luau"]);
	ok([...probe, "--selection", "--return", "-o", "Parte.luau"]);
	assert.equal(ok(probe), read("Medir.luau"));
	assert.doesNotMatch(
		read("Medir.luau"),
		/GetAsync|RequestAsync|require\(|loadstring|\.Source\b|:Destroy\(|\.Parent\s*=/,
	);
	const types = spawnSync(
		tool("luau-lsp"),
		[
			"analyze",
			"--definitions=@roblox=" + local("../target/lunarc/globalTypes.None.d.luau"),
			"Medir.luau",
			"Parte.luau",
		],
		{ cwd: dir, encoding: "utf8", timeout: 30000 },
	);
	assert.equal(types.status, 0, types.stderr + types.stdout);
	assert.doesNotMatch(types.stderr + types.stdout, /\.luau\(\d+,\d+\):/);
	const all = lune("Medir.luau");
	const selection = lune("Parte.luau");
	const src = ["--from", "Medir.log"];
	const log = (message) => write("Medir.log", "CREDENTIAL=PRIVATE-KEY\n" + message + "\n");
	const [a, b] = all.split("\n");
	assert.match(a, / 1\/2 /);
	assert.match(b, / 2\/2 /);
	log(selection + "\n[FLog::Output] " + a + "  -  Client\nPRIVATE-TEXT\n[Client] " + b);
	const state = check(...src);
	assert.equal(state.sample.selected, false);
	assert.equal(state.sample.materials.parts, 5);
	assert.equal(state.sample.lighting.bloom, 1);
	assert.equal(state.sample.camera.bloom, 1);
	assert.equal(state.sample.camera.rays, 1);
	assert.equal(state.sample.camera.minThreshold, 0.78);
	assert.match(state.observations.join(" "), /Bloom se combinan/);
	log(all + "\n" + selection);
	const focus = check(...src);
	assert.equal(focus.sample.selected, true);
	assert.equal(focus.sample.materials.parts, 3);
	assert.equal(focus.sample.materials.roughness, 1);
	assert.equal(focus.sample.materials.lights, 1);
	log(lune("Medir.luau", "night"));
	assert.match(ok([...audit, ...src]), /horizonte/);
	log(lune("Medir.luau", "clear"));
	assert.doesNotMatch(ok([...audit, ...src]), /Glare/);
	log(lune("Medir.luau", "no-camera"));
	assert.equal(check(...src).sample.camera, null);
	for (const problem of [
		"",
		a,
		b,
		all + "\n" + a,
		a + "\n" + b.replace("3af4", "7fa3"),
		all.replace('parts":5', 'parts":0'),
		all.replace('bloom":1', 'bloom":"PRIVATE-TEXT"'),
		all.replace("2/2", "2/5000000"),
	]) {
		log(problem);
		const result = cli([...audit, ...src]);
		assert.equal(result.status, 2, problem);
		assert.doesNotMatch(result.stderr + result.stdout, forbidden);
	}
	fs.symlinkSync(file("Medir.luau"), file("Link.luau"));
	for (const name of ["Medir.luau", "Link.luau", "Notas.txt"]) assert.equal(cli([...probe, "-o", name]).status, 2);
});

// Minimal SDR RGBA fixtures with known pixel counts and correct chunk CRCs.
function png(pixels, width = 4, height = 2) {
	const number = (n) => {
		const b = Buffer.alloc(4);
		b.writeUInt32BE(n);
		return b;
	};
	const chunk = (name, payload) => {
		const data = Buffer.concat([Buffer.from(name), payload]);
		return Buffer.concat([number(payload.length), data, number(crc32(data))]);
	};
	return Buffer.concat([
		Buffer.from("89504e470d0a1a0a", "hex"),
		chunk("IHDR", Buffer.concat([number(width), number(height), Buffer.from([8, 6, 0, 0, 0])])),
		chunk(
			"IDAT",
			deflateSync(
				Buffer.from(
					pixels.flatMap((v, i) => [...(i % width ? [] : [0]), ...(Array.isArray(v) ? v : [v, v, v, 255])]),
				),
			),
		),
		chunk("IEND", Buffer.alloc(0)),
	]);
}

test("PNG comparison measures only the matching crop, distinguishes white from red and warns when shadows also lose detail", (t) => {
	const { ok, write, read, file, cli } = sandbox(t);
	const red = [255, 0, 0, 255],
		edge = [250, 250, 249, 255];
	write("A.png", png([255, 255, red, 25, 255, 250, edge, 25]));
	write("B.png", png([255, 220, red, 20, 255, 5, edge, 20]));
	const args = [...diff, "A.png", "B.png"];
	const region = ["--region", "1,0,2,2"];
	const report = JSON.parse(ok([...args, ...region, "--json", "-o", "Cambios.json"]));
	assert.deepEqual(report, JSON.parse(read("Cambios.json")));
	assert.equal(report.action, "diff");
	assert.deepEqual(report.sample.size, [4, 2]);
	assert.deepEqual(report.sample.region, [1, 0, 2, 2]);
	assert.deepEqual(report.sample.before, { highChannel: 4, nearWhite: 2, nearBlack: 0, p05: 54, p50: 250, p95: 255 });
	assert.deepEqual(report.sample.after, { highChannel: 2, nearWhite: 0, nearBlack: 1, p05: 5, p50: 54, p95: 250 });
	assert.match(report.observations.join(" "), /sombras/);
	assert.equal(JSON.parse(ok([...args, "--json"])).sample.before.nearWhite, 4);
	assert.match(ok([...args, ...region]), /50\.00 % → 0\.00 %/);
	for (const bad of [
		"-1,0,2,2",
		"1,0,2,3",
		"1,4,2,1",
		"1,0,0,1",
		"1.5,0,2,2",
		"a",
		"1,2,3",
		"0,0,1,1,2",
		"4294967295,1,1,1",
	]) {
		assert.equal(cli([...args, "--region", bad]).status, 2, bad);
	}
	fs.symlinkSync(file("B.png"), file("link.png"));
	write("hidden.png", png([[255, 255, 255, 0], 0, 0, 0, 0, 0, 0, 0]));
	write("small.png", png([255, 255], 2, 1));
	write("big.png", png([], 30000, 30000));
	write("cut.png", png(Array(8).fill(255)).subarray(0, 43));
	write("bad.png", "PRIVATE-TEXT");
	for (const name of ["link.png", "hidden.png", "small.png", "big.png", "cut.png", "bad.png"]) {
		const r = cli([...diff, "A.png", name]);
		assert.equal(r.status, 2, name);
		assert.doesNotMatch(r.stderr + r.stdout, forbidden);
	}
	assert.equal(cli([...args, "-o", "Cambios.json"]).status, 2);
});

function rpc(ok, args, name, params = {}) {
	const input =
		JSON.stringify({
			jsonrpc: "2.0",
			id: 11,
			method: "tools/call",
			params: {
				name,
				arguments: params,
				_meta: {
					"io.modelcontextprotocol/protocolVersion": "2026-07-28",
					"io.modelcontextprotocol/clientCapabilities": {},
				},
			},
		}) + "\n";
	return JSON.parse(ok(["agent", "game", ...args], { input }).trim());
}

test("lighting is opt-in for agents, never executes project code, and regenerates bounded messages from numeric facts", (t) => {
	const { lune, ok, check, write, read, file, cli } = measured(t);
	ok(["new", "game", "--language", "luau", "--yes"]);
	lune();
	const options = ["--lighting", "Medidas.json", "--max-bytes", "512"];
	const tools = (flags) => JSON.parse(ok(["agent", "game", ...flags, "--list"]));
	assert(!tools([]).find((v) => v.name === "lunarc_lighting"));
	const captured = check("--input", "Luz.rbxlx", "-o", "Medidas.json");
	const tool = tools(options).find((v) => v.name === "lunarc_lighting");
	assert(tool.annotations.readOnlyHint && !tool.annotations.openWorldHint);
	assert.deepEqual(tool.inputSchema.properties, {});
	const cfg = JSON.parse(ok(["agent", "game", ...options, "--config", "zed"]));
	assert(JSON.stringify(cfg).includes(file("Medidas.json")));
	const run = (flags, params = {}) => rpc(ok, flags, "lunarc_lighting", params);
	assert.equal(run(options, { file: "Luz.rbxlx" }).error.code, -32602);
	const response = run(options).result;
	const body = response.structuredContent;
	assert.equal(body.kind, "lighting");
	assert(body.omitted > 0);
	assert.equal(response.isError, false);
	assert(Buffer.byteLength(response.content[0].text) <= 512);
	assert.deepEqual(body, JSON.parse(response.content[0].text));
	assert.doesNotMatch(JSON.stringify(response), forbidden);
	assert.match(JSON.stringify(run(["--lighting", "Luz.rbxlx"])), /Exposición/);
	ok([...probe, "-o", "Medir.luau"]);
	write("Studio.log", lune("Medir.luau"));
	assert.match(JSON.stringify(run(["--lighting", "Studio.log"])), /Bloom se combinan/);
	const edited = { ...captured, summary: "PRIVATE-TEXT", observations: ["CREDENTIAL"], url: "PRIVATE-URL" };
	write("Medidas.json", JSON.stringify(edited));
	assert.doesNotMatch(JSON.stringify(run(options)), forbidden);
	assert.doesNotMatch(ok(["context", "--from", "Medidas.json", "--max-bytes", "512"]), forbidden);
	edited.sample.materials.parts = "PRIVATE-TEXT";
	write("Medidas.json", JSON.stringify(edited));
	const forged = run(options);
	assert.equal(forged.result.isError, true);
	assert.doesNotMatch(JSON.stringify(forged), forbidden);
	edited.sample.materials.parts = 0;
	write("Medidas.json", JSON.stringify(edited));
	assert.equal(run(options).result.isError, true);
	write("A.png", png([255, 255, 255, 255, 23, 23, 0, 0]));
	write("B.png", png([220, 220, 220, 220, 23, 23, 0, 0]));
	ok([...diff, "A.png", "B.png", "-o", "Imagen.json"]);
	const picture = run(["--lighting", "Imagen.json"]).result;
	assert.match(picture.content[0].text, /Casi blanco/);
	assert.doesNotMatch(picture.content[0].text, /\.png|\.json|PRIVATE/);
	fs.symlinkSync(file("Imagen.json"), file("link.json"));
	assert.equal(cli(["agent", "game", "--lighting", "link.json", "--list"]).status, 2);
	assert.doesNotMatch(read("Imagen.json"), /\.png|base64|data:/);
});

test("the lighting skill is discoverable in Spanish, installs only on request and serves each reference separately", (t) => {
	const { ok, read, file, write, cli } = sandbox(t);
	const name = "lunarc-lighting";
	ok(["new", "game", "--language", "luau", "--yes"]);
	const folder = "game/.agents/skills/" + name;
	assert(!fs.existsSync(file(folder)));
	const entry = rpc(ok, [], "lunarc_skill", { name }).result.structuredContent;
	assert.deepEqual(entry.references, ["luz", "materiales", "pruebas"]);
	assert.equal(entry.text, ok(["skills", "show", name]));
	assert.match(entry.text, /−0,5 EV/);
	const discovery = rpc(ok, [], "lunarc_skill_search", { query: "reflejos de plástico y sol" }).result
		.structuredContent;
	assert.equal(discovery.skills[0].name, name);
	const install = ["skills", "install", "game", "--only", name];
	ok([...install, "--dry-run"]);
	assert(!fs.existsSync(file(folder)));
	ok(install);
	for (const reference of entry.references) {
		const response = rpc(ok, [], "lunarc_skill", { name, reference }).result.structuredContent;
		const path = folder + "/references/" + reference + ".md";
		assert.equal(response.text, read(path));
		assert.equal(response.text, ok(["skills", "show", name, "--reference", reference]));
		assert(entry.text.includes("references/" + reference + ".md"));
	}
	const custom = folder + "/references/luz.md";
	write(custom, "PRIVATE-GUIDE");
	assert.equal(cli([...install, "--update"]).status, 1);
	assert.equal(read(custom), "PRIVATE-GUIDE");
	assert.doesNotMatch(JSON.stringify(rpc(ok, [], "lunarc_skill", { name, reference: "luz" })), forbidden);
});
