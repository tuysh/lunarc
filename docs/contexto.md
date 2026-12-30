# Reducir el contexto de un asistente

Si el agente solo necesita saber qué falló, puedes empezar por el resumen de Lunarc y volver al informe original cuando necesites el mensaje exacto. El comando funciona localmente. Resume archivos en el equipo sin iniciar Studio, consultar credenciales, ejecutar el código del juego ni enviar datos.

Para un agente sin terminal, [`lunarc agent`](agentes.md) utiliza estos mismos resúmenes mediante MCP. Puedes limitar el presupuesto del diagnóstico y autorizar por separado un registro, una entrega de Blender o medidas de interfaz. En `lunarc_logs` pasa el último `nextCursor` como `cursor` y comprueba `reset` y `trimmed` para distinguir las novedades de una lectura parcial.

## Orientarse en un proyecto

```bash
lunarc context
lunarc context ../Archipielago --place lobby
lunarc context --json --max-bytes 900
```

Lunarc comprueba el manifiesto, muestra el lenguaje y las rutas de Rojo, y deja fuera el código fuente y los datos de la conexión de Studio. Para buscar una instancia concreta puedes continuar con `lunarc why`. Si el mapa usa un archivo externo de Rojo, verás su ruta.

## Resumir un informe

```bash
# En Bash, evita que un error anterior de la tubería pase inadvertido
set -o pipefail
lunarc doctor --json | lunarc context --from -
lunarc model check Faro.blend --json | lunarc context --from -
lunarc context --from informe.json --max-bytes 900
```

`--from` recibe un archivo normal o un solo JSON por la entrada estándar. No hace falta estar en un proyecto. Solo la parte izquierda de cada tubería ejecuta la tarea. Usa pruebas y modelos de confianza.

