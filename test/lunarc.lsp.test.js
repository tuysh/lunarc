import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import test from "node:test";
import { pathToFileURL } from "node:url";

import { launcher, sandbox } from "./lunarc.fixture.js";

function frame(message) {
	const body = JSON.stringify({ jsonrpc: "2.0", ...message });
	return "Content-Length: " + Buffer.byteLength(body) + "\r\n\r\n" + body;
}

async function* messages(stdout) {
	let bytes = Buffer.alloc(0);
	for await (const chunk of stdout) {
		bytes = Buffer.concat([bytes, chunk]);
		while (bytes.length) {
			const end = bytes.indexOf("\r\n\r\n");
			if (end < 0) break;
			const header = bytes.subarray(0, end).toString();
			const size = Number(/^Content-Length: (\d+)/i.exec(header)?.[1]);
			assert(size > 0, header);
			if (bytes.length < end + 4 + size) break;
			yield JSON.parse(bytes.subarray(end + 4, end + 4 + size));
			bytes = bytes.subarray(end + 4 + size);
		}
	}
	assert.equal(bytes.length, 0, "unexpected text on the JSON-RPC stream");
}

// Wait for initialize before sending initialized, and for shutdown before exit.
// In particular, Luau LSP can prioritize shutdown over other pending requests.
async function connect(root, language, { flags = [], probe } = {}) {
	const child = spawn(launcher, ["lsp", root, "--stdio", ...flags], { timeout: probe ? 30000 : 12000 });
	const closed = once(child, "close");
	const rootUri = pathToFileURL(root).href;
	const shutdown = () => child.stdin.write(frame({ id: 2, method: "shutdown", params: null }));
	let stderr = "";
	let state = "starting";
	child.stderr.on("data", chunk => { stderr += chunk; });
	try {
		child.stdin.write(frame({ id: 1, method: "initialize", params: { processId: null, rootUri, capabilities: {} } }));
		for await (const message of messages(child.stdout)) {
			if (message.method === "window/showMessage" && message.params?.type === 1) assert.fail(message.params.message);
			if (probe && state === "pending" && message.method === "textDocument/publishDiagnostics" &&
				message.params.uri === probe.uri && message.params.diagnostics.length) {
				assert(message.params.diagnostics.some(diag => diag.message.includes("null") &&
					diag.range.start.line === 1 && diag.source === "sloptor"), JSON.stringify(message.params));
				state = "ready";
				shutdown();
			}
			if (message.method) continue;
			assert(!message.error, JSON.stringify(message));
			if (message.id === 1) {
				assert.equal(state, "starting");
				assert(message.result.capabilities.textDocumentSync);
				assert.match(message.result.serverInfo.name, language === "luau" ? /luau/i : /sloptor/i);
				state = "ready";
				child.stdin.write(frame({ method: "initialized", params: {} }));
				if (probe) {
					state = "pending";
					child.stdin.write(frame({ method: "textDocument/didOpen", params: { textDocument: probe } }));
				} else {
					shutdown();
				}
			} else if (message.id === 2) {
				assert.equal(state, "ready");
				assert.equal(message.result, null);
				state = "stopped";
				child.stdin.end(frame({ method: "exit", params: null }));
			}
		}
		assert.deepEqual(await closed, [0, null], stderr);
		assert.equal(state, "stopped", stderr);
	} finally {
		child.kill();
	}
}

