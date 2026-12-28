import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import path from "node:path";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("the wizard offers a guided first mission without changing the previous choices", (t) => {
	const { file, cli, read, ok } = sandbox(t);
	const input = "Islas del alba\n\n3\nluau\nnone\n";
	const result = cli(["new", "--interactive"], { input });
	assert.equal(result.status, 0, result.stderr);
	assert.match(result.stderr, /Mi primera misión/);
	assert.match(result.stdout, /Salta al puente naranja/);
	assert.match(read("islas-del-alba/README.md"), /distancia de 12/);
	assert.equal(JSON.parse(ok(["list", "--json"], { cwd: file("islas-del-alba") })).places.length, 1);
});

for (const language of ["luau", "typescript"]) {
	test("tutorial " + language + " checks jumps and individual progress in the packaged scripts", {
		skip: language === "typescript" && process.env.LUNARC_E2E !== "1" && "set LUNARC_E2E=1 to install dependencies",
	}, (t) => {
		const { file, ok, cli, read, write } = sandbox(t);
		const lua = language === "luau";
		const extension = lua ? "luau" : "ts";
		const cwd = file("game");
		const config = "game/src/shared/config." + extension;
		const args = ["new", "game", "--template", "tutorial", "--language", language, "--name", 'Islas "Nube" ⛅', "--yes"];
		if (!lua) args.push("--install");
		ok(args, { timeout: 120000 });
		assert.match(read(config), /Islas \\"Nube\\" ⛅/);
		ok(["check"], { cwd });
		if (lua) ok(["analyze"], { cwd });
		assert.equal(JSON.parse(ok(["test", "--json"], { cwd })).passed, 2);
		write(config, read(config).replace("gap = 4", "gap = 6"));
		ok(["test"], { cwd });
		ok(["build"], { cwd });
		const packed = JSON.parse(ok(["inspect", "dist/main.rbxlx", "--json"], { cwd }));
		assert(packed.scripts.some((s) => s.className === "LocalScript"));
		assert(packed.scripts.some((s) => s.className === "Script"));
		const contract = JSON.parse(ok(["contract", "--input", "dist/main.rbxlx", "--json"], { cwd }));
		assert.equal(contract.summary.rules, 3);
		assert.equal(contract.summary.sourceBytes, packed.summary.sourceBytes);
		assert.deepEqual(contract.issues, []);
		const lune = path.resolve(import.meta.dirname, "../target/lunarc/bin/lune");
		const fixture = path.join(import.meta.dirname, "lunarc.tutorial.luau");
		const simulation = spawnSync(lune, ["run", fixture], { cwd, encoding: "utf8", timeout: 10000 });
		assert.equal(simulation.status, 0, simulation.stderr + simulation.stdout);
		write(config, read(config).replace("gap = 6", "gap = 12"));
		const failed = cli(["test", "--json", "--filter", "route"], { cwd });
		assert.equal(failed.status, 1, failed.stderr);
		const report = JSON.parse(failed.stdout);
		assert.equal(report.failed, 1);
		assert.match(report.tests[0].result.output, /1 a 8 studs/);
	});
}
