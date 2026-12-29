import assert from "node:assert/strict";
import { execFile, spawnSync } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import https from "node:https";
import test from "node:test";
import { promisify } from "node:util";

import { launcher, sandbox } from "./lunarc.fixture.js";
import { key } from "./lunarc.cloud.fixture.js";

// Exercise the real curl multipart encoder, certificate verification and pipe
// against a loopback-only fixture. Production has no endpoint override.
test("curl transmits the reviewed place, image and header via HTTPS and declines redirects", {
	skip: process.env.LUNARC_E2E !== "1" && "enable LUNARC_E2E to test loopback HTTPS",
}, async t => {
	const { dir, file, write, ok } = sandbox(t);
	const curl = spawnSync("which", ["curl"], { encoding: "utf8" }).stdout.trim();
	assert.ok(curl.startsWith("/"));
	const cert = file("cert.pem");
	const generated = spawnSync("openssl", ["req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
		"-subj", "/CN=localhost", "-addext", "subjectAltName=IP:127.0.0.1", "-keyout", file("key.pem"), "-out", cert],
	{ encoding: "utf8" });
	assert.equal(generated.status, 0, generated.stderr);
	const received = [];
	const server = https.createServer({ key: fs.readFileSync(file("key.pem")), cert: fs.readFileSync(cert) }, (req, res) => {
		const chunks = [];
		req.on("data", b => chunks.push(b));
		req.on("end", () => {
			received.push({ url: req.url, method: req.method, headers: req.headers, bytes: Buffer.concat(chunks) });
			res.setHeader("Content-Type", "application/json");
			if (req.url === "/assets/v1/assets" && req.method === "POST") {
				res.end(JSON.stringify({ path: "operations/image-check", done: true, response: {
					assetId: "908", assetType: "Image", creationContext: { creator: { groupId: "1234" } },
				} }));
			} else if (received.length > 1) {
				res.writeHead(307, { Location: "/never" });
				res.end("untrusted private response");
			} else {
				res.end(JSON.stringify({ path: "operations/local-check" }));
			}
		});
	});
	server.listen(0, "127.0.0.1");
	await once(server, "listening");
	t.after(() => { server.closeAllConnections(); server.close(); });
	write("bin/curl", "#!" + process.execPath + "\n" +
		"const args=process.argv.slice(2), i=args.indexOf('--url')+1;\n" +
		"if (!i || !args[i].startsWith('https://apis.roblox.com/assets/v1/')) process.exit(81);\n" +
		"args[i]='https://127.0.0.1:" + server.address().port + "' + new URL(args[i]).pathname;\n" +
		"args.push('--noproxy', '*', '--cacert', " + JSON.stringify(cert) + ");\n" +
		"process.exit(require('node:child_process').spawnSync(" + JSON.stringify(curl) + ",args,{stdio:'inherit'}).status ?? 82);\n", 0o755);
	// A user-level curl configuration must not add requests, redirection or headers.
	write("Home/.curlrc", "location\nheader = \"X-Should-Not-Exist: unwanted\"\n");
	const env = { ...process.env, ROBLOX_API_KEY: key, PATH: file("bin") + ":" + process.env.PATH,
		HOME: file("Home"), CURL_HOME: file("Home") };
	ok(["new", "Café", "--language", "luau", "--yes"]);
	fs.appendFileSync(file("Café/lunarc.toml"), "\n[publish.test]\nplaces = { main = 321 }\n");
	ok(["build", "Café"]);
	const plan = JSON.parse(ok(["publish", "Café", "--env", "test", "--json"]));
	const run = args => promisify(execFile)(launcher, ["publish", "Café", "--env", "test", "--json", ...args],
		{ env, cwd: dir, timeout: 20000 });
	const reply = JSON.parse((await run(["--apply", "--confirm", plan.confirmation])).stdout);
	assert.equal(reply.state, "pending");
	const [patch] = received;
	assert.equal(patch.method, "PATCH");
	assert.equal(patch.url, "/assets/v1/assets/321");
	assert.equal(patch.headers["x-api-key"], key);
	assert.equal(patch.headers["x-should-not-exist"], undefined);
	const form = await new Response(patch.bytes, { headers: { "content-type": patch.headers["content-type"] } }).formData();
	assert.deepEqual(JSON.parse(form.get("request")), { assetId: 321, assetType: "Place", published: false });
	const data = form.get("fileContent");
	assert.equal(data.type, "application/xml");
	assert.deepEqual(Buffer.from(await data.arrayBuffer()), fs.readFileSync(file("Café/dist/main.rbxlx")));
	await assert.rejects(run(["--operation", reply.operation]), e => {
		assert.equal(e.code, 1);
		assert.equal(JSON.parse(e.stdout).failure.status, 307);
		assert.doesNotMatch(e.stdout + e.stderr, /untrusted private response|fixture-only/);
		return true;
	});
	assert.deepEqual(received.map(r => r.url), ["/assets/v1/assets/321", "/assets/v1/operations/local-check"]);
	fs.appendFileSync(file("Café/lunarc.toml"), '\n[assets]\nowner = "group:1234"\n');
	const png = fs.readFileSync(new URL("../docs/assets/calibracion.png", import.meta.url));
	write("Café/assets/Árbol.png", png);
	const args = ["assets", "Café", "--json"];
	const review = JSON.parse(ok(args));
	const sync = await promisify(execFile)(launcher, [...args, "--apply", "--confirm", review.confirmation],
		{ env, cwd: dir, timeout: 20000 });
	assert.equal(JSON.parse(sync.stdout).state, "synced");
	assert.equal(received.length, 3);
	const post = received[2];
	assert.equal(post.url, "/assets/v1/assets");
	assert.equal(post.method, "POST");
	assert.equal(post.headers["x-api-key"], key);
	assert.equal(post.headers["x-should-not-exist"], undefined);
	const image = await new Response(post.bytes, { headers: { "content-type": post.headers["content-type"] } }).formData();
	assert.deepEqual(JSON.parse(image.get("request")), {
		assetType: "Image", displayName: "Árbol", description: "", creationContext: { creator: { groupId: "1234" } },
	});
	assert.equal(image.get("fileContent").type, "image/png");
	assert.deepEqual(Buffer.from(await image.get("fileContent").arrayBuffer()), png);
});
