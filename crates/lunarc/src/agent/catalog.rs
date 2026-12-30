//! Serve and enforce the same closed set of tool arguments.

use serde_json::{Value, json};

use super::{Answer, Server};
use crate::skills;

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
	let mut spec = json!({
		"name":name, "description":description,
		"inputSchema":{"type":"object","required":required,"additionalProperties":false},
		"annotations":{"readOnlyHint":true, "destructiveHint":false,"idempotentHint":true,"openWorldHint":false}
	});
	spec["inputSchema"]["properties"] = properties;
	spec
}

fn field(max: u64, description: &str) -> Value {
	json!({"type":"string", "minLength":1,"maxLength":max,"description":description})
}

fn valid(schema: &Value, args: &Value) -> bool {
	let Some(values) = args.as_object() else { return false };
	if let Some(required) = schema["required"].as_array()
		&& !required
			.iter()
			.all(|k| k.as_str().is_some_and(|name| values.contains_key(name)))
	{
		return false;
	}
	values.iter().all(|(name, arg)| {
		let rule = &schema["properties"][name];
		let Some(value) = arg.as_str() else { return false };
		if rule.is_null() || value.trim().is_empty() || value.chars().any(char::is_control) {
			return false;
		}
		rule["maxLength"]
			.as_u64()
			.is_none_or(|max| value.chars().count() as u64 <= max)
			&& rule["enum"].as_array().is_none_or(|options| options.contains(arg))
	})
}

impl Server {
	pub(super) fn tools(&self) -> Value {
		let place = field(128, "Alias de Rojo que devuelve lunarc_project.");
		let mut all = vec![
			tool(
				"lunarc_project",
				"Empieza aquí. Lenguaje, mapas y entornos. Con editor revisa solo su configuración, herramientas y mapa en disco, sin ejecutar el juego.",
				json!({"place":place, "editor":{"type":"string","enum":["vscode","neovim","zed"],
					"description":"Opcional. Para comprobar el mapa activo, pasa también el alias esperado en place."}}),
				&[],
			),
			tool(
				"lunarc_assets",
				"Plan local de recursos por contenido. Subidas previstas, caché, operaciones y entregas de Blender. No realiza envíos.",
				json!({}),
				&[],
			),
			tool(
				"lunarc_publish",
				"Revisa un lugar ya empaquetado, sus reglas y materiales que requieren Studio. No guarda ni publica.",
				json!({"environment":field(128,"Entorno de lunarc.toml."),"place":place}),
				&["environment"],
			),
			tool(
				"lunarc_skill_search",
				"Busca hasta cuatro guías integradas por tarea, sin instalar ni leer archivos del proyecto.",
				json!({"query":field(128,"Tema, por ejemplo texturas, red o ahorrar tokens.")}),
				&["query"],
			),
			tool(
				"lunarc_skill",
				"Lee una guía integrada o una de sus referencias de mapas o iluminación.",
				json!({"name":field(64,"Nombre exacto de la guía."),
					"reference":{"type":"string","enum":["materiales","formas","studio","luz","pruebas"]}}),
				&["name"],
			),
		];
		if self.log.is_some() {
			all.push(tool("lunarc_logs","Agrupa trazas por archivo y línea del registro elegido al arrancar. Sin mensajes. Pasa el cursor anterior para leer solo las novedades.",
				json!({"place":place,"cursor":field(64,"nextCursor de la consulta anterior."),
					"level":{"type":"string","enum":["info","warning","error"],"description":"Nivel mínimo. Por defecto incluye todas las ubicaciones."}}), &[]));
		}
		if self.map.is_some() {
			all.push(tool("lunarc_map","Escenas de Blender, entrega o informe de model verify. Usa focus con un ID de zona, pieza o marcador. En verify solo piezas con límites visuales.",
				json!({"focus":field(128,"Por ejemplo Z001 o Z001_0001.")}), &[]));
		}
		if self.smoke.is_some() {
			all.push(tool("lunarc_smoke","Revisa el registro de Play de la copia autorizada. Comprueba place, passed, phase y las rutas exigidas. Para esperar otra sesión pasa el último nextCursor.",
				json!({"cursor":field(24,"nextCursor de la prueba anterior en el mismo registro.")}), &[]));
		}
		if self.ui.is_some() {
			all.push(tool("lunarc_ui","Medidas de las pantallas autorizadas. Compara los avisos o pide un control C1, C2… No incluye texto del juego ni capturas de imagen.",
				json!({"focus":field(3,"ID del control en orden de la consulta, por ejemplo C1.")}), &[]));
		}
		if self.motion.is_some() {
			all.push(tool("lunarc_motion","Lee las acciones disponibles o las mediciones de una animación de Blender. Usa focus para revisar un hueso del clip. Verifica el resultado en Studio.",json!({"focus":field(5,"Índice del hueso J1, J2… según el informe.")}),&[]));
		}
		if self.pbr.is_some() {
			all.push(tool("lunarc_pbr","Mide color base, rugosidad y metalicidad en el GLB autorizado. Usa focus para ver los canales de una pieza. Confirma el resultado en Studio.",json!({"focus":field(16,"Índice local P1 o código Z001_0004.")}),&[]));
		}
		if self.lighting.is_some() {
			all.push(tool("lunarc_lighting","Revisa la luz y los materiales del lugar autorizado o compara los datos de un informe de capturas. Confirma la pérdida de detalle visualmente.",json!({}),&[]));
		}
		if self.profile.is_some() {
			all.push(tool("lunarc_profile","Compara p95, p50, física, memoria y presupuestos del informe autorizado. Comprueba si los datos son de ejemplo y cuántas vueltas se midieron.",json!({}),&[]));
		}
		Value::Array(all)
	}

