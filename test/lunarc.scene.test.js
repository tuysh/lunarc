import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { once } from "node:events";
import fs from "node:fs";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import test from "node:test";

import { launcher, sandbox } from "./lunarc.fixture.js";

const original = "Mi plaza.rbxlx";
const input = ["--input", original];
const bench = ["Banco", "--on", "Plaza", "--beside", "Camino", "--side", "right", "--gap", "1",
	"--face", "Fuente", "--copy", "Banco Este"];
const free = [...bench, "--find-free"];
const light = ["Farol", "--snap", "Farol/Base", "--to", "Farola/Arriba"];
const near = (a, b, tolerance = 0.001) => assert(Math.abs(a - b) <= tolerance, `${a} != ${b}`);
const lune = fileURLToPath(new URL("../target/lunarc/bin/lune", import.meta.url));

function scene(t) {
	const box = sandbox(t);
	const { cli, ok } = box;
	ok(["scene", "demo", "-o", original]);
	const report = (args, status = 0) => {
		const result = cli(["scene", ...args, "--json"]);
		assert.equal(result.status, status, result.error ?? result.stderr + result.stdout);
		assert.equal(result.stderr, "");
		const data = JSON.parse(result.stdout);
		assert.equal(data.kind, "scene");
		assert.equal(data.schemaVersion, 1);
		assert.equal(data.ok, !status);
		return data;
	};
	const plan = (args, status) => report(["place", ...args, ...input], status);
	const apply = (args, code, out) => report(["place", ...args, ...input, "--apply", "--confirm", code, "-o", out]);
	return { ...box, report, plan, apply };
}

test("a bench with an offset pivot faces the fountain at the requested edge distance and finds a free spot", t => {
	const { file, ok, read, report, plan, apply, cli } = scene(t);
	const old = read(original);
	const list = report(["list", ...input]);
	assert.equal(list.count, 6);
	assert.deepEqual(list.items.map(i => i.path), ["Plaza", "Camino", "Fuente", "Farola", "Farol", "Banco"]);
	assert.deepEqual(report(["list", ...input, "--find", "pie"]).items.map(i => i.path), ["Banco/Pie#1", "Banco/Pie#2"]);
	assert.equal(report(["list", ...input, "--under", "Banco", "--offset", "1", "--limit", "1"]).items[0].path, "Banco/Respaldo");
	assert.equal(plan(["Banco/Pie", "--on", "Plaza"], 1).reason, "ambiguous");
	const blocked = plan(bench, 1);
	assert.equal(blocked.reason, "collision");
	assert.deepEqual(blocked.blockers, ["Farola"]);
	assert.equal(blocked.confirmation, undefined);
	const preview = plan(free);
	assert.match(preview.confirmation, /^[a-f0-9]{64}$/);
	assert.deepEqual(plan(free), preview);
	assert.equal(preview.applied, false);
	assert.equal(preview.parts, 4);
	assert.equal(preview.attempts, 8);
	near(preview.after[0] - preview.size[0] / 2, 4);
	near(preview.after[1] - preview.size[1] / 2, 0);
	near(preview.after[2], 4);
	const vx = -9 - preview.after[0], vz = -preview.after[2];
	near(-preview.pivot[5], vx / Math.hypot(vx, vz));
	near(-preview.pivot[11], vz / Math.hypot(vx, vz));
	assert.notDeepEqual(preview.after, preview.pivot.slice(0, 3));
	assert.deepEqual(fs.readdirSync(file()), [original]);
	const out = "Propuesta.rbxlx";
	const applied = apply(free, preview.confirmation, out);
	assert.equal(applied.applied, true);
	assert.equal(read(original), old);
	const listed = report(["list", "--input", out]);
	assert.deepEqual(listed.items.slice(0, 6), list.items);
	assert.equal(listed.items[6].path, "Banco Este");
	for (const axis of [0, 1, 2]) near(listed.items[6].center[axis], preview.after[axis]);
	const raw = read(out);
	const model = raw.slice(raw.indexOf("<Item class=\"Model\"", raw.indexOf("<Item class=\"Model\"") + 1));
	const ref = /<Ref name="PrimaryPart">([^<]*)/.exec(model)[1];
	assert(model.includes('referent="' + ref + '"'));
	assert(!old.includes('referent="' + ref + '"'));
	assert.equal(plan(["Banco", "--on", "Farola"], 1).reason, "outside");
	assert.match(ok(["scene", "place", ...free, ...input]), /--apply --confirm/);
	assert.notEqual(cli(["scene", "place", ...free, ...input, "--apply", "--confirm", preview.confirmation, "-o", out]).status, 0);
	assert.equal(read(out), raw);
});

