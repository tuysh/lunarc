//! One small local index for help, completion, discovery and installation.

use std::io::{self, Write};

use serde::Serialize;
use usage_rs::complete::{Candidate, CompleteCtx};

use crate::Result;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, usage_rs::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub(super) enum Pack {
	#[default]
	Core,
	Design,
	Systems,
	Quality,
	Lean,
	All,
}

impl Pack {
	pub(super) fn includes(self, skill: &Skill) -> bool {
		self == Self::All || self == skill.pack
	}

	const fn name(self) -> &'static str {
		match self {
			Self::Core => "core",
			Self::Design => "design",
			Self::Systems => "systems",
			Self::Quality => "quality",
			Self::Lean => "lean",
			Self::All => "all",
		}
	}
}

#[derive(Serialize)]
pub(super) struct Skill {
	pub name: &'static str,
	pack: Pack,
	description: &'static str,
	bytes: usize,
	#[serde(skip)]
	pub text: &'static str,
	#[serde(skip)]
	keywords: &'static str,
}

macro_rules! skill {
	($pack:ident, $name:literal, $description:literal, $keywords:literal) => {{
		const TEXT: &str = include_str!(concat!("../../templates/skills/lunarc-", $name, "/SKILL.md"));
		Skill {
			name: concat!("lunarc-", $name),
			text: TEXT,
			bytes: TEXT.len(),
			pack: Pack::$pack,
			description: $description,
			keywords: $keywords,
		}
	}};
}

pub(super) const CATALOG: &[Skill] = &[
	skill!(
		Core,
		"dev",
		"Luau, TypeScript, Rojo, depuración y pruebas locales",
		"desarrollo programar codigo linux lune scripts editor zed neovim nvim vscode lsp sourcemap autocompletado"
	),
	skill!(
		Core,
		"studio",
		"Conexión MCP, permisos de Studio y subidas con Open Cloud",
		"upload_directories vinegar tuxblox ssh remoto importar publicar assets"
	),
	skill!(
		Core,
		"modeling",
		"Modelado en Blender, mallas y exportación FBX o GLB",
		"3d arte materiales modelos modelar texturas escala uv studs"
	),
	skill!(
		Design,
		"loop",
		"Diseño del primer minuto, tutorial y bucle de juego",
		"prototipo onboarding ideas mecanica retencion inicio core loop diversion"
	),
	skill!(
		Design,
		"level",
		"Diseño de niveles, rutas, obstáculos y reaparición",
		"mapa obby obbies explorar plataformas graybox bloques mundo checkpoint"
	),
	skill!(
		Design,
		"scene",
		"Colocar, mover y duplicar modelos en un lugar de Roblox",
		"colocacion piezas objetos escena posicion orientar encajar attachment snap pivote cframe rotar alinear obstaculos plano espacio frente puerta grupos pairedwith"
	),
	skill!(
		Design,
		"blender-map",
		"Pasar un mapa de Blender a Roblox Studio por zonas GLB",
		"mapas importar convertir exportar escena coleccion colisiones escala coordenadas maqueta streaming spawn rbxlx fidelidad horneado bake normales texturas materiales pbr transparencia gltf formas calibracion calibration patron importador escenas fotograma fotogramas frame snapshot estatica visibilidad ocultas"
	),
	skill!(
		Design,
		"lighting",
		"Iluminación, blancos quemados al sol, brillo y reflejos de plástico",
		"luz luces iluminacion ciega cegar deslumbramiento deslumbrante sol reflejo plastico plastic bloom halo halos exposicion sobreexposicion pantalla saturacion contraluz sombras resplandor glare sunrays rugosidad roughness metalness reflectance pbr surfaceappearance screenshots capturas png glb albedo texel metallicfactor roughnessfactor glossiness"
	),
	skill!(
		Design,
		"animation",
		"Animaciones de Blender a Studio, esqueletos, acciones y bucles",
		"animacion animaciones rig rigs esqueleto r15 custom skinning articulacion huesos hueso bones pesos root motion in-place quieto retarget bucle loop fbx glb nla action clip clips keyframes poses exportar martin aleteo"
	),
	skill!(
		Design,
		"feel",
		"Respuesta de los controles, cámara, animación y efectos",
		"movimiento pulido sonido impacto vfx salto combate feedback game feel"
	),
	skill!(
		Design,
		"ui",
		"Interfaz móvil, mando, teclado y accesibilidad",
		"hud ux menu botones tactil pantalla pantallas traduccion controles gamepad ui mobile textfits recorte resoluciones emulador safe insets tablet"
	),
	skill!(
		Design,
		"balance",
		"Economía, dificultad y equilibrio de recompensas",
		"progresion azar monedas saldo simulacion precios semillas loot curva tienda"
	),
	skill!(
		Systems,
		"architecture",
		"Módulos de Luau y TypeScript compartidos entre mapas",
		"arquitectura sistemas dependencias servicio tipos organizar multiplace rojo"
	),
	skill!(
		Systems,
		"network",
		"RemoteEvent, latencia y validación del servidor",
		"red seguridad remote remotes remotefunction multijugador replicacion cliente autoridad"
	),
	skill!(
		Systems,
		"data",
		"Perfiles, DataStore y guardado del progreso",
		"datos persistencia migracion reconexion updateasync sesiones inventario guardar"
	),
	skill!(
		Systems,
		"assets",
		"Sincronizar recursos y generar referencias tipadas de Open Cloud",
		"assets imagenes texturas audio sonido modelos subir sincronizacion cuotas id rbxassetid contenido sha256 inventario"
	),
	skill!(
		Quality,
		"playtest",
		"Pruebas de juego en Studio, dos clientes y dispositivos",
		"qa sesion jugador experiencia emulacion testers multijugador testear smoke arranque comprobacion cliente servidor play solo"
	),
	skill!(
		Quality,
		"performance",
		"Rendimiento, FPS, memoria, profile diff y MicroProfiler",
		"optimizar optimizacion tiempo carga lentitud lag gpu cpu picos trafico perfilado p95 regression regresion frametime heartbeat physics tirones"
	),
	skill!(
		Quality,
		"release",
		"Preparar una beta, revisar riesgos y poder volver atrás",
		"lanzamiento publicar publicacion publish staging produccion prod version calidad despliegue rollback place open cloud"
	),
	skill!(
		Lean,
		"context",
		"Ahorrar tokens al resumir informes y limitar el contexto",
		"ahorro reducir consumir menos costo coste comprimir resumen logs presupuesto agente budget compact"
	),
	skill!(
		Lean,
		"review",
		"Revisar un cambio de Git con poco contexto",
		"diff pr revision codigo regresion parche pull request tokens"
	),
	skill!(
		Lean,
		"debug",
		"Aislar fallos, trazas y semillas sin volcar los registros",
		"error bug depurar depuracion output ci traceback stacktrace logs follow directo vivo jsonl registros diagnostico pruebas intermitentes"
	),
];

