# Skills opcionales para tu juego

Lunarc incluye 22 guías en español que puedes leer sin crear un juego, instalar herramientas externas ni abrir una cuenta de Roblox. Elige una por tarea o un grupo completo. Si solo quieres que un agente aprenda a resumir diagnósticos, empieza por [lunarc-context](../crates/lunarc/templates/skills/lunarc-context/SKILL.md).

```bash
lunarc skills search "ahorrar tokens"
lunarc skills search "reflejos de plástico"
lunarc skills show lunarc-animation
lunarc skills show lunarc-lighting --reference luz
lunarc skills search calibración
lunarc skills search "móvil"
lunarc skills search "mapa de Blender a Studio"
lunarc skills list --pack design
lunarc skills show lunarc-playtest
lunarc skills show lunarc-blender-map --reference materiales
```

La guía de mapas instala tres referencias de texto en su propia carpeta `references/`. La principal permite elegir entre [materiales](../crates/lunarc/templates/skills/lunarc-blender-map/references/materiales.md), [formas](../crates/lunarc/templates/skills/lunarc-blender-map/references/formas.md) y [Studio](../crates/lunarc/templates/skills/lunarc-blender-map/references/studio.md) según el problema. Usa `--reference materiales`, `--reference formas` o `--reference studio` para leer solo una. Para renovar una copia intacta de v0.15.0 a v0.19.0 usa `lunarc skills install --only lunarc-blender-map --update`. Se comprueban los cambios locales de cada archivo antes de instalar. Si el defecto aparece al importar, `lunarc skills show lunarc-blender-map --reference studio` explica el [patrón de calibración](fidelidad.md#calibrar-el-importador). Si sospechas que una pieza perdió una textura, pide a la skill que compare solo esa pieza con `--compare-mesh` y que revise los canales de la copia guardada con `--check-textures`.

`list` sin filtros muestra todo el catálogo. `search` compara palabras del nombre, la descripción y los temas sin distinguir mayúsculas ni tildes. Escribe varias palabras entre comillas. Los dos comandos aceptan `--pack` y `--json`. El JSON incluye `name`, `description`, `pack` y `bytes` para cada resultado. Para leer las instrucciones completas usa `show`.

| Grupo | Guía | En qué ayuda |
| --- | --- | --- |
| `core` | [lunarc-dev](../crates/lunarc/templates/skills/lunarc-dev/SKILL.md) | Encontrar scripts de Luau o TypeScript en Rojo y ejecutar pruebas locales. |
| `core` | [lunarc-studio](../crates/lunarc/templates/skills/lunarc-studio/SKILL.md) | Elegir la ventana MCP y diagnosticar permisos aunque `upload_directories` esté vacío. |
| `core` | [lunarc-modeling](../crates/lunarc/templates/skills/lunarc-modeling/SKILL.md) | Preparar mallas y revisar escala, materiales y exportaciones de Blender. |
| `design` | [lunarc-loop](../crates/lunarc/templates/skills/lunarc-loop/SKILL.md) | Convertir una idea en un primer minuto que invite a volver a jugar. |
| `design` | [lunarc-level](../crates/lunarc/templates/skills/lunarc-level/SKILL.md) | Probar obstáculos, bifurcaciones, cámara y reaparición antes de decorar. |
| `design` | [lunarc-scene](../crates/lunarc/templates/skills/lunarc-scene/SKILL.md) | [Colocar, orientar y encajar modelos](escenas.md) sin calcular coordenadas. |
| `design` | [lunarc-blender-map](../crates/lunarc/templates/skills/lunarc-blender-map/SKILL.md) | [Pasar un mapa de Blender a Studio](mapas.md) por zonas, [comparar formas y materiales con capturas](fidelidad.md#comparar-una-captura-de-studio) y comprobar medidas, colisiones y aparición. |
| `design` | [lunarc-animation](../crates/lunarc/templates/skills/lunarc-animation/SKILL.md) | [Aislar una acción de Blender](animaciones.md), revisar pesos, desplazamiento y poses, e importar el clip en Studio. |
| `design` | [lunarc-lighting](../crates/lunarc/templates/skills/lunarc-lighting/SKILL.md) | [Conservar detalle en blancos al sol y aislar los reflejos](iluminacion.md) sin apagar el interior. |
| `design` | [lunarc-feel](../crates/lunarc/templates/skills/lunarc-feel/SKILL.md) | Ajustar los tiempos y las señales de un salto o golpe con latencia. |
| `design` | [lunarc-ui](../crates/lunarc/templates/skills/lunarc-ui/SKILL.md) | Adaptar menús a móvil, mando y teclado. [Comparar medidas de Play](interfaz.md) y localizar recortes de botones y texto. |
| `design` | [lunarc-balance](../crates/lunarc/templates/skills/lunarc-balance/SKILL.md) | Comparar economía, dificultad y probabilidades con las mismas semillas. |
| `systems` | [lunarc-architecture](../crates/lunarc/templates/skills/lunarc-architecture/SKILL.md) | Ordenar dependencias y código compartido entre mapas. |
| `systems` | [lunarc-network](../crates/lunarc/templates/skills/lunarc-network/SKILL.md) | Definir qué valida el servidor y probar solicitudes repetidas. |
| `systems` | [lunarc-data](../crates/lunarc/templates/skills/lunarc-data/SKILL.md) | Ensayar fallos de guardado, migraciones y sesiones simultáneas. |
| `systems` | [lunarc-assets](../crates/lunarc/templates/skills/lunarc-assets/SKILL.md) | [Sincronizar recursos](open-cloud.md#sincronizar-recursos), generar referencias tipadas y recuperar operaciones pendientes. |
| `quality` | [lunarc-playtest](../crates/lunarc/templates/skills/lunarc-playtest/SKILL.md) | [Comprobar el arranque en Play](arranque.md), observar una partida y reproducir un fallo con dos clientes. |
| `quality` | [lunarc-performance](../crates/lunarc/templates/skills/lunarc-performance/SKILL.md) | [Comparar fotogramas, física, memoria y presupuestos en Play](rendimiento.md). |
| `quality` | [lunarc-release](../crates/lunarc/templates/skills/lunarc-release/SKILL.md) | Revisar el [destino de Open Cloud](open-cloud.md), los bloqueos de una beta y la vuelta atrás. |
| `lean` | [lunarc-context](../crates/lunarc/templates/skills/lunarc-context/SKILL.md) | Reducir los informes que llegan al agente y conservar los fallos. |
| `lean` | [lunarc-review](../crates/lunarc/templates/skills/lunarc-review/SKILL.md) | Revisar el parche y las funciones afectadas con poco contexto. |
| `lean` | [lunarc-debug](../crates/lunarc/templates/skills/lunarc-debug/SKILL.md) | [Seguir Output](lunarc.md#seguir-output-en-directo) con límites de tiempo y eventos, agrupar trazas y reproducir un fallo con su semilla. |

Con el [servidor de Lunarc](agentes.md) un agente también puede buscar por tema con `lunarc_skill_search` y pedir el texto de una guía o una de sus referencias con `lunarc_skill`. No es necesario instalar el grupo entero. Para actualizar la guía principal del proyecto usa `lunarc skills install --only lunarc-dev --update`.

## Al crear o importar

Los asistentes de `new`, `init` y `mcp setup` ofrecen añadir las guías al final. Pulsa Intro para omitirlas, responde «sí» para añadir `core` o escribe el nombre de otro grupo. También puedes usar `--no-skills` para saltar la pregunta. `--yes` por sí solo deja las skills desactivadas. La selección de MCP y la de skills son independientes.

```bash
# Examina nombres y rutas sin crear archivos
lunarc new Isla --language luau --skills --dry-run --yes
# Para Codex, sin activar Studio MCP
lunarc new Isla --language luau --skills --yes
# Únicamente las guías para reducir el contexto
lunarc new Costa --language luau --skills-pack lean --yes
# Para el mismo cliente que usará MCP
lunarc new Puerto --language luau --mcp vinegar --client cursor --skills --yes
# Indica un cliente aunque no utilices MCP
lunarc init MiJuego --skills-client claude --yes
```

Al aceptar, se usa el cliente MCP elegido en ese comando. Si no has indicado ninguno, el asistente te pregunta. En un guion no interactivo con `--skills` se usa Codex por defecto. `--skills-client` elige explícitamente otra carpeta y habilita la instalación. `--skills-pack` también activa la instalación y selecciona solo ese grupo.

| Cliente | Valor | Carpeta en el proyecto |
| --- | --- | --- |
| Codex | `codex` | `.agents/skills/` |
| Claude Code | `claude` | `.claude/skills/` |
| VS Code con Copilot | `vscode` | `.github/skills/` |
| Cursor | `cursor` | `.cursor/skills/` |

## Añadir una guía concreta o revisar una instalación

Desde cualquier subcarpeta del juego o indicando la carpeta con `lunarc.toml` después de `install` o `status`, por ejemplo `lunarc skills status Isla --client cursor`.

```bash
lunarc skills install --only lunarc-studio --client vscode --dry-run
lunarc skills install --only lunarc-studio --client vscode
lunarc skills status --only lunarc-studio --client vscode --json
```

Sin `--only` ni `--pack`, `install` y `status` seleccionan las tres guías de `core`. Puedes añadir más grupos en pasos independientes. Cada carpeta contiene un `SKILL.md` legible. No se ejecutan scripts, se guardan preferencias personales ni se conceden permisos. Reabre el proyecto si tu cliente no detecta la guía. En algunos clientes tendrás que habilitar Agent Skills y confiar en el espacio de trabajo. Puedes probar con «Usa lunarc-studio y explícame por qué Studio muestra una lista de carpetas vacía. No publiques nada».

`status` devuelve `0` si todas las copias seleccionadas coinciden, o `1` si alguna falta (`missing`), es anterior (`outdated`), está personalizada (`custom`) o hay un enlace o ruta incompatible (`blocked`). `install` comprueba el conjunto antes de escribir y respeta tanto las diferencias como los enlaces. Las guías idénticas permanecen intactas (`current`). Si hay conflictos puedes instalar una distinta con `--only`.

### Elegir por tarea

```bash
# Instala solo las guías para diseñar una experiencia
lunarc skills install --pack design
# Revisa qué guías de calidad faltan
lunarc skills status --pack quality
# Examina todos los destinos de Cursor sin escribir
lunarc skills install --pack all --client cursor --dry-run
```

Usa `--only` o `--pack` en cada comando. La selección anterior no se guarda. Si instalaste solo `lean`, comprueba ese mismo grupo con `lunarc skills status --pack lean`.

Prueba una petición concreta, por ejemplo «Usa lunarc-level. Diseña dos rutas desde la caja hasta el faro con un atajo que use el puente. Indica qué observar en el primer intento». Para ahorrar contexto, prueba «Usa lunarc-debug. Encuentra la primera prueba que falla y dame la semilla y una forma de repetirla». Consulta [cómo resumir los informes y medir el ahorro](contexto.md).

### Actualizar una guía

Si una guía coincide exactamente con la huella de una versión anterior de Lunarc, `status` devuelve `1` y marca la guía como `outdated`. Puedes actualizar esa copia intacta con consentimiento explícito.

```bash
lunarc skills install --only lunarc-modeling --update --dry-run
lunarc skills install --only lunarc-modeling --update
```

La opción `--update` también crea las guías seleccionadas que falten. Las copias personalizadas se conservan. Puedes comparar una guía en Bash con `diff -u .agents/skills/lunarc-studio/SKILL.md <(lunarc skills show lunarc-studio)`.

Las guías se pueden versionar con el juego. Para dejar de usar una, mueve su carpeta individual fuera del directorio de skills. Las herramientas que Roblox Studio ofrece mediante `skill` se consultan por separado en el servidor [MCP de Studio](studio.md).

## Otras skills que puedes consultar

Estas referencias de la comunidad están fijadas a la revisión consultada. Las guías de Lunarc se escribieron para este entorno en español. El instalador solo copia sus archivos Markdown incluidos. Si eliges un proyecto externo, revisa su licencia, los permisos, las dependencias y los comandos antes de usarlo.

| Para qué | Referencia | Qué revisar |
| --- | --- | --- |
| Probar una idea de juego | [roblox-game-design](https://github.com/emiliancristea/roblox-dev-skills/blob/835e42c92e1ee1dacab6dd77a6a12140e6291873/.agents/skills/roblox-game-design/SKILL.md) y [roblox-game-balance](https://github.com/emiliancristea/roblox-dev-skills/blob/835e42c92e1ee1dacab6dd77a6a12140e6291873/.agents/skills/roblox-game-balance/SKILL.md) | Qué decisiones, recursos y supuestos conviene documentar para simular el progreso. |
| Observar la primera partida | [roblox-playtesting](https://github.com/emiliancristea/roblox-dev-skills/blob/835e42c92e1ee1dacab6dd77a6a12140e6291873/.agents/skills/roblox-playtesting/SKILL.md) | Cómo registrar sesiones de Studio y convertir un bloqueo en una prueba. |
| Revisar los controles | [gamedev-ui-ux](https://github.com/RidhuanDEV/roblox-skills/blob/cd81b85f562505591840a57d28da943b1904433e/gamedev-ui-ux/SKILL.md) | Navegación con mando, interfaz táctil, accesibilidad y cámara. |
| Revisar mensajes del cliente | [roblox-networking](https://github.com/flatbedj/roblox-skills/blob/2472fb1d8aae72630a6a03ddfe1882ff4fb97790/roblox-networking/SKILL.md) | Cuándo usar cada tipo de mensaje y qué debe comprobar el servidor. |
| Gestionar registros muy extensos | [token-budget](https://github.com/arjunkshah/token-skill/blob/9a94006387fdfae4e906711de0f3a34719f3193e/skills/token-budget/SKILL.md) | Compresión con recuperación del original. Revisa dónde quedan los archivos, su retención y los datos sensibles antes de instalar herramientas adicionales. |

[Codex](https://developers.openai.com/codex/skills) usa la descripción para decidir qué instrucciones leer. Otros clientes pueden gestionar el contexto de otra forma. Si una guía se usa poco, puedes mantenerla fuera del proyecto y consultarla puntualmente mediante `lunarc skills show`.

En Studio, si el servidor MCP ofrece la herramienta `skill`, consulta las guías [de Roblox para Open Cloud y permisos](https://create.roblox.com/docs/studio/mcp-open-cloud), por ejemplo `rbx-open-cloud-usage`, `rbx-permissions` y `rbx-import-asset`. Su disponibilidad depende de la sesión de Studio.
