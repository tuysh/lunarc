import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

// Executed in a separate stdio process. Record each invocation, never contact Roblox.
function gateway() {
	const fs = require("node:fs");
	const input = require("node:readline").createInterface({ input: process.stdin });
	const mode = process.env.MODE;
	const secret = "PRIVATE-HEADER-AND-BODY";
	const files = mode === "unsupported" ? { type: "array" } : {
		type: "array",
		items: {
			type: "object",
			properties: { field_name: { type: "string" }, file_path: { type: "string" }, content_type: { type: "string" } },
			required: ["field_name", "file_path"],
		},
	};
	let lists = 0;
	input.on("line", (line) => {
		const { id, method, params } = JSON.parse(line);
		const send = (result) => console.log(JSON.stringify({ jsonrpc: "2.0", id, result }));
		const text = (value) => send({ content: [{ type: "text", text: JSON.stringify(value) }] });
		if (method === "initialize") {
			send({ protocolVersion: "2025-11-25", capabilities: { tools: {} }, serverInfo: { name: "Studio" } });
		} else if (method === "tools/list") {
			const first = [{ name: "list_roblox_studios" }, { name: "get_permissions" }];
			const last = [{
				name: "open_cloud_invoke",
				inputSchema: { type: "object", properties: { files, body: { type: "string" } } },
			}];
			send(params.cursor ? { tools: last } : { tools: first, nextCursor: "cloud" });
		} else if (method === "tools/call") {
			fs.appendFileSync(process.env.EVENTS, JSON.stringify(params) + "\n");
			if (params.name === "list_roblox_studios") {
				const studio = {
					id: "{id-1}", name: "Isla del Café",
					place_id: mode === "local" ? 0 : 230,
					creator: { groupId: "590" },
				};
				const studios = [studio];
				if (mode === "multiple") studios.push({ studio_id: "id-2", name: "Isla del Café", placeId: 235 });
				text({ studios: mode === "slow" && !lists++ ? [] : studios });
			} else if (params.name === "get_permissions") {
				if (mode === "preflight-timeout") return;
				if (mode === "changed") fs.appendFileSync(process.env.MODEL, "changed");
				const scopes = ["asset:read"];
				if (mode !== "denied") scopes.push("asset:write");
				send({ structuredContent: { scopes, upload_directories: mode === "listed" ? [secret] : [], private: secret } });
			} else if (params.name === "open_cloud_invoke") {
				const args = params.arguments;
				if (args.method === "GET") {
					const body = JSON.stringify({ path: "operations/a-b", done: true, response: { path: "assets/402" } });
					text({ statusCode: 200, body });
				} else if (mode === "folder") {
					send({ isError: true, content: [{ type: "text", text: secret + " is not a file or inside a directory shared with the Assistant" }] });
				} else if (mode === "rpc") {
					console.log(JSON.stringify({ jsonrpc: "2.0", id, error: { code: -32001, message: secret + " permission denied" } }));
				} else if (mode === "403") {
					text({ statusCode: 403, body: secret });
				} else if (mode === "malformed") {
					text({ success: true, body: secret });
				} else if (mode === "timeout") {
					setInterval(() => {}, 5000);
				} else {
					text({ path: "operations/a-b" });
				}
			} else {
				process.exit(9);
			}
		}
	});
}

const filename = "Puente pequeño.fbx";
const source = "; FBX 7.4.0 project file\nFBXHeaderExtension:  {\n}\n";
const studioPath = String.raw`C:\Models\Las Islas\Puente pequeño.fbx`;
const selected = ["--studio-id", "{id-1}", "--studio-path", studioPath, "--owner", "group:590"];
const args = ["mcp", "upload", filename, "--json"];
const apply = [...args, ...selected, "--apply"];

function mock(t) {
	const { cli, file, ok, read, write } = sandbox(t);
	const env = { XDG_CONFIG_HOME: file("home"), EVENTS: file("events"), MODEL: file("game", filename) };
	write("studio-mcp", `#!/usr/bin/env node\n(${gateway.toString()})();\n`, 0o755);
	write("events", "");
	ok(["new", "game", "--language", "luau", "--mcp", "tuxblox", "--gateway", file("studio-mcp"), "--yes"], { env });
	write("game/" + filename, source);
	const run = (argv, mode = "", status = 0) => {
		write("events", "");
		const result = cli(argv, { cwd: file("game"), env: { ...env, MODE: mode } });
		assert.equal(result.status, status, `${mode} ${result.stderr} ${result.stdout}`);
		assert.doesNotMatch(result.stdout + result.stderr, /PRIVATE-HEADER-AND-BODY/);
		return JSON.parse(result.stdout);
	};
	const events = () => read("events").trim().split("\n").filter(Boolean).map((s) => JSON.parse(s));
	return { run, events, file };
}

test("the offline upload preview needs neither a game nor a configured transport", (t) => {
	const { file, ok, cli, write } = sandbox(t);
	write(filename, source);
	const result = JSON.parse(ok(args));
	assert.equal(result.mode, "preview");
	assert.equal(result.uploadAttempted, false);
	assert.equal(result.model.sha256, createHash("sha256").update(source).digest("hex"));
	assert.equal(result.model.name, "Puente pequeño");
	assert.equal(result.request, null);
	assert.equal(result.permissions, null);
	fs.symlinkSync(file(filename), file("linked.fbx"));
	write("empty.glb", "");
	write("other.fbx", "not FBX");
	write("other.glb", "glTF");
	write("huge.glb", "glTF");
	fs.truncateSync(file("huge.glb"), 20000001);
	for (const bad of ["empty.glb", "linked.fbx", "other.glb", "other.fbx", "huge.glb", "."]) {
		assert.notEqual(cli(["mcp", "upload", bad]).status, 0);
	}
	for (const extra of [
		["--apply"], ["--apply", "--check"], ["--apply", "--owner", "user:1"], ["--owner", "root"],
		["--studio-path", "relative.fbx"], ["--studio-path", "/wrong.fbx"], ["--yes"],
	]) {
		assert.notEqual(cli([...args, ...extra]).status, 0);
	}
});

