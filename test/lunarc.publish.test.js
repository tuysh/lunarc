import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import test from "node:test";
import { fileURLToPath } from "node:url";

import { cloud, key } from "./lunarc.cloud.fixture.js";

const endpoint = "https://apis.roblox.com/assets/v1/";
const modes = [
	"[publish.staging]",
	"places = { lobby = 701, game = 702 }",
	"[publish.prod]",
	'mode = "publish"',
	"places = { lobby = 801 }",
].join("\n");
const stage = ["publish", "Juego", "--env", "staging", "--place", "lobby"];
const prod = ["publish", "Juego", "--env", "prod"];
const apply = (cmd, plan) => [...cmd, "--apply", "--confirm", plan.confirmation];
const operation = (place, published, revision = "12") => ({
	data: { path: "operations/op-A", done: true,
		response: { path: "assets/" + place, revisionId: revision, isPublished: published } },
});

function prepare(t) {
	const api = cloud(t);
	const { write, ok, read } = api;
	ok(["new", "Juego", "--language", "luau", "--template", "multiplace", "--yes"]);
	const config = "Juego/lunarc.toml";
	const manifest = read(config).replace("game.rbxlx", "game.rbxl") + "\n" + modes + "\n";
	write(config, manifest);
	ok(["build", "Juego"]);
	return { ...api, config, manifest };
}

test("publish plans exact binary and XML outputs, validates contracts and never calls curl during review", t => {
	const { file, ok, cli, config, check, read, requests, write, manifest, env } = prepare(t);
	const before = fs.readdirSync(file("Juego")).sort();
	const plan = check([...stage, "--dry-run"], 0, { env: { ROBLOX_API_KEY: "" } });
	assert.deepEqual(plan, check(stage));
	assert.deepEqual(plan.target, { environment: "staging", place: "lobby", placeId: "701", mode: "save" });
	assert.equal(plan.kind, "publish");
	assert.equal(plan.state, "planned");
	assert.equal(plan.uploadAttempted, false);
	assert.equal(plan.file.contentType, "application/xml");
	assert.equal(plan.file.sha256, createHash("sha256").update(read("Juego/dist/lobby.rbxlx")).digest("hex"));
	assert.match(plan.confirmation, /^[a-f0-9]{64}$/);
	assert.notEqual(plan.confirmation, plan.file.sha256);
	const binary = check(["publish", "--env", "staging", "--place", "game"], 0, { cwd: file("Juego/src/lobby") });
	assert.equal(binary.file.path, "dist/game.rbxl");
	assert.equal(binary.file.contentType, "application/octet-stream");
	const live = check(prod);
	assert.equal(live.file.sha256, plan.file.sha256);
	assert.notEqual(live.confirmation, plan.confirmation);
	assert.deepEqual(fs.readdirSync(file("Juego")).sort(), before);
	assert.match(ok(stage, { env }), /GUARDAR SIN PUBLICAR/);
	assert.match(ok(prod, { env }), /PUBLICAR/);
	for (const args of [
		["publish", "Juego", "--env", "staging"],
		["publish", "Juego", "--env", "other"], [...prod, "--place", "game"],
		[...stage, "--wait", "1"], [...prod, "--operation", "../../a"],
		[...prod, "--operation", "https://example.invalid"],
		apply(prod, plan), apply(stage, live), apply(stage, { confirmation: plan.file.sha256 }),
	]) assert.equal(check(args, 2).uploadAttempted, false);
	for (const args of [
		[...stage, "--apply"], [...stage, "--confirm", plan.confirmation],
		[...apply(stage, plan), "--dry-run"], [...apply(stage, plan), "--operation", "op-A"],
	]) assert.equal(cli(args, { env }).status, 2);
	assert.equal(check(apply(stage, plan), 2, { env: { ROBLOX_API_KEY: "" } }).state, "invalid");
	assert.equal(check(apply(stage, plan), 2, { env: { ROBLOX_API_KEY: "test\nprivate" } }).state, "invalid");
	const complete = line => ok(["__complete_word__", "--shell", "fish", "--line", line], { env });
	assert.match(complete("lunarc publish Juego --env "), /prod/);
	assert.match(complete("lunarc publish Juego --env "), /staging/);
	for (const wrong of [
		manifest.replace("701", "0"), manifest.replace("701", "702"),
		manifest.replace("701", "-1"), manifest.replace("lobby = 701", "missing = 701"),
		manifest.replace('mode = "publish"', 'mode = "Publicar"'),
		manifest.replace('mode = "publish"', 'api_key = "' + key + '"'),
	]) {
		write(config, wrong);
		assert.equal(check(prod, 2).state, "invalid");
	}
	write(config, manifest + '\n[[contract.require]]\npath = ["Missing"]\n');
	assert.match(check(stage, 2).error, /contract/);
	write(config, manifest + "\n[[contract.budget]]\nmax_bytes = 99999\n");
	assert.equal(check(stage).rules, 1);
	assert.equal(check(apply(stage, plan), 2).state, "invalid");
	write(config, manifest.replace("701", "703"));
	assert.equal(check(apply(stage, plan), 2).state, "invalid");
	write(config, manifest);
	fs.appendFileSync(file("Juego/dist/lobby.rbxlx"), "\n");
	assert.equal(check(apply(stage, plan), 2).state, "invalid");
	write("Juego/dist/lobby.rbxlx", "not a place");
	assert.equal(check(stage, 2).state, "invalid");
	write("Juego/dist/game.rbxl", read("Juego/dist/lobby.rbxlx"));
	assert.equal(check(["publish", "Juego", "--env", "staging", "--place", "game"], 2).state, "invalid");
	assert.deepEqual(requests(), []);
});