	pub(super) fn invoke(&self, name: &str, args: &Value) -> Option<Answer> {
		let tools = self.tools();
		let spec = tools.as_array()?.iter().find(|t| t["name"] == name)?;
		if !valid(&spec["inputSchema"], args) {
			return None;
		}
		let place = args["place"].as_str();
		Some(match name {
			"lunarc_project" => args["editor"]
				.as_str()
				.map_or_else(|| self.brief(place), |name| self.editor(name, place)),
			"lunarc_assets" => self.assets(),
			"lunarc_publish" => self.publish(args["environment"].as_str()?, place),
			"lunarc_skill_search" => {
				skills::search(args["query"].as_str()?).map_err(|_| "Indica un tema concreto para buscar una guía.")
			}
			"lunarc_skill" => skills::guide(args["name"].as_str()?, args["reference"].as_str())
				.ok_or("Guía o referencia desconocida. Usa lunarc_skill_search."),
			"lunarc_map" => self.delivery(self.map.as_deref()?, args["focus"].as_str()),
			"lunarc_profile" => self.performance(self.profile.as_deref()?),
			"lunarc_motion" => self.motion_report(self.motion.as_deref()?, args["focus"].as_str()),
			"lunarc_pbr" => crate::lighting::materials(self.pbr.as_deref()?, args["focus"].as_str(), self.budget)
				.map_err(|_| "Revisa el modelo o informe de --pbr y el índice local de la pieza."),
			"lunarc_lighting" => crate::lighting::for_agent(self.lighting.as_deref()?, self.budget)
				.map_err(|_| "Revisa el lugar o informe autorizado con --lighting y repite la medición."),
			"lunarc_ui" => self.interface(self.ui.as_deref()?, args["focus"].as_str()),
			"lunarc_smoke" => {
				let binding = self.smoke.as_ref()?;
				let log = self.log.as_deref()?;
				super::project()
					.and_then(|config| binding.review(&config, log, args["cursor"].as_str()))
					.map_err(|_| "Revisa el paquete de origen, la copia autorizada y el registro de Studio.")
			}
			"lunarc_logs" => self.logs(
				self.log.as_deref()?,
				place,
				args["level"].as_str().unwrap_or("info"),
				args["cursor"].as_str(),
			),
			_ => return None,
		})
	}
}