| Informe de origen | Qué se conserva |
| --- | --- |
| `doctor --json` o `doctor --share` | Controles, errores y avisos. Los errores aparecen primero. |
| [`logs --json`](lunarc.md#seguir-output-en-directo) | Eventos por nivel y repeticiones por ubicación local. Distingue una lectura parcial, las rutas ambiguas y los mapas obsoletos. El estado corresponde a la lectura. |
| [`publish --env staging --json`](open-cloud.md) | Estado, modo, bytes, reglas, aviso de instancias que requieren Studio y necesidad de consultar una operación. |
| [`assets --json`](open-cloud.md#sincronizar-recursos) | Recuento del plan, subidas previstas, caché, bloqueos y resultados de operaciones. Omite propietario, IDs, rutas y huellas. |
| [`smoke check Arranque --json`](arranque.md) | Fase pendiente o resultado del servidor y el cliente. Indica si se exigieron rutas, sin mensajes ni identificadores de sesión. |
| [`ui check Medidas.log --json`](interfaz.md) o `ui.json` | Avisos por pantalla y control, con el estado global. `--focus C1` añade la ruta y las medidas de ese control. |
| `test --json` | Resultados, parada anticipada, pruebas fallidas, código, semilla e intento. |
| `verify --json` | Código, pasos, pruebas omitidas o ejecutadas, mapas construidos, fallos y métricas de scripts. |
| `contract --json` | Reglas, incumplimientos y rutas de instancias afectadas. |
| `inspect --json` | Scripts, errores de sintaxis y tamaños. |
| `model check --json` o `model export --json` | Mallas, triángulos, incidencias y malla de mayor coste. |
| `model map --json` o el archivo `map.json` | Estado, zonas, colisiones, apariciones, horneado, canales de textura, diferencias de color, opacidad y detalle si se pidieron e incidencias. |
| `model verify --json` | Archivos verificados, peores vistas si activas [límites visuales](fidelidad.md#comprobar-límites-de-diferencia) y, con una copia guardada, montaje, ausencias, diferencias y cambios comunes de escala o posición. Con `--check-textures` incluye los canales comprobados y las asignaciones que faltan. |
| `mcp upload --json` | Si se intentó un envío, sus permisos cuando se conocen y si queda pendiente. Nunca inicia ni repite una subida. |

### Consultar una parte del mapa

Conserva la [entrega de Blender](mapas.md) para poder volver a los detalles. En el primer comando se lee la zona. En los siguientes se consulta una pieza por su identificador o un marcador por su nombre exacto. Sustituye los ejemplos por los de tu entrega.

```bash
lunarc context --from Entrega/map.json --focus Z003
lunarc context --from Entrega/map.json --focus Z003_0001
lunarc context --from Entrega/map.json --focus COL_Caja_0
lunarc model verify Entrega --input Copia.rbxlx --check-textures --json | lunarc context --from -
# Si generaste la entrega con --compare
lunarc model verify Entrega --max-detail-error 5 --json | lunarc context --from -
```

`--focus` selecciona un elemento único del inventario. Al elegir una malla se incluyen sus canales de textura cuando están disponibles. En un mapa creado con [`--compare-each`](fidelidad.md#comparar-varias-piezas), el resumen muestra los ID seleccionados. Usa `--focus ID` para consultar los tres ángulos de una pieza. En un informe de verificación con límites, `revisar` enumera los ID que fallaron. Usa `lunarc context --from Limites.json --focus Z001_0001` para consultar los máximos y los límites de una pieza. El estado y el código de salida conservan el resultado de la verificación completa. Un identificador puede cambiar si se reorganizan las colecciones. Para ver los resultados de [la comparación visual](fidelidad.md) usa el resumen del mapa sin `--focus`. Si el mapa se preparó con `--compare-mesh` verás la pieza elegida junto a los resultados de las tres vistas. El nombre de cada vista corresponde a `iso`, `reverse` o `top`.

Con `--check-textures`, los informes de `model verify` desde v0.19.0 indican el canal que falta. Por ejemplo, `error MAP_TEXTURE · Z003_0007 · NormalMap` permite buscar la pieza en **Materiales** y revisar solo el relieve. Con `MAP_ALPHA` revisa tanto la imagen de color como `AlphaMode.Transparency`. El resumen obtiene la pista de una lista de canales conocidos y omite los mensajes libres y los identificadores de recursos. Los informes antiguos conservan el código y la pieza.

### Localizar una diferencia en una animación

```bash
lunarc model motion Ave.blend --action Aleteo --loop --json > Vuelo.json
lunarc context --from Vuelo.json
lunarc context --from Vuelo.json --focus J3
```

Anota los índices `J1`, `J2` y siguientes que acompañan a los errores máximos. `--focus` identifica el hueso por posición en `rig.joints`, su padre y los fotogramas donde más se desvió. El resumen acepta también la [lista de acciones](animaciones.md) sin `--focus`.

### Conservar el original para investigar

Un ejemplo para Bash en un proyecto de confianza. `mktemp` elige un archivo privado nuevo. Conserva el informe mientras lo necesites. Puede incluir mensajes, código o rutas privadas.

```bash
informe=$(mktemp) || exit 1
estado=0
lunarc test --seed 71 --repeat 10 --json > "$informe" || estado=$?
printf 'Informe en %s · estado de las pruebas %s\n' "$informe" "$estado"
lunarc context --from "$informe"
```

Una prueba que falla en el segundo intento puede producir esta salida.

```text
test · FALLO · correctas=5 fallos=1 · parada anticipada
código=1 seed=72 intento=2 · tests/route.test.luau
```

Repite el caso con `lunarc test --filter route --seed 72`. Para leer solo el fallo almacenado, si tienes `jq` usa `jq '.tests[] | select(.ok == false and .seed == 72)' "$informe"`. Revisa el contenido antes de compartirlo. El resumen puede incluir nombres del proyecto, rutas relativas, identificadores de controles y nombres de piezas. Para un diagnóstico sin esos nombres usa `lunarc doctor --share`.

### Revisar los cambios de Open Cloud

```bash
lunarc assets --json | lunarc context --from -
lunarc publish --env staging --json | lunarc context --from -
```

El resumen permite decidir si conviene inspeccionar el detalle. Los recuentos de **Plan** describen lo previsto al iniciar el comando. **Resultado** resume lo que llegó a completarse en esa ejecución. Confirma el destino, propietario y archivos en el informe completo antes de autorizar una escritura. Un resumen omite las huellas de confirmación.

### Un fallo que se repite en Studio

```bash
lunarc logs --tail 500 --level error --json | lunarc context --from - --max-bytes 512
```

El resumen agrupa las ubicaciones locales por nivel. No incluye los nombres de instancias en ejecución ni el texto de ningún mensaje. Si una traza corresponde a varios lugares, se indica cada ubicación candidata. Un mismo fallo puede producir varios eventos. Revisa el registro original en privado para conocer la causa.

En una prueba local con 20 repeticiones del mismo error en Luau, cada repetición tenía un mensaje, un inicio de pila, una ubicación y un fin de pila. El registro sintético ocupaba 3 020 tokens con `o200k_base`. El informe `logs --json` con 40 eventos ocupaba 2 679. El resumen ocupaba 41 en texto y 63 en JSON.

```text
logs · OK · lectura · líneas=80 eventos=40 error=40 aviso=0 info=0 largas=0
20× error · main · src/server/main.server.luau:5
```

### Límites y estados

- `--max-bytes` ajusta la salida entre 256 y 65 536 bytes UTF-8. El valor habitual es 1 600. El límite incluye el salto de línea final. Se omiten registros completos y se marca con `…` un nombre largo. La entrada está limitada a 16 MiB.
- `--json` devuelve `kind`, `ok`, `inputBytes`, `summary`, `items` y `omitted`. Este último cuenta registros de detalle que no caben y las incidencias ya omitidas por `contract` o por la comprobación de una copia del mapa. La selección deja fuera los mensajes y registros crudos. Si necesitas más detalles, usa el original.
- La salida del comando vale `0` para un informe correcto, `1` para un informe de fallo reconocido y `2` si la entrada no se pudo resumir. Guarda el estado del comando original si necesitas distinguir un tiempo de espera de otro fallo.

## Medición de referencia

Esta medición cuenta el texto de cuatro ejecuciones locales correctas. Usamos `o200k_base` de `js-tiktoken` 1.0.21, incluido el salto final del JSON y del resumen. Los dos formatos se calcularon sobre el mismo archivo de entrada. El juego de ejemplo Islas tiene tres pruebas y tres scripts.

| Entrada | Tokens del JSON original | Resumen de texto | Resumen con `--json` |
| --- | ---: | ---: | ---: |
| `doctor --json` | 188 | 15 | 36 |
| `test --seed 71 --repeat 10 --json` | 1 323 | 13 | 34 |
| `verify --json` | 438 | 31 | 53 |
| `model check Faro.blend --json` | 1 441 | 36 | 57 |
| **Total** | **3 390** | **95** | **180** |

Con una lectura completa de [lunarc-context](../crates/lunarc/templates/skills/lunarc-context/SKILL.md) se suman 358 tokens, para un total de 453 con las cuatro salidas de texto. Las cifras dependen de las rutas, duración, fallos y tokenizador. Excluyen el resto de la conversación, las herramientas y cualquier consulta posterior del informe original. En una entrada muy pequeña, resumir puede aumentar el consumo.

### Cuatro pantallas

En el [ejemplo simulado](interfaz.md#probarlo-en-un-minuto-sin-studio) de v0.27.0, con `--min-screens 4 --min-button 44`, el JSON completo ocupó 1971 tokens con `o200k_base`. El contenido de texto de `lunarc_ui` sin parámetros ocupó 136 y la consulta con `{"focus":"C1"}`, 204. El primer aviso de ambas consultas indica que el botón sale 12 px de la zona segura en el móvil horizontal.

Se midió cada respuesta una sola vez, con el SDK de MCP para JavaScript, sin las definiciones de herramientas, el envoltorio del protocolo ni la copia de datos estructurados. El coste del cliente y el modelo puede variar.

### Un mapa con texturas

También medimos el inventario de [Costa](mapas.md) en v0.19.0, generado con `--textured` y exportado con `--bake 512 --compare`. Incluía cuatro zonas, 64 mallas, 29 marcadores y tres pares de vistas. Si una puerta perdiera el relieve, el agente podría consultar solo la malla afectada.

| Consulta | Tokens de entrada en el archivo | Resumen de texto | Resumen con `--json` |
| --- | ---: | ---: | ---: |
| `context --from Entrega/map.json` | 31 128 | 126 | 150 |
| Mismo archivo con `--focus Z003_0007` | 31 128 | 90 | 111 |
| Informe simulado de `model verify` con un `NormalMap` ausente | 174 | 70 | 88 |

La primera columna numérica cuenta los tokens que consumiría pegar el archivo completo. Lunarc lee el archivo localmente. Las otras dos columnas cuentan solo el texto que devuelve cada consulta.

### Repetir la medición

Si ya dispones de `js-tiktoken`, guarda este ejemplo en un archivo `medir.cjs` junto al módulo. Ejecuta `node medir.cjs informe.json` o `node medir.cjs Entrega/map.json --focus Z003_0007`.

```js
const { readFileSync } = require("node:fs")
const { spawnSync } = require("node:child_process")
const codec = require("js-tiktoken").getEncoding("o200k_base")
const input = readFileSync(process.argv[2], "utf8")
const tokens = text => codec.encode(text, [], []).length
console.log("Original", tokens(input))
for (const flags of [[], ["--json"]]) {
  const run = spawnSync("lunarc", ["context", "--from", "-", ...process.argv.slice(3), ...flags], { input, encoding: "utf8" })
  if (![0, 1].includes(run.status)) throw run.error ?? new Error(run.stderr)
  console.log(flags.length ? "JSON" : "Texto", tokens(run.stdout))
}
```

Para añadir solo las [skills de ahorro de contexto](skills.md) al juego usa `lunarc skills install --pack lean`.
