import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";
import { crc32, deflateSync } from "node:zlib";

import { sandbox } from "./lunarc.fixture.js";

const pbr = ["lighting", "pbr"];
const allG = [0, 255, 0, 255],
	allB = [0, 0, 255, 255];
const white = [255, 255, 255, 255],
	black = [0, 0, 0, 255];
const jpeg = Buffer.from(
	"/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQH/wAALCAABAAEBAREA/8QAFAABAAAAAAAAAAAAAAAAAAAAAP/EABQQAQAAAAAAAAAAAAAAAAAAAAD/2gAIAQEAAD8AP//Z",
	"base64",
);
function u32(x) {
	const b = Buffer.alloc(4);
	b.writeUInt32BE(x);
	return b;
}
function png(colors, width = colors.length, wide = false) {
	const chunk = (id, payload) => {
		const bytes = Buffer.concat([Buffer.from(id), payload]);
		return Buffer.concat([u32(payload.length), bytes, u32(crc32(bytes))]);
	};
	const raster = colors.flatMap((pixel, i) => [
		...(i % width ? [] : [0]),
		...pixel.flatMap((c) => (wide ? [c >> 8, c & 255] : [c])),
	]);
	return Buffer.concat([
		Buffer.from("89504e470d0a1a0a", "hex"),
		chunk(
			"IHDR",
			Buffer.concat([u32(width), u32(colors.length / width), Buffer.from([wide ? 16 : 8, 6, 0, 0, 0])]),
		),
		chunk("IDAT", deflateSync(Buffer.from(raster))),
		chunk("IEND", Buffer.alloc(0)),
	]);
}
function pad(b, byte = 0) {
	return Buffer.concat([b, Buffer.alloc((4 - (b.length % 4)) % 4, byte)]);
}
function floats(values) {
	const b = Buffer.alloc(values.length * 4);
	values.forEach((n, i) => b.writeFloatLE(n, i * 4));
	return b;
}
// One self-contained mesh. Each test controls positions, texel addresses,
// factors, vertex colors and alpha, independently of Blender and Studio.
function glb(opts = {}) {
	const pos = opts.pos ?? [0, 0, 0, 1, 0, 0, 0, 1, 0],
		count = pos.length / 3;
	const uv = opts.uv ?? Array.from({ length: count }, () => [0.25, 0.25]).flat();
	const doc = {
		asset: { version: "2.0" },
		scenes: [{ nodes: [0] }],
		nodes: [{ mesh: 0, name: "Z001_0004 PRIVATE-<script>-rbxassetid" }],
		meshes: [{ primitives: [{ attributes: { POSITION: 0, TEXCOORD_0: 1 }, material: 0 }] }],
		materials: [
			{
				name: "PRIVATE",
				pbrMetallicRoughness: { metallicFactor: 0, roughnessFactor: 1, ...opts.factors },
				...opts.material,
			},
		],
		samplers: [{ magFilter: 9728, ...opts.sampler }],
		textures: [],
		images: [],
		accessors: [],
		bufferViews: [],
	};
	const data = [];
	let offset = 0;
	function view(bytes) {
		const id = doc.bufferViews.push({ buffer: 0, byteOffset: offset, byteLength: bytes.length }) - 1;
		const block = pad(bytes);
		data.push(block);
		offset += block.length;
		return id;
	}
	doc.accessors.push(
		{ bufferView: view(floats(pos)), count, type: "VEC3", componentType: 5126 },
		{ bufferView: view(floats(uv)), count, type: "VEC2", componentType: 5126 },
	);
	if (opts.colors) {
		const type = opts.colorType ?? 5121;
		doc.accessors.push({
			bufferView: view(opts.colors),
			type: opts.kind ?? "VEC4",
			count,
			normalized: type !== 5126,
			componentType: type,
		});
		doc.meshes[0].primitives[0].attributes.COLOR_0 = 2;
	}
	for (const [slot, bytes] of [
		["baseColorTexture", opts.base],
		["metallicRoughnessTexture", opts.packed],
	]) {
		if (!bytes) continue;
		const index = doc.textures.length;
		doc.textures.push({ source: index, sampler: 0 });
		doc.images.push({ bufferView: view(bytes), mimeType: bytes[0] === 255 ? "image/jpeg" : "image/png" });
		doc.materials[0].pbrMetallicRoughness[slot] = { index };
	}
	const binary = Buffer.concat(data);
	doc.buffers = [{ byteLength: binary.length }];
	opts.edit?.(doc);
	const text = pad(Buffer.from(JSON.stringify(doc)), 32),
		file = Buffer.alloc(28 + text.length + binary.length);
	file.write("glTF");
	file.writeUInt32LE(2, 4);
	file.writeUInt32LE(file.length, 8);
	file.writeUInt32LE(text.length, 12);
	file.write("JSON", 16);
	text.copy(file, 20);
	file.writeUInt32LE(binary.length, 20 + text.length);
	file.write("BIN\0", 24 + text.length);
	binary.copy(file, 28 + text.length);
	return file;
}
function lab(t) {
	const box = sandbox(t);
	const { ok, write } = box;
	const scan = (opts = {}, args = []) => {
		write("M.glb", glb(opts));
		const text = ok([...pbr, "M.glb", "--json", ...args]);
		assert.doesNotMatch(text, /PRIVATE|rbxassetid|base64|<script>|M\.glb/);
		const report = JSON.parse(text);
		assert.equal(report.kind, "lighting");
		assert.equal(report.action, "pbr");
		const surface = report.sample.pieces[0].surfaces[0];
		return { report, surface, m: surface.readings };
	};
	return { ...box, scan };
}