test("only the reviewed snapshot is sent, saving and publishing have distinct verified receipts", t => {
	const { file, check, requests, simulate } = prepare(t);
	const game = ["publish", "Juego", "--env", "staging", "--place", "game"];
	const stagePlan = check(game);
	const livePlan = check(prod);
	simulate(operation(702, false), { ...operation(801, true), replace: file("Juego/dist/lobby.rbxlx") });
	const saved = check(apply(game, stagePlan));
	assert.equal(saved.state, "saved");
	assert.equal(saved.operation, "op-A");
	const published = check(apply(prod, livePlan));
	assert.equal(published.state, "published");
	assert.equal(published.revisionId, "12");
	const calls = requests();
	assert.equal(calls.length, 2);
	for (const [i, plan] of [stagePlan, livePlan].entries()) {
		const call = calls[i];
		const assetId = Number(plan.target.placeId);
		assert.equal(call.method, "PATCH");
		assert.equal(call.url, endpoint + "assets/" + assetId);
		assert.deepEqual(call.metadata, { assetType: "Place", assetId, published: i === 1 });
		assert.equal(call.mime, plan.file.contentType);
		assert.equal(call.bytes, plan.file.bytes);
		assert.equal(call.sha256, plan.file.sha256);
		assert.ok(!fs.existsSync(call.temp));
	}
});

test("GET resumes pending operations without the build and a failed poll never retries a write", t => {
	const { file, check, simulate, requests } = prepare(t);
	const pending = { data: { path: "operations/op-A" } };
	simulate(pending, { data: { path: "operations/op-A", done: false } }, operation(801, true));
	const plan = check(prod);
	const posted = check(apply(prod, plan));
	assert.equal(posted.state, "pending");
	assert.equal(posted.operation, "op-A");
	fs.unlinkSync(file("Juego/dist/lobby.rbxlx"));
	const response = check([...prod, "--operation", "operations/op-A", "--wait", "5"]);
	assert.equal(response.state, "published");
	assert.equal(response.uploadAttempted, false);
	assert.deepEqual(requests().map(c => c.method), ["PATCH", "GET", "GET"]);
	for (const call of requests().slice(1)) assert.equal(call.url, endpoint + "operations/op-A");
});

test("bad receipts, denied requests and interrupted writes never reveal response bodies or trigger a retry", t => {
	const { check, requests, simulate } = prepare(t);
	const plan = check(prod);
	const cases = [
		[{ data: { path: "operations/op-A", done: true, error: { message: key } } }, "failed"],
		[operation(999, true), "mismatch"], [operation(801, false), "mismatch"],
		[{ status: 403, data: { message: key } }, "unconfirmed"],
		[{ status: 429, data: { message: key } }, "unconfirmed"],
		[{ status: 302, body: "redirect " + key }, "unconfirmed"],
		[{ exit: 28 }, "unconfirmed"], [{ body: "invalid " + key }, "unconfirmed"],
		[{ data: { path: "operations/../a" } }, "unconfirmed"],
		[{ data: { path: "operations/op-A", done: true, response: { path: "assets/801" } } }, "unconfirmed"],
		[{ data: { path: "operations/op-A", done: true, response: { path: "assets/801", isPublished: true } } }, "unconfirmed"],
		[{ body: "Z".repeat(1024 * 1024 + 1) }, "unconfirmed"],
	];
	for (const [reply, state] of cases) {
		simulate(reply);
		const result = check(apply(prod, plan), 1);
		assert.equal(result.state, state);
		assert.equal(result.uploadAttempted, true);
		assert(!result.ok);
	}
	assert.equal(requests().length, cases.length);
	simulate({ data: { path: "operations/op-A" } }, { exit: 7 });
	const interrupted = check([...apply(prod, plan), "--wait", "4"], 1);
	assert.equal(interrupted.operation, "op-A");
	assert.equal(interrupted.state, "unconfirmed");
	assert.deepEqual(requests().slice(-2).map(c => c.method), ["PATCH", "GET"]);
});

