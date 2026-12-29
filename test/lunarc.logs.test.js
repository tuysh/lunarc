import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import test from "node:test";

import { eventually, launcher, sandbox } from "./lunarc.fixture.js";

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

const stamp = "2026-02-09T12:33:24.440Z";
function log(text, channel = "Output", thread = "ff07") {
	return stamp + ",19.4403," + thread + ",6 [FLog::" + channel + "] " + text;
}

test("logs follows per-thread error stacks, hides chatter and remaps only local script locations", t => {
	const { file, ok, write } = sandbox(t);
	ok(["new", "Juego", "--language", "luau", "--template", "multiplace", "--yes"]);
	const input = [
		log("Info: https://localhost/privado", "Network"),
		log("Error: texto privado", "Error"),
		log("Warning: otra tarea", "Warning", "200"),
		log("Info: Stack Begin"),
		log("Info: Stack Begin", "Output", "200"),
		log("Info: Script 'Players.Secreto.PlayerScripts.Lobby.main', Line 4 - function correr"),
		log("Info: Script 'ReplicatedStorage.Shared.config', Line 2", "Output", "200"),
		log("Info: Stack End", "Output", "200"),
		log("Info: Script ‘ServerScriptService.Lobby.main’, Línea 6"),
		log("Info: Stack End"),
		log("Info: sin error"),
		log('Info: [string "Workspace.Desconocido"]:2:8: texto privado'),
		log("Info: Players.Secreto.Character.Avatar:1"),
	].join("\r\n");
	write("Mi salida.log", input);
	const options = ["logs", "--file", "Mi salida.log", "--project", "Juego", "--place", "lobby"];
	const text = ok([...options, "--json"]);
	assert.doesNotMatch(text, /privado|Secreto|correr|otra tarea|sin error|Mi salida|localhost/);
	const report = JSON.parse(text);
	assert.equal(report.lines, 13);
	assert.equal(report.source, "file");
	assert.equal(report.mapping, true);
	assert.deepEqual(report.events.map(e => e.level), ["error", "warning", "error", "warning", "error", "info", "info"]);
	assert.equal(report.events[2].timestamp, stamp);
	assert.deepEqual(report.events[2].matches[0].source, { file: "src/lobby/client/main.client.luau", line: 4, column: null });
	assert.equal(report.events[2].row, 6);
	assert.equal(report.events[2].fromPlayer, true);
	assert.equal(report.events[3].matches.length, 1);
	assert.equal(report.events[5].column, 8);
	assert.deepEqual(report.events[5].matches, []);
	assert.equal(report.events[6].instance, "Players.<player>.Character.Avatar");
	const errors = [...options, "--level", "error", "--frames-only"];
	assert.deepEqual(ok([...errors, "--jsonl"]).trim().split("\n").map(JSON.parse), [report.events[2], report.events[4]]);
	const human = ok(errors);
	assert.match(human, /src\/lobby\/server\/main.server.luau:6/);
	assert.doesNotMatch(human, /privado|Secreto|Avatar|aviso|Shared/);
	const messages = ok([...options, "--messages"]);
	assert.match(messages, /sin error/);
	assert.doesNotMatch(messages, /localhost/);
});

