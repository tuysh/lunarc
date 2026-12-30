# Un agente de IA en tu proyecto de Roblox

El servidor local `lunarc` responde por entrada y salida estándar. Un agente que solo tiene acceso a herramientas MCP puede localizar el código, revisar un plan de Open Cloud, consultar guías y resumir un registro de Studio, una entrega de Blender o las medidas de una interfaz. No necesita una terminal, una clave de Roblox ni una sesión de Studio.

El [servidor de Studio](studio.md) se llama `roblox-studio` y puede modificar el lugar abierto. Decide por separado si quieres habilitarlo. También puedes instalar [skills en Markdown](skills.md) sin habilitar ninguno de los dos servidores.

## Primer proyecto

En `lunarc new` elige la conexión con Studio, si la quieres. Al final puedes activar el MCP local de Lunarc. Pulsa Intro para omitirlo. Estas alternativas hacen explícita la elección.

```bash
# Solo el MCP de Lunarc, una misión de saltos y tres guías breves
lunarc new Saltos --template tutorial --language luau --with-agent --client codex --skills-pack lean --yes

# Ambos servidores. Studio se conecta mediante Vinegar
lunarc new Puerto --language luau --mcp vinegar --with-agent --client vscode --yes

# Prueba la selección sin escribir en el disco
lunarc new Islas --language luau --mcp remote --host mi-estudio --with-agent --client claude --dry-run --yes
```

`--with-agent` también funciona en `init` y `mcp setup`. El asistente solo crea archivos nuevos. Si ya tienes un perfil de Studio y quieres añadir únicamente Lunarc, usa `agent --config` como se explica abajo. La opción `mcp setup --mcp none` desactiva el perfil de Studio de esa carpeta.

## Proyecto existente

Ejecuta estas órdenes desde un proyecto de confianza con `lunarc.toml`. La primera enumera los esquemas disponibles. La segunda imprime una entrada de configuración para el cliente elegido.

```bash
lunarc agent --list
lunarc agent --config codex
```

| Cliente | Opción | Archivo del proyecto | Entrada que debes integrar |
| --- | --- | --- | --- |
| Codex | `--config codex` | `.codex/config.toml` | `[mcp_servers.lunarc]` |
| Claude Code | `--config claude` | `.mcp.json` | `mcpServers.lunarc` |
| VS Code | `--config vscode` | `.vscode/mcp.json` | `servers.lunarc` |
| Cursor | `--config cursor` | `.cursor/mcp.json` | `mcpServers.lunarc` |

Si el archivo ya existe, integra solo la entrada `lunarc` bajo la sección correspondiente. Evita redirigir la salida sobre un archivo existente. Revisa las rutas absolutas y mantenlas fuera de Git. Recarga el cliente, revisa sus permisos y pídele que consulte `lunarc_project`. Para otro cliente stdio usa `--config json` y adapta el formato.