test("PBR factors multiply the addressed texel, convert only albedo from sRGB and never average unused image regions", (t) => {
	const { ok, scan, read } = lab(t);
	const opts = {
		base: png([[128, 128, 128, 255], white]),
		packed: png([[90, 187, 255, 255], allB]),
		factors: { roughnessFactor: 0.7, metallicFactor: 0 },
	};
	const { report, m } = scan(opts, ["-o", "Datos.json"]);
	assert.deepEqual(report, JSON.parse(read("Datos.json")));
	assert.deepEqual(report, scan(opts).report);
	assert.equal(m.visible, 8192);
	assert.deepEqual(m.luminance, { p05: 0.216, p50: 0.216, p95: 0.216 });
	assert.equal(m.green, 0.733);
	assert.equal(m.blue, 1);
	assert.equal(m.roughness.p50, 0.513);
	assert.equal(m.metalness.p95, 0);
	assert.match(ok([...pbr, "M.glb", "--focus", "P1"]), /azul 1 × 0/);
	assert.equal(scan({ base: jpeg }).m.luminance.p50, 0.216);
	assert.equal(
		scan({ packed: png([[0, 32768, 16384, 65535]], 1, true), factors: { metallicFactor: 1 } }).m.metalness.p50,
		0.25,
	);
	const constant = scan({
		factors: { roughnessFactor: 0.32, metallicFactor: 0.88, baseColorFactor: [0.6, 0.6, 0.6, 0.3] },
	});
	assert.equal(constant.m.roughness.p05, 0.32);
	assert.equal(constant.m.metalness.p95, 0.88);
	assert.equal(constant.m.luminance.p50, 0.6);
	assert.equal(constant.m.partial, 0);
	assert.equal(constant.m.green, null);
});