test("near can look at the same landmark and chooses the closest free grid cell", t => {
	const { plan, cli } = scene(t);
	const args = ["Banco", "--on", "Plaza", "--face", "Fuente"];
	const centered = [...args, "--at", "Fuente"];
	assert.equal(plan(centered, 1).reason, "direction");
	const nearest = plan([...args, "--near", "Fuente"]);
	assert.deepEqual(nearest, plan([...centered, "--find-free"]));
	assert.deepEqual(nearest, plan([...args, "--near", "Fuente"]));
	// Distance from the center is 2.5 (fountain) + 1 (bench), rounded
	// up to four whole studs. Equal alternatives use a stable order.
	near(nearest.after[0], -9);
	near(nearest.after[2], -4);
	near(-nearest.pivot[11], 1);
	const half = plan([...args, "--near", "Fuente", "--step", "0.5"]);
	near(half.after[0], -9);
	near(half.after[2], -3.5);
	for (const conflict of [["--at", "Fuente"], ["--beside", "Camino", "--side", "left"]]) {
		assert.equal(cli(["scene", "place", ...args, "--near", "Fuente", ...conflict, ...input]).status, 2);
	}
});

test("a socket move preserves opaque XML and rejects changed intents, stale maps and implicit writes", t => {
	const { read, file, write, report, plan, apply, cli } = scene(t);
	const sentinel = '<string name="FutureProperty">KEEP &amp; ME</string>';
	const old = read(original).replace('<string name="Name">Farol</string>', m => m + sentinel);
	write(original, old);
	const preview = plan(light);
	assert.deepEqual(preview.after, [5, 7, 0]);
	const confirm = ["--apply", "--confirm", preview.confirmation, "-o", "Moved.rbxlx"];
	for (const more of [["--apply"], ["--confirm", preview.confirmation], ["-o", "Moved.rbxlx"], ["--opposed", ...confirm]]) {
		assert.notEqual(cli(["scene", "place", ...light, ...input, ...more]).status, 0);
	}
	write(original, old + "\n");
	assert.match(cli(["scene", "place", ...light, ...input, ...confirm]).stderr, /cambiado/);
	write(original, old);
	assert(!fs.existsSync(file("Moved.rbxlx")));
	apply(light, preview.confirmation, "Moved.rbxlx");
	assert(read("Moved.rbxlx").includes(sentinel));
	const listed = report(["list", "--input", "Moved.rbxlx", "--find", "Base"]);
	assert.deepEqual(listed.items[0].center, [5, 6, 0]);
	const mask = s => s.replace(/<CoordinateFrame name="CFrame">[\s\S]*?<\/CoordinateFrame>/g, "#");
	assert.equal(mask(read("Moved.rbxlx")), mask(old));
	assert.equal(read(original), old);
});

const call = (id, name, args = {}) => ({
	jsonrpc: "2.0", id, method: "tools/call", params: { name, arguments: args, _meta: {
		"io.modelcontextprotocol/protocolVersion": "2026-07-28",
		"io.modelcontextprotocol/clientCapabilities": {},
	}},
});
const proposal = {
	object: "Banco", on: "Plaza", beside: "Camino", side: "right", gap: 1, face: "Fuente",
	copy: "Banco Este", findFree: true,
};
const data = reply => {
	assert.equal(reply.result?.isError, false, JSON.stringify(reply));
	const result = reply.result.structuredContent;
	assert.deepEqual(result, JSON.parse(reply.result.content[0].text));
	return result;
};