Si cambias de carpeta, `lunarc mcp status --check-clients` comprueba las rutas base. `lunarc mcp repair --client codex` propone reparar entradas locales, de Studio o combinadas creadas por el asistente. Revisa la propuesta antes de añadir `--apply`. Si editaste el archivo o añadiste `--map`, `--log`, `--smoke` o `--ui`, vuelve a generar la entrada con tus rutas actuales. Para usar de nuevo Studio en una carpeta trasladada hay que [configurar su perfil](studio.md#si-cambias-el-proyecto-o-lunarc-de-carpeta).

### Conectar el agente a Zed

Desde el juego, ejecuta `lunarc agent --config zed`. En Zed usa `zed: open settings file` e integra la entrada `lunarc` en `context_servers`. Revisa el estado en [AI → MCP Servers](https://zed.dev/docs/ai/mcp). El servidor responde desde la carpeta fijada en `args`, incluso si abres otro proyecto. Desactívalo o actualiza esa ruta al cambiar de juego. Mantén ese ajuste personal fuera del repositorio.

`lunarc editor zed` prepara el lenguaje y las tareas por separado. La configuración MCP se imprime para revisión manual. `--client` y `mcp repair` no cambian los ajustes de Zed. Si también quieres dar acceso a Studio, consulta [la entrada independiente](studio.md#conectar-el-cliente).

### Colocar modelos con un servidor independiente

Usa [`lunarc scene mcp`](escenas.md#dar-acceso-a-un-agente-de-ia) para pedir una propuesta sobre una copia del lugar. `lunarc_scene` explora las rutas y `lunarc_place` calcula la colocación. El servidor tiene su propia configuración y permisos. Con `--copies CARPETA` habilitas `lunarc_scene_apply` para guardar revisiones dentro de esa carpeta. Para [explorar una ventana de Studio](escenas.md#trabajar-en-una-ventana-de-studio) usa `--studio-id ID` en vez de `--input LUGAR`. El acceso es de lectura salvo que incluyas `--allow-edit`, que permite al agente modificar esa ventana. El MCP de proyecto descrito en esta página sigue siendo de solo lectura.

Para que el usuario decida en Studio, entrégale los argumentos JSON de `lunarc_place` o usa `lunarc scene intent`. El [complemento local de revisión](escenas.md#revisar-una-propuesta-dentro-de-studio) vuelve a calcular la posición y necesita un clic explícito para aplicar.

## Qué puede pedir el agente

| Herramienta | Argumentos de ejemplo | Qué devuelve |
| --- | --- | --- |
| `lunarc_project` | `{}` o `{"place":"lobby"}` | Lenguaje, rutas de Rojo, alias, entornos y entradas habilitadas. |
| `lunarc_project` | `{"editor":"zed","place":"game"}` | [Perfil, herramientas y mapa de ese editor](editores.md#diagnosticar-el-editor) en disco. Admite `zed`, `neovim` y `vscode`. Omite el contenido de los ajustes. |
| `lunarc_skill_search` | `{"query":"texturas de Blender"}` | Hasta cuatro guías integradas por tema. |
| `lunarc_skill` | `{"name":"lunarc-blender-map","reference":"materiales"}` | Una guía o una referencia. También admite `formas` y `studio` para mapas. |
| `lunarc_assets` | `{}` | Archivos, contenidos que faltan por tipo, pendientes, estado del módulo y selección de modelos. Requiere `[assets]`. |
| `lunarc_publish` | `{"environment":"staging","place":"main"}` | Modo, reglas del paquete, destinos compartidos y materiales que requieren Studio. Requiere un [entorno](open-cloud.md) y un lugar ya generado. |
| `lunarc_logs` | `{"level":"error","place":"main"}` | Solo con `--log`. Agrupa ubicaciones locales y recuentos, sin texto de mensajes. |
| `lunarc_smoke` | `{}` o `{"cursor":"CURSOR"}` | Solo con `--smoke CARPETA --log REGISTRO`. [Prueba de arranque](arranque.md) de cliente y servidor con el mapa, la fase y los estados de cada lado. |
| `lunarc_ui` | `{}` o `{"focus":"C1"}` | Solo con `--ui Pantallas`. Avisos por pantalla y control. Con foco incluye la ruta del control y sus dimensiones si caben. |
| `lunarc_lighting` | `{}` | Solo con `--lighting ARCHIVO`. [Iluminación, materiales o comparación de capturas](iluminacion.md) sin imágenes ni identificadores de recursos. |
| `lunarc_pbr` | `{}` o `{"focus":"P6"}` | Solo con `--pbr ARCHIVO`. [Albedo, rugosidad y metalicidad](iluminacion.md#revisar-el-glb-antes-de-entrar-a-studio) por superficie. También acepta un código de entrega único. |
| `lunarc_motion` | `{}` o `{"focus":"J3"}` | Solo con `--motion INFORME.json`. Acciones de Blender disponibles o diferencias medidas por hueso al reimportar un clip. |
| `lunarc_profile` | `{}` | Solo con `--profile Datos`. Medianas por vuelta, variación de tiempos, memoria y presupuestos de una [comparación de rendimiento](rendimiento.md). |
| `lunarc_map` | `{"focus":"Z001_0006"}` | Solo con `--map`. Examina una zona, pieza o marcador. Con `{}` devuelve un resumen de la entrega o del informe autorizado de `model verify`. |

Desde v0.25.0, `lunarc_project` incluye [las capacidades de la edición instalada](portatil.md#comprobar-la-edición-desde-un-agente) en `installation`.

`place` es opcional. Usa un alias exacto del proyecto. El agente puede consultar las 22 guías sin instalarlas. `lunarc_skill` lee la versión de Lunarc, incluso si modificaste una copia del proyecto.

## Compartir solo una entrega y un registro

```bash
lunarc agent --list --map Entrega --log Salida.log
lunarc agent --config cursor --map Entrega/map.json --log Salida.log --max-bytes 900
```

Las rutas se interpretan desde la carpeta donde escribes el comando y deben existir. Elige archivos normales sin enlaces simbólicos. Recarga el cliente con la nueva entrada. Puede pedir resúmenes de esas rutas aunque el contenido cambie. Para retirar el acceso quita los argumentos correspondientes y reinicia el servidor.

- **Para depurar** pide «Dime qué tres líneas concentran más errores. Cuando guarde, comprueba si han vuelto a aparecer». Conserva `nextCursor` y envíalo como `cursor` junto con los mismos filtros. Si `reset` es verdadero, el cursor ya no coincide con el registro, la ventana o los filtros. Descarta el conteo anterior. `trimmed` indica que puede faltar parte del historial. `incompleteLine` indica una línea aún sin terminar. Cada lectura examina como máximo las últimas 1000 líneas completas dentro de 2 MiB. Para seguir todas las llegadas usa [`lunarc logs --follow`](lunarc.md#seguir-output-en-directo).
- **Para revisar un mapa** pide «Consulta las vistas de la entrega y dime en qué zona conviene revisar el relieve. Abre solo la referencia de materiales si hace falta». El servidor lee `map.json`, de hasta 16 MiB. Con [`--compare-each`](fidelidad.md#comparar-varias-piezas), pide primero `lunarc_map` con `{}` para obtener los ID y después con `{"focus":"Z001_0001"}` para ver las tres mediciones de esa pieza sin enviar renders. Las diferencias miden la conversión Blender–GLB. Comprueba el [resultado de Studio](fidelidad.md) con una copia del lugar y capturas comparables.
- **Antes de publicar** pide «Calcula cuántas subidas serían nuevas y si staging comparte destino con otro entorno». El estado `planned` indica que solo se revisó el plan local. Compara la versión y la huella desde tu terminal. La revisión no demuestra que el juego arranque ni que la cuenta tenga permiso.

## Localizar un fallo de color

```bash
lunarc model verify Entrega --max-color-error 2 --max-detail-error 5 --json > Limites.json
lunarc agent --map Limites.json --config zed
```

Si una pieza rebasa el límite, el primer comando devuelve código 1 y escribe el informe. En el cliente configurado, pide a `lunarc_map` un resumen con `{}` y después solo el ID de `revisar` con `{"focus":"Z002_0001"}`. Se incluye el peor ángulo de cada métrica para esa pieza. El estado general de la entrega sigue visible. La consulta lee el informe guardado. Para verificar archivos que hayan cambiado vuelve a ejecutar `model verify`.

## Localizar una escena en Blender

```sh
lunarc model map Puerto.blend --list-scenes --json > Escenas.json
lunarc agent --config zed --map Escenas.json
```

Pide «Consulta `lunarc_map` con `{}`. Necesito el exterior cuando la pasarela ya se pueda cruzar. Identifica la escena y el marcador. Indica si el archivo da información suficiente». Solo se comparten los datos de la lista local. Para comprobar qué queda visible, [genera un plan con la escena y el fotograma](mapas.md#elegir-una-escena-y-un-fotograma) y cambia el archivo autorizado a `--map Plan.json`. El agente verá los recuentos y los códigos de diagnóstico incluso si no quedan mallas visibles. El servidor MCP no abre Blender.

## Comprobar una sesión de Play

Después de preparar una prueba con `lunarc smoke prepare -o Arranque`, inicia Play en esa copia, elige el registro de Studio y configura el cliente con `lunarc agent --config codex --log Salida.log --smoke Arranque`. La carpeta de la prueba se interpreta desde la raíz del juego. El servidor fija la copia al iniciarse y rechaza un reemplazo durante la sesión. Solo revisa la evidencia local.

Pide «Comprueba que `smokePlace` corresponde al mapa que me interesa. Con `lunarc_smoke` dime si pasaron las dos comprobaciones y si había rutas exigidas. Guarda el cursor para el siguiente Play». Una prueba preparada o una llamada MCP sin error todavía pueden estar pendientes. Consulta [los estados y las fases](arranque.md#interpretar-el-resultado). Los cursores de `lunarc_smoke` y `lunarc_logs` son independientes.

## Revisar la interfaz

En el proyecto puedes ensayar con cuatro pantallas simuladas antes de [medir las del juego](interfaz.md). La primera orden devuelve 1 por dos problemas deliberados. La segunda genera la configuración para el archivo de tu cliente.

```bash
lunarc ui check --example --min-screens 4 --min-button 44 -o Ejemplo
lunarc agent --config codex --ui Ejemplo
```

Prueba a pedir «Usa `lunarc_ui` con `{}`. Si hay avisos, consulta solo el primer control con `focus`. Indica el dispositivo, cuánto sobresale el botón y cómo confirmarías el ajuste». `lunarc_project.uiBound` indica si autorizaste un informe. `example` identifica las medidas simuladas. `ok` y `counts` corresponden al conjunto completo, incluso al centrarse en un control.

El servidor lee solo el `ui.json` indicado, de hasta 1 MiB, y vuelve a calcular los avisos. El agente puede solicitar todas las rutas del informe una por una. Usa etiquetas y nombres de controles que puedas compartir. No necesita ver el registro de Studio, el texto del juego ni las imágenes que superpongas en el comparador.

## Conservar detalle en fachadas blancas

Desde el juego, prepara una copia del lugar o un informe. La guía y sus tres referencias están disponibles por MCP aunque no las hayas instalado.

```bash
lunarc lighting audit --input dist/main.rbxlx -o Luz.json
lunarc agent --config zed --lighting Luz.json
```

Pide «Usa `lunarc_skill` con `{"name":"lunarc-lighting"}` y `lunarc_lighting` con `{}`. Explica qué medirías para separar un problema de exposición de un halo de Bloom. Propón una única prueba reversible. Dime qué detalle del interior debemos conservar».

`lunarc_project.lightingBound` indica si se autorizó el archivo. Puedes elegir un mapa local, un registro de la consulta o el JSON de `lighting audit` o `lighting diff`. Lunarc vuelve a calcular los mensajes desde las cifras. Esta herramienta solo lee el archivo autorizado. [Los ensayos de Play](iluminacion.md) se hacen por separado.

## Consultar el material de una pieza

```sh
lunarc lighting pbr Entrega/Mapa.glb -o Materiales.json
lunarc agent --config zed --lighting Luz.json --pbr Materiales.json
```

Con `--pbr` también puedes dar acceso directo a un GLB estático. Para consultas repetidas conviene medirlo una vez y compartir el JSON. Si solo quieres exponer una pieza, genera ese informe con `--focus P6`. `lunarc_project.pbrBound` y `lightingBound` son independientes. La respuesta contiene cifras e identificadores de pieza, sin imágenes, rutas ni nombres del artista.

Pide «Consulta `lunarc_pbr` con `{"focus":"P6"}` y `lunarc_lighting` con `{}`. Dime qué aporta el material al brillo y qué falta comprobar en Studio. Si hay metal junto a pintura mate, conserva la diferencia». Sustituye P6 por el código de **Materiales** para ese GLB. Vuelve a generar el informe si la malla cambia.

## Revisar una animación

```bash
lunarc model motion Ave.blend --list --json > Acciones.json
lunarc model motion Ave.blend --action Aleteo --loop --in-place --json > Vuelo.json
lunarc agent --config zed --motion Vuelo.json
```

Con `--motion Acciones.json` el cliente conoce las acciones y los esqueletos. Con `--motion Vuelo.json` puede leer los resultados de la comprobación. Pídele «Usa lunarc_motion para buscar la diferencia más grande entre claves y revisa el hueso correspondiente». `{"focus":"J3"}` incluye el nombre del tercer hueso, su padre y sus máximos. Los identificadores empiezan en 1 y pertenecen al informe actual.

El permiso solo cubre un JSON local de hasta 4 MiB. Los mensajes libres, las rutas de entrada y los nombres de archivos de salida quedan fuera del resumen. Los nombres del rig, las acciones y los huesos sí se comparten. El cliente no recibe las imágenes, no abre Blender y no crea archivos. [Guía y límites de la medición](animaciones.md).

## Revisar el rendimiento

Entra en un proyecto de confianza y prueba dos revisiones simuladas. El ejemplo incumple el límite de 2 ms y la primera orden devuelve 1.

```bash
lunarc profile diff --example --max-regression-ms 2 -o Datos
lunarc agent --config zed --profile Datos
```

Pide «Usa `lunarc_profile` y explica qué ocurrió con los fotogramas lentos. Distingue el cambio observado de su posible causa». `lunarc_project.profileBound` indica si autorizaste el archivo. La herramienta solo admite `{}`. Valida los resúmenes y vuelve a calcular las diferencias y los presupuestos de `profile.json` (hasta 128 KiB). El agente recibe el diagnóstico sin los nombres de revisión o del equipo. Comprueba siempre `example` antes de sacar conclusiones. Para crear un informe real sigue la [guía de medición en Play](rendimiento.md).

## Para integrar un cliente

`lunarc agent [PROYECTO]` sin `--config` ni `--list` arranca el servidor. El transporte usa un objeto JSON-RPC por línea y admite solicitudes de hasta 256 KiB. Habla el protocolo MCP con [initialize](https://modelcontextprotocol.io/specification/2025-11-25/basic/lifecycle) o con los [metadatos por solicitud de 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/basic/versioning). Descubre los argumentos en `tools/list`. Lee `structuredContent` o, si tu cliente solo admite texto, el JSON de `content[0].text`. Ambos representan el mismo resultado.

`isError` señala una consulta fallida. En ese caso revisa `hint`. Comprueba además `ok` en los diagnósticos y los contadores omitidos. Un diagnóstico puede señalar problemas aunque la llamada haya funcionado. `--max-bytes` limita el cuerpo del [resumen](contexto.md) entre 512 y 16384 bytes. Los metadatos, las guías y el envoltorio del protocolo se contabilizan aparte.

## Límites de acceso

El cliente no puede elegir un nuevo archivo, pasar órdenes de terminal, ejecutar pruebas, crear paquetes, iniciar Studio ni enviar solicitudes a Open Cloud mediante estas herramientas. Las revisiones usan los lectores locales de Lunarc y, cuando hace falta, las herramientas de la instalación como Rojo y Lune. Pueden usar archivos temporales. No necesitan `ROBLOX_API_KEY`.

Usa una instalación y un proyecto de confianza. Los nombres de mapas y piezas, rutas del proyecto y ubicaciones de código pueden llegar al proveedor de IA del cliente. Trátalos como datos del proyecto. Revisa los permisos de otras herramientas del cliente por separado, incluidas la terminal y la conexión `roblox-studio`.
