import assert from "node:assert/strict";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

test("trace recognises Luau string chunks, curly quotes and suffixes containing commas", (t) => {
	const { file, ok } = sandbox(t);
	ok(["new", "world", "--language", "luau", "--yes"]);
	const input = [
		'[string "ServerScriptService.Main.main"]:6: unexpected',
		"Script ‘game/ReplicatedStorage/Shared/config’, Línea 2",
		"Script 'ServerScriptService.Main.main', Line 3 - function 'start', private",
	].join("\n");
	const text = ok(["trace", "--json"], { cwd: file("world"), input });
	assert.doesNotMatch(text, /unexpected|private/);
	const { frames } = JSON.parse(text);
	assert.deepEqual(frames.map(frame => frame.matches[0].source.line), [6, 2, 3]);
});