test("the separate scene MCP defaults to two read-only tools and validates every argument", t => {
	const { ok, file, write, cli } = scene(t);
	const args = ["scene", "mcp", ...input];
	const list = JSON.parse(ok([...args, "--list"]));
	assert.deepEqual(list.map(entry => entry.name), ["lunarc_scene", "lunarc_place"]);
	assert(list.every(entry => entry.annotations.readOnlyHint && !entry.annotations.openWorldHint));
	const requests = [call(1, "lunarc_place", proposal), call(2, "lunarc_scene", { find: "Pie" })];
	for (const bad of [{ input: "/etc/passwd" }, { script: "print('hello')" }, { object: "a\nb" }, { gap: -1 },
		{ apply: true }, { findFree: 1 }, { at: "Fuente" }, { turn: 500 }, { copy: null }, { object: "z".repeat(513) }]) {
		requests.push(call(3, "lunarc_place", { ...proposal, ...bad }));
	}
	requests.push(call(4, "lunarc_scene_apply", { confirmation: "a".repeat(64) }));
	requests.push(call(5, "lunarc_scene", { limit: 41 }));
	write("fake/lune", "#!/bin/sh\ntouch '" + file("called") + "'\nexit 1\n", 0o755);
	const replies = ok(args, {
		input: requests.map(r => JSON.stringify(r)).join("\n") + "\n",
		env: { PATH: file("fake") + ":" + process.env.PATH },
	});
	assert(!replies.includes(file()));
	assert(!fs.existsSync(file("called")));
	const [proposalReply, listing, ...invalid] = replies.trim().split("\n").map(v => JSON.parse(v));
	assert.equal(data(proposalReply).ok, true);
	assert.equal(data(proposalReply).editable, false);
	assert.equal(data(proposalReply).confirmation, undefined);
	assert.equal(data(proposalReply).pivot, undefined);
	assert.equal(data(listing).count, 2);
	assert(invalid.every(reply => reply.error.code === -32602));
	fs.symlinkSync(file(original), file("link.rbxlx"));
	assert.notEqual(cli(["scene", "mcp", "--input", "link.rbxlx", "--list"]).status, 0);
	assert.notEqual(cli([...args, "--copies", "missing", "--list"]).status, 0);
});

test("an authorized MCP session chains confirmed copies, rejects replay and stops on a stale source", async t => {
	const { ok, file, read, write, dir } = scene(t);
	const source = read(original);
	const copies = "Revisiones";
	fs.mkdirSync(file(copies));
	const args = ["scene", "mcp", ...input, "--copies", copies];
	const specs = JSON.parse(ok([...args, "--list"]));
	assert.equal(specs.length, 3);
	assert.equal(specs.at(-1).annotations.readOnlyHint, false);
	const snippet = JSON.parse(ok([...args, "--config", "zed"])).context_servers["lunarc-scene"];
	assert.equal(snippet.command, fs.realpathSync(launcher));
	assert.deepEqual(snippet.args, ["scene", "mcp", "--input", file(original), "--copies", file(copies)]);
	const child = spawn(snippet.command, snippet.args, { cwd: dir, stdio: ["pipe", "pipe", "inherit"] });
	t.after(() => { if (child.exitCode === null) child.kill(); });
	const lines = createInterface({ input: child.stdout })[Symbol.asyncIterator]();
	const request = async message => {
		child.stdin.write(JSON.stringify(message) + "\n");
		const line = await lines.next();
		assert(!line.done);
		assert(!line.value.includes(dir));
		return JSON.parse(line.value);
	};
	const plan = async params => data(await request(call(1, "lunarc_place", params)));
	const commit = confirmation => request(call(2, "lunarc_scene_apply", { confirmation }));
	const first = await plan(proposal);
	assert(first.ok && !first.applied && first.editable);
	assert.equal((await commit("0".repeat(64))).result.isError, true);
	assert.deepEqual(fs.readdirSync(file(copies)), []);
	const second = await plan(proposal);
	child.stdin.write(JSON.stringify(call(undefined, "lunarc_scene_apply", { confirmation: second.confirmation })) + "\n");
	const committed = data(await commit(second.confirmation));
	assert(committed.applied);
	assert.match(committed.revision, /^Escena-[a-f0-9]{16}\.rbxlx$/);
	assert.equal((await commit(second.confirmation)).result.isError, true);
	const listed = data(await request(call(3, "lunarc_scene", { find: "Este" })));
	assert.equal(listed.items[0].path, "Banco Este");
	const snap = { object: "Farol", snap: "Farol/Base", to: "Farola/Arriba" };
	const third = await plan(snap);
	const saved = copies + "/" + committed.revision;
	write(saved, read(saved) + "\n");
	assert.equal((await commit(third.confirmation)).result.isError, true);
	assert.deepEqual(fs.readdirSync(file(copies)), [committed.revision]);
	assert(data(await commit((await plan(snap)).confirmation)).applied);
	assert.equal(fs.readdirSync(file(copies)).length, 2);
	const done = once(child, "close");
	child.stdin.end();
	assert.deepEqual(await done, [0, null]);
	assert.equal(read(original), source);
});

