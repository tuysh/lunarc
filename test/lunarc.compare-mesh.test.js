import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("map never silently keeps only the last --compare-mesh, even in a dry run", (t) => {
	const { cli, file, write } = sandbox(t);
	const source = "pair-lunarc.blend";
	write(source, "not opened");
	const env = { LUNARC_BLENDER: file("absent") };
	for (const args of [
		["--compare", "--compare-mesh", "A", "--compare-mesh", "B", "-o", "Entrega"],
		["--compare-mesh", "A", "--dry-run", "--compare-mesh", "B", "--json"],
		["--compare-mesh=A", "--compare-mesh=B", "-o", "Entrega"],
		["--compare-mesh", "A", "--compare-mesh=A", "--dry-run"],
		["--compare-mesh=Z001_0001", "--bake", "128", "--compare-mesh", "B", "-o", "Entrega"],
	]) {
		const result = cli(["model", "map", source, ...args], { env });
		assert.equal(result.status, 2, JSON.stringify([args, result.stderr, result.stdout]));
		assert.match(result.stderr, /--compare-mesh se repitió/);
		assert.doesNotMatch(result.stderr, /LUNARC_BLENDER|Instala Blender/);
		assert.equal(fs.existsSync(file("Entrega")), false);
	}
	const blank = cli(["model", "map", source, "--dry-run", "--compare-mesh", " "], { env });
	assert.equal(blank.status, 2);
	assert.match(blank.stderr, /--compare-mesh/);
	// Both valid selection modes must still reach Blender.
	for (const args of [["--compare"], ["--compare-mesh", "Pieza A"], ["--compare", "--compare-mesh=Z001_0002"]]) {
		const result = cli(["model", "map", source, "--dry-run", ...args], { env });
		assert.equal(result.status, 1, args.join(" "));
		assert.match(result.stderr, /LUNARC_BLENDER/);
	}
});
