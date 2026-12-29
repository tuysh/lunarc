#!/usr/bin/env node
// Local stdio fixture. Never connects to an editor, network or account.
const fs = require("node:fs");
const { spawnSync } = require("node:child_process");
const { createInterface } = require("node:readline");

const env = process.env;
const mode = env.STUDIO_MODE;
const record = value => fs.appendFileSync(env.STUDIO_EVENTS, JSON.stringify(value) + "\n");
if (env.ROBLOX_API_KEY) process.exit(20);
const field = mode === "script" ? "script" : "code";
const required = [field, "studio_id", "datamodel_type"];
const properties = {
	[field]: { type: "string" }, studio_id: { type: "string" },
	datamodel_type: { type: "string", enum: mode === "wrong-schema" ? ["Client"] : ["Edit", "Client", "Server"] },
};

function dispatch(name, args) {
	if (name === "list_roblox_studios") {
		record(name);
		return { studios: [{ studio_id: "other", name: "SECRET-OTHER" }, { id: "window-1", place_id: "42" }] };
	}
	if (args.studio_id !== "window-1") process.exit(23);
	if (name === "get_studio_state") {
		record(name);
		return { play_state: mode === "play" ? "Playing" : "Stopped", datamodel_types: ["Edit"] };
	}
	if (name !== "execute_luau" || args.datamodel_type !== "Edit" || typeof args[field] !== "string") process.exit(24);
	const live = args[field].includes("TryBeginRecording");
	record(live ? "commit" : "query");
	if (mode === "disconnect" && live) process.exit(29);
	if (mode === "misleading" && live) return { protocol: "LunarcScene1", ok: true, applied: true, action: "place" };
	fs.writeFileSync(env.STUDIO_QUERY, args[field]);
	const p = spawnSync(env.STUDIO_LUNE, ["run", env.STUDIO_MOCK], { encoding: "utf8", timeout: 7000 });
	if (p.status !== 0) {
		fs.writeFileSync(env.STUDIO_FAILURE, p.stderr + p.stdout);
		process.exit(25);
	}
	const data = JSON.parse(p.stdout);
	data.context = "SECRET-LOG";
	if (Array.isArray(data.items) && data.items[0]) data.items[0].source = "SECRET-CODE";
	if (mode === "wrong-destination") data.destination = "SECRET-DESTINATION";
	if (mode === "untrusted-reply") data.after = ["SECRET-TEXT", 0, 0];
	if (mode === "untrusted-site") data.placements[1].extra = "SECRET-SITE";
	if (mode === "missing-site") data.placements.pop();
	if (mode === "wrong-site") data.placements[1].destination = data.placements[0].destination;
	return { result: JSON.stringify(data) };
}

createInterface({ input: process.stdin }).on("line", line => {
	const message = JSON.parse(line);
	if (message.id == null) return;
	let result;
	if (message.method === "initialize") {
		result = { protocolVersion: "2025-11-25", capabilities: { tools: {} }, serverInfo: { name: "local-fixture" } };
	} else if (message.method === "tools/list") {
		result = { tools: [{ name: "list_roblox_studios" }, { name: "get_studio_state" },
			{ name: "execute_luau", inputSchema: { type: "object", properties, required } }] };
	} else {
		if (message.method !== "tools/call") process.exit(26);
		const value = dispatch(message.params.name, message.params.arguments);
		result = mode === "script" ? { structuredContent: value } : { content: [{ type: "text", text: JSON.stringify(value) }] };
	}
	process.stdout.write(JSON.stringify({ jsonrpc: "2.0", id: message.id, result }) + "\n");
});