test("SVG floor plans distinguish an obstacle, escape XML and keep preview data out of confirmations", t => {
	const { plan, read, file, cli } = scene(t);
	const blocked = plan([...bench, "--preview", "Blocked.svg"], 1);
	assert.equal(blocked.boxes, undefined);
	assert.match(read("Blocked.svg"), /Hay un obstáculo/);
	assert.match(read("Blocked.svg"), /Farola/);
	const named = free.map(x => x === "Banco Este" ? "<script>bad()</script>" : x);
	const preview = plan([...named, "--preview", "plan.svg"]);
	assert.equal(preview.confirmation, plan(named).confirmation);
	const image = read("plan.svg");
	assert(!image.includes("<script"));
	assert(!image.includes(file()));
	assert.match(image, /&lt;script&gt;/);
	assert.match(image, /<polygon points=/);
	assert.match(image, /Cabe en la posición/);
	assert.doesNotMatch(image, /href=|NaN|Infinity/);
	for (const extra of [["--preview", "plan.svg"], ["--preview", "bad.svg", "--apply", "--confirm", preview.confirmation, "-o", "bad.rbxlx"]]) {
		assert.notEqual(cli(["scene", "place", ...named, ...input, ...extra]).status, 0);
	}
	assert.equal(read("plan.svg"), image);
	assert(!fs.existsSync(file("bad.rbxlx")));
});

test("placement preserves hollow models and rotated boxes, follows tilted supports and refuses external welds", t => {
	const { file, dir, report, cli } = scene(t);
	const sample = fileURLToPath(new URL("lunarc.scene.luau", import.meta.url));
	const made = spawnSync(lune, ["run", sample], { cwd: dir, encoding: "utf8" });
	assert.equal(made.status, 0, made.stderr);
	const play = (args, status = 0, ext = "rbxlx") => report(["place", ...args, "--input", "Cases." + ext], status);
	const box = ["Caja", "--on", "Suelo"];
	assert.deepEqual(play(box).after, [0, 1, 0]); // Between the arch's posts.
	assert(play(["Barra", "--turn", "0"]).ok);
	assert.equal(play(["Barra", "--turn", "90"], 1).reason, "collision");
	for (const model of ["Cartel", "Arco"]) {
		const args = [model, "--on", "Rampa"];
		const result = play(args);
		if (model === "Cartel") assert.deepEqual(result.previousPivot.slice(0, 3), [31, 1, -3]);
		near(result.pivot[7], Math.cos(20 * Math.PI / 180));
		near(result.pivot[4], -Math.cos(35 * Math.PI / 180) * Math.sin(20 * Math.PI / 180));
		const out = model + ".rbxlx";
		assert(play([...args, "--apply", "--confirm", result.confirmation, "-o", out]).applied);
		const next = report(["place", ...args, "--input", out]);
		next.pivot.forEach((v, i) => near(v, result.pivot[i]));
	}
	assert.equal(play(["P~1~2~0", "--on", "Suelo"], 1).reason, "locked");
	assert.equal(play(["Atada", "--on", "Suelo"], 1).reason, "externalLink");
	assert.equal(play(["Robot", "--on", "Suelo", "--copy", "Nuevo"], 1).reason, "unsafeCopy");
	assert.equal(play(["Caja", "--on", "Caja"], 1).reason, "selfReference");
	assert.equal(play(["Arco", "--on", "Suelo", "--face", "Arco/Pilar#1"], 1).reason, "selfReference");
	const binary = play(box, 0, "rbxl");
	assert.equal(binary.editable, false);
	assert.equal(binary.confirmation, undefined);
	const writing = cli(["scene", "place", ...box, "--input", "Cases.rbxl", "--apply", "--confirm", "1".repeat(64), "-o", "Wrong.rbxlx"]);
	assert.notEqual(writing.status, 0);
	assert(!fs.existsSync(file("Wrong.rbxlx")));
});