test("logs finds native and Flatpak Studio files only, lists without running tools and respects selectors", t => {
	const { dir, file, write, ok, cli } = sandbox(t);
	const env = { HOME: dir, XDG_DATA_HOME: file("share"), TUXBLOX_ROOT: "", LUNARC_ROJO: file("missing") };
	const locations = [
		["share/vinegar/appdata/Roblox/logs", "vinegar"],
		[".var/app/org.vinegarhq.Vinegar/data/vinegar/appdata/Roblox/logs", "vinegar-flatpak"],
		[".tuxblox/RobloxStudio/logs", "tuxblox"],
		[".var/app/net.tuxblox.TuxBlox/data/tuxblox/RobloxStudio/logs", "tuxblox-flatpak"],
	];
	assert.deepEqual(JSON.parse(ok(["logs", "--list", "--json"], { env })).files, []);
	assert.equal(cli(["logs"], { env }).status, 2);
	for (const [i, [folder, launcher]] of locations.entries()) {
		const name = folder + "/0.55_2022_Studio_df0_last.log";
		write(name, log("Error: dato privado " + launcher, "Error"));
		fs.utimesSync(file(name), 1700000000 + i, 1700000000 + i);
		write(folder + "/0.55_2022_Player_df0_last.log", "datos del jugador");
		write(folder + "/Studio-1123.log", "datos del lanzador");
		write(folder + "/_Studio_.dmp", "volcado");
		fs.symlinkSync(file(name), file(folder, "copia_Studio_no.log"));
		assert.match(ok(["logs", "--launcher", launcher, "--messages"], { env }), new RegExp(launcher + "$", "m"));
	}
	const list = ok(["logs", "--list", "--json"], { env });
	assert.doesNotMatch(list, /privado|Player|copia|Studio-1123|dmp/);
	assert.deepEqual(JSON.parse(list).files.map(f => f.launcher), locations.map(pair => pair[1]).reverse());
	assert.equal(JSON.parse(ok(["logs", "--json"], { env })).source, "tuxblox-flatpak");
	write("Otro lugar/RobloxStudio/logs/a_Studio_b.log", log("Info: actualizado"));
	assert.match(ok(["logs", "--messages", "--launcher", "tuxblox"], {
		env: { ...env, TUXBLOX_ROOT: file("Otro lugar") },
	}), /actualizado/);
});

test("tail and stdin bound the payload, keep newest events and reject special files and ambiguous options", t => {
	const { dir, file, write, ok, cli } = sandbox(t);
	const input = Array.from({ length: 250 }, (_, i) => log("Error: Workspace.Mapa:" + (i + 1), "Error")).join("\n");
	write("entrada", input);
	write("terminada", input + "\n");
	const args = ["logs", "--json", "--file"];
	for (const name of ["entrada", "terminada"]) {
		const report = JSON.parse(ok([...args, name, "--tail", "5", "--limit", "2"]));
		assert(report.trimmed && report.limited && !report.mapping);
		assert.equal(report.lines, 5);
		assert.deepEqual(report.events.map(e => e.line), [249, 250]);
		const normal = JSON.parse(ok([...args, name]));
		assert.equal(normal.lines, 200);
		assert.equal(normal.events.length, 50);
	}
	const large = "X".repeat(70 * 1024) + "\n" + log("Info: \x1b[2Jútil\x00" + "c".repeat(3000));
	const result = JSON.parse(ok([...args, "-", "--messages"], { input: large }));
	assert.equal(result.oversized, 1);
	assert.equal(result.events.length, 1);
	assert.equal(result.events[0].message.length, 1025);
	assert.doesNotMatch(result.events[0].message, /[\x00-\x1f]/);
	const pipe = ok(["logs", "--file", "-", "--jsonl", "--limit", "2"], { input });
	assert.deepEqual(pipe.trim().split("\n").map(s => JSON.parse(s).line), [1, 2]);
	fs.symlinkSync(file("entrada"), file("link"));
	assert.equal(spawnSync("mkfifo", [file("fifo")]).status, 0);
	for (const flags of [
		["--file", "link"], ["--file", "fifo"], ["--file", dir], ["--level", "none"],
		["--limit", "0"], ["--tail", "0"], ["--tail", "10001"], ["--timeout", "1"],
		["--list", "--file", "-"], ["--json", "--jsonl"], ["--file", "-", "--follow"],
		["--follow", "--timeout", "0"], ["--follow", "--json"], ["--launcher", "vinegar", "--file", "entrada"],
		["--no-map", "--place", "main"], ["--no-map", "--project", dir],
	]) {
		const result = cli(["logs", ...flags], { timeout: 3000 });
		assert.equal(result.status, 2, flags.join(" ") + " " + result.stderr);
	}
});