test("lsp owns stdio, resolves the nearest game and never hands credentials to the editor server", (t) => {
	const { ok, file, cli, write } = sandbox(t);
	ok(["new", "Juego local", "--yes", "--language", "typescript"]);
	write("sloptor de prueba", '#!/bin/sh\n[ -z "$ROBLOX_API_KEY" ] && [ -f lunarc.toml ] && printf "%s\\n" "$@"\n', 0o755);
	const options = {
		cwd: file("Juego local/src/shared"),
		env: { LUNARC_BIN: file("sloptor de prueba"), ROBLOX_API_KEY: "test-only" },
	};
	const args = ok(["lsp", "--stdio"], options).trim().split("\n");
	assert.deepEqual(args.filter(arg => !arg.endsWith(".json")), ["lsp", "--project", "--rojo", "--stdio"]);
	assert.match(args[4], /\.lunarc-lsp-[^/]+\.json$/);
	assert(!fs.readdirSync(file("Juego local")).some(name => name.startsWith(".lunarc-")));
	assert(!fs.existsSync(file("Juego local/out")));
	assert.notEqual(cli(["lsp", "--port", "1234"], options).status, 0);
	const missing = cli(["lsp", "Juego local"], { env: { LUNARC_BIN: file("absent") } });
	assert.notEqual(missing.status, 0);
	assert.match(missing.stderr, /Sloptor/);
	assert.equal(missing.stdout, "");
});

test("Luau LSP refuses missing definitions and does not follow a symlink to initialize a map", (t) => {
	const { ok, file, cli, dir } = sandbox(t);
	ok(["new", "Luau", "--yes", "--language", "luau"]);
	const args = ["lsp", "Luau", "--init-map", "--stdio"];
	const missing = cli(args, { env: { LUNARC_LUAU_TYPES: file("absent") } });
	assert.notEqual(missing.status, 0);
	assert.match(missing.stderr, /LUNARC_LUAU_TYPES/);
	assert(!fs.existsSync(file("Luau/.lunarc")));
	fs.symlinkSync(dir, file("Luau/.lunarc"));
	const denied = cli(args, { env: { LUNARC_LUAU_TYPES: file("Luau/lunarc.toml") } });
	assert.notEqual(denied.status, 0);
	assert.match(denied.stderr, /sourcemap\.json/);
	assert(!fs.existsSync(file("sourcemap.json")));
});

test("real Luau and TypeScript servers initialize and shut down cleanly through the Lunarc launcher", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 for the installed language servers",
	timeout: 60000,
}, async (t) => {
	const { ok, file, write, read } = sandbox(t);
	for (const [name, language, template] of [
		["Isla Ártica", "luau", "game"], ["Dos", "luau", "multiplace"], ["Scripts", "typescript", "game"],
	]) {
		ok(["new", name, "--template", template, "--language", language, "--yes"]);
		const start = (...flags) => connect(file(name), language, { flags });
		const path = name + "/.lunarc/sourcemap.json";
		await start();
		assert(!fs.existsSync(file(path)));
		await Promise.all([start("--init-map"), start("--init-map")]);
		if (name !== "Isla Ártica") {
			assert(!fs.existsSync(file(path)));
			continue;
		}
		assert.equal(JSON.parse(read(path)).name, name + "-main");
		const previous = read(path) + "\n\n";
		write(path, previous);
		await Promise.all([start("--init-map"), start("--init-map")]);
		assert.equal(read(path), previous);
	}
});

test("Sloptor checks unsaved overlays against inline places without acquiring the dev session's inputs", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 for the TypeScript toolchain",
	timeout: 150000,
}, async (t) => {
	const { ok, file, write, read } = sandbox(t);
	const project = "Árbol TS";
	ok(["new", project, "--template", "multiplace", "--language", "typescript", "--install", "--yes"],
		{ timeout: 90000 });
	for (const name of [".lunarc.tsconfig.json", ".lunarc-compiler.project.json"]) {
		write(project + "/" + name, "owned by dev");
	}
	const source = project + "/src/shared/config.ts";
	const original = read(source);
	const root = file(project);
	const before = fs.readdirSync(root);
	const probe = {
		uri: pathToFileURL(file(source)).href, languageId: "typescript", version: 1,
		text: original.trimEnd() + "\nexport const unsupported = null;\n",
	};
	await connect(root, "typescript", { probe });
	assert.equal(original, read(source));
	assert.deepEqual(fs.readdirSync(root), before);
	for (const name of [".lunarc.tsconfig.json", ".lunarc-compiler.project.json"]) {
		assert.equal(read(project, name), "owned by dev");
	}
});