test("texture addressing handles clamp, repeat, mirror, top-left V, bilinear sRGB and four alpha cases", (t) => {
	const { scan } = lab(t);
	const packed = png([allG, allB, allB, allG], 2);
	const sample = (u, v, sampler = {}) =>
		scan({ packed, uv: [u, v, u, v, u, v], sampler, factors: { metallicFactor: 1 } }).m;
	assert.equal(sample(0.25, 0.25).roughness.p50, 1);
	assert.equal(sample(0.25, 0.75).roughness.p50, 0);
	assert.equal(sample(-0.25, 0.25).roughness.p50, 0);
	assert.equal(sample(-0.25, 0.25, { wrapS: 33648 }).roughness.p50, 1);
	assert.equal(sample(1.25, 0.25, { wrapS: 33648 }).roughness.p50, 0);
	assert.equal(sample(0.25, 3.25, { wrapT: 33071 }).roughness.p50, 0);
	assert.equal(sample(0.5, 0.25, { magFilter: 9729 }).metalness.p50, 0.5);
	const middle = scan({
		base: png([black, white]),
		uv: [0.5, 0.5, 0.5, 0.5, 0.5, 0.5],
		sampler: { magFilter: 9729 },
	});
	assert.equal(middle.m.luminance.p50, 0.5);
	const exact = scan({
		base: png([black, white]),
		uv: Array(6).fill(0.5),
		colors: Buffer.alloc(12, 255),
		material: { alphaMode: "MASK", alphaCutoff: 1 },
		edit: (d) => {
			d.materials[0].pbrMetallicRoughness.metallicRoughnessTexture = { index: 0 };
		},
	});
	assert.equal(exact.m.visible, exact.surface.samples);
	assert.equal(exact.m.luminance.p05, 1);
	assert.equal(exact.m.roughness.p05, 1);
	const base = png([
		[255, 255, 255, 0],
		[0, 0, 0, 128],
	]);
	assert.equal(scan({ base }).m.luminance.p50, 1);
	assert.equal(scan({ base, material: { alphaMode: "MASK" } }).m, null);
	assert.equal(scan({ base, material: { alphaMode: "BLEND" } }).m, null);
	const masked = scan({ base, material: { alphaMode: "MASK" }, uv: [0, 0, 1, 0, 0, 1] });
	assert.ok(masked.m.visible > 1900 && masked.m.visible < 2200);
	assert.equal(masked.m.luminance.p95, 0);
	const blended = scan({ base, material: { alphaMode: "BLEND" }, uv: [0, 0, 1, 0, 0, 1] });
	assert.equal(blended.m.partial, masked.m.visible);
	assert.equal(blended.m.visible, masked.m.visible);
});

test("geometric area weights the material independently of how often UV islands repeat and skips degenerate triangles", (t) => {
	const { scan } = lab(t);
	const a = [0, 0, 0, 1, 0, 0, 0, 1, 0];
	const b = [0, 0, 0, 0, 1, 0, 0, 0, 1];
	const opts = {
		pos: [...a, ...b],
		packed: png([allG, allB]),
		uv: [0.25, 0, 0.25, 0, 0.25, 0, 0.75, 0, 0.75, 0, 0.75, 0],
	};
	assert.deepEqual(scan(opts).m.roughness, { p05: 0, p50: 0, p95: 1 });
	const scaled = (n) => scan({ ...opts, edit: (d) => (d.nodes[0].scale = [n, 1, 1]) }).m;
	assert.equal(scaled(-100).roughness.p05, 1);
	assert.equal(scaled(0.001).roughness.p95, 0);
	const dead = scan({ pos: Array(9).fill(0) });
	assert.equal(dead.surface.samples, 0);
	assert.equal(dead.m, null);
});

