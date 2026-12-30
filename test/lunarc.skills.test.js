import assert from "node:assert/strict";
import fs from "node:fs";
import test from "node:test";

import { sandbox } from "./lunarc.fixture.js";

const names = ["lunarc-dev", "lunarc-studio", "lunarc-modeling"];
const clients = { codex: ".agents", vscode: ".github", claude: ".claude", cursor: ".cursor" };

test("skill catalog is local, self-contained, and inspectable before creating a game", (t) => {
	const { ok, dir } = sandbox(t);
	const catalog = JSON.parse(ok(["skills", "list", "--pack", "core", "--json"]));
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
	for (const flags of [["--skills"], ["--skills-client", "codex"], ["--skills-pack", "lean"]]) {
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

test("the same catalog drives discovery, safe completion and offline guide contents", (t) => {
	const { dir, ok, cli } = sandbox(t);
	const packs = { core: 3, design: 9, systems: 4, quality: 3, lean: 3 };
	const list = (...args) => JSON.parse(ok(["skills", "list", ...args, "--json"]));
	const guides = list();
	assert.equal(new Set(guides.map((s) => s.name)).size, 22);
	assert.deepEqual(guides, list("--pack", "all"));
	assert.deepEqual(guides, Object.entries(packs).flatMap(([pack, count]) => {
		const selected = list("--pack", pack);
		assert.equal(selected.length, count);
		assert.ok(selected.every((item) => item.pack === pack));
		return selected;
	}));
	for (const { name, description, bytes, text, keywords } of guides) {
		assert.match(name, /^lunarc-[a-z-]+$/);
		assert.ok(description.length < 100);
		assert.equal(text, undefined);
		assert.equal(keywords, undefined);
		const file = ok(["skills", "show", name]);
		assert.match(file, new RegExp(`^---\\nname: ${name}\\ndescription: [^:\\n]{20,250}\\n---\\n\\n# `));
		assert.equal(bytes, Buffer.byteLength(file));
		assert.ok(bytes <= (names.includes(name) ? 4000 : 2050), name);
		assert.doesNotMatch(file, /\/workspace\/|\/home\//);
	}
	for (const line of ["skills show lunarc-", "skills install --only lunarc-", "skills status --only lunarc-"]) {
		const words = ok(["__complete_word__", "--shell", "fish", "--line", "lunarc " + line]);
		for (const { name } of guides) assert.ok(words.includes(name), name + " " + words);
	}
	assert.notEqual(cli(["skills", "show", "../../otra"]).status, 0);
	assert.deepEqual(fs.readdirSync(dir), []);
});

test("local skill search ranks topics without returning entire files", (t) => {
	const { dir, ok, cli } = sandbox(t);
	const search = (topic, ...args) => JSON.parse(ok(["skills", "search", topic, ...args, "--json"]));
	for (const [topic, best] of [
		["mover modelos", "scene"], ["colocar objetos", "scene"], ["Zed LSP", "dev"], ["Neovim sourcemap", "dev"],
		["brillo que ciega al sol", "lighting"], ["reflejos de plástico", "lighting"], ["blancos quemados", "lighting"],
		["iluminación", "lighting"], ["bloom", "lighting"], ["roughness", "lighting"], ["exposición", "lighting"],
		["animaciones de Blender", "animation"], ["rig R15", "animation"], ["huesos y pesos", "animation"],
		["ahorrar tokens", "context"], ["MÓVIL", "ui"], ["movil", "ui"], ["mo\u0301vil", "ui"],
		["diseño de niveles", "level"], ["pasar un mapa de Blender a Roblox Studio", "blender-map"], ["economía", "balance"], ["datos", "data"], ["seguridad", "network"],
		["memoria", "performance"], ["errores de CI", "debug"], ["git diff", "review"], ["uv", "modeling"],
		["upload_directories", "studio"], ["beta", "release"], ["jugar con dos clientes", "playtest"],
		["sincronizar recursos", "assets"], ["rbxassetid", "assets"], ["smoke arranque", "playtest"],
		["publish staging", "release"], ["logs en vivo", "debug"], ["jsonl", "debug"],
		["TextFits pantallas", "ui"], ["safe insets", "ui"],
	]) {
		const [first] = search(topic);
		assert.equal(first?.name, "lunarc-" + best, topic);
		assert.equal(first.text, undefined);
	}
	assert.deepEqual(search("memoria", "--pack", "design"), []);
	assert.match(ok(["skills", "search", "zzzzzz"]), /Sin coincidencias/);
	for (const topic of [" ", "de la", "a".repeat(513)]) {
		assert.notEqual(cli(["skills", "search", topic, "--json"]).status, 0);
	}
	assert.deepEqual(fs.readdirSync(dir), []);
});

test("pack selection works from the wizard and on existing projects, preserving user edits", (t) => {
	const { ok, cli, file, read, write } = sandbox(t);
	const args = ["new", "isla", "--name", "Isla", "--language", "luau", "--template", "game", "--mcp", "none"];
	const trial = cli([...args, "--interactive", "--dry-run"], { input: "desconocido\nLEAN\n2\n" });
	assert.equal(trial.status, 0, trial.stderr);
	assert.match(trial.stderr, /nombre de un grupo/);
	assert.match(trial.stderr, /ahorro de tokens/);
	assert.match(trial.stderr, /\.claude\/skills\/lunarc-context/);
	assert.doesNotMatch(trial.stderr, /lunarc-dev/);
	assert.ok(!fs.existsSync(file("isla")));
	ok([...args, "--skills-pack", "lean", "--yes"]);
	assert.deepEqual(fs.readdirSync(file("isla/.agents/skills")).sort(), ["lunarc-context", "lunarc-debug", "lunarc-review"]);
	const install = (...flags) => ["skills", "install", "isla", ...flags];
	for (const flags of [["--pack", "all", "--only", "lunarc-ui"], ["--only", "lunarc-invalid"], ["--pack", "unknown"]]) {
		assert.notEqual(cli(install(...flags)).status, 0);
	}
	assert.equal(cli(["skills", "status", "isla", "--pack", "all"]).status, 1);
	ok(install("--pack", "design", "--dry-run"));
	assert.ok(!fs.existsSync(file("isla/.agents/skills/lunarc-ui")));
	ok(install("--only", "lunarc-ui"));
	const custom = "isla/.agents/skills/lunarc-ui/SKILL.md";
	write(custom, "Guía personalizada");
	assert.equal(cli(install("--pack", "all", "--update")).status, 1);
	assert.equal(read(custom), "Guía personalizada");
	assert.equal(fs.readdirSync(file("isla/.agents/skills")).length, 4);
	for (const client of ["claude", "vscode", "cursor"]) {
		ok(install("--pack", "all", "--client", client));
		const status = JSON.parse(ok(["skills", "status", "isla", "--client", client, "--pack", "all", "--json"]));
		assert.equal(status.skills.length, 22);
		assert.ok(status.skills.every((s) => s.state === "current" && s.path.startsWith(clients[client] + "/skills/")));
	}
});

test("the Blender map skill installs optional local references and protects custom content and links", (t) => {
	const { ok, cli, read, file, write } = sandbox(t);
	const name = "lunarc-blender-map";
	const folder = "costa/.agents/skills/" + name;
	const topics = ["materiales", "formas", "studio"];
	const selection = ["costa", "--only", name];
	const install = ["skills", "install", ...selection];
	const status = ["skills", "status", ...selection, "--json"];
	const show = ["skills", "show", name];
	const guide = ok(show);
	assert.match(guide, /--bake 1024/);
	assert.match(guide, /--compare/);
	assert.match(guide, /--check-textures/);
	assert.match(ok([...show, "--reference", "formas"]), /--compare-mesh/);
	assert.match(ok([...show, "--reference", "formas"]), /--compare-each/);
	assert.match(guide, /--compare-each/);
	const materials = ok([...show, "--reference", "materiales"]);
	assert.match(materials, /Vista.html/);
	assert.match(materials, /Object Info → Random/);
	assert.match(materials, /--max-detail-error/);
	assert.match(guide, /Ampliar el detalle/);
	assert.match(guide, /Añadir captura de Studio/);
	const studio = ok([...show, "--reference", "studio"]);
	assert.match(studio, /Encuadrar en Studio/);
	assert.match(studio, /--template calibration/);
	assert.match(guide, /patrón de calibración/);
	assert.match(ok(["skills", "search", "calibración"]), /lunarc-blender-map/);
	assert.match(guide, /--focus/);
	assert.notEqual(cli([...show, "--reference", "../otro"]).status, 0);
	assert.notEqual(cli(["skills", "show", "lunarc-context", "--reference", "studio"]).status, 0);
	ok(["new", "costa", "--language", "luau", "--yes"]);
	const preview = JSON.parse(ok([...install, "--dry-run", "--json"]));
	assert.equal(preview.skills[0].references.length, 3);
	assert.ok(!fs.existsSync(file(folder)));
	ok(install);
	const entry = JSON.parse(ok(status)).skills[0];
	assert.ok(entry.references.every((ref) => ref.state === "current"));
	for (const topic of topics) {
		const path = "references/" + topic + ".md";
		assert.ok(guide.includes("(" + path + ")"));
		assert.equal(read(folder, path), ok([...show, "--reference", topic]));
	}
	const omitted = folder + "/references/formas.md";
	fs.unlinkSync(file(omitted));
	assert.equal(cli(status).status, 1);
	ok(install);
	assert.ok(fs.existsSync(file(omitted)));
	write(omitted, "Instrucciones del equipo\n");
	assert.equal(cli([...install, "--update"]).status, 1);
	assert.equal(read(omitted), "Instrucciones del equipo\n");
	fs.unlinkSync(file(omitted));
	fs.symlinkSync(file("outside"), file(omitted));
	assert.equal(cli([...install, "--update"]).status, 1);
	assert.ok(!fs.existsSync(file("outside")));
	fs.renameSync(file(folder, "references"), file("mine"));
	fs.symlinkSync(file("mine"), file(folder, "references"));
	assert.equal(cli(install).status, 1);
});
