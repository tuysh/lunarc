import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import test from "node:test";
import { Script } from "node:vm";

// Exercise the actual local file handler with a controlled, asynchronous
// decoder. The browser must not decode an image until its header fits.
const page = fs.readFileSync(new URL("../crates/lunarc/templates/model/compare.html", import.meta.url), "utf8");
const script = page.match(/<script>([\s\S]*?)<\/script>/)[1];
const handler = script.slice(script.indexOf("function dimensions("), script.indexOf('el("compareShot").onclick'));

function fixture() {
	const error = {hidden: true};
	const decoded = [];
	const env = {
		Blob, input: {}, current: 0, upload: 0, shots: [null, null, null],
		el(id) {
			assert.equal(id, "fileError");
			return error;
		},
		stage: {scrollIntoView() {}},
		switchPair() { error.hidden = true; },
		async createImageBitmap(blob) {
			const image = { width: 2, height: 3, type: blob.type, closed: false, close() { this.closed = true; } };
			decoded.push(image);
			return image;
		},
	};
	env.shotSets = [env.shots];
	new Script(handler).runInNewContext(env);
	async function choose(buffer, size = buffer.length) {
		env.input.files = [{name: "private.png", size, arrayBuffer: async () => Uint8Array.from(buffer).buffer}];
		await env.input.onchange();
	}
	return { env, error, decoded, choose };
}

// Only the header is needed for the mock decoder.
const png = Buffer.from("89504e470d0a1a0a0000000d494844520000000200000003", "hex");
const jpg = Buffer.from("ffd8ffe000040000ffc20008080003000201", "hex");

test("the comparison page checks PNG/JPEG content and dimensions before decoding a screenshot", async () => {
	const hash = createHash("sha256").update(script).digest("base64");
	assert.ok(page.includes("script-src 'sha256-" + hash + "'"));
	assert.ok(page.includes("default-src 'none'"));
	new Script(script);
	const { env, error, decoded, choose } = fixture();
	await choose(png);
	assert.equal(decoded[0].type, "image/png");
	assert.equal(env.shots[0].image, decoded[0]);
	await choose(jpg);
	assert.equal(decoded[0].closed, true);
	assert.equal(env.shots[0].image.type, "image/jpeg");
	assert.equal(env.shots[0].mix, 50);
	assert.equal(error.hidden, true);
	for (const [w, h] of [[0, 3], [8193, 2], [4097, 4096]]) {
		const large = Buffer.from(png);
		large.writeUInt32BE(w, 16);
		large.writeUInt32BE(h, 20);
		await choose(large);
		assert.equal(error.hidden, false);
	}
	await choose(png, 16 * 1024 * 1024 + 1);
	await choose(Buffer.from("<svg/>"));
	await choose(Buffer.from("ffd8ffffe00000", "hex"));
	for (let n = 0; n < jpg.length; n++) await choose(jpg.subarray(0, n));
	assert.equal(decoded.length, 2);
	assert.equal(env.shots[0].image, decoded[1]);
	assert.equal(decoded[1].closed, false);
	assert.doesNotMatch(error.textContent, /private/);
});

test("a pending screenshot cannot switch views or replace a newer selection", async () => {
	const { env, choose, error } = fixture();
	const pending = Promise.withResolvers();
	const started = Promise.withResolvers();
	const decode = env.createImageBitmap;
	env.createImageBitmap = async () => {
		started.resolve();
		return pending.promise;
	};
	const first = choose(png);
	await started.promise;
	env.createImageBitmap = decode;
	await choose(jpg);
	env.current = 1;
	let closed = false;
	pending.resolve({width: 2, height: 3, close() { closed = true; }});
	await first;
	assert.ok(closed);
	assert.equal(env.shots[0].image.type, "image/jpeg");
	assert.equal(env.shots[1], null);
	assert.equal(error.hidden, true);
});

test("all pieces share a capture budget without overwriting the active angle", async () => {
	const { env, choose, error, decoded } = fixture();
	await choose(jpg);
	const valid = env.shots[0];
	env.shotSets.push(Array.from({ length: 3 }, () => ({ image: { width: 4096, height: 4096 } })));
	await choose(png);
	assert.equal(decoded.length, 1);
	assert.equal(env.shots[0], valid);
	assert.equal(valid.image.closed, false);
	assert.match(error.textContent, /48 megapíxeles/);
	env.shotSets[1].pop();
	await choose(png);
	assert.equal(decoded.length, 2);
	assert.equal(valid.image.closed, true);
	assert.equal(error.hidden, true);
});
