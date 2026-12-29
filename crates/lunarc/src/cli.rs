//! Typed arguments for the launcher, including commands that work before a manifest exists.

use crate::{Result, scaffold, shell, studio};

pub fn count(n: u64, singular: &str, plural: &str) -> String {
	let form = if n == 1 { singular } else { plural };
	format!("{n} {form}")
}

#[derive(Debug, usage_rs::Cli)]
#[usage(bin = "lunarc", completion, unknown_flags = "error")]
struct Cli {
	#[usage(subcommand)]
	command: Action,
}

#[derive(Debug, usage_rs::Subcommands)]
enum Action {
	/// Imprime o instala el autocompletado para la terminal.
	Completion(shell::Generate),
	/// Prepara las herramientas locales de Lunarc para Linux.
	Setup(shell::Setup),
	/// Crea un proyecto nuevo de Roblox.
	New(scaffold::New),
	/// Importa el código y los proyectos de Rojo de una carpeta existente.
	Init(crate::import::Import),
	/// Prepara tareas y ajustes del editor sin reemplazar archivos existentes.
	Editor(crate::editor::Editor),
	/// Inicia Luau LSP con los tipos de Roblox o el servidor de Sloptor por stdio.
	Lsp(crate::editor::Lsp),
	/// Resume el manifiesto o un informe JSON local sin ejecutar el proyecto.
	Context(crate::context::Context),
	/// Servidor MCP local de solo lectura para agentes. Usa --config para obtener la entrada del cliente.
	Agent(crate::agent::Agent),
	/// Consulta o instala guías opcionales de Lunarc para agentes.
	Skills(crate::skills::Skills),
	/// Prepara modelos de Blender para Roblox Studio en Linux.
	Model(crate::model::Model),
	/// Revisa un lugar empaquetado y, con confirmación, guarda o publica una versión.
	Publish(crate::cloud::publish::Publish),
	/// Revisa los recursos por contenido y sincroniza referencias de Luau o TypeScript.
	Assets(crate::cloud::assets::Assets),
	/// Configura la conexión con Roblox Studio.
	Mcp(studio::Mcp),
	/// Prepara Roblox Studio para trabajar en Linux.
	Studio(studio::Studio),
	/// Revisa una copia de Studio o compara scripts con --base, sin aplicar cambios.
	Syncback(crate::syncback::Preview),
	/// Reenvía los puertos de Rojo al equipo de Studio por SSH.
	Tunnel(studio::Tunnel),
	/// Compila al guardar y sirve uno o todos los mapas con Rojo.
	Dev(crate::live::Dev),
	/// Sirve uno o todos los mapas en Rojo sin iniciar el compilador.
	Serve(crate::live::Session),
	/// Revisa el entorno, el proyecto, sus herramientas y los puertos de Rojo.
	Doctor(crate::doctor::Doctor),
	/// Ensaya dos mapas de Rojo, MCP y la pérdida del túnel en un juego temporal.
	Rehearse(crate::rehearse::Rehearse),
	/// Ejecuta las pruebas locales de tests/ con Lune. Usa solo proyectos de confianza.
	Test(crate::runner::Tests),
	/// Prepara o revisa una prueba de arranque de cliente y servidor en Play de Studio.
	Smoke(crate::smoke::Smoke),
	/// Compara medidas de una interfaz en distintos tamaños de pantalla de Studio.
	Ui(crate::ui::Ui),
	/// Revisa luz y materiales sin editar el lugar y compara capturas PNG.
	Lighting(crate::lighting::Lighting),
	/// Compara tiempos de cliente o servidor, física y memoria en recorridos de Play.
	Profile(crate::profile::Profile),
	/// Explora un lugar y coloca objetos en relación con otros modelos.
	Scene(crate::scene::Scene),
	/// Verifica tipos, pruebas, lugares temporales y contratos. Usa solo proyectos de confianza.
	Verify(crate::verify::Verify),
	/// Comprueba las reglas de [contract] sobre un lugar guardado sin ejecutar sus scripts.
	Contract(crate::contract::Check),
	/// Genera el árbol de instancias de Rojo para Luau Language Server.
	Sourcemap(crate::sourcemap::Sourcemap),
	/// Comprueba tipos y avisos de Luau con las definiciones de Roblox por mapa.
	Analyze(crate::analyze::Analyze),
	/// Localiza un archivo en los lugares de Rojo o busca los archivos de una instancia.
	Why(crate::why::Why),
	/// Localiza las líneas de una traza de Studio en el proyecto.
	Trace(crate::trace::Trace),
	/// Lee o sigue Output de Studio y traduce trazas a tus fuentes locales.
	Logs(crate::trace::logs::Logs),
	/// Lista los lugares y puertos del proyecto.
	List(shell::List),
	/// Comprueba la sintaxis de Luau o los tipos de TypeScript.
	Check(shell::Check),
	/// Compila TypeScript o comprueba la sintaxis de Luau.
	Compile(crate::manifest::ProjectDir),
	/// Compila y empaqueta todos los mapas o la selección.
	Build(shell::Build),
	/// Revisa los cambios al guardar sin abrir Rojo.
	Watch(shell::Watch),
	/// Inspecciona los scripts empaquetados sin ejecutarlos.
	Inspect(shell::Inspect),
	/// Compara la estructura de scripts de dos lugares.
	Compare(shell::Compare),
	/// Compara el compilador con rbxtsc en copias temporales.
	Bench(shell::Bench),
}

pub fn execute() -> Result<u8> {
	match Cli::parse().command {
		Action::Completion(completion) => completion.run(),
		Action::New(new) => new.create(),
		Action::Init(import) => import.import(),
		Action::Editor(editor) => editor.run(),
		Action::Lsp(lsp) => lsp.run(),
		Action::Context(context) => context.run(),
		Action::Agent(agent) => agent.run(),
		Action::Skills(skills) => skills.run(),
		Action::Model(model) => model.run(),
		Action::Publish(publish) => publish.run(),
		Action::Assets(assets) => assets.run(),
		Action::Mcp(mcp) => mcp.execute(),
		Action::Studio(studio) => studio.execute(),
		Action::Syncback(preview) => preview.run(),
		Action::Tunnel(tunnel) => tunnel.execute(),
		Action::Dev(dev) => dev.execute(),
		Action::Serve(session) => session.serve(),
		Action::Doctor(doctor) => doctor.run(),
		Action::Rehearse(rehearsal) => rehearsal.run(),
		Action::Test(tests) => tests.run(),
		Action::Smoke(smoke) => smoke.run(),
		Action::Ui(ui) => ui.run(),
		Action::Lighting(lighting) => lighting.run(),
		Action::Profile(profile) => profile.run(),
		Action::Scene(scene) => scene.run(),
		Action::Verify(verify) => verify.run(),
		Action::Contract(check) => check.run(),
		Action::Sourcemap(map) => map.run(),
		Action::Analyze(analysis) => analysis.run(),
		Action::Why(why) => why.run(),
		Action::Trace(trace) => trace.run(),
		Action::Logs(logs) => logs.run(),
		// The shell and run_project own these commands. Their specs here support
		// --help and completion without parsing Sloptor's pass-through options.
		Action::Setup(_)
		| Action::List(_)
		| Action::Check(_)
		| Action::Compile(_)
		| Action::Build(_)
		| Action::Watch(_)
		| Action::Inspect(_)
		| Action::Compare(_)
		| Action::Bench(_) => Err("Usa el lanzador lunarc del repositorio.".into()),
	}
}
