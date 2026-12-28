import { spawn } from "node:child_process";
import { once } from "node:events";
import { readFileSync, realpathSync, watch, writeFileSync } from "node:fs";
import { basename, dirname, resolve, sep } from "node:path";
import { createInterface } from "node:readline";
import { setTimeout as delay } from "node:timers/promises";
import { stripVTControlCharacters } from "node:util";

// Consume real compiler boundaries. A type-only edit may legitimately write no Luau.
async function* builds(child, reference) {
	let log = "";
	let initial;
	for await (const raw of createInterface({ input: child.stdout })) {
		if (reference) {
			const line = stripVTControlCharacters(raw);
			log += line + "\n";
			const match = /Found (\d+) errors?\. Watching for file changes\./.exec(line);
			if (!match) continue;
			yield { ok: match[1] === "0", log };
			log = "";
		} else {
			const event = JSON.parse(raw);
			if (event.event === "watching") {
				yield initial;
				initial = null;
			}
			if (event.event === "buildEnd") {
				const log = event.diagnostics.map((d) => d.file + ": " + d.code + " " + d.message).join("\n");
				const result = { ok: event.ok, log, files: event.files, durationMs: event.durationMs };
				if (initial === undefined) initial = result;
				else yield result;
			}
		}
	}
}

function inside(dir, relative) {
	const file = realpathSync(resolve(dir, relative));
	if (!file.startsWith(realpathSync(dir) + sep)) throw new Error("Ruta fuera de la copia temporal: " + relative);
	return file;
}

export function edit(dir, spec) {
	const path = inside(dir, spec.source);
	const original = readFileSync(path, "utf8");
	if (!spec.from || typeof spec.to !== "string" || spec.from === spec.to || original.split(spec.from).length !== 2) {
		throw new Error("La edición exige una coincidencia única y un cambio real en " + spec.source);
	}
	return { path, original, next: original.replace(spec.from, () => spec.to) };
}

async function residentKiB(pid) {
	// Both processes have time to release their per-build allocations.
	await delay(300);
	const status = readFileSync("/proc/" + pid + "/status", "utf8");
	return Number(/^VmRSS:\s+(\d+) kB/m.exec(status)[1]);
}

async function localEdit(dir, spec, nextBuild) {
	const change = edit(dir, spec);
	const output = inside(dir, spec.output);
	const containsMarker = () => readFileSync(output, "utf8").includes(spec.marker);
	if (!spec.marker || containsMarker()) throw new Error("El marcador de la prueba local debe ser nuevo.");
	// Watch the parent to handle both in-place writes and atomic renames.
	let written;
	let failure;
	const observer = watch(dirname(output), (_, name) => {
		if (name !== basename(output) || written !== undefined) return;
		const now = performance.now();
		try {
			if (containsMarker()) written = now;
		} catch (error) {
			if (error.code !== "ENOENT") failure = error;
		}
	});
	observer.on("error", (error) => { failure = error; });
	try {
		const start = performance.now();
		writeFileSync(change.path, change.next);
		const result = await nextBuild();
		// A notification may be queued just behind the compiler's last line.
		if (written === undefined) await delay(50);
		if (failure) throw failure;
		if (written === undefined || !containsMarker()) throw new Error("No se observó el Luau esperado en " + spec.output);
		return { localMs: written - start, localFiles: result.files, localCompilerMs: result.durationMs };
	} finally {
		observer.close();
	}
}

export async function measureWatch(dir, tool, spec, probe) {
	const args = tool.reference ? ["--watch"] : [...tool.args, "--watch", "--json"];
	const child = spawn(tool.bin, args, { cwd: dir, stdio: ["ignore", "pipe", "inherit"] });
	const closed = once(child, "close");
	const events = builds(child, tool.reference);
	async function nextBuild(expected) {
		const timeout = setTimeout(() => child.kill("SIGKILL"), 90_000);
		try {
			const { value: result } = await events.next();
			if (!result) throw new Error("El proceso watch terminó antes de responder.");
			if (expected) {
				const found = result.log.split("\n").some((line) => line.includes(expected.dependent + ":") && line.includes(expected.code));
				if (result.ok || !found) throw new Error("Faltó el diagnóstico del dependiente " + expected.dependent + "\n" + result.log);
			} else if (!result.ok) {
				throw new Error(result.log);
			}
			return result;
		} finally {
			clearTimeout(timeout);
		}
	}

	try {
		await nextBuild();
		const initialKiB = await residentKiB(child.pid);
		const local = await localEdit(dir, spec.local, nextBuild);
		const afterLocalKiB = await residentKiB(child.pid);
		const shared = edit(dir, spec.shared);
		const start = performance.now();
		writeFileSync(shared.path, shared.next);
		const result = await nextBuild();
		const sharedMs = performance.now() - start;
		const afterSharedKiB = await residentKiB(child.pid);
		if (probe && spec.negative) {
			const broken = edit(dir, spec.negative);
			writeFileSync(broken.path, broken.next);
			await nextBuild(spec.negative);
			writeFileSync(broken.path, broken.original);
			await nextBuild();
		}
		return { ...local, sharedMs, sharedFiles: result.files, initialKiB, afterLocalKiB, afterSharedKiB };
	} finally {
		child.kill();
		const timeout = setTimeout(() => child.kill("SIGKILL"), 3000);
		await closed;
		clearTimeout(timeout);
	}
}
