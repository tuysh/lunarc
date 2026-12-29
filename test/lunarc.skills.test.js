import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

const names = ["lunarc-dev", "lunarc-studio", "lunarc-modeling"];
const clients = { codex: ".agents", vscode: ".github", claude: ".claude", cursor: ".cursor" };

test("skill catalog is local, self-contained, and inspectable before creating a game", (t) => {
	const { ok, dir } = sandbox(t);
	const catalog = JSON.parse(ok(["skills", "list", "--json"]));
	assert.deepEqual(catalog.map(({ name }) => name), names);
	for (const name of names) {
		const text = ok(["skills", "show", name]);
		assert.ok(text.startsWith(`---\nname: ${name}\ndescription: `));
		assert.match(text, /\n---\n\n# /);
		assert.ok(!text.includes(dir));
	}
	const studio = ok(["skills", "show", "lunarc-studio"]);
	assert.match(studio, /upload_directories: \[\]/);
	assert.match(studio, /autorización explícita/);
	assert.match(studio, /5040645\/2/);
	assert.match(ok(["help", "skills", "install"]), /--dry-run/);
	assert.deepEqual(fs.readdirSync(dir), []);
});

test("noninteractive scaffolding and MCP clients never imply skill consent", (t) => {
	const { file, cli, ok } = sandbox(t);
	ok(["new", "isla", "--yes", "--language", "luau", "--mcp", "vinegar", "--client", "codex"], { env: { XDG_CONFIG_HOME: file("config") } });
	assert.ok(fs.existsSync(file("isla/.codex/config.toml")));
	for (const dest of Object.values(clients)) assert.ok(!fs.existsSync(file("isla", dest, "skills")));
	for (const flags of [["--skills"], ["--skills-client", "codex"]]) {
		assert.notEqual(cli(["new", "otro", "--yes", "--no-skills", ...flags]).status, 0);
		assert.ok(!fs.existsSync(file("otro")));
	}
	const args = ["new", "otro", "--name", "Juego", "--mcp", "none", "--language", "luau", "--template", "game", "--interactive"];
	const preview = cli([...args, "--dry-run"], { input: "sí\n3\n" });
	assert.equal(preview.status, 0, preview.stderr);
	assert.match(preview.stderr, /skills.*s\/N/);
	assert.match(preview.stderr, /\.github\/skills\/lunarc-modeling\/SKILL.md/);
	assert.doesNotMatch(preview.stdout, /SKILL/);
	assert.ok(!fs.existsSync(file("otro")));
	ok(args, { input: "\n" });
	assert.ok(!fs.existsSync(file("otro/.agents")));
	const noQuestion = cli([...args.map((v) => v === "otro" ? "nueva" : v), "--no-skills"]);
	assert.equal(noQuestion.status, 0, noQuestion.stderr);
	assert.doesNotMatch(noQuestion.stderr, /skills/);
});

test("project skills follow the selected client, work without MCP and never overwrite customized guides", (t) => {
	const { file, cli, read, ok, write } = sandbox(t);
	ok(["new", "isla", "--skills", "--language", "luau", "--yes"]);
	const cwd = file("isla/src");
	for (const [client, folder] of Object.entries(clients)) {
		const args = ["--client", client, "--json"];
		const preview = JSON.parse(ok(["skills", "install", "--dry-run", ...args], { cwd }));
		assert.equal(preview.dryRun, true);
		assert.ok(preview.skills.every(({ state }) => state === (client === "codex" ? "current" : "missing")));
		if (client !== "codex") assert.ok(!fs.existsSync(file("isla", folder)));
		ok(["skills", "install", ...args], { cwd });
		const check = JSON.parse(ok(["skills", "status", "isla", ...args]));
		assert.deepEqual(check.skills.map(({ state }) => state), names.map(() => "current"));
		for (const name of names) {
			assert.equal(read("isla", folder, "skills", name, "SKILL.md"), ok(["skills", "show", name]));
		}
	}
	const guide = "isla/.agents/skills/lunarc-dev/SKILL.md";
	fs.unlinkSync(file(guide));
	const custom = "isla/.agents/skills/lunarc-studio/SKILL.md";
	write(custom, "Mis instrucciones");
	const blocked = cli(["skills", "install", "isla", "--json"]);
	assert.equal(blocked.status, 1);
	assert.deepEqual(JSON.parse(blocked.stdout).skills.map((item) => item.state), ["missing", "custom", "current"]);
	assert.ok(!fs.existsSync(file(guide)));
	assert.equal(cli(["skills", "install", "isla", "--update"]).status, 1);
	assert.ok(!fs.existsSync(file(guide)));
	ok(["skills", "install", "isla", "--only", "lunarc-dev"]);
	assert.equal(read(guide), ok(["skills", "show", "lunarc-dev"]));
	assert.equal(read(custom), "Mis instrucciones");
	assert.equal(cli(["skills", "status", "isla"]).status, 1);
});

test("init and mcp setup preflight skills, handle symlinks and honor client overrides", (t) => {
	const { file, cli, ok, write, read } = sandbox(t);
	write("source/src/shared/message.luau", 'return "hi"');
	fs.mkdirSync(file("outside"));
	fs.symlinkSync(file("outside"), file("source/.github"));
	const args = ["init", "source", "--yes", "--language", "luau", "--skills-client", "vscode"];
	assert.notEqual(cli(args).status, 0);
	assert.ok(!fs.existsSync(file("source/lunarc.toml")));
	assert.deepEqual(fs.readdirSync(file("outside")), []);
	fs.unlinkSync(file("source/.github"));
	ok([...args, "--dry-run"]);
	assert.ok(!fs.existsSync(file("source/.github")));
	ok(args);
	assert.equal(read("source/.github/skills/lunarc-dev/SKILL.md"), ok(["skills", "show", "lunarc-dev"]));
	const env = { XDG_CONFIG_HOME: file("config") };
	ok(["mcp", "setup", "source", "--mcp", "tuxblox", "--gateway", "/bin/true", "--client", "cursor", "--skills", "--yes"], { env });
	assert.ok(fs.existsSync(file("source/.cursor/skills/lunarc-studio/SKILL.md")));
	assert.ok(!fs.existsSync(file("source/.agents")));
	const status = ok(["mcp", "status", "source", "--json"], { env });
	assert.equal(JSON.parse(status).provider, "tuxblox");
	fs.mkdirSync(file("source/.claude/skills/lunarc-dev"), { recursive: true });
	fs.symlinkSync(file("outside/absent"), file("source/.claude/skills/lunarc-dev/SKILL.md"));
	const blocked = cli(["mcp", "setup", "source", "--mcp", "none", "--skills-client", "claude", "--yes"], { env });
	assert.notEqual(blocked.status, 0);
	assert.ok(!fs.existsSync(file("outside/absent")));
	assert.equal(ok(["mcp", "status", "source", "--json"], { env }), status);
});