test("follow flushes completed lines, refreshes Rojo, and recovers from replacement and copy-truncate", async t => {
	const { dir, write, ok, file } = sandbox(t);
	ok(["new", "Juego", "--language", "luau", "--yes"]);
	const first = log("Error: ReplicatedStorage.Shared.Árbol:1: falta", "Error");
	write("salida", first + "\n");
	const child = spawn(launcher, ["logs", "--file", "salida", "--project", "Juego", "--jsonl", "--follow",
		"--timeout", "20", "--limit", "4", "--messages"], { cwd: dir, stdio: ["ignore", "pipe", "pipe"] });
	t.after(() => child.kill());
	const done = once(child, "close");
	let stdout = "", stderr = "";
	child.stdout.setEncoding("utf8").on("data", s => { stdout += s; });
	child.stderr.on("data", s => { stderr += s; });
	const events = () => stdout.split("\n").slice(0, -1).map(s => JSON.parse(s));
	const wait = n => eventually(() => events().length >= n, () => stderr + stdout);
	await wait(1);
	assert.deepEqual(events()[0].matches, []);
	write("Juego/src/shared/Árbol.luau", "return 2\n");
	const bytes = Buffer.from(first + "\r\n");
	const cut = bytes.indexOf("Á") + 1;
	fs.appendFileSync(file("salida"), bytes.subarray(0, cut));
	// Cross a poll boundary while the accent is still incomplete.
	await new Promise(resolve => setTimeout(resolve, 300));
	assert.equal(events().length, 1);
	fs.appendFileSync(file("salida"), bytes.subarray(cut));
	await wait(2);
	assert.equal(events()[1].matches[0].source.file, "src/shared/Árbol.luau");
	assert.equal(events()[1].message, events()[0].message);
	fs.renameSync(file("salida"), file("anterior"));
	write("salida", "Workspace.Nuevo:19\n");
	await wait(3);
	write("salida", log("Warning: ServerScriptService.Main.main:2", "Warning") + "\n");
	const [status] = await done;
	assert.equal(status, 0, stderr + stdout);
	assert.deepEqual(events().map(e => e.line), [1, 1, 19, 2]);
	assert.equal(events()[3].level, "warning");
	assert.equal(events()[3].matches[0].source.file, "src/server/main.server.luau");
});

test("a bounded, quiet agent follow exits without replaying history", t => {
	const { ok, write } = sandbox(t);
	write("salida", "Workspace.Ayer:14\nWorkspace.Hoy:4");
	assert.equal(ok(["logs", "--file", "salida", "--follow", "--tail", "0", "--jsonl", "--timeout", "1"]), "");
});

test("context folds duplicate locations with a byte limit and does not copy raw log data", t => {
	const { file, ok, cli } = sandbox(t);
	ok(["new", "Juego", "--template", "multiplace", "--language", "luau", "--yes"]);
	const source = log("Error: ReplicatedStorage.Shared.config:1: mensaje secreto", "Error") + "\n";
	const issue = log("Warning: Players.Oculto.Character.Script:4: ruta privada", "Warning") + "\n";
	const input = ok(["logs", "--file", "-", "--json", "--messages", "--limit", "10"], {
		cwd: file("Juego"), input: source.repeat(60) + issue,
	});
	assert.match(input, /mensaje secreto/);
	const args = ["context", "--from", "-", "--json"];
	const data = JSON.parse(ok(args, { input }));
	assert.equal(data.kind, "logs");
	assert.equal(data.items.length, 3);
	assert.match(data.summary, /parcial.*eventos=10 error=9 aviso=1/);
	assert.match(data.items[0], /9× error · game · src\/shared\/config.luau:1 \(candidata\)/);
	assert.match(data.items[1], /9× error · lobby/);
	assert.doesNotMatch(JSON.stringify(data), /secreto|Oculto|privada|Script|2026/);
	const tiny = ok([...args, "--max-bytes", "256"], { input });
	assert.ok(Buffer.byteLength(tiny) <= 256);
	assert.ok(JSON.parse(tiny).omitted > 0);
	const bad = JSON.parse(input);
	bad.events[1].matches[0].source.file = "/home/name/private";
	assert.doesNotMatch(ok(args, { input: JSON.stringify(bad) }), /private/);
	bad.events[1].level = "custom";
	assert.equal(cli(args, { input: JSON.stringify(bad) }).status, 2);
});
