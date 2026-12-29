// A process-level stand-in for curl. No DNS, HTTP or real credential.
import assert from "node:assert/strict";
import fs from "node:fs";

import { sandbox } from "./lunarc.fixture.js";

export const key = "fixture-only-api-key-NoRealAccess";

export function cloud(t) {
	const world = sandbox(t);
	const { file, write, cli, read } = world;
	write("socket/curl", "#!" + process.execPath + "\n" + fakeCurl.toString() + "\nfakeCurl();\n", 0o755);
	write("responses", "[]");
	write("calls", "");
	const env = {
		HOME: file("Home"),
		PATH: file("socket") + ":" + process.env.PATH,
		ROBLOX_API_KEY: key,
		SSLKEYLOGFILE: file("not allowed"),
		FIXTURE: world.dir,
	};
	const requests = () => read("calls").split("\n").filter(Boolean).map(s => JSON.parse(s));
	function simulate(...responses) {
		write("responses", JSON.stringify(responses));
	}
	function check(args, expected = 0, options = {}) {
		const result = cli([...args, "--json"], {
			timeout: 30000, ...options, env: { ...env, ...options.env },
		});
		assert.equal(result.status, expected, args.join(" ") + "\n" + result.stderr + "\n" + result.stdout);
		assert.ok(!(result.stdout + result.stderr).includes(key));
		assert.ok(!fs.existsSync(file("not allowed")));
		return JSON.parse(result.stdout);
	}
	return { ...world, env, check, requests, simulate };
}

// Copied into the temporary executable by cloud().
function fakeCurl() {
	const fs = require("node:fs");
	const crypto = require("node:crypto");
	const assert = require("node:assert/strict");
	const root = process.env.FIXTURE;
	const args = process.argv.slice(2);
	const value = name => {
		const index = args.indexOf("--" + name);
		assert.ok(index >= 0, name);
		return args[index + 1];
	};
	const credential = fs.readFileSync(0, "utf8").trim();
	assert.equal(credential, "x-api-key: fixture-only-api-key-NoRealAccess");
	assert.equal(process.env.ROBLOX_API_KEY, undefined);
	assert.equal(process.env.SSLKEYLOGFILE, undefined);
	assert.ok(!args.join(" ").includes(credential.split(" ")[1]));
	assert.equal(args[0], "-q");
	assert.equal(value("proto"), "=https");
	assert.equal(value("header"), "@-");
	assert.equal(value("retry"), "0");
	assert.equal(value("max-redirs"), "0");
	assert.ok(!args.some(v => ["--location", "-L", "--location-trusted", "--insecure", "-k"].includes(v)));
	assert.equal(value("write-out"), "\n%{http_code}");
	const method = value("request"), url = value("url");
	assert.match(url, /^https:\/\/apis\.roblox\.com\/assets\/v1\/(?:assets(?:\/[1-9]\d*)?|operations\/[\w-]+)$/);
	const entry = { method, url };
	const replies = JSON.parse(fs.readFileSync(root + "/responses", "utf8"));
	const next = replies.shift();
	fs.writeFileSync(root + "/responses", JSON.stringify(replies));
	if (method !== "GET") {
		assert.ok(["PATCH", "POST"].includes(method));
		const meta = value("form-string");
		assert.ok(meta.startsWith("request="));
		entry.metadata = JSON.parse(meta.slice(8));
		const [, name, mime] = value("form").match(/^fileContent=@(data\.[a-z0-9]+);type=([a-z0-9+./-]+)$/);
		entry.mime = mime;
		if (next?.replace) fs.writeFileSync(next.replace, "new input after inspection");
		const bytes = fs.readFileSync(name);
		assert.equal(fs.statSync(".").mode & 0o077, 0);
		entry.bytes = bytes.length;
		entry.sha256 = crypto.createHash("sha256").update(bytes).digest("hex");
		entry.temp = process.cwd();
	} else {
		assert.ok(!args.includes("--form") && !args.includes("--form-string"));
	}
	fs.appendFileSync(root + "/calls", JSON.stringify(entry) + "\n");
	if (!next) process.exit(90);
	process.stderr.write("Private error body. " + credential);
	if (next.exit) process.exit(next.exit);
	const response = next.body ?? JSON.stringify(next.data);
	process.stdout.write(response + "\n" + (next.status ?? 200));
}
