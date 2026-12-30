# Historial de cambios de Lunarc

Lunarc sigue el [Versionado Semántico 2.0.0](https://semver.org/lang/es/) desde `v0.1.0`. Usa `lunarc --version` para consultar tu instalación. El compilador tiene su propio [historial de Sloptor](docs/sloptor-changelog.md).

## [Sin publicar]

## [v0.41.0] - 2026-12-30

Actualiza el [paquete para Linux](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup`. Si usas la guía de mapas, actualízala con `lunarc skills install --only lunarc-blender-map --update`.

### Añadido

- [Varias piezas en una entrega](docs/fidelidad.md#comparar-varias-piezas) con `model map --compare-each A B`. Acepta de 2 a 8 nombres o ID, comprueba la selección en `--dry-run` y genera tres vistas por pieza sin repetir el horneado. Propuesta [#2](https://github.com/tuysh/lunarc/issues/2).
- `Comparar.html` cambia de pieza manteniendo el ángulo y conserva cada captura de Studio por separado mientras está abierto. Las capturas comparten un límite de memoria.
- `model verify` aplica los límites a cada pieza. `context --focus` y `lunarc_map` consultan tanto las tres vistas de una malla en `map.json` como sus máximos en el informe guardado de verificación.

### Corregido

- `model map` conserva los cambios sutiles de normales entre caras. Blender podía promediar las esquinas de un bisel durante la triangulación y provocar `MAP_NORMALS`. Se mantiene el límite de 0,5° y la continuidad de las superficies suaves.
- Corrige reflejos desplazados en caras con sombreado plano cuyos vértices están en distintos planos. Al triangular, `model map` usa la orientación de cada triángulo y conserva las normales personalizadas de las caras suaves.
- `model new` configura el explorador de archivos de las plantillas de Blender con una ruta relativa para evitar guardar allí la carpeta personal de quien genera el modelo.

## [v0.40.0] - 2026-12-30

Actualiza el [paquete para Linux](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup`. Puedes instalar la guía nueva con `lunarc skills install --only lunarc-animation`.

### Añadido

- [Animaciones de Blender a Studio](docs/animaciones.md) con `model motion`. Enumera esqueletos y acciones, aísla un clip u hornea la línea de tiempo y comprueba el resultado tras reimportar GLB o FBX. Puede entregar solo el esqueleto animado en FBX.
- `--loop` y `--in-place` miden el cierre y el desplazamiento. Se revisan pesos, nombres y padres, superficies deformadas, escalas, duración e interpolación. `--target r15` comprueba la jerarquía de creación de avatares.
- Un martín pescador editable con dos acciones en `model new --template bird`. La skill opcional `lunarc-animation` guía la comprobación en Studio.
- `context --focus J3` y el MCP de lectura `lunarc_motion` revisan un hueso del informe JSON autorizado con `agent --motion`.

## [v0.39.0] - 2026-12-30

Actualiza el [paquete para Linux](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup`. Si instalaste la guía de mapas, actualízala en tu proyecto con `lunarc skills install --only lunarc-blender-map --update`.

### Añadido

- [Elegir escena y fotograma](docs/mapas.md#elegir-una-escena-y-un-fotograma) en `model map` con `--scene` y `--frame`. `--static-snapshot` permite extraer una pose fija sin guardar cambios en el original. El informe identifica el estado evaluado y cuenta los objetos omitidos incluso en selecciones vacías. Propuesta [#1](https://github.com/tuysh/lunarc/issues/1).
- `model map --list-scenes` muestra las escenas y sus marcadores de tiempo. `context`, `lunarc_map` y la skill de Blender ayudan a localizar el estado deseado y revisar el plan.
- `model view --aligned` mantiene el encuadre entre distintas posiciones de un mismo mapa y distingue las pestañas con nombres repetidos.

### Corregido

- `model map` detecta `--compare-mesh` repetido antes de abrir Blender, también con `--dry-run`. Antes se descartaban todas las selecciones salvo la última y el informe podía ocultar la omisión. Incidencia [#2](https://github.com/tuysh/lunarc/issues/2).
- El GLB se limita a la escena elegida aunque otras conserven objetos seleccionados. Los materiales animados se evalúan en el instante solicitado antes del horneado y de las tres vistas de comparación.

## [v0.38.0] - 2026-12-29

Actualiza el [paquete para Linux](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup`. Si instalaste la guía de iluminación de v0.37.0, actualízala en tu proyecto con `lunarc skills install --only lunarc-lighting --update`.

### Añadido

- `lunarc lighting pbr Mapa.glb --focus P1` mide albedo, rugosidad y metalicidad en las zonas de la textura que cubre la malla. La [guía de iluminación](docs/iluminacion.md#revisar-el-glb-antes-de-entrar-a-studio) enseña a interpretar las cifras con la brújula, la rejilla y el relieve de calibración.
- `lunarc agent --pbr` comparte un GLB o su informe con `lunarc_pbr` en modo lectura. Admite consultas por pieza, incluso junto a `lunarc_lighting`. Las skills de iluminación y mapas de Blender explican cuándo revisar el material.

### Corregido

- El visor WebGL conserva los colores de vértice, identifica las piezas en **Materiales** y filtra los mapas de color y de emisión en espacio lineal. Si una misma imagen también define la rugosidad o el metal, conserva los valores de esos canales.

## [v0.37.0] - 2026-12-29

Actualiza el [paquete para Linux](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup`. Practica con `lunarc lighting kit -o TallerLuz` y abre [la guía de iluminación](docs/iluminacion.md). Para instalar solo esta skill en tu proyecto, usa `lunarc skills install --only lunarc-lighting`.

### Añadido

- La skill opcional `lunarc-lighting` propone pruebas de exposición, halos, rugosidad y reflejos con controles al sol, en sombra y en interior. Las tres referencias se pueden consultar por separado mediante `lunarc_skill`.
- `lighting audit` examina un lugar de Roblox sin ejecutar sus scripts o lee una medición de `lighting probe` hecha en Studio. Distingue los efectos de `Lighting` y la cámara actual, las piezas de plástico y las fuentes PBR. Admite selecciones y distingue entre una textura asignada y otra que no se puede consultar.
- `lighting trial` prepara siete ensayos temporales de una variable para el cliente de Play. `lighting kit` crea un patio sin scripts, una guía local, mediciones y ejercicios con relieves blancos, una entrada a la sombra y esferas de control.
- `lighting viewer` genera un comparador HTML sin red. Permite seleccionar la misma región en dos PNG y copiar el comando para medirla. También está incluido en el taller.
- `lighting diff` compara dos capturas PNG de igual tamaño y perfil. Cuenta las parejas de píxeles antes casi blancos que vuelven a mostrar contraste y las que lo pierden en la sombra. Admite una región en píxeles. `context` resume los informes. `agent --lighting` habilita una herramienta de solo lectura sin entregar imágenes ni identificadores de recursos al agente.

## [v0.36.0] - 2026-12-29

Actualiza el [paquete para Linux](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup`. Genera un taller nuevo con `lunarc scene kit -o Taller` y abre `Fila.json` con el complemento actualizado. Renueva la skill opcional con `lunarc skills install --only lunarc-scene --update`.

### Añadido

- `scene place`, `scene intent` y `lunarc_place` centran un objeto entre dos referencias de la escena. Con `--count` y `--copy` colocan hasta 16 copias numeradas, cada una orientada hacia su objetivo. Si alguna se cruza con otra o sale de la base, la fila completa queda bloqueada.
- El panel de Studio permite elegir los extremos en el Explorador. Los planos muestran los dos extremos y el frente de cada copia. El taller incluye `Fila.json`, `Fila.svg` y `ConFila.rbxlx`.
- La skill opcional `lunarc-scene` explica cómo revisar `placements` y `failedIndex` antes de guardar una revisión local o registrar el cambio en Studio.

### Corregido

- El terminal acepta giros negativos como `--turn -90` tanto en `place` como en `intent`.

## [v0.35.0] - 2026-12-29

Actualiza el [paquete para Linux](docs/portatil.md) o usa `git pull --ff-only` y `./lunarc setup`. Prueba `lunarc profile diff --example -o Ejemplo` y abre `Ejemplo/Comparar.html`. Para renovar la skill opcional ejecuta `lunarc skills install --only lunarc-performance --update`.

### Añadido

- [Mediciones de rendimiento en Play](docs/rendimiento.md) con `lunarc profile probe`. Genera una consulta Luau para el cliente o servidor y distingue el calentamiento de cada vuelta.
- `lunarc profile diff` compara percentiles de tiempo, física y memoria con presupuestos opcionales. Reconstruye fragmentos intercalados, detecta condiciones distintas y crea un informe HTML sin conexión. Prueba `--example` para ver una regresión simulada.
- `lunarc context` y la herramienta MCP opcional `lunarc_profile` comparten un diagnóstico breve sin nombres de revisiones ni registros completos. La skill `lunarc-performance` incluye el flujo de medición.

### Corregido

- El simulador de SSH de las pruebas de desarrollo entrega su JSON de una sola vez para evitar lecturas incompletas.

## [v0.34.0] - 2026-12-29

Actualiza el [paquete de Linux](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup`. Si instalaste el complemento, vuelve a generarlo con `lunarc scene plugin -o LunarcScene.lua` en una carpeta nueva y revisa el cambio antes de actualizarlo. Para la guía usa `lunarc skills install --only lunarc-scene --update`.

### Añadido

- [Protección de contactos](docs/escenas.md#proteger-los-contactos) al mover modelos. El agente, el plano, el complemento y la terminal señalan las piezas que dejarían de tocar el conjunto.
- `--keep-contacts` y `keepContacts` en `lunarc_place` descartan la posición si pierde uno de los contactos iniciales. La búsqueda de espacio puede seguir probando otras posiciones.
- Los planos dan prioridad a los obstáculos y apoyos frente al decorado cuando la vista de una escena grande se recorta.

## [v0.33.0] - 2026-12-29

Actualiza el [paquete para Linux](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup`. Crea `lunarc scene kit -o Taller` y abre `Taller/EMPIEZA.md`. El complemento es opcional y experimental. Revisa su código antes de instalarlo y prueba en una copia.

### Añadido

- [Complemento local de Studio](docs/escenas.md#revisar-una-propuesta-dentro-de-studio) generado con `lunarc scene plugin`. Permite preparar una colocación con la selección del Explorador y revisar el origen, destino y obstáculos en una vista 3D independiente.
- `lunarc scene intent` prepara los argumentos JSON para el complemento sin acceder al juego. Es posible revisar una propuesta de IA sin conceder al agente permisos de edición ni acceso al MCP de Roblox.
- Aplicación manual con el historial de Studio, comprobación de la geometría e invalidación de la propuesta si cambia la entrada o el modo de Studio. Las pruebas simulan las interfaces del editor.
- [Taller de escenas](docs/escenas.md#probar-la-plaza) con `lunarc scene kit`. Incluye dos lugares de práctica sin scripts, cuatro planos con sus peticiones para el agente, el complemento opcional y sumas SHA-256.

## [v0.32.0] - 2026-12-29

Actualiza el [paquete para Linux](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup`. Puedes usar una maqueta exportada en una versión anterior. Revisa los [grupos vinculados](docs/escenas.md#mover-también-las-colisiones-de-blender) antes de mover una zona.

### Añadido

- [Colocación conjunta de dos grupos](docs/escenas.md#mover-también-las-colisiones-de-blender) con `scene place --with` y el campo `with` de `lunarc_place`. Las maquetas de Blender indican las zonas que requieren mover la parte visual y las colisiones juntas.
- `--front` permite orientar una pieza o un Attachment del modelo hacia otra referencia. El plano y el informe muestran el frente elegido. Los agentes reciben `forward`, `support` y las rutas de los grupos vinculados.
- Prueba de colocación sobre la isla que Blender genera durante la verificación, con otra copia del lugar y control de integridad del original.

## [v0.31.0] - 2026-12-29

Actualiza el [paquete para Linux](docs/portatil.md) o usa `git pull --ff-only` y `./lunarc setup`. Prueba el [flujo de Studio](docs/escenas.md#trabajar-en-una-ventana-de-studio) en una copia y revisa los permisos antes de habilitar cambios. El uso con archivos locales sigue disponible sin cuenta.

### Añadido

- [Colocación en una ventana de Studio](docs/escenas.md#trabajar-en-una-ventana-de-studio) con `--studio-id` en `scene list`, `scene place` y `scene mcp`. La conexión experimental usa el perfil MCP de Vinegar, TuxBlox o SSH del proyecto.
- `scene place --near` y el campo `near` de `lunarc_place` buscan un hueco empezando por la posición más cercana de la cuadrícula. Una petición como «cerca de la fuente y mirando hacia ella» continúa aunque el primer punto no dé una dirección válida.
- Vista previa sin código de escritura, control de cambios de geometría y aplicación mediante el historial de Studio. Si no se puede verificar la operación, Lunarc pide revisar la escena antes de repetir.
- El agente de escenas requiere `--allow-edit` para editar la ventana. La skill opcional `lunarc-scene` explica los permisos y cómo verificar el cambio.

## [v0.30.0] - 2026-12-29

Actualiza el [paquete de Luau](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup` en el repositorio. Prueba la [plaza de ejemplo](docs/escenas.md) sin abrir Studio. Para leer la nueva guía usa `lunarc skills show lunarc-scene`.

### Añadido

- [`lunarc scene`](docs/escenas.md) explora Workspace y propone dónde mover, duplicar, orientar o encajar modelos. El plano SVG muestra la posición anterior, el frente y los obstáculos. `scene demo` crea una plaza para probarlo sin Studio.
- Escritura de otra copia `.rbxlx` con una huella de confirmación y verificación posterior. El original queda intacto. Los lugares binarios `.rbxl` se pueden consultar.
- [MCP independiente de escenas](docs/escenas.md#dar-acceso-a-un-agente-de-ia) con dos herramientas de consulta y una tercera para guardar revisiones si se indica `--copies`. La guía opcional `lunarc-scene` se incorpora al grupo `design`.

## [v0.29.0] - 2026-12-29

Actualiza el [paquete de Luau](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup` desde las fuentes. Conserva tus perfiles de editor. Para revisar la guía local usa `lunarc skills status --only lunarc-dev`.

### Añadido

- [`lunarc editor status`](docs/editores.md#diagnosticar-el-editor) compara los perfiles de Zed, Neovim y VS Code, las herramientas locales y el árbol de Rojo. Con `--place` distingue otro lugar de un mapa que necesita actualizarse. Admite `--editor` y `--json`.
- [`lunarc_project`](docs/agentes.md#qué-puede-pedir-el-agente) acepta `editor` y `place` para revisar el perfil sin enviar sus ajustes. La skill opcional `lunarc-dev` incluye este procedimiento.
- [Zed como cliente MCP](docs/agentes.md#conectar-el-agente-a-zed) con dos entradas independientes para integrar manualmente. `lunarc agent --config zed` muestra la del agente local y `lunarc mcp config --format zed` la de Studio.

## [v0.28.0] - 2026-12-29

Actualiza el [paquete de Luau](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup` en el repositorio. Para TypeScript actualiza también Sloptor con ese mismo comando. Las configuraciones existentes se conservan. Consulta la propuesta con `lunarc editor zed --print` o `lunarc editor neovim --print`.

### Añadido

- [Zed y Neovim](docs/editores.md) en el asistente, en `new` e `init` con `--editor`, y en proyectos existentes con `lunarc editor`. Las tareas de los tres editores comparten los lugares de Rojo y las opciones de pruebas, registros y sincronización protegida. En Luau se puede mantener el mapa al guardar sin abrir Studio.
- Zed puede localizar una traza seleccionada o el archivo activo sin interpolarlos en una orden de terminal. En Neovim, `:Lunarc trace` coloca las coincidencias en la lista quickfix.
- `lunarc lsp --stdio` conecta el editor con Luau LSP y los tipos de Roblox de `lunarc analyze`, o con Sloptor para TypeScript. `--init-map` crea el primer mapa de Rojo en un juego Luau con un solo lugar y conserva el mapa que esté usando el editor.

## [v0.27.0] - 2026-12-29

Actualiza el [paquete portátil](docs/portatil.md) o ejecuta `git pull --ff-only` y `./lunarc setup` en tu clon. Para actualizar la guía de interfaz del juego usa `lunarc skills install --only lunarc-ui --update`.

### Añadido

- [Medición de pantallas](docs/interfaz.md) en el cliente de Play. `lunarc ui probe` prepara una consulta para los controles que elijas. `lunarc ui check` compara hasta seis pantallas, marca recortes, textos que no caben y botones que se solapan. `--example` incluye cuatro pantallas simuladas con dos avisos.
- [Recorrido opcional del simulador](docs/interfaz.md#recorrer-varias-pantallas-en-una-sola-partida) con `ui devices` y `ui sweep`. `--return` genera un resultado que puede recoger el MCP de Studio.
- Comparador `Comparar.html` sin conexión, con capturas opcionales que permanecen en el navegador. La herramienta de [MCP `lunarc_ui`](docs/agentes.md#revisar-la-interfaz) y `lunarc context --from Pantallas/ui.json --focus C1` resumen el mismo informe por control.
- La guía opcional `lunarc-ui` y el tutorial de saltos enseñan a repetir la medición. En nuevos proyectos del tutorial, el contador de Luau y TypeScript se llama `Mision/Progreso`.

### Corregido

- El lanzador reconoce `lunarc help smoke prepare` y `lunarc help smoke check` fuera de un proyecto.
- [La instalación completa](docs/lunarc.md#preparar-el-entorno) comprueba que CMake sea de la versión 3.18 o posterior y que Make o Ninja estén disponibles según el generador elegido antes de iniciar Cargo. La instalación de Luau y el paquete portátil siguen funcionando sin CMake.

## [v0.26.0] - 2026-12-29

Actualiza el paquete siguiendo la [guía portátil](docs/portatil.md) o usa `git pull --ff-only` y `./lunarc setup` desde el repositorio. Para renovar la guía de pruebas, ejecuta `lunarc skills install --only lunarc-playtest --update` en el juego.

### Añadido

- [Prueba de arranque en Studio](docs/arranque.md) con `lunarc smoke prepare -o CARPETA` y `lunarc smoke check CARPETA`. La copia incorpora dos observadores que comprueban el intercambio entre un cliente y el servidor. Las opciones `--expect-server` y `--expect-client` permiten exigir rutas creadas por el juego.
- En XML se conservan los bytes originales, incluidos los campos de terreno desconocidos para Lune. El formato binario se vuelve a serializar. Ambos recorridos revisan la jerarquía y los scripts de la copia. La prueba requiere Play en Studio. Las pruebas locales usan mensajes y jugadores simulados.
- [Consulta MCP `lunarc_smoke`](docs/agentes.md#comprobar-una-sesión-de-play) de solo lectura al autorizar una prueba y un registro. `--cursor` y `nextCursor` permiten exigir una nueva sesión. La skill `lunarc-playtest`, el tutorial y los resúmenes de `context` documentan el flujo.

### Cambiado

- `lunarc publish` rechaza copias instrumentadas que contienen scripts con el atributo reservado `LunarcSmoke`. Cada carpeta de prueba excluye de Git la copia y su informe sin modificar las reglas del proyecto. Vuelve a empaquetar el original antes de publicar.

## [v0.25.0] - 2026-12-29

Para empezar con Luau sigue la [guía del paquete portátil](docs/portatil.md). Si ya tienes un clon, actualiza con `git pull --ff-only` y `./lunarc setup`. La edición completa sigue incluyendo Sloptor.

### Añadido

- [Distribución de Luau para Linux x86‑64 y ARM64](docs/portatil.md#descargar-y-comprobar) con gestor estático, scripts, 19 skills y MCP local. El instalador verifica el gestor y la arquitectura antes de instalar Rojo, Lune y Luau LSP. Admite descargas oficiales y reutilización sin conexión.
- El [empaquetador](scripts/lunarc/portable/build.py) genera archivos `.tar.gz` con huellas internas y externas, información de la compilación y avisos de licencias. Su salida JSON incluye el tamaño y la huella de cada paquete.
- `lunarc doctor --json` y la herramienta MCP `lunarc_project` indican en `installation` la edición portátil, la preferencia de Luau y la disponibilidad de la traducción de trazas a TypeScript.

### Cambiado

- Al importar sin indicar el lenguaje, la instalación ligera propone Luau si falta `tsconfig.json`. Para importar un proyecto de TypeScript sin ese archivo indica `lunarc init --language typescript`.

## [v0.24.0] - 2026-12-29

Actualiza con `git pull --ff-only` y `./lunarc setup`. Para ver las herramientas de tu proyecto ejecuta `lunarc agent --list`. Puedes renovar la guía principal con `lunarc skills install --only lunarc-dev --update`.

### Añadido

- El [MCP local de Lunarc](docs/agentes.md) permite a un agente consultar el proyecto, buscar y leer guías y revisar los planes de recursos y publicación. Funciona por entrada y salida estándar, sin credenciales ni acceso a la terminal para el agente.
- Las opciones `--log` y `--map` habilitan dos consultas adicionales. El usuario elige el registro o la entrega de Blender. El agente puede pedir solo las ubicaciones de errores nuevos mediante un cursor, o examinar una única pieza del mapa.
- `new`, `init` y `mcp setup` permiten elegir el MCP local con `--with-agent --client CLIENTE` para Codex, Claude Code, VS Code o Cursor, con o sin el servidor de Studio. Las skills siguen siendo opcionales.
- `mcp status` y `mcp repair` reconocen los archivos de cliente que incluyen uno o ambos servidores. Las configuraciones personalizadas se conservan.

## [v0.23.0] - 2026-12-29

Actualiza con `git pull --ff-only` y `./lunarc setup`. Para activar la sincronización añade `[assets]` con el propietario. Para enseñar el flujo a un agente, usa `lunarc skills install --only lunarc-assets`.

### Añadido

- [`lunarc assets`](docs/open-cloud.md#sincronizar-recursos) revisa imágenes, sonidos y modelos sin credenciales. Identifica contenidos repetidos por SHA-256, genera referencias tipadas de Luau o TypeScript y permite comprobar el estado local con `--check`.
- Las escrituras necesitan una huella de confirmación. `--max-uploads` limita las creaciones. `lunarc.assets.lock.json` conserva los recibos para reanudar la operación con `--pending-only` y bloquea reenvíos inciertos hasta su revisión.
- Para una [entrega de Blender](docs/open-cloud.md#elegir-la-representación-de-un-mapa-de-blender), `map_mode` distingue el mapa completo de las zonas. La revisión comprueba las huellas, el bloque binario del GLB y las referencias de textura.
- `publish` avisa cuando dos entornos comparten lugar e incluye las coincidencias en la huella del plan. [`context --from`](docs/contexto.md#revisar-los-cambios-de-open-cloud) resume ambos comandos sin incluir rutas, ID ni huellas.

## [v0.22.0] - 2026-12-29

Actualiza con `git pull --ff-only` y `./lunarc setup`. Los proyectos existentes siguen funcionando sin configurar Open Cloud. Para renovar la guía del agente, usa `lunarc skills install --only lunarc-release --update`.

### Añadido

- [`lunarc publish --env staging`](docs/open-cloud.md) revisa un lugar empaquetado y sus reglas sin usar una cuenta ni iniciar Studio. Elige uno o varios destinos en `[publish.ENTORNO]`. La revisión vincula la huella del plan con un único lugar, su contenido y el modo de guardado o publicación.
- `--apply --confirm HUELLA` permite enviar esa copia con una clave de Open Cloud. `--operation ID` consulta el estado sin reenviarla. El modo `save` es el predeterminado.
- El plan avisa si encuentra `SurfaceAppearance`, operaciones de sólidos u otras instancias que Roblox solo actualiza desde Studio y muestra el recuento por clase en `studioOnly`.
- Autocompletado de entornos y mapas, informes `--json` y pasos para revisar un despliegue con la guía opcional `lunarc-release`. Las pruebas de integración usan respuestas simuladas y un servidor HTTPS local.

## [v0.21.0] - 2026-12-29

Actualiza con `git pull --ff-only` y `./lunarc setup`. En cada proyecto puedes renovar la guía con `lunarc skills install --only lunarc-debug --update`. Si ya tienes tareas de VS Code, consulta `lunarc editor vscode --print` y añade solo las tareas que quieras.

### Añadido

- [`lunarc logs --follow`](docs/lunarc.md#seguir-output-en-directo) sigue Output de Studio con Vinegar y TuxBlox, también en Flatpak. Acepta archivos o entrada estándar, separa pilas por hilo, filtra por nivel y muestra rutas de Luau o TypeScript. `--messages` incluye voluntariamente el texto de consola.
- Para agentes, `--json` entrega una consulta breve. `--jsonl` emite cada evento y admite seguimiento con `--timeout` y `--limit`. [`lunarc context --from -`](docs/contexto.md#un-fallo-que-se-repite-en-studio) agrupa las ubicaciones repetidas y omite mensajes.
- La skill `lunarc-debug` incluye un flujo de reproducción acotado. Las tareas de VS Code permiten seguir las trazas de un mapa.

### Corregido

- `trace` reconoce fragmentos de Luau con `[string "…"]`, comillas tipográficas y sufijos con comas.

## [v0.20.0] - 2026-12-29

Actualiza con `git pull --ff-only` y `./lunarc setup`. En la carpeta de tu juego puedes renovar la guía con `lunarc skills install --only lunarc-blender-map --update`. Para probar el importador, genera el patrón en una carpeta nueva y ejecuta `lunarc model map Patron.blend -o Control --compare --strict`.

### Añadido

- `lunarc model new Patron.blend --template calibration` crea un [patrón de calibración](docs/fidelidad.md#calibrar-el-importador) para comprobar escala, ejes, texturas, transparencia y relieve antes de importar un mapa. La base admite un acabado procedural opcional con `--textured`.
- La [prueba de importación](docs/calibracion.html) y el [GLB de referencia](docs/assets/calibracion.glb) funcionan sin conexión desde el clon. Permiten registrar seis comprobaciones, comparar medidas y guardar un informe en Markdown sin instalar Blender.
- Las guías opcionales `lunarc-modeling` y `lunarc-blender-map` explican cómo usar el patrón para localizar defectos. Busca `lunarc skills search calibración` o consulta solo la referencia de Studio.

## [v0.19.0] - 2026-12-29

Actualiza con `git pull --ff-only` y `./lunarc setup`. Genera una carpeta nueva con `lunarc model map Mundo.blend -o Revision --compare` para usar las capturas locales. En el proyecto puedes renovar la guía con `lunarc skills install --only lunarc-blender-map --update`.

### Añadido

- [Comparación con Studio](docs/fidelidad.md#comparar-una-captura-de-studio) en `Comparar.html`. Admite una captura local PNG o JPEG por ángulo. Puedes alinearla, superponerla o verla junto a Blender y al GLB. Las capturas se descartan al cerrar la página y no alteran las mediciones de la entrega.
- **Encuadrar en Studio** muestra un comando opcional para reproducir cada vista con la cámara ortográfica de Studio en modo edición. Imprime una orden de restauración antes de cambiar la cámara. La alineación manual funciona sin la beta.
- La skill `lunarc-blender-map` incluye el diagnóstico con capturas en su referencia de Studio. `skills install --update` reconoce la versión anterior y conserva las modificaciones locales.
- [Diagnóstico compacto de texturas](docs/contexto.md#consultar-una-parte-del-mapa). Si `model verify --check-textures` detecta una asignación pendiente, el JSON identifica el canal y `lunarc context` muestra la propiedad de Studio que conviene revisar.

### Corregido

- [Escalones de la isla de ejemplo](docs/mapas.md#probar-la-escalera-del-faro). En las nuevas escenas de Costa los cuatro marcadores se calculan con las medidas de las piedras. El rellano alcanza el umbral de la puerta. Las escenas ya guardadas conservan sus marcadores.
- [Colores lineales que se oscurecían en el GLB](docs/fidelidad.md#si-el-color-se-oscurece). En las imágenes compatibles, `model map` convierte el color base y la emisión a sRGB en una copia, sin cambiar las UV, la resolución, el alfa ni los canales de datos. `--dry-run` cuenta las mallas afectadas y la skill de mapas explica cómo comprobarlas.
- [Relieve de los materiales](docs/fidelidad.md#si-el-relieve-se-ve-al-revés). Los GLB de `model map` incluyen y comprueban las tangentes donde hay un mapa de normales. El visor conserva la orientación bajo escalas negativas y corrige la dirección del canal verde al estimarla en GLB anteriores.
- `model preview` y `Comparar.html` eliminan los metadatos de texto, EXIF y fecha de los renders PNG que genera Blender. Vuelve a generar las vistas antiguas antes de compartirlas para evitar revelar la ruta local del archivo.

## [v0.18.0] - 2026-12-29

Actualiza con `git pull --ff-only` y `./lunarc setup`. Renueva la guía con `lunarc skills install --only lunarc-blender-map --update`. Si tu escena usa colores por objeto o escalas heredadas, genera una nueva entrega con `--compare`.

### Añadido

- **Ampliar el detalle** localiza la zona de 48 × 48 píxeles que más cambió entre Blender y el GLB en cada vista. El terminal y `lunarc context` muestran las diferencias de color, opacidad y detalle.
- `model verify` acepta [límites visuales en porcentaje](docs/fidelidad.md#comprobar-límites-de-diferencia) con `--max-color-error`, `--max-opacity-error` y `--max-detail-error`. Se pueden revisar entregas existentes sin volver a renderizar. La medida de detalle requiere una comparación de esta versión en adelante.
- La skill opcional de mapas explica cómo revisar las tolerancias, el color por objeto y la escala heredada.

### Corregido

- Los renders de referencia y el horneado conservan el color y el índice del objeto y la inclinación de las piezas que heredan escalas distintas por eje. Se evita que dos copias blancas oculten la pérdida de un tinte o que una vista de referencia deformada indique un falso cambio de forma.
- `MAP_SHADER` avisa cuando una entrada depende de la cámara, el rayo, **Object Info → Random** o atributos del objeto o la instancia. Se omite la sugerencia de hornear cuando antes hay que corregir el material.
- El visor espera a terminar la carga de las texturas y descarta las pendientes al cambiar de zona. Se evita mostrar una pieza blanca durante la carga o guardar una captura incompleta.
- Si se reinicia la conexión local al arrancar Rojo, `dev` y `serve` vuelven a intentarlo dentro del plazo original. Se sigue comprobando la identidad de cada mapa antes de abrir Studio o el túnel SSH.

## [v0.17.0] - 2026-12-29

Actualiza con `git pull --ff-only` y `./lunarc setup`. Para renovar la skill de mapas usa `lunarc skills install --only lunarc-blender-map --update`. Genera una carpeta nueva para [revisar la asignación de texturas](docs/fidelidad.md#recuperar-las-imágenes-para-studio) de una copia de Studio.

### Añadido

- En el [visor local](docs/modelado.md#visor-3d-portátil), **Albedo** muestra el color de las texturas. **Materiales** permite guardar imágenes incorporadas de color y normales, y extraer la rugosidad y el metal en dos PNG separados.
- `lunarc model new --textured` genera nodos editables para las cuatro plantillas. Con `model map --compare-mesh PIEZA` puedes comparar el mismo detalle del original y del GLB sin quitar las demás mallas de la entrega.
- `model verify Entrega --input Copia.rbxlx --check-textures` y el comprobador de selección de Studio detectan canales de textura sin asignar y el modo de transparencia incorrecto. Se comprueban referencias guardadas sin descargar recursos. `lunarc context` resume las diferencias y muestra los canales de la pieza elegida con `--focus`.

### Cambiado

- Las guías opcionales de modelado y mapas incorporan el diagnóstico de materiales y la comparación por pieza. `skills install --update` comprueba por separado cada referencia anterior y conserva las personalizaciones.
- `model check` y `model export` avisan si los materiales de un `.blend` pueden perder detalle al exportar directamente y señalan diferencias entre la vista y el render. La exportación directa se detiene si hay instancias de malla pendientes de convertir.

## [v0.16.0] - 2026-12-29

Actualiza con `git pull --ff-only` y `./lunarc setup`. En tu juego puedes renovar la guía con `lunarc skills install --only lunarc-blender-map --update`. Revisa primero una colección pequeña de tu mapa con `--dry-run`.

### Añadido

- [Comparación visual de Blender y GLB](docs/fidelidad.md) con `lunarc model map --compare`. El visor sin conexión permite revisar tres pares de renders, ampliar detalles y consultar diferencias de color y opacidad.
- `--bake` hornea en Cycles los materiales que requieren adaptación y genera un atlas por malla afectada. `--convert-curves` permite convertir texto, superficies y curvas estáticas en la copia temporal. `--realize-instances` convierte las instancias de Geometry Nodes en mallas.
- `lunarc model verify` comprueba los archivos de la entrega y permite fijar la huella de `map.json`. Con `--input` y Lune revisa las posiciones y propiedades de una copia guardada de Studio, detecta duplicados y estima cambios comunes de escala y posición.
- `lunarc context --from Entrega/map.json --focus Z003` acota la consulta a una zona, pieza o marcador. Los resúmenes incluyen el horneado y las medidas visuales cuando se solicitan. La skill de mapas añade tres referencias opcionales sobre formas, materiales y montaje.

### Corregido

- Se evita entregar un mapa incompleto cuando hay texturas procedurales, canales que se perderían, instancias sin convertir o imágenes sin UV de origen. Las diferencias de modificadores entre vista y render generan un aviso.
- Se conserva la triangulación y se transforman las normales de las mallas con escala no uniforme o reflejada. Cada GLB se comprueba por esquina, orientación, normales, UV, material, factores y píxeles de los canales de textura.

## [v0.15.0] - 2026-12-29

Actualiza con `git pull --ff-only` y `./lunarc setup`. Consulta [el flujo de mapas](docs/mapas.md) y prueba `lunarc model map Mundo.blend --dry-run` con Blender 4 o posterior. En el juego usa `lunarc skills install --only lunarc-blender-map` si quieres la nueva guía.

### Añadido

- La guía opcional `lunarc-blender-map` explica cómo llevar un mapa de Blender a Studio y probar la escala y la jugabilidad. Se incluye en `design` y se puede instalar por separado. El catálogo alcanza 18 guías.
- `lunarc model new --template island` genera una escena editable de cuatro zonas con un puente, un faro y dos islas. Usa `lunarc model map` para preparar tus propias escenas, comprobar la escala y reimportar el mapa y las zonas en Blender.
- Las entregas locales incluyen la maqueta `Maqueta.rbxlx`, los GLB, un inventario de archivos y la guía del importador. Los vacíos de tipo cubo `COL_` y `SPAWN_` definen colisiones y apariciones de Roblox. La maqueta y el modelo de colisiones no contienen scripts.
- El visor sin conexión permite cambiar de zona y consultar centros en studs. El archivo opcional `Comprobar.luau` revisa la selección de Studio sin cambiar el lugar. `lunarc context --from Entrega/map.json` extrae un resumen de la entrega.

## [v0.14.0] - 2026-12-29

Actualiza con `git pull --ff-only` y `./lunarc setup`. Para explorar las nuevas guías sin instalar nada, prueba `lunarc skills search "ahorrar tokens"`. En un proyecto de confianza puedes resumir pruebas con `lunarc test --json | lunarc context --from -`.

### Añadido

- Catorce skills nuevas sobre diseño de juegos, sistemas de Roblox, pruebas y ahorro de contexto. El catálogo de 17 guías se puede consultar sin conexión con `lunarc skills search "TEMA"` y filtrar con `--pack`.
- Los asistentes y `--skills-pack` permiten elegir un grupo por proyecto. Las opciones `core`, `design`, `systems`, `quality`, `lean` y `all` también funcionan con `skills install` y `status` mediante `--pack`. Sin grupo, las instalaciones conservan la selección básica de tres guías.
- `lunarc context` resume el manifiesto o un mapa sin ejecutar el juego. `--from` extrae resultados de los informes JSON de diagnóstico, pruebas, verificación, contratos, inspección de scripts, mallas y MCP. La salida respeta un límite de bytes, señala omisiones y conserva el estado de fallo sin copiar registros completos.

## [v0.13.0] - 2026-12-29

Actualiza el repositorio con `git pull --ff-only` y repite `./lunarc setup`. Instala Blender solo si quieres crear, revisar, exportar o renderizar escenas. Para renovar la guía anterior usa `lunarc skills install --only lunarc-modeling --update` en el proyecto con el cliente que elegiste.

### Añadido

- `lunarc model doctor`, `new`, `check`, `preview` y `export` permiten crear y revisar modelos con Blender en Linux. Hay tres plantillas editables y tres paletas. Las vistas PNG se renderizan con Cycles en CPU.
- El análisis de BLEND, GLB y FBX cuenta triángulos por malla, comprueba UV, materiales y texturas y admite presupuestos propios. La exportación de mallas estáticas vuelve a abrir el resultado para detectar pérdidas antes de guardar.
- `lunarc model view` crea un visor HTML interactivo a partir de uno o varios GLB sin instalar Blender. Funciona sin conexión e incluye selección, aislamiento, aristas, dimensiones en metros y studs, controles táctiles y descarga PNG.
- `lunarc skills install --update` reconoce la guía de modelado de v0.12.0 por su huella. Solo con esta opción se puede actualizar una copia intacta. Las guías personalizadas se conservan.

## [v0.12.0] - 2026-12-29

Para actualizar, ejecuta `git pull --ff-only` y `./lunarc setup` con tus opciones habituales. Las skills son opcionales y puedes instalarlas en un juego existente. La publicación de un modelo requiere `--apply` y crea un recurso permanente si Studio acepta la solicitud.

### Añadido

- Guías opcionales de desarrollo, Studio y modelado para Codex, Claude Code, VS Code y Cursor. Los asistentes de `new`, `init` y `mcp setup` permiten elegir si se instalan. También puedes usar `lunarc skills list`, `show`, `install` y `status` sin cambiar la conexión MCP.
- Guía para tratar una lista `upload_directories` vacía como información incompleta y distinguirla de una denegación real de Studio. Incluye el caso de subcarpetas y las rutas de equipos remotos.
- `lunarc mcp studios` identifica la ventana de Studio. `lunarc mcp upload` revisa un FBX o GLB local y con `--check` consulta los permisos del juego sin crear recursos. El modo de envío con `--apply` exige ventana, propietario y ruta de Studio. Se puede fijar la huella local con `--sha256`.
- `lunarc mcp operation` consulta recibos de Open Cloud. Una respuesta incompleta o un tiempo de espera nunca disparan otra subida.

## [v0.11.0] - 2026-12-29

Para actualizar, ejecuta `git pull --ff-only` y repite `./lunarc setup` con tus opciones. Conserva una copia del lugar original antes de editarlo en Studio. La vista previa habitual de Rojo sigue disponible sin `--base`. Solo la generación de parches necesita Git.

### Añadido

- `lunarc syncback --base original.rbxlx --input copia.rbxl` compara los scripts de Studio con el lugar original y las fuentes de Luau actuales. El informe detecta conflictos, reconoce cambios ya incorporados y omite el código fuente.
- Con `--patch` puedes revisar el código en un parche de texto de Git. Lunarc no modifica el juego. Si una ruta es ambigua, hay cambios incompatibles o se modifica una fuente durante la exportación, detiene el parche.
- Al comparar lugares guardados en Windows y Linux, Lunarc reconoce la conversión de saltos de línea de Rojo y mantiene el formato local LF o CRLF. Los archivos con finales de línea mezclados requieren revisión manual.

### Corregido

- Si cierras `lunarc dev` durante el análisis de un script de Luau o se interrumpe el túnel SSH, Lunarc espera a que termine el proceso de Lune. La sesión de Studio permanece independiente.
- `doctor --live --strict` reconoce los archivos temporales en uso por una compilación de TypeScript en Linux. Conserva el aviso si encuentra archivos sin bloqueo, por ejemplo después de un cierre inesperado.
- `lunarc watch` y `check --watch` vuelven a comprobar el código Luau si sustituyes la carpeta de fuentes o una carpeta superior. Si falta la carpeta, muestran un diagnóstico y esperan a que reaparezca.
- Los resúmenes de la terminal usan el singular cuando hay un único archivo, error, aviso o resultado de prueba. El diagnóstico de una carpeta ausente se distingue de un error de sintaxis.

## [v0.10.0] - 2026-12-29

Para actualizar, ejecuta `git pull --ff-only` y repite `./lunarc setup` con tus opciones. Los proyectos actuales mantienen su comportamiento. En Luau con rutas en el TOML, añade `--with-types` o `--with-tests` a `lunarc dev --safe-sync` para activar las comprobaciones nuevas. Usa `--with-tests` solo si confías en el proyecto.

### Añadido

- `lunarc dev --safe-sync --with-types` comprueba los tipos de Roblox en cada mapa de Luau seleccionado. El analizador respeta las rutas y las configuraciones de Luau de la revisión y señala los archivos originales.
- Con `--with-tests`, Lunarc ejecuta las pruebas de confianza una vez por revisión en una copia desechable. Se puede combinar con `--with-types`. Los cambios de pruebas y datos también pueden desbloquear una revisión.
- La guía de la primera misión en Luau incluye un ejercicio para observar qué recibe Rojo cuando un cambio compila y falla una prueba.

### Corregido

- La sincronización protegida descarta las revisiones superadas por otro guardado incluso durante el primer arranque. En Linux cancela las pruebas pendientes al guardar, al cortar el túnel SSH o al pulsar Ctrl+C.
- La vigilancia se recupera al sustituir una carpeta superior de las fuentes y mantiene la revisión anterior si encuentra un enlace simbólico.

## [v0.9.0] - 2026-12-29

Para actualizar, ejecuta `git pull --ff-only` y repite `./lunarc setup` con tus opciones. Puedes usar `lunarc test --watch` en proyectos existentes. Para añadir las nuevas tareas a tu editor, revisa `lunarc editor vscode --print`. Si tienes un servicio de pruebas compartido entre archivos, inícialo en otra terminal.

### Añadido

- La plantilla `tutorial` incluye una ronda reproducible en Luau y TypeScript. El reloj virtual de las pruebas simula retrasos, desconexiones y mensajes repetidos. Con `lunarc test --filter replay --seed 921` puedes investigar una medalla duplicada sin abrir Studio.
- `lunarc test --watch` vuelve a probar al guardar fuentes, pruebas o datos. Con TypeScript y `dev` activo puedes usar `--no-compile`. Incluye tareas de VS Code y un informe JSON por ejecución.
- `lunarc new --dry-run` muestra el manifiesto y los archivos previstos sin crear el proyecto. El asistente indica si encuentra Vinegar con StudioMCP, el servidor de TuxBlox y el cliente SSH, manteniendo la conexión desactivada por defecto.

### Corregido

- En Linux, `lunarc test` y `lunarc verify` cierran los auxiliares del grupo de cada prueba al terminar, agotar el tiempo o recibir Ctrl+C. Así una prueba bloqueada deja de ocupar recursos durante la siguiente ejecución.

## [v0.8.0] - 2026-12-29

Para actualizar, ejecuta `git pull --ff-only` y repite `./lunarc setup` con las opciones de tu instalación. Antes de abrir Studio, prueba `./lunarc rehearse`. También funciona en la instalación ligera.

### Añadido

- `lunarc setup --verify` comprueba las cinco descargas locales sin ejecutarlas. Con `--tools-from CARPETA` puedes reutilizar las de otro clon y con `--offline` usar la caché local de Cargo sin hacer descargas.
- `lunarc rehearse` comprueba la instalación sin cuenta ni conexión. Crea dos mapas temporales, provoca y corrige un error en Rojo y simula la negociación MCP y un corte del túnel SSH. El informe `--json` omite rutas y puertos.

### Corregido

- El instalador verifica también la huella del ejecutable extraído. Detecta binarios modificados aunque anuncien la versión esperada y prepara las sustituciones antes de cambiar las herramientas.

## [v0.7.0] - 2026-12-29

Para actualizar usa `git pull --ff-only` y repite `./lunarc setup`. La sincronización protegida es opcional. Para ver la nueva tarea de VS Code sin reemplazar tus archivos, ejecuta `lunarc editor vscode --print` en el juego.

### Añadido

- `lunarc dev --safe-sync` conserva en Rojo la última revisión válida de Luau ante errores de sintaxis, empaquetado o contrato. Admite varios mapas con rutas en el TOML y se integra con el mapa del editor, el túnel SSH y las tareas de VS Code.
- `lunarc inspect --html` genera un informe interactivo sin conexión. Puedes comparar versiones, buscar scripts por ruta, investigar copias exactas e imprimir los resultados filtrados. El resumen JSON añade el número de grupos y los bytes repetidos.

## [v0.6.0] - 2026-12-29

Para actualizar, ejecuta `git pull --ff-only` y repite `./lunarc setup` con las opciones de tu instalación. Los proyectos existentes pueden seguir usando su manifiesto actual. Para probar el autocompletado en una sesión de Bash, usa `source <(lunarc completion bash)`.

### Añadido

- `lunarc help COMANDO` muestra la ayuda sin entrar en un proyecto. `lunarc completion` prepara el autocompletado de la terminal con sugerencias de comandos, opciones y nombres de mapas de `lunarc.toml`.
- `lunarc doctor` y `lunarc mcp status --check-clients` detectan rutas antiguas en Codex, Claude Code, VS Code y Cursor. Con `lunarc mcp repair --client vscode` puedes revisar las rutas tras mover una carpeta y actualizarlas con `--apply` si el archivo conserva la plantilla original.
- Las reglas opcionales de `[contract]` en `lunarc.toml` comprueban instancias, clases, scripts privados y límites de bytes por lugar. `lunarc verify` las aplica en la compilación temporal y `lunarc contract --input copia.rbxlx` revisa una copia ya guardada. La plantilla `tutorial` incluye tres reglas para practicar.

## [v0.5.0] - 2026-12-28

Para probar el recorrido completo, crea un juego con `lunarc new saltos --language luau --template tutorial --yes`, entra en su carpeta y ejecuta `lunarc verify`. Para actualizar Lunarc, usa `git pull --ff-only` y repite `./lunarc setup` con las opciones de tu instalación.

### Añadido

- `lunarc new --template tutorial` crea una misión de saltos en Luau o TypeScript. Incluye tres islas, progreso por jugador, una guía para ajustar la separación y pruebas locales de las reglas del recorrido.
- `lunarc verify` reúne tipos, pruebas y revisión de cada lugar en una carpeta temporal. Incluye un informe JSON para CI, una tarea de VS Code y un script de npm en las plantillas de TypeScript.
- `lunarc inspect --summary` muestra totales sin enumerar cada script y permite limitar el informe JSON a las cantidades agregadas.
- `lunarc test --seed 921 --repeat 20 --fail-fast` prueba semillas consecutivas y permite reproducir la que falló. La misión incluye un ejemplo con contactos aleatorios.
- `lunarc trace` localiza los scripts de una traza de Studio. La instalación completa traduce las posiciones a TypeScript con mapas V3. Las plantillas nuevas activan `sourceMap` y la configuración de VS Code permite pegar una línea de Output.

### Proyectos existentes

Puedes mantener tu configuración actual. Para ver ubicaciones de TypeScript activa `"sourceMap": true` en `compilerOptions` y vuelve a compilar. Los mapas pueden incluir el código fuente completo, así que evita publicar la carpeta de salida. Si tu juego todavía no tiene pruebas, puedes usar `lunarc verify --skip-tests`. Para revisar las nuevas tareas sin sobrescribir tu configuración, usa `lunarc editor vscode --print`.

## [v0.4.0] - 2026-12-28

Esta versión permite revisar lo que entra y sale de Studio. Para actualizar el entorno y descargar el plugin de Rojo, ejecuta `git pull --ff-only` y `./lunarc setup` en el repositorio. Si solo usas Luau, ejecuta `./lunarc setup --luau-only`. La instalación del plugin en Studio es opcional.

### Añadido

- `lunarc inspect` revisa los scripts de un lugar sin ejecutarlos ni incluir su código fuente en el informe. Puedes comparar dos archivos con `--diff`, filtrar contenedores compartidos y fijar un límite de bytes.
- `lunarc init --dry-run` permite revisar el manifiesto y las rutas detectadas antes de crear archivos o guardar preferencias de Studio.
- El proveedor MCP de TuxBlox detecta las instalaciones de AppImage y Flatpak y respeta `TUXBLOX_ROOT`.
- `lunarc setup` prepara el plugin oficial de Rojo 7.8.1. Con `lunarc studio plugin` puedes localizarlo e instalarlo en una carpeta elegida sin sobrescribir otras versiones.
- `lunarc studio open` abre un lugar empaquetado en Vinegar o TuxBlox. Con `lunarc dev --open` puedes generar el archivo e iniciar Studio cuando Rojo esté listo.
- `lunarc syncback` muestra los archivos que Rojo escribiría o quitaría al recuperar una copia guardada en Studio. La vista previa conserva las fuentes y la salida de TypeScript.
- Los proyectos de Rojo de Luau y TypeScript admiten comentarios y comas finales, tanto en `.project.json` como en `.project.jsonc`. La importación avisa de nombres duplicados.

### Cambiado

- Al importar, Lunarc evita elegir como salida los lugares que ya existen. Sin proyectos de Rojo, reconoce las carpetas `server`, `client` y `shared` también en TypeScript. Revisa el destino de las demás carpetas en la previsualización. Los manifiestos existentes conservan sus rutas.

## [v0.3.0] - 2026-12-28

Puedes llevar un lugar del editor a Studio con `lunarc dev --build --sourcemap`. Para actualizar, ejecuta `git pull --ff-only` y `./lunarc setup` en el repositorio. Si solo usas Luau, puedes elegir `./lunarc setup --luau-only`.

### Añadido

- `./lunarc setup --check` comprueba los requisitos antes de compilar. Con `--luau-only` puedes instalar el entorno sin compilar Sloptor y crear juegos de Luau por defecto.
- El instalador verifica y prepara Luau Language Server 1.71.0 con las definiciones de Roblox para scripts de juego.
- `lunarc analyze` comprueba los tipos de Luau en el contexto de cada lugar. `lunarc sourcemap --write --watch` mantiene el árbol de instancias actualizado para el editor.
- `lunarc why` muestra qué lugares montan un archivo de Luau o TypeScript. Con `--instance` permite buscar el archivo de una instancia de Studio.
- `lunarc doctor --live` identifica los servidores locales de Rojo. `lunarc tunnel --host EQUIPO` permite sincronizar con otro equipo sin activar MCP.
- `lunarc dev --build` genera el lugar inicial y muestra qué archivo abrir en Studio. Con `--sourcemap` actualiza el árbol del editor, con `--auto-port` resuelve conflictos locales y con `--tunnel` mantiene SSH en la misma terminal.
- Con `lunarc new --editor vscode` o `lunarc editor vscode` puedes generar tareas de VS Code, sugerencias de extensiones y ajustes de Luau LSP. Se conservan tus archivos existentes.
- `lunarc doctor --share` genera un diagnóstico sin rutas, nombres ni puertos. `lunarc mcp test --require-tool NOMBRE` comprueba si el servidor anuncia esa herramienta sin ejecutarla.

### Cambiado

- Antes de iniciar SSH, `lunarc tunnel` comprueba que cada puerto esté sirviendo el proyecto de Rojo esperado. Cada túnel usa una conexión independiente.

## [v0.2.0] - 2026-12-28

Puedes empezar en Luau o TypeScript y probar los módulos del juego sin abrir Studio. Para actualizar una instalación existente, ejecuta `git pull --ff-only` y `./lunarc setup` en el repositorio de Lunarc.

### Añadido

- Puedes crear e importar proyectos de Luau con `--language luau`. Después de instalar las herramientas, puedes desarrollar sin Node.js, npm ni conexión a Internet. Las plantillas permiten que Luau Language Server infiera los tipos de los módulos compartidos.
- `lunarc check --watch` revisa la sintaxis de Luau sin ejecutar el código. `lunarc dev` muestra los errores al guardar y mantiene activa la sincronización con Rojo.
- Puedes ejecutar los comandos desde subcarpetas del juego. Lunarc busca el `lunarc.toml` más cercano hasta llegar a la raíz del repositorio.
- `lunarc test` ejecuta pruebas con Lune en procesos independientes. Permite listar y filtrar archivos, limitar la duración y generar un informe JSON. Los juegos nuevos incluyen una prueba del módulo compartido.

### Cambiado

- El asistente de `new` e `init` pregunta por el lenguaje. Los manifiestos existentes y las ejecuciones sin preguntas conservan TypeScript por defecto.

## [v0.1.0] - 2026-12-28

Primera versión de Lunarc para Linux. Sigue la [guía de inicio](docs/lunarc.md) para preparar el entorno y crear un juego.

### Añadido

- `lunarc setup --link` instala Rojo y Lune con sumas de verificación y añade un lanzador en `~/.local/bin`.
- `lunarc new` crea un proyecto de TypeScript con cliente, servidor y módulos compartidos. Puedes empezar con un solo lugar o con un lobby y un juego.
- `lunarc init` importa proyectos existentes. En `lunarc.toml` puedes configurar los mapas, los puertos, las salidas y el perfil de compilación.
- `lunarc check`, `build` y `dev` comprueban tipos, generan lugares de Roblox y sincronizan los cambios con Rojo al guardar.
- Puedes conectar el [MCP de Roblox Studio](docs/studio.md) con Vinegar, TuxBlox u otro equipo por SSH. `lunarc mcp test` comprueba la conexión y `lunarc tunnel` reenvía los puertos de Rojo.
- `lunarc doctor` revisa herramientas, dependencias, puertos y la configuración de Studio. `list`, `check` y `doctor` incluyen salida JSON para editores e integración continua.
- `lunarc compare` contrasta el inventario de scripts de dos lugares y `lunarc bench` mide el rendimiento frente a rbxtsc.

[Sin publicar]: https://github.com/tuysh/lunarc/compare/v0.41.0...dev
[v0.41.0]: https://github.com/tuysh/lunarc/compare/v0.40.0...v0.41.0
[v0.40.0]: https://github.com/tuysh/lunarc/compare/v0.39.0...v0.40.0
[v0.39.0]: https://github.com/tuysh/lunarc/compare/v0.38.0...v0.39.0
[v0.38.0]: https://github.com/tuysh/lunarc/compare/v0.37.0...v0.38.0
[v0.37.0]: https://github.com/tuysh/lunarc/compare/v0.36.0...v0.37.0
[v0.36.0]: https://github.com/tuysh/lunarc/compare/v0.35.0...v0.36.0
[v0.35.0]: https://github.com/tuysh/lunarc/compare/v0.34.0...v0.35.0
[v0.34.0]: https://github.com/tuysh/lunarc/compare/v0.33.0...v0.34.0
[v0.33.0]: https://github.com/tuysh/lunarc/compare/v0.32.0...v0.33.0
[v0.32.0]: https://github.com/tuysh/lunarc/compare/v0.31.0...v0.32.0
[v0.31.0]: https://github.com/tuysh/lunarc/compare/v0.30.0...v0.31.0
[v0.30.0]: https://github.com/tuysh/lunarc/compare/v0.29.0...v0.30.0
[v0.29.0]: https://github.com/tuysh/lunarc/compare/v0.28.0...v0.29.0
[v0.28.0]: https://github.com/tuysh/lunarc/compare/v0.27.0...v0.28.0
[v0.27.0]: https://github.com/tuysh/lunarc/compare/v0.26.0...v0.27.0
[v0.26.0]: https://github.com/tuysh/lunarc/compare/v0.25.0...v0.26.0
[v0.25.0]: https://github.com/tuysh/lunarc/compare/v0.24.0...v0.25.0
[v0.24.0]: https://github.com/tuysh/lunarc/compare/v0.23.0...v0.24.0
[v0.23.0]: https://github.com/tuysh/lunarc/compare/v0.22.0...v0.23.0
[v0.22.0]: https://github.com/tuysh/lunarc/compare/v0.21.0...v0.22.0
[v0.21.0]: https://github.com/tuysh/lunarc/compare/v0.20.0...v0.21.0
[v0.20.0]: https://github.com/tuysh/lunarc/compare/v0.19.0...v0.20.0
[v0.19.0]: https://github.com/tuysh/lunarc/compare/v0.18.0...v0.19.0
[v0.18.0]: https://github.com/tuysh/lunarc/compare/v0.17.0...v0.18.0
[v0.17.0]: https://github.com/tuysh/lunarc/compare/v0.16.0...v0.17.0
[v0.16.0]: https://github.com/tuysh/lunarc/compare/v0.15.0...v0.16.0
[v0.15.0]: https://github.com/tuysh/lunarc/compare/v0.14.0...v0.15.0
[v0.14.0]: https://github.com/tuysh/lunarc/compare/v0.13.0...v0.14.0
[v0.13.0]: https://github.com/tuysh/lunarc/compare/v0.12.0...v0.13.0
[v0.12.0]: https://github.com/tuysh/lunarc/compare/v0.11.0...v0.12.0
[v0.11.0]: https://github.com/tuysh/lunarc/compare/v0.10.0...v0.11.0
[v0.10.0]: https://github.com/tuysh/lunarc/compare/v0.9.0...v0.10.0
[v0.9.0]: https://github.com/tuysh/lunarc/compare/v0.8.0...v0.9.0
[v0.8.0]: https://github.com/tuysh/lunarc/compare/v0.7.0...v0.8.0
[v0.7.0]: https://github.com/tuysh/lunarc/compare/v0.6.0...v0.7.0
[v0.6.0]: https://github.com/tuysh/lunarc/compare/v0.5.0...v0.6.0
[v0.5.0]: https://github.com/tuysh/lunarc/compare/v0.4.0...v0.5.0
[v0.4.0]: https://github.com/tuysh/lunarc/compare/v0.3.0...v0.4.0
[v0.3.0]: https://github.com/tuysh/lunarc/compare/v0.2.0...v0.3.0
[v0.2.0]: https://github.com/tuysh/lunarc/compare/v0.1.0...v0.2.0
[v0.1.0]: https://github.com/tuysh/lunarc/tree/v0.1.0