test("mcp test is read-only, studios lists sessions, and checking an empty list does not claim file access", (t) => {
	const { run, events } = mock(t);
	const test = run(["mcp", "test", "--json"]);
	assert.ok(test.ok);
	assert.deepEqual(events(), []);
	const windows = run(["mcp", "studios", "--json"], "multiple");
	assert.equal(windows.studios[1].placeId, "235");
	assert.deepEqual(events().map((call) => call.name), ["list_roblox_studios"]);
	assert.ok(run(["mcp", "studios", "--json"], "slow").ok);
	assert.equal(events().length, 2);
	const check = run([...args, "--check"]);
	assert.equal(check.mode, "check");
	assert.equal(check.studio.id, "{id-1}");
	assert.equal(check.permissions.uploadDirectories, "empty");
	assert.match(check.sharingHint, /No confirma ni descarta/);
	assert.equal(check.uploadAttempted, false);
	assert.equal(check.permissions.read, "allowed");
	assert.equal(check.permissions.write, "allowed");
	assert.deepEqual(events(), [
		{ name: "list_roblox_studios", arguments: {} },
		{ name: "get_permissions", arguments: { studio_id: "{id-1}" } },
	]);
	const ready = run([...args, ...selected, "--check"], "listed");
	assert.equal(ready.permissions.uploadDirectories, "listed");
	assert.equal(ready.request.files[0].file_path, studioPath);
	assert.equal(events().length, 2);
});

test("one explicit POST is allowed after empty upload_directories and a separate GET reads the receipt", (t) => {
	const { run, events } = mock(t);
	const result = run([...apply, "--description", "Puente para el puerto"], "multiple");
	assert.equal(result.mode, "upload");
	assert.equal(result.uploadAttempted, true);
	assert.equal(result.receipt.done, false);
	assert.equal(result.receipt.operation, "a-b");
	assert.deepEqual(events().map((call) => call.name), ["list_roblox_studios", "get_permissions", "open_cloud_invoke"]);
	const request = events().at(-1).arguments;
	assert.deepEqual(request, result.request);
	assert.equal(request.method, "POST");
	assert.equal(request.studio_id, "{id-1}");
	assert.equal(request.endpoint, "/assets/v1/assets");
	assert.deepEqual(request.scopes, ["asset:read", "asset:write"]);
	assert.deepEqual(request.files, [{ field_name: "fileContent", file_path: studioPath, content_type: "model/fbx" }]);
	assert.deepEqual(JSON.parse(JSON.parse(request.body).request), {
		assetType: "Model", displayName: "Puente pequeño", description: "Puente para el puerto",
		creationContext: { creator: { groupId: "590" } },
	});
	const status = run(["mcp", "operation", "operations/a-b", "--studio-id", "{id-1}", "--json"]);
	assert.equal(status.receipt.done, true);
	assert.equal(status.receipt.assetId, "402");
	assert.deepEqual(events().map((call) => call.name), ["list_roblox_studios", "open_cloud_invoke"]);
	assert.deepEqual(events().at(-1).arguments, {
		studio_id: "{id-1}", method: "GET", endpoint: "/assets/v1/operations/a-b", scopes: ["asset:read"],
	});
});

test("ambiguous, local, mismatched or unapproved targets and changed files cannot cause a POST", (t) => {
	const { run, events } = mock(t);
	for (const [argv, mode, reason] of [
		[[...apply, "--sha256", "0".repeat(64)], "", /SHA-256/],
		[[...args, "--check"], "multiple", /varias ventanas/],
		[apply, "denied", /asset:write/],
		[apply, "local", /publicada/],
		[apply.map((arg) => arg === "{id-1}" ? "gone" : arg), "", /ventana/],
		[apply.map((arg) => arg === "group:590" ? "user:590" : arg), "", /propietario/],
		[apply, "unsupported", /esquema/],
		[apply, "changed", /cambió/],
	]) {
		const error = run(argv, mode, 1);
		assert.match(error.error, reason);
		assert.equal(error.uploadAttempted, false);
		assert.ok(!events().some((event) => event.name === "open_cloud_invoke"));
	}
});

test("Studio folder errors, lost replies and HTTP errors never retry or expose private fields", (t) => {
	const { run, events } = mock(t);
	const before = run([...apply, "--timeout", "2"], "preflight-timeout", 1);
	assert.equal(before.uploadAttempted, false);
	assert.match(before.error, /Sin respuesta/);
	assert.doesNotMatch(before.error, /No se repetirá/);
	assert.ok(!events().some(event => event.name === "open_cloud_invoke"));
	for (const mode of ["folder", "403", "rpc", "malformed", "timeout"]) {
		// The timer covers process startup and tool discovery as well as
		// the POST. Allow time to reach the deliberately missing reply,
		// even when Blender is rendering in a parallel test.
		const report = run([...apply, "--timeout", "5"], mode, 1);
		assert.equal(report.ok, false);
		assert.equal(report.uploadAttempted, true, mode + " " + report.error);
		assert.match(report.error, /No se repetirá/);
		if (mode === "folder") assert.match(report.error, /Save.*Add files/);
		if (mode === "timeout") assert.match(report.error, /Sin respuesta/);
		assert.equal(events().filter((event) => event.arguments.method === "POST").length, 1);
	}
});
