import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import test from "node:test";
import vm from "node:vm";

const html = fs.readFileSync(new URL("../docs/calibracion.html", import.meta.url), "utf8");
const [, script] = html.match(/<script>([\s\S]*?)<\/script>/);
const sha = (data, encoding) => createHash("sha256").update(data).digest(encoding);

test("the offline guide pins its script and ships the referenced model with embedded images", () => {
	assert.ok(html.includes("script-src 'sha256-" + sha(script, "base64") + "'"));
	assert.deepEqual([...html.matchAll(/(?:src|href)="([^"]+)"/g)].map(m => m[1]).sort(),
		["assets/calibracion.glb", "assets/calibracion.png"]);
	const data = fs.readFileSync(new URL("../docs/assets/calibracion.glb", import.meta.url));
	assert.ok(script.includes(sha(data, "hex")));
	assert.equal(data.toString("ascii", 0, 4), "glTF");
	assert.equal(data.readUInt32LE(4), 2);
	assert.equal(data.readUInt32LE(8), data.length);
	assert.equal(data.toString("ascii", 16, 20), "JSON");
	const { meshes, materials, images, buffers } = JSON.parse(data.subarray(20, 20 + data.readUInt32LE(12)));
	assert.equal(meshes.length, 13);
	assert.equal(buffers.length, 1);
	assert.equal(buffers[0].uri, undefined);
	assert.equal(images.length, 4);
	assert.ok(images.every(image => !image.uri && Number.isInteger(image.bufferView)));
	assert.ok(materials.some(m => m.alphaMode === "BLEND"));
	assert.ok(materials.some(m => m.normalTexture && m.pbrMetallicRoughness.metallicRoughnessTexture));
});

test("the import guide distinguishes scaled measurements and exports only the observed problems", async () => {
	const createElement = () => ({
		style: { setProperty() {} }, value: "", setAttribute() {},
		append(child) { this.firstChild ??= child; },
		click() { if (!this.disabled) this.onclick?.(); },
	});
	const nodes = Object.fromEntries([...html.matchAll(/\bid="([^"]+)"/g)].map(m => [m[1], createElement()]));
	let saved;
	vm.runInNewContext(script, {
		document: { createElement, getElementById: id => nodes[id] },
		Blob, URL: { createObjectURL(blob) { saved = blob; return "blob:local"; }, revokeObjectURL() {} },
		setTimeout: fn => fn(),
	}, { timeout: 2000 });
	const report = () => {
		nodes.out.click();
		return saved.text();
	};
	assert.equal((await report()).match(/\| Pendiente \|/g).length, 6);
	nodes.cube.value = "2,0";
	nodes.posts.value = "12";
	nodes.posts.oninput();
	assert.equal(nodes.ok.disabled, true);
	assert.match(await report(), /escala de ×2/);
	nodes.cube.value = "<script>";
	nodes.cube.oninput();
	assert.doesNotMatch(await report(), /<script>/);
	nodes.cube.value = "1";
	nodes.posts.value = "6";
	nodes.posts.oninput();
	for (let i = 0; i < 6; i++) {
		(i === 4 ? nodes.review : nodes.ok).click();
		nodes.next.click();
	}
	const result = await report();
	assert.equal(result.match(/\| Coincide \|/g).length, 5);
	assert.match(result, /Relieve \| Revisar/);
	assert.deepEqual(result.match(/--focus \w+/g), ["--focus Z001_0006"]);
	nodes.posts.value = "7";
	nodes.posts.oninput();
	assert.equal(nodes.counter.textContent, "5 de 6 revisados");
	assert.match(nodes.readout.textContent, /difieren/);
});