test("paired Blender groups move and copy together, with a door defining the visual front", t => {
	const { dir, ok, cli, read } = sandbox(t);
	const sample = fileURLToPath(new URL("lunarc.scene-groups.luau", import.meta.url));
	const made = spawnSync(lune, ["run", sample], { cwd: dir, encoding: "utf8" });
	assert.equal(made.status, 0, made.stderr + made.stdout);
	const initial = read("Scene.rbxlx");
	const rows = file => JSON.parse(ok(["scene", "list", "--input", file, "--find", "a", "--limit", "40", "--json"])).items;
	const house = "Maqueta/Casa", bounds = "Colisiones/Casa";
	const row = name => rows("Scene.rbxlx").find(item => item.path === name);
	assert.equal(row(house).pairedWith, bounds);
	assert.equal(row(bounds).pairedWith, house);
	assert.equal(row(house + "/Puerta").group, house);
	assert.equal(row("Plaza").support, true);
	const plan = (object, args, status = 0) => {
		const res = cli(["scene", "place", object, "--input", "Scene.rbxlx", "--json", ...args]);
		assert.equal(res.status, status, res.stderr + res.stdout);
		return JSON.parse(res.stdout);
	};
	for (const object of [house, bounds, house + "/Puerta"]) {
		const rejected = plan(object, ["--on", "Plaza"], 1);
		assert.equal(rejected.reason, "linkedZone");
		assert.equal(rejected.pairedWith, object === bounds ? house : bounds);
		assert.equal(rejected.confirmation, undefined);
	}
	assert.equal(plan(house, ["--on", "Plaza", "--with", "Torre"], 1).reason, "linkedZone");
	const args = ["--with", bounds, "--on", "Plaza", "--face", "Torre"];
	assert.equal(plan(house, [...args, "--front", "Torre"], 1).reason, "front");
	assert.equal(plan(house, [...args, "--front", bounds + "/COL_Pared"], 1).reason, "front");
	assert.equal(plan(house, ["--with", house + "/Puerta", "--on", "Plaza"], 1).reason, "group");
	const move = [...args, "--front", house + "/Puerta"];
	const preview = plan(house, [...move, "--preview", "Pair.svg"]);
	assert.match(read("Pair.svg"), /Colisiones\/Casa/);
	assert.match(read("Pair.svg"), /Maqueta\/Casa/);
	assert.equal(preview.parts, 3);
	assert.equal(preview.withDestination, bounds);
	near(preview.forward[2], -1);
	near(preview.forward[0], 0);
	const check = (file, name) => {
		const listed = rows(file);
		const center = path => listed.find(item => item.path === path).center;
		const wall = center("Maqueta/" + name + "/Pared");
		const door = center("Maqueta/" + name + "/Puerta");
		const collider = center("Colisiones/" + name + "/COL_Pared");
		wall.forEach((value, axis) => near(value, collider[axis]));
		near(door[0], wall[0]);
		near(door[2], wall[2] - 2);
	};
	const save = (args, file) => ["--apply", "--confirm", plan(house, args).confirmation, "-o", file];
	assert(plan(house, [...move, ...save(move, "Moved.rbxlx")]).applied);
	check("Moved.rbxlx", "Casa");
	const copy = [...move, "--copy", "Otra"];
	const result = plan(house, [...copy, ...save(copy, "Copy.rbxlx")]);
	assert(result.applied);
	assert.equal(result.withDestination, "Colisiones/Otra");
	check("Copy.rbxlx", "Otra");
	assert.equal(rows("Copy.rbxlx").find(row => row.path === "Maqueta/Otra").pairedWith, "Colisiones/Otra");
	assert.deepEqual(rows("Copy.rbxlx").find(row => row.path === house), row(house));
	const batch = ["--with", bounds, "--on", "Plaza", "--from", "Marca A", "--to", "Marca B", "--count", "3", "--copy", "Casa", "--turn", "-90"];
	const built = plan(house, [...batch, ...save(batch, "Street.rbxlx")]);
	assert.equal(built.parts, 9);
	for (const [i, item] of built.placements.entries()) {
		assert.equal(item.withDestination, "Colisiones/Casa " + (i + 1));
		near(item.after[0], (i - 1) * 11);
		near(item.after[2], 12);
		check("Street.rbxlx", "Casa " + (i + 1));
	}
	assert.equal(read("Scene.rbxlx"), initial);
});

