import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { once } from "node:events";
import net from "node:net";
import { setTimeout as delay } from "node:timers/promises";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

export const launcher = path.resolve(import.meta.dirname, "../lunarc");

export function sandbox(t) {
	const dir = fs.mkdtempSync(path.join(os.tmpdir(), "lunarc Linux "));
	t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
	const file = (...paths) => path.join(dir, ...paths);
	const read = (...paths) => fs.readFileSync(file(...paths), "utf8");
	const write = (name, text, mode = 0o644) => {
		fs.mkdirSync(path.dirname(file(name)), { recursive: true });
		fs.writeFileSync(file(name), text, { mode });
	};
	const cli = (args, { cwd = dir, input = "", env = {}, timeout = 10000 } = {}) =>
		spawnSync(launcher, args, { cwd, encoding: "utf8", timeout, input, env: { ...process.env, ...env } });
	const ok = (args, options) => {
		const result = cli(args, options);
		assert.equal(result.status, 0, `${args.join(" ")}\n${result.error ?? ""}\n${result.stderr}\n${result.stdout}`);
		return result.stdout;
	};
	return { dir, file, read, write, cli, ok };
}

export async function reserve(port = 0) {
	const server = net.createServer().listen(port, "127.0.0.1");
	await once(server, "listening");
	return server;
}

export async function availablePair() {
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

export async function eventually(check, reason, timeout = 10000) {
	const deadline = Date.now() + timeout;
	while (Date.now() < deadline) {
		if (await check()) return;
		await delay(60);
	}
	assert.fail(reason());
}