test("a link, FIFO, oversized output or missing folder cannot become a publishable input", t => {
	const { check, file, requests } = prepare(t);
	const path = file("Juego/dist/lobby.rbxlx");
	const backup = file("Juego/dist/reserva.rbxlx");
	fs.renameSync(path, backup);
	fs.symlinkSync(backup, path);
	assert.equal(check(stage, 2).state, "invalid");
	fs.unlinkSync(path);
	assert.equal(spawnSync("mkfifo", [path]).status, 0);
	assert.equal(check(stage, 2, { timeout: 3000 }).state, "invalid");
	fs.unlinkSync(path);
	fs.writeFileSync(path, "");
	fs.truncateSync(path, 100 * 1024 * 1024 + 1);
	assert.equal(check(stage, 2).state, "invalid");
	fs.renameSync(backup, path);
	fs.renameSync(file("Juego/dist"), file("Juego/respaldos"));
	assert.equal(check(stage, 2).state, "invalid");
	fs.symlinkSync(file("Juego/respaldos"), file("Juego/dist"));
	assert.equal(check(stage, 2).state, "invalid");
	assert.deepEqual(requests(), []);
});

test("a publish plan calls out unsupported materials, wraps and solid geometry before any write", t => {
	const { file, ok, check, requests, read, write } = prepare(t);
	assert.deepEqual(check(prod).studioOnly, {});
	const name = "Juego/dist/lobby.rbxlx";
	const items = ["SurfaceAppearance", "SurfaceAppearance", "UnionOperation", "WrapLayer", "Part"].map((kind, i) =>
		'<Item class="' + kind + '" referent="Test' + i + '"><Properties>' +
		'<string name="Name">Private design name</string></Properties></Item>');
	const text = read(name).replace("</roblox>", items.join("") + "</roblox>");
	write(name, text);
	const classes = { SurfaceAppearance: 2, UnionOperation: 1, WrapLayer: 1 };
	const result = check(prod);
	assert.equal(result.state, "planned");
	assert.deepEqual(result.studioOnly, classes);
	assert.match(result.warning, /Studio/);
	assert.doesNotMatch(JSON.stringify(result), /Private design name/);
	assert.match(ok(prod), /Aviso .*Studio.*SurfaceAppearance/);
	write("convert.luau", 'local r = require("@lune/roblox")\nlocal fs = require("@lune/fs")\n' +
		'fs.writeFile("Juego/dist/game.rbxl", r.serializePlace(r.deserializePlace(fs.readFile("' + name + '"))))\n');
	const lune = fileURLToPath(new URL("../target/lunarc/bin/lune", import.meta.url));
	const converted = spawnSync(lune, ["run", "convert.luau"], { encoding: "utf8", cwd: file(".") });
	assert.equal(converted.status, 0, converted.stderr);
	assert.deepEqual(check([...stage.slice(0, -1), "game"]).studioOnly, classes);
	assert.deepEqual(requests(), []);
});

test("a shared staging and production destination warns even across aliases and changes the approval fingerprint", t => {
	const { check, config, manifest, ok, requests, write } = prepare(t);
	const first = check(stage);
	assert.deepEqual(first.sharedWith, []);
	write(config, manifest.replace("lobby = 801", "game = 701"));
	const shared = check(stage);
	assert.deepEqual(shared.sharedWith, [{ environment: "prod", place: "game", mode: "publish" }]);
	assert.match(ok(stage), /Aviso.*mismo lugar.*prod.*game/);
	assert.match(ok(["context", "--from", "-"], { input: JSON.stringify(shared) }), /otros entornos=1/);
	assert.notEqual(first.confirmation, shared.confirmation);
	assert.equal(check(apply(stage, first), 2).uploadAttempted, false);
	write(config, manifest);
	assert.equal(check(apply(stage, shared), 2).uploadAttempted, false);
	assert.deepEqual(requests(), []);
});