test("moving surfaces reports lost contacts and can require them in the CLI and agent", t => {
	const { plan, apply, cli, ok, read, file } = scene(t);
	const proposal = plan(light);
	assert.equal(proposal.contactCount, 1);
	assert.equal(proposal.lostCount, 1);
	assert.deepEqual(proposal.lostContacts, ["Plaza"]);
	const guarded = [...light, "--keep-contacts"];
	const blocked = plan([...guarded, "--preview", "Base.svg"], 1);
	assert.equal(blocked.reason, "lostContacts");
	assert.deepEqual(blocked.lostContacts, ["Plaza"]);
	assert.equal(blocked.confirmation, undefined);
	assert.match(read("Base.svg"), /Cambio bloqueado/);
	assert.match(read("Base.svg"), /Plaza/);
	assert.match(ok(["scene", "place", ...light, ...input]), /Contactos que se pierden · 1 de 1/);
	const write = cli(["scene", "place", ...guarded, ...input, "--apply", "--confirm", proposal.confirmation, "-o", "Detached.rbxlx"]);
	assert.notEqual(write.status, 0);
	assert.equal(fs.existsSync(file("Detached.rbxlx")), false);
	assert.equal(cli(["scene", "place", ...guarded, ...input, "--copy", "Otro"]).status, 2);
	const safe = ["Banco", "--on", "Plaza", "--near", "Fuente", "--keep-contacts"];
	const moved = plan(safe);
	assert.equal(moved.contactCount, 1);
	assert.equal(moved.lostContacts, undefined);
	assert.equal(apply(safe, moved.confirmation, "Cerca.rbxlx").applied, true);
	const args = { object: "Farol", snap: "Farol/Base", to: "Farola/Arriba", keepContacts: true };
	assert.deepEqual(JSON.parse(ok(["scene", "intent", ...guarded])), args);
	const response = ok(["scene", "mcp", ...input], { input: JSON.stringify(call(1, "lunarc_place", args)) + "\n" });
	const reply = data(JSON.parse(response));
	assert.equal(reply.reason, "lostContacts");
	assert.deepEqual(reply.lostContacts, ["Plaza"]);
	assert.equal(reply.confirmation, undefined);
});

test("the nearest free cell can break a contact, so search continues on a rotated, tilted floor", t => {
	const { report, dir } = scene(t);
	const fixture = fileURLToPath(new URL("lunarc.scene-contacts.luau", import.meta.url));
	const create = spawnSync(lune, ["run", fixture], { cwd: dir, encoding: "utf8" });
	assert.equal(create.status, 0, create.stderr + create.stdout);
	const args = ["place", "Caja", "--input", "Caja.rbxlx", "--on", "Piso", "--near", "Señal"];
	const loose = report(args);
	assert.equal(loose.attempts, 1);
	assert.equal(loose.contactCount, 2);
	assert.deepEqual(loose.lostContacts, ["Pilar"]);
	const tight = report([...args, "--keep-contacts"]);
	assert(tight.attempts > 1);
	assert.equal(tight.contactCount, 2);
	assert.equal(tight.lostContacts, undefined);
	near(Math.hypot(...tight.after.map((n, i) => n - loose.after[i])), 2);
	near(Math.hypot(...tight.after.map((n, i) => n - tight.before[i])), 1);
});

