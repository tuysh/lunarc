import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, readdirSync, readlinkSync, realpathSync, rmSync } from "node:fs";
import { isAbsolute, join, sep } from "node:path";

export function run(dir, bin, args) {
	const result = spawnSync(bin, args, { cwd: dir, encoding: "utf8", timeout: 120_000 });
	if (result.error) throw result.error;
	if (result.status !== 0) {
		throw new Error([bin, ...args].join(" ") + "\n" + result.stdout + result.stderr);
	}
	return result.stdout.trim();
}

export function sha256(file) {
	return createHash("sha256").update(readFileSync(file)).digest("hex");
}

function copy(inputs, dest) {
	execFileSync("cp", ["-a", "--reflink=auto", "--", ...inputs, dest]);
}

// Take one snapshot, including local changes and installed dependencies, before timing anything.
// Relative links such as node_modules/.bin/rbxtsc must resolve inside *each* copy.
export function snapshot(project, dest, spec) {
	for (const name of [...spec.inputs, ...spec.places, spec.outDir]) {
		if (typeof name !== "string" || !/^[\w@][\w@.-]*$/.test(name)) throw new Error("Nombre inválido en el caso: " + name);
	}
	mkdirSync(dest);
	copy(spec.inputs.map((name) => join(project, name)), dest);
	for (const path of [spec.outDir, "include", ".rotor", ...spec.places.map((p) => p + ".rbxlx")]) {
		if (existsSync(join(dest, path))) throw new Error("Se encontró una salida previa: " + path);
	}
	const entries = [];
	for (const name of readdirSync(dest, { recursive: true, withFileTypes: true })) {
		const file = join(name.parentPath, name.name);
		if (name.isSymbolicLink()) {
			if (isAbsolute(readlinkSync(file)) || !realpathSync(file).startsWith(realpathSync(dest) + sep)) {
				throw new Error("Enlace externo en la copia: " + file);
			}
			entries.push([file.slice(dest.length), "link", readlinkSync(file)]);
		} else if (name.isFile()) {
			entries.push([file.slice(dest.length), "file", sha256(file)]);
		}
	}
	return createHash("sha256").update(JSON.stringify(entries.sort())).digest("hex");
}

export async function isolated(snapshotDir, dest, action) {
	// Only clean up a directory created by this trial.
	mkdirSync(dest);
	try {
		copy([snapshotDir + "/."], dest);
		return await action(dest);
	} finally {
		rmSync(dest, { force: true, recursive: true });
	}
}

// Only accept direct, simple checks. Never invoke npm test, pre/post hooks, or a shell.
export function checks(dir, scripts) {
	const pkg = JSON.parse(readFileSync(join(dir, "package.json"), "utf8"));
	if (!scripts.length) throw new Error("Se necesita al menos una prueba de referencia.");
	return scripts.flatMap((name) => {
		const script = pkg.scripts[name];
		if (!script) throw new Error("Falta la prueba " + name);
		return script.split("&&").map((part) => {
			const cmd = part.trim();
			if (!/^(?:node [\w./][\w./-]*\.[cm]?js|lune run [\w./][\w./-]*)(?: [\w./-]+)*$/.test(cmd)
				|| cmd.includes("..") || cmd.includes(" /")) {
				throw new Error("Prueba no admitida sin recompilar: " + cmd);
			}
			return cmd.split(" ");
		});
	});
}

export function outputs(dir, spec, ignoreBanner = false) {
	const root = join(dir, spec.outDir);
	const files = readdirSync(root, { recursive: true }).filter((file) => /\.luau?$/.test(file)).sort();
	if (!files.length) throw new Error("No se generaron módulos en " + spec.outDir);
	return Object.fromEntries(files.map((name) => {
		const path = join(root, name);
		if (!ignoreBanner) return [name, sha256(path)];
		const source = readFileSync(path, "utf8").replace(/^-- Compiled with (?:roblox-ts|sloptor) v[^\n]*\n/, "");
		return [name, createHash("sha256").update(source).digest("hex")];
	}));
}

export function validate(dir, spec, commands) {
	const fingerprint = () => JSON.stringify([
		outputs(dir, spec),
		...spec.places.map((place) => sha256(join(dir, place + ".rbxlx"))),
	]);
	const before = fingerprint();
	const results = commands.map(([bin, ...args]) => {
		const command = [bin, ...args].join(" ");
		try {
			run(dir, bin === "node" ? process.execPath : bin, args);
			return { command, ok: true };
		} catch (error) {
			console.error(error.message);
			return { command, ok: false, error: error.message };
		}
	});
	if (fingerprint() !== before) throw new Error("Las pruebas cambiaron las salidas bajo evaluación.");
	return results;
}

export function median(numbers) {
	const sorted = [...numbers].sort((a, b) => a - b);
	const mid = Math.floor(sorted.length / 2);
	return sorted.length % 2 ? sorted[mid] : (sorted[mid - 1] + sorted[mid]) / 2;
}
