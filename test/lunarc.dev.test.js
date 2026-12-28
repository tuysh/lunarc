import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import net from "node:net";
import test from "node:test";
import { setTimeout as delay } from "node:timers/promises";

import { launcher, sandbox } from "./lunarc.fixture.js";

async function reserve(port = 0) {
	const server = net.createServer().listen(port, "127.0.0.1");
	await once(server, "listening");
	return server;
}

async function availablePair() {
	for (let attempt = 0; attempt < 20; attempt++) {
		const first = await reserve();
		try {
			const { port } = first.address();
			if (port === 65535) continue;
			const second = await reserve(port + 1);
			second.close();
			return port;
		} catch (err) {
			if (err.code !== "EADDRINUSE") throw err;
		} finally {
			first.close();
		}
	}
	throw new Error("No consecutive ports available");
}

async function eventually(check, reason) {
	const deadline = Date.now() + 10000;
	while (Date.now() < deadline) {
		if (await check()) return;
		await delay(60);
	}
	assert.fail(reason());
}

test("real dev session serves distinct maps, recompiles edits, recovers from type errors and releases ports", {
	skip: process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 for live Rojo tests",
	timeout: 150000,
}, async (t) => {
	const { file, ok, read, write } = sandbox(t);
	const port = await availablePair();
	ok(["new", "islas", "--yes", "--template", "multiplace", "--port", String(port), "--install"], { timeout: 90000 });
	const cwd = file("islas");
	const proc = spawn(launcher, ["dev"], { cwd, stdio: ["ignore", "pipe", "pipe"] });
	const exited = once(proc, "exit");
	let log = "";
	for (const stream of [proc.stdout, proc.stderr]) stream.on("data", (data) => { log += data.toString(); });
	const wait = (check) => eventually(async () => {
		assert.equal(proc.exitCode, null, log);
		return check();
	}, () => log);
	try {
		await wait(() => log.includes("Watching") && (log.match(/Rojo server listening/g) ?? []).length === 2);
		for (const [i, name] of ["lobby", "game"].entries()) {
			const response = await fetch(`http://127.0.0.1:${port + i}/api/rojo`, { signal: AbortSignal.timeout(3000) });
			assert.equal(response.status, 200);
			assert(Buffer.from(await response.arrayBuffer()).includes(`islas-${name}`));
		}
		assert(JSON.parse(ok(["check", "--json"], { cwd })).ok);
		const output = () => read("islas/out/shared/config.luau");
		write("islas/src/shared/config.ts", 'export const projectName = "cambio";\n');
		await wait(() => output().includes("cambio"));
		write("islas/src/shared/config.ts", "export const projectName: string = 42;\n");
		await wait(() => log.includes("TS2322"));
		write("islas/src/shared/config.ts", 'export const projectName = "corregido";\n');
		await wait(() => output().includes("corregido"));
	} finally {
		if (proc.exitCode === null) proc.kill("SIGINT");
		const [code] = await exited;
		assert.equal(code, 130, log);
	}
	assert.deepEqual(fs.readdirSync(cwd).filter((p) => p.startsWith(".lunarc")), []);
	for (const p of [port, port + 1]) (await reserve(p)).close();
});
