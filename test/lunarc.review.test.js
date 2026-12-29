import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

function example(t) {
	const ctx = sandbox(t);
	const { ok, read, write } = ctx;
	ok(["new", "islas", "--language", "luau", "--template", "tutorial", "--yes"]);
	ok(["build", "islas"]);
	const config = "islas/src/shared/config.luau";
	const original = read("islas/dist/main.rbxlx");
	const edit = original.replace("gap = 4", "gap = 6");
	assert.notEqual(edit, original);
	write("copia de Studio.rbxlx", edit);
	const args = ["syncback", "islas", "-i", "copia de Studio.rbxlx", "--base", "islas/dist/main.rbxlx"];
	return { ...ctx, original, edit, config, args };
}

test("three-way review shows only incoming scripts, exports a checked Git patch and preserves local-only edits", t => {
	const { args, config, file, cli, ok, read, write } = example(t);
	const source = read(config);
	const server = "islas/src/server/main.server.luau";
	const local = read(server) + "-- LOCAL_ONLY\n";
	write(server, local);
	const expected = {
		place: "main", dryRun: true, scope: "scripts", compared: 3, changed: true, ready: 1, alreadyApplied: 0, blocked: 0,
		changes: [{ path: ["ReplicatedStorage", "Shared", "config"], file: "src/shared/config.luau", status: "ready" }],
	};
	assert.deepEqual(JSON.parse(ok([...args, "--json"])), expected);
	const report = cli([...args, "--fail-on-change"]);
	assert.equal(report.status, 1);
	assert.match(report.stdout, /Listo.*src\/shared\/config.luau/);
	assert.doesNotMatch(report.stdout + report.stderr, /gap =|LOCAL_ONLY|projectName =/);
	const patch = ok([...args, "--patch"]);
	assert.match(patch, /^diff --git a\/src\/shared\/config.luau b\/src\/shared\/config.luau/);
	assert.match(patch, /-\s*gap = 4/);
	assert.match(patch, /\+\s*gap = 6/);
	assert.doesNotMatch(patch, /LOCAL_ONLY|\/tmp\/|lunarc-review-/);
	assert.equal(read(config), source);
	assert.equal(read(server), local);
	const apply = (...flags) => execFileSync("git", ["apply", ...flags, "-"], { cwd: file("islas"), input: patch });
	apply("--check");
	apply();
	assert.equal(read(config), source.replace("gap = 4", "gap = 6"));
	assert.equal(read(server), local);
	assert.equal(ok([...args, "--patch"]), "");
	const result = JSON.parse(ok([...args, "--json"]));
	assert.equal(result.alreadyApplied, 1);
	assert.equal(result.changes[0].status, "alreadyApplied");
	assert.equal(result.ready, 0);
});

test("conflicting edits block the entire patch even when another file is ready", t => {
	const { args, cli, config, edit, read, write } = example(t);
	const local = read(config).replace("gap = 4", "gap = 7");
	write(config, local);
	const server = read("islas/src/server/main.server.luau");
	assert(edit.includes(server));
	write("copia de Studio.rbxlx", edit.replace(server, server + '\nerror("STUDIO_ONLY")\n'));
	const outcome = cli([...args, "--json"]);
	assert.equal(outcome.status, 1, outcome.stderr);
	const review = JSON.parse(outcome.stdout);
	assert.equal(review.ready, 1);
	assert.equal(review.blocked, 1);
	assert.deepEqual(review.changes.map(i => i.status), ["conflict", "ready"]);
	const patch = cli([...args, "--patch"]);
	assert.equal(patch.status, 1);
	assert.equal(patch.stdout, "");
	assert.match(patch.stderr, /Conflicto con cambios locales/);
	assert.doesNotMatch(outcome.stdout + outcome.stderr + patch.stderr, /gap =|STUDIO_ONLY/);
	assert.equal(read(config), local);
	assert.equal(read("islas/src/server/main.server.luau"), server);
});

test("review validates options, unchanged data and file paths relative to the caller", t => {
	const { file, cli, ok, args, write, original } = example(t);
	const cwd = file("islas/src");
	write("copia de Studio.rbxlx", original);
	const report = JSON.parse(ok(["syncback", "-i", "../../copia de Studio.rbxlx",
		"--base", "../dist/main.rbxlx", "--fail-on-change", "--json"], { cwd }));
	assert.equal(report.changed, false);
	assert.deepEqual(report.changes, []);
	assert.equal(ok([...args, "--patch"]), "");
	ok(["new", "ts", "--yes", "--language", "typescript"]);
	for (const invalid of [
		[...args.slice(0, 4), "--patch"],
		[...args, "--patch", "--json"],
		[...args.slice(0, -1), "islas/lunarc.toml"],
		["syncback", "ts", ...args.slice(2)],
	]) {
		const result = cli(invalid);
		assert.equal(result.status, 2, result.stderr);
		assert.equal(result.stdout, "");
	}
	write("copia de Studio.rbxlx", "malformed");
	const bad = cli([...args, "--patch"]);
	assert.equal(bad.status, 2, bad.stderr);
	assert.equal(bad.stdout, "");
});