test("three and four component vertex colors contribute in linear space and reach the WebGL viewer", (t) => {
	const { scan, ok, read } = lab(t);
	const colors = Buffer.from(Array(3).fill([128, 128, 128, 80]).flat());
	const state = scan({ colors, material: { alphaMode: "BLEND" }, factors: { baseColorFactor: [0.5, 0.5, 0.5, 1] } });
	assert.equal(state.m.luminance.p50, 0.251);
	assert.equal(state.m.partial, state.m.visible);
	assert.ok(state.surface.vertexColor);
	ok(["model", "view", "M.glb", "-o", "Colores.html"]);
	const viewer = read("Colores.html");
	assert.match(viewer, /"colors":\[\[0\.5019608/);
	assert.match(viewer, /paint\.rgb\*tint\.rgb/);
	assert.match(viewer, /vertexAttrib4f\(4,1,1,1,1\)/);
	assert.match(viewer, /gl\.SRGB8_ALPHA8:gl\.RGBA8/);
	assert.match(viewer, /required\.add\(textureKey\(id,slot\)\)/);
	assert.doesNotMatch(viewer, /linearRGB\(texel/);
	const halfUV = Buffer.alloc(18);
	for (let i = 0; i < 9; i++) halfUV.writeUInt16LE(32768, 2 * i);
	assert.equal(scan({ colors: halfUV, kind: "VEC3", colorType: 5123 }).m.luminance.p05, 0.5);
	const fade = scan({ colors: floats([1, 1, 1, 0, 0, 0, 0, 0, 0]), kind: "VEC3", colorType: 5126 });
	assert.ok(Math.abs(fade.m.luminance.p50 - 0.293) < 0.003);
});

test("the Blender calibration asset measures the compass, masked grid and two relief materials independently", (t) => {
	const { write, ok } = lab(t);
	write("Calibracion.glb", fs.readFileSync(new URL("../docs/assets/calibracion.glb", import.meta.url)));
	const text = ok([...pbr, "Calibracion.glb", "--json", "-o", "Patron.json"]);
	const sample = JSON.parse(text).sample;
	assert.equal(sample.partCount, 13);
	const [compass, grid, relief] = sample.pieces.slice(3, 6).map((p) => p.surfaces[0].readings);
	assert.deepEqual(compass.luminance, { p05: 0.024, p50: 0.024, p95: 0.745 });
	assert.ok(grid.visible > 5400 && grid.visible < 5600);
	assert.deepEqual(relief.roughness, { p05: 0.271, p50: 0.271, p95: 0.922 });
	assert.deepEqual(relief.metalness, { p05: 0, p50: 0, p95: 1 });
	assert.equal(
		ok(["context", "--from", "Patron.json", "--focus", "P6"]),
		ok(["context", "--from", "Patron.json", "--focus", "Z001_0006"]),
	);
});

test("GLB and saved reports return identical scoped diagnostics in the CLI, context and a separate opt-in MCP tool", (t) => {
	const { file, cli, ok, write, scan, read } = lab(t);
	ok(["new", "Roca", "--language", "luau", "--yes"]);
	const many = {
		packed: png([allB]),
		edit: (d) => {
			d.scenes[0].nodes.push(1);
			d.nodes.push({ mesh: 1, name: "Z002_0008 PRIVATE" });
			d.meshes.push({
				primitives: [
					{ attributes: { POSITION: 0 }, material: 1 },
					{ attributes: { POSITION: 0 }, material: 1 },
				],
			});
			d.materials.push({
				pbrMetallicRoughness: { roughnessFactor: 0.8, baseColorFactor: [0.02, 0.02, 0.02, 1] },
				extensions: { KHR_materials_clearcoat: { clearcoatFactor: 0.3 } },
			});
		},
	};
	const { report } = scan(many, ["-o", "Control.json"]);
	assert.equal(report.sample.partCount, 2);
	assert.equal(report.sample.surfaceCount, 3);
	assert.equal(report.sample.pieces[1].surfaces.length, 2);
	assert.match(report.observations[0], /P1/);
	const focus = ["--focus", "Z002_0008"];
	const part = scan(many, [...focus, "-o", "Solo.json"]).report;
	assert.equal(part.sample.focus, 2);
	assert.deepEqual(part.sample.pieces, [report.sample.pieces[1]]);
	assert.match(part.observations.join(" "), /extensiones sin medir/);
	const view = (src, id) => ok(["context", "--from", src, "--focus", id, "--max-bytes", "3000"]);
	assert.equal(view("Control.json", "P2"), view("Solo.json", "Z002_0008"));
	assert.match(view("Control.json", "P2"), /S2/);
	assert.doesNotMatch(view("Control.json", "P2"), /Z001_0004/);
	assert.notEqual(cli(["context", "--from", "Solo.json", "--focus", "P1"]).status, 0);
	for (const id of ["P0", "P03", "P7", "Z009_0100", "PRIVATE", "../P1"])
		assert.equal(cli([...pbr, "M.glb", "--focus", id]).status, 2);
	assert.equal(cli([...pbr, "M.glb", "-o", "Solo.json"]).status, 2);
	assert.deepEqual(JSON.parse(read("Solo.json")), part);
	const tools = (flags) => JSON.parse(ok(["agent", "Roca", ...flags, "--list"]));
	assert.equal(
		tools([]).some((t) => t.name === "lunarc_pbr"),
		false,
	);
	const enable = ["--pbr", "M.glb", "--max-bytes", "600"];
	const catalog = tools(enable);
	const meta = catalog.find((t) => t.name === "lunarc_pbr");
	assert.ok(meta.annotations.readOnlyHint && !meta.annotations.openWorldHint);
	assert.ok(!catalog.some((t) => t.name === "lunarc_lighting"));
	const cfg = JSON.parse(ok(["agent", "Roca", ...enable, "--config", "zed"])).context_servers.lunarc;
	assert.ok(cfg.args.includes("--pbr") && cfg.args.includes(file("M.glb")));
	const rpc = (src, args = {}, tool = "lunarc_pbr") => {
		const input =
			JSON.stringify({
				jsonrpc: "2.0",
				id: 12,
				method: "tools/call",
				params: {
					name: tool,
					arguments: args,
					_meta: {
						"io.modelcontextprotocol/protocolVersion": "2026-07-28",
						"io.modelcontextprotocol/clientCapabilities": {},
					},
				},
			}) + "\n";
		const res = JSON.parse(ok(["agent", "Roca", "--pbr", src, "--max-bytes", "600"], { input }));
		assert.doesNotMatch(JSON.stringify(res), /PRIVATE|rbxassetid|UNTRUSTED|<script>|data:image|M\.glb/);
		return res;
	};
	assert.equal(rpc("M.glb", {}, "lunarc_project").result.structuredContent.pbrBound, true);
	assert.equal(rpc("M.glb", { file: "otra.glb" }).error.code, -32602);
	const result = rpc("M.glb", { focus: "P1" }).result;
	assert.ok(Buffer.byteLength(result.content[0].text) <= 600);
	assert.match(result.content[0].text, /azul 1 × 0/);
	assert.equal(rpc("M.glb", { focus: "P9" }).result.isError, true);
	const poisoned = { ...report, summary: "UNTRUSTED", observations: ["PRIVATE"] };
	write("test.json", JSON.stringify(poisoned));
	assert.match(rpc("test.json", { focus: "Z001_0004" }).result.content[0].text, /azul 1 × 0/);
	poisoned.sample.pieces[0].key = "Z001_0004 PRIVATE";
	write("test.json", JSON.stringify(poisoned));
	assert.equal(rpc("test.json", { focus: "P1" }).result.isError, true);
	poisoned.sample.pieces[0].key = null;
	poisoned.sample.pieces[0].surfaces[0].readings.metalness.p95 = 1;
	write("test.json", JSON.stringify(poisoned));
	assert.equal(rpc("test.json").result.isError, true);
	fs.symlinkSync(file("M.glb"), file("alias.glb"));
	assert.equal(cli(["agent", "Roca", "--pbr", "alias.glb", "--list"]).status, 2);
	assert.equal(cli([...pbr, "alias.glb"]).status, 2);
});

test("ambiguous aliases, unsupported UV sets, invalid vertex attributes, broken images and remote buffers fail safely", (t) => {
	const { scan, write, cli, file } = lab(t);
	const duplicate = {
		edit: (d) => {
			d.scenes[0].nodes.push(1);
			d.nodes.push({ ...d.nodes[0] });
		},
	};
	scan(duplicate);
	assert.equal(cli([...pbr, "M.glb", "--focus", "Z001_0004"]).status, 2);
	assert.equal(scan(duplicate, ["--focus", "P2"]).report.sample.focus, 2);
	const broken = png([white]);
	broken[broken.length - 16] ^= 1;
	for (const opts of [
		{ base: broken },
		{ base: jpeg.subarray(0, 17) },
		{
			base: png([white]),
			edit: (d) => {
				d.images[0] = { uri: "https://example.invalid/file.png", mimeType: "image/png" };
			},
		},
		{
			base: png([white]),
			edit: (d) => {
				d.materials[0].pbrMetallicRoughness.baseColorTexture.texCoord = 1;
			},
		},
		{
			colors: Buffer.alloc(12),
			edit: (d) => {
				d.accessors[2].normalized = false;
			},
		},
		{
			colors: Buffer.alloc(12),
			edit: (d) => {
				d.accessors[2].count = 2;
			},
		},
		{
			colors: Buffer.alloc(12),
			edit: (d) => {
				d.accessors[2].type = "VEC2";
			},
		},
		{ colors: floats(Array(12).fill(NaN)), colorType: 5126 },
		{ colors: floats(Array(12).fill(1.1)), colorType: 5126 },
		{
			edit: (d) => {
				d.accessors[0].normalized = true;
				d.accessors[0].componentType = 5121;
			},
		},
	]) {
		write("Fail.glb", glb(opts));
		assert.equal(cli([...pbr, "Fail.glb", "-o", "Fail.json"]).status, 2);
		assert.equal(fs.existsSync(file("Fail.json")), false);
	}
});
