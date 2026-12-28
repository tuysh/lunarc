// Linux only. Invoke via ./lunarc bench; all compiler and test processes run inside copies.
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { cpus, release, tmpdir, totalmem } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { checks, isolated, median, outputs, run, sha256, snapshot, validate } from "./project.js";
import { measureWatch } from "./watch.js";

const repo = fileURLToPath(new URL("../..", import.meta.url));
const read = (path) => readFileSync(path, "utf8");

function revision(dir) {
	const git = (...args) => spawnSync("git", args, { cwd: dir, encoding: "utf8" }).stdout?.trim();
	const commit = git("rev-parse", "HEAD");
	return commit ? { commit, dirty: Boolean(git("status", "--porcelain")) } : null;
}

function cold(dir, tool, spec, rssPath) {
	const start = performance.now();
	run(dir, "/usr/bin/time", ["-o", rssPath, "-f", "%M", tool.bin, ...tool.args]);
	const coldMs = performance.now() - start;
	const peakKiB = Number(read(rssPath).trim());
	if (!(peakKiB > 0)) throw new Error("No se pudo medir el pico de RAM con GNU time.");
	const places = {};
	for (const place of spec.places) {
		const before = performance.now();
		run(dir, "rojo", ["build", place + ".project.json", "-o", place + ".rbxlx"]);
		places["rojo." + place + "Ms"] = performance.now() - before;
	}
	return { coldMs, peakKiB, ...places, totalMs: performance.now() - start };
}

function summary(rows) {
	const metrics = Object.keys(rows[0]).filter((key) => typeof rows[0][key] === "number");
	return Object.fromEntries(metrics.map((key) => [key, median(rows.map((row) => row[key]))]));
}

async function benchmark(project, spec, runs, work, save) {
	const original = join(work, "source");
	const inputHash = snapshot(project, original, spec);
	const commands = checks(original, spec.validationScripts);
	const rbxtsc = "./node_modules/.bin/rbxtsc";
	const fork = process.env.LUNARC_BIN;
	const version = run(original, rbxtsc, ["--version"]);
	if (version !== "3.0.0") throw new Error("Se necesita rbxtsc 3.0.0. Se encontró " + version);
	const forkArgs = ["build", "--no-fast"];
	if (spec.checkers !== undefined) {
		if (!Number.isSafeInteger(spec.checkers) || spec.checkers < 1) throw new Error("Valor de checkers inválido.");
		forkArgs.push("--checkers", String(spec.checkers));
	}
	const report = {
		date: new Date().toISOString(),
		machine: {
			os: /^PRETTY_NAME="?([^"\n]+)/m.exec(read("/etc/os-release"))?.[1],
			kernel: release(), cpu: cpus()[0].model, logicalCpus: cpus().length, ramBytes: totalmem(),
		},
		versions: {
			node: process.version, rbxtsc: version, fork: run(original, fork, ["--version"]),
			rojo: run(original, "rojo", ["--version"]), lune: run(original, "lune", ["--version"]),
			typescript: JSON.parse(read(join(original, "node_modules/typescript/package.json"))).version,
		},
		compiler: { revision: revision(repo), sha256: sha256(fork), profile: dirname(fork).split("/").pop(), args: forkArgs },
		project: { revision: revision(project), sha256: inputHash },
		spec, runs, samples: { rbxtsc: [], lunarc: [] }, validation: {},
	};
	const tools = [
		{ name: "rbxtsc", reference: true, bin: rbxtsc, args: [] },
		{ name: "lunarc", reference: false, bin: fork, args: forkArgs },
	];
	const files = {};
	const copy = (action) => isolated(original, join(work, "project"), action);
	save(report);
	for (let i = 0; i < runs; i++) {
		// Alternate the starting compiler. Never time two processes at once.
		for (const tool of tools) {
			const name = tool.name;
			console.log("Ronda %d/%d · %s", i + 1, runs, name);
			const build = await copy((dir) => {
				const result = cold(dir, tool, spec, join(work, "rss"));
				if (i === 0) {
					files[name] = outputs(dir, spec, true);
					console.log("  %d módulos, %d pruebas", Object.keys(files[name]).length, commands.length);
					report.validation[name] = validate(dir, spec, commands);
					save(report);
				}
				return result;
			});
			const watch = await copy((dir) => measureWatch(dir, tool, spec, i === 0));
			report.samples[name].push({ ...build, ...watch });
			save(report);
			console.log("  Limpia %d ms · Edición %d ms · Tipo %d ms", Math.round(build.coldMs), Math.round(watch.localMs), Math.round(watch.sharedMs));
		}
		tools.reverse();
	}
	report.medians = { rbxtsc: summary(report.samples.rbxtsc), lunarc: summary(report.samples.lunarc) };
	const { rbxtsc: before, lunarc: after } = report.medians;
	const passed = report.validation.rbxtsc.filter((item) => item.ok).map((item) => item.command);
	const regressions = report.validation.lunarc.filter((item) => !item.ok && passed.includes(item.command));
	const missing = Object.keys(files.rbxtsc).filter((f) => !(f in files.lunarc));
	const extra = Object.keys(files.lunarc).filter((f) => !(f in files.rbxtsc));
	const different = Object.keys(files.rbxtsc).filter((f) => f in files.lunarc && files.lunarc[f] !== files.rbxtsc[f]);
	report.differentAfterBanner = different;
	report.comparison = {
		coldReductionPercent: 100 * (1 - after.coldMs / before.coldMs),
		peakReductionPercent: 100 * (1 - after.peakKiB / before.peakKiB),
		localUnder100ms: report.samples.lunarc.filter((sample) => sample.localMs < 100).length,
		referencePassed: passed.length, total: commands.length, regressions,
		modules: Object.keys(files.rbxtsc).length, missing, extra, different: different.length,
		dependentDiagnosticAndRecovery: Boolean(spec.negative),
	};
	save(report);
	console.table(Object.keys(before).map((metric) => ({
		metric, rbxtsc: Number(before[metric].toFixed(2)), lunarc: Number(after[metric].toFixed(2)),
	})));
	console.log(report.comparison);
	if (missing.length || extra.length || regressions.length || passed.length !== commands.length) process.exitCode = 1;
}

async function main() {
	const { positionals, values } = parseArgs({
		allowPositionals: true,
		options: { runs: { type: "string", default: "10" }, report: { type: "string" } },
	});
	const runs = Number(values.runs);
	if (positionals.length !== 2 || !Number.isSafeInteger(runs) || runs < 1) {
		throw new Error("Uso: ./lunarc bench PROYECTO CASO.json [--runs 10] [--report archivo.json]");
	}
	const project = resolve(positionals[0]);
	if (process.platform !== "linux") throw new Error("El medidor necesita Linux y GNU time.");
	const spec = JSON.parse(read(positionals[1]));
	const dest = resolve(values.report ?? join(repo, "target/lunarc", "bench-" + Date.now() + ".json"));
	mkdirSync(dirname(dest), { recursive: true });
	writeFileSync(dest, "{}\n", { flag: "wx" });
	console.log("Informe", dest);
	const work = mkdtempSync(join(tmpdir(), "lunarc-"));
	try {
		await benchmark(project, spec, runs, work, (data) => writeFileSync(dest, JSON.stringify(data, null, 2) + "\n"));
	} finally {
		rmSync(work, { recursive: true, force: true });
	}
}

main().catch((error) => {
	console.error(error.message);
	process.exitCode = 1;
});