test("review rejects additions, deletions, ambiguous paths, changes to execution and broken Luau", t => {
	const { original, edit, args, config, cli, read, write } = example(t);
	const source = read(config);
	const start = '<Item class="ModuleScript" referent="2">';
	const module = original.slice(original.indexOf(start), original.indexOf("</Item>") + 7);
	assert(module.includes("gap = 4"));
	const extra = '<Item class="Folder" referent="99"><Properties><string name="Name">Shared</string></Properties></Item>';
	const cases = [
		[original.replace(module, ""), "removed"],
		[original.replace(module, module + module.replace('referent="2"', 'referent="99"').replace(">config<", ">../untrusted<")), "added"],
		[edit.replace('<Item class="Folder" referent="1">', extra + '<Item class="Folder" referent="1">'), "ambiguous"],
		[original.replace('class="ModuleScript"', 'class="Script"'), "properties"],
		[original.replace('>main</string>', '>main</string><bool name="Disabled">true</bool>'), "properties"],
		[original.replace("gap = 4", "gap = if then"), "invalidSyntax"],
	];
	for (const [xml, status] of cases) {
		write("copia de Studio.rbxlx", xml);
		const result = cli([...args, "--json"]);
		assert.equal(result.status, 1, status + result.stderr + result.stdout);
		const details = JSON.parse(result.stdout);
		assert.equal(details.blocked, 1, result.stdout);
		assert.equal(details.changes[0].status, status);
		const patch = cli([...args, "--patch"]);
		assert.equal(patch.status, 1, patch.stderr);
		assert.equal(patch.stdout, "");
		assert.doesNotMatch(patch.stderr + result.stdout, /gap =|local config/);
		assert.equal(read(config), source);
	}
});

test("a linked, moved or missing local file cannot become a patch destination", t => {
	const { file, cli, read, write, config, args } = example(t);
	const source = read(config);
	fs.renameSync(file(config), file("outside.luau"));
	const assertBlocked = () => {
		const report = cli([...args, "--json"]);
		assert.equal(report.status, 1, report.stderr);
		assert.equal(JSON.parse(report.stdout).changes[0].status, "unmapped");
		assert.equal(cli([...args, "--patch"]).stdout, "");
	};
	write("islas/src/shared/other.luau", source);
	assertBlocked();
	fs.symlinkSync(file("outside.luau"), file(config));
	assertBlocked();
	assert.equal(read("outside.luau"), source);
});

test("binary places, named maps and nested Unicode source paths produce a portable text patch", t => {
	const { file, read, cli, ok, write } = sandbox(t);
	ok(["new", "islas", "--language", "luau", "--template", "multiplace", "--yes"]);
	const manifest = "islas/lunarc.toml";
	fs.mkdirSync(file("islas/datos"));
	fs.renameSync(file("islas/src"), file("islas/datos/mis scripts"));
	write(manifest, read(manifest).replace('source = "src"', 'source = "datos/mis scripts"').replace("lobby.rbxlx", "lobby.rbxl"));
	const target = "islas/datos/mis scripts/shared/Área nueva.luau";
	const original = 'return "antes"\n';
	const saved = 'return "después"\n';
	write(target, original);
	ok(["build", "islas", "lobby"]);
	fs.copyFileSync(file("islas/dist/lobby.rbxl"), file("before.rbxl"));
	write(target, saved);
	ok(["build", "islas", "lobby"]);
	write(target, original);
	const args = ["syncback", "islas", "-i", "islas/dist/lobby.rbxl", "--base", "before.rbxl"];
	assert.equal(cli(args).status, 2);
	args.push("--place", "lobby");
	const report = JSON.parse(ok([...args, "--json"]));
	assert.equal(report.changes[0].file, "datos/mis scripts/shared/Área nueva.luau");
	assert.equal(report.ready, 1);
	const patch = ok([...args, "--patch"]);
	assert.equal(read(target), original);
	execFileSync("git", ["apply", "--check", "-"], { cwd: file("islas"), input: patch });
	execFileSync("git", ["apply", "-"], { cwd: file("islas"), input: patch });
	assert.equal(read(target), saved);
});