test("a segment supports a midpoint move, numbered independent copies and an all-or-nothing conflict plan", t => {
	const { plan, report, apply, read, ok, cli, file } = scene(t);
	const source = read(original);
	const base = ["Banco", "--on", "Plaza", "--from", "Plaza/Inicio", "--to", "Plaza/Fin", "--face", "Fuente"];
	const center = plan(base);
	near(center.after[0], 15);
	near(center.after[2], 0);
	assert.equal(center.destination, "Banco");
	assert.equal(center.placements, undefined);
	assert.deepEqual(center.segment, [[15, 0, -13], [15, 0, 13]]);
	const row = [...base, "--copy", "Banco Este", "--count"];
	const trio = [...row, "3"];
	const preview = plan([...trio, "--preview", "Fila.svg"]);
	assert.equal(preview.parts, 12);
	assert.equal(preview.placements.length, 3);
	assert.equal(preview.confirmation, plan(trio).confirmation);
	assert.deepEqual(preview.placements[0].after, preview.after);
	assert.equal(preview.placements[0].destination, preview.destination);
	assert.match(read("Fila.svg"), /Banco Este × 3/);
	assert.match(read("Fila.svg"), /Primera.*Última/);
	assert.equal((read("Fila.svg").match(/\) rotate\(/g) ?? []).length, 3);
	assert.equal(cli(["scene", "place", ...input, ...row, "2", "--apply", "--confirm", preview.confirmation, "-o", "Wrong.rbxlx"]).status, 2);
	assert(!fs.existsSync(file("Wrong.rbxlx")));
	const applied = apply(trio, preview.confirmation, "Tres.rbxlx");
	assert(applied.applied);
	assert.deepEqual(applied.placements, preview.placements);
	const list = report(["list", "--input", "Tres.rbxlx"]);
	const after = read("Tres.rbxlx");
	const refs = Array.from(after.matchAll(/ referent="([^"]+)"/g), m => m[1]);
	assert.equal(new Set(refs).size, refs.length);
	const models = after.split('<Item class="Model"').slice(1);
	assert.equal(models.length, 4);
	for (const model of models) {
		const ref = /<Ref name="PrimaryPart">([^<]*)/.exec(model)[1];
		assert(model.includes('referent="' + ref + '"'));
	}
	for (const [i, part] of preview.placements.entries()) {
		assert.equal(part.destination, "Banco Este " + (i + 1));
		const z = (i - 1) * 6.5;
		near(part.after[0], 15);
		near(part.after[2], z);
		near(part.forward[0], -24 / Math.hypot(24, z));
		near(part.forward[2], -z / Math.hypot(24, z));
		const item = list.items.find(k => k.path === part.destination);
		item.center.forEach((v, j) => near(v, part.after[j]));
	}
	const bad = plan([...row, "5", "--preview", "Blocked.svg"], 1);
	assert.deepEqual(bad.blockers, ["Banco Este 1"]);
	assert.equal(bad.failedIndex, 2);
	assert.equal(bad.confirmation, undefined);
	assert.doesNotMatch(bad.hint, /find-free/);
	assert.match(read("Blocked.svg"), /Revisa la posición 2/);
	assert.match(ok(["scene", "place", ...trio, ...input]), /Fila · 3 posiciones/);
	assert.equal(read(original), source);
	for (const flags of [["--count", "0"], ["--count", "2"], ["--count", "17", "--copy", "Fila"], ["--count", "3.5", "--copy", "Otra"],
		["--at", "Fuente"], ["--near", "Camino"], ["--find-free"], ["--step", "1"], ["--snap", "Banco/Pie"]]) {
		assert.equal(cli(["scene", "place", ...base, ...flags, ...input]).status, 2);
	}
});

test("agent tools expose row placement with bounded arguments and concise per-copy results", t => {
	const { ok } = scene(t);
	const args = ["scene", "mcp", ...input];
	const schema = JSON.parse(ok([...args, "--list"])).find(tool => tool.name === "lunarc_place").inputSchema;
	assert.equal(schema.properties.count.minimum, 1);
	assert.equal(schema.properties.count.maximum, 16);
	const params = { object: "Banco", on: "Plaza", from: "Plaza/Inicio", to: "Plaza/Fin", count: 3, copy: "Fila", face: "Fuente" };
	const bad = [{ from: undefined }, { to: undefined }, { copy: undefined }, { count: 0 }, { count: 17 }, { count: "3" }, { step: 1 }, { findFree: true }];
	const lines = [params, { ...params, count: 5 }, ...bad.map(x => ({ ...params, ...x }))].map((v, i) => JSON.stringify(call(i + 1, "lunarc_place", v)));
	const [good, blocked, ...errors] = ok(args, { input: lines.join("\n") + "\n" }).trim().split("\n").map(JSON.parse);
	const row = data(good);
	assert.equal(row.placements.length, 3);
	assert.deepEqual(row.placements.map(x => x.destination), ["Fila 1", "Fila 2", "Fila 3"]);
	assert.equal(row.pivot, undefined);
	assert.equal(row.boxes, undefined);
	assert.equal(blocked.result.structuredContent.failedIndex, 2);
	assert.equal(blocked.result.structuredContent.confirmation, undefined);
	assert.equal(errors.length, bad.length);
	assert(errors.every(o => o.error?.code === -32602 || o.result?.isError === true));
});