pub(super) fn find(name: &str) -> Result<&'static Skill> {
	CATALOG
		.iter()
		.find(|item| item.name == name)
		.ok_or_else(|| "Skill desconocida. Consulta lunarc skills list.".into())
}

pub(super) fn names<T>(_: &T, _: &CompleteCtx<'_>) -> Vec<Candidate<'static>> {
	CATALOG
		.iter()
		.map(|s| Candidate::described(s.name, s.description))
		.collect()
}

fn normalize(s: &str) -> String {
	s.to_lowercase()
		.chars()
		.filter(|c| !('\u{0300}'..='\u{036f}').contains(c))
		.map(|c| match c {
			'á' => 'a',
			'é' => 'e',
			'í' => 'i',
			'ó' => 'o',
			'ú' | 'ü' => 'u',
			'ñ' => 'n',
			c if c.is_alphanumeric() => c,
			_ => ' ',
		})
		.collect()
}

fn score(skill: &Skill, terms: &[&str]) -> usize {
	let title = normalize(skill.description);
	let name = skill.name.trim_start_matches("lunarc-");
	terms
		.iter()
		.map(|term| {
			let matches = |word: &str| word == *term || (term.len() >= 3 && word.starts_with(term));
			if name == *term {
				8
			} else if title.split_whitespace().any(matches) {
				4
			} else if skill.keywords.split_whitespace().any(matches) || matches(name) || matches(skill.pack.name()) {
				2
			} else {
				0
			}
		})
		.sum()
}

pub(super) fn search(pack: Pack, query: Option<&str>) -> Result<Vec<&'static Skill>> {
	if query.is_some_and(|q| q.len() > 512) {
		return Err("Usa una búsqueda de hasta 512 bytes.".into());
	}
	let normalized = normalize(query.unwrap_or_default());
	let mut terms: Vec<_> = normalized
		.split_whitespace()
		.filter(|term| {
			term.len() >= 2
				&& !matches!(
					*term,
					"de" | "en" | "el" | "la" | "un" | "los" | "las" | "con" | "para" | "del" | "lunarc" | "roblox"
				)
		})
		.collect();
	terms.sort_unstable();
	terms.dedup();
	if query.is_some() && terms.is_empty() {
		return Err("Indica un tema, por ejemplo «ahorrar tokens» o «móvil».".into());
	}
	let mut results: Vec<_> = CATALOG
		.iter()
		.filter(|s| pack.includes(s))
		.filter_map(|s| {
			let weight = score(s, &terms);
			(query.is_none() || weight > 0).then_some((weight, s))
		})
		.collect();
	results.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
	Ok(results.into_iter().map(|(_, skill)| skill).collect())
}

pub(super) fn list(pack: Pack, query: Option<&str>, json: bool) -> Result<()> {
	let skills = search(pack, query)?;
	let mut out = io::stdout().lock();
	if json {
		writeln!(out, "{}", serde_json::to_string(&skills)?)?;
	} else if skills.is_empty() {
		writeln!(
			out,
			"Sin coincidencias. Usa lunarc skills list para ver todos los temas."
		)?;
	} else {
		for s in skills {
			writeln!(out, "{:<8}  {:<19}  {}", s.pack.name(), s.name, s.description)?;
		}
	}
	Ok(())
}