test("a concurrent save or a temporary directory inside sources cannot produce a patch", t => {
	const { cli, args, file, config, read, write } = example(t);
	const local = read(config);
	const tmp = file("islas/src/shared/work");
	fs.mkdirSync(tmp);
	const unsafe = cli([...args, "--patch"], { env: { TMPDIR: tmp } });
	assert.equal(unsafe.status, 2, unsafe.stderr);
	assert.match(unsafe.stderr, /TMPDIR/);
	assert.equal(unsafe.stdout, "");
	assert.deepEqual(fs.readdirSync(tmp), []);
	const git = execFileSync("sh", ["-c", "command -v git"], { encoding: "utf8" }).trim();
	write("bin/git", `#!/bin/sh
printf 'return 42\\n' > "${file(config)}"
exec "${git}" "$@"
`, 0o755);
	const changed = cli([...args, "--patch"], { env: { PATH: file("bin") + ":" + process.env.PATH } });
	assert.equal(changed.status, 2, changed.stderr);
	assert.match(changed.stderr, /Cambió .* durante la revisión/);
	assert.equal(changed.stdout, "");
	assert.equal(read(config), "return 42\n");
	assert.notEqual(read(config), local);
});

test("Studio text patches match Rojo's LF form and preserve uniform Windows endings byte for byte", t => {
	const { file, cli, ok, write, read } = sandbox(t);
	ok(["new", "isla", "--language", "luau", "--yes"]);
	const name = "isla/src/shared/windows.luau";
	const before = "local score = 1\r\nreturn score\r\n";
	const after = "local score = 2\r\nreturn score\r\n";
	write(name, before);
	ok(["build", "isla"]);
	fs.renameSync(file("isla/dist/main.rbxlx"), file("old.rbxlx"));
	write(name, after);
	ok(["build", "isla"]);
	write(name, before);
	const args = ["syncback", "isla", "-i", "isla/dist/main.rbxlx", "--base", "old.rbxlx"];
	assert.equal(JSON.parse(ok([...args, "--json"])).ready, 1);
	const patch = ok([...args, "--patch"]);
	assert.match(patch, /\+local score = 2\r\n/);
	execFileSync("git", ["apply", "--whitespace=nowarn", "-"], { cwd: file("isla"), input: patch });
	assert.equal(read(name), after);
	assert.equal(JSON.parse(ok([...args, "--json"])).alreadyApplied, 1);
	write(name, before.replace("\r\n", "\n"));
	const mixed = cli([...args, "--json"]);
	assert.equal(mixed.status, 1);
	assert.equal(JSON.parse(mixed.stdout).changes[0].status, "unsupportedText");
	assert.equal(cli([...args, "--patch"]).stdout, "");
});

test("large binary place edits stay complete, suppress script bodies by default and never execute code", t => {
	const { file, ok, read, write, cli } = sandbox(t);
	ok(["new", "demo", "--language", "luau", "--yes"]);
	write("demo/lunarc.toml", read("demo/lunarc.toml").replace("main.rbxlx", "main.rbxl"));
	const target = "demo/src/shared/big.luau";
	write(target, "return 1\n");
	ok(["build", "demo"]);
	fs.renameSync(file("demo/dist/main.rbxl"), file("original.rbxl"));
	const args = ["syncback", "demo", "-i", "demo/dist/main.rbxl", "--base", "original.rbxl"];
	const sentinel = file("should not execute");
	const source = 'require("@lune/fs").writeFile(' + JSON.stringify(sentinel) + ', "TEST_BODY")\n' +
		'-- PRIVATE_TEXT\n'.repeat(8800) + 'return 2\n';
	write(target, source);
	ok(["build", "demo"]);
	write(target, "return 1\n");
	const review = cli([...args, "--json"]);
	assert.equal(review.status, 0, review.stderr);
	assert.doesNotMatch(review.stdout + review.stderr, /TEST_BODY|PRIVATE_TEXT|should not execute/);
	const patch = ok([...args, "--patch"]);
	assert(patch.length > 128 * 1024);
	execFileSync("git", ["apply", "-"], { cwd: file("demo"), input: patch });
	assert.equal(read(target), source);
	assert(!fs.existsSync(sentinel));
	write(target, "-- control \x1b[31m\nreturn 2\n");
	ok(["build", "demo"]);
	write(target, "return 1\n");
	const blocked = cli([...args, "--json"]);
	assert.equal(blocked.status, 1);
	assert.equal(JSON.parse(blocked.stdout).changes[0].status, "unsupportedText");
	assert.equal(cli([...args, "--patch"]).stdout, "");
});
