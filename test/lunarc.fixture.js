import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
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
