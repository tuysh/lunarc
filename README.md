# Lunarc para Linux

Lunarc crea proyectos de Roblox en Linux y sincroniza uno o varios lugares con Rojo. Puedes trabajar en Luau directamente o compilar TypeScript con este fork de Sloptor. Conecta el [MCP de Studio](docs/studio.md) con Vinegar, TuxBlox o un equipo remoto por SSH.

## Crear un juego

**Luau sin compilar.** Descarga la [edición portátil de Linux](docs/portatil.md) para x86‑64 o ARM64 desde [GitHub Releases](https://github.com/tuysh/lunarc/releases). Verifica el paquete, extráelo en una carpeta nueva y usa `./lunarc setup --link`. Puedes crear tu primer juego sin instalar Rust ni Node.js.

**Desde las fuentes.** Revisa [los requisitos de Linux](docs/lunarc.md#preparar-el-entorno) y ejecuta lo siguiente desde el repositorio. La versión completa usa CMake 3.18 o posterior y Make o Ninja para compilar Sloptor. Para instalar solo Luau añade `--luau-only` a las dos órdenes de `setup`. La opción `--link` crea un enlace en `~/.local/bin`. Instala Node.js y npm si vas a usar TypeScript.

```bash
./lunarc setup --check
./lunarc setup --link
export PATH="$HOME/.local/bin:$PATH"
cd ..
lunarc new
```

¿Aún no tienes Studio? Tras instalar, ejecuta [`lunarc rehearse`](docs/lunarc.md#ensayar-sin-una-cuenta). Podrás ver cómo dos servidores de Rojo conservan el código válido al guardar un error y se recuperan al corregirlo. El ensayo usa un proyecto temporal y simula MCP y SSH en tu equipo.

El asistente te pide el nombre, la carpeta, la plantilla, el lenguaje y la conexión con Studio. Puedes crear un juego, separar el lobby y el juego con módulos compartidos o empezar con [una misión de saltos](docs/lunarc.md#tu-primera-misión) con pruebas incluidas. Usa `lunarc help new` para ver las opciones y [activa el autocompletado](docs/lunarc.md#ayuda-y-autocompletado) en tu terminal.

Con [`lunarc new --dry-run`](docs/lunarc.md#revisar-el-proyecto-antes-de-crearlo) puedes recorrer el asistente y revisar los archivos y puertos sin crear carpetas ni guardar preferencias. Las opciones de MCP indican qué herramientas se han detectado en Linux.

```bash
# Desde la carpeta del juego
lunarc check
lunarc test
lunarc dev --build
```

Las [pruebas locales con Lune](docs/lunarc.md#probar-módulos-sin-abrir-studio) comprueban los módulos compartidos. Para jugar, abre el archivo de `dist/` en Studio y conecta el plugin de Rojo al puerto que muestra `dev`. Con Studio en otro equipo puedes iniciar el [túnel SSH](docs/studio.md#studio-en-otro-equipo) en esa misma terminal.

En una segunda terminal, [`lunarc test --watch`](docs/lunarc.md#probar-al-guardar) repite las pruebas al guardar. Para TypeScript con `dev` activo, añade `--no-compile` para usar la salida del compilador en marcha. Ejecuta las pruebas solo en proyectos de confianza.

Si todavía necesitas el [plugin de Rojo](docs/studio.md#preparar-el-plugin-de-rojo), ejecuta `lunarc studio plugin` para localizar la copia verificada incluida en la instalación.

Para [abrir el lugar local](docs/studio.md#abrir-un-lugar-local) desde la terminal, prueba `lunarc dev main --open --launcher vinegar` o `lunarc dev main --open --launcher tuxblox`.

**Instalación ligera.** Si solo necesitas Luau, usa `./lunarc setup --luau-only --link`. Después puedes crear un juego sin conexión con `lunarc new isla --language luau --yes`. Consulta el [flujo de Luau](docs/lunarc.md#programar-en-luau) para comprobar la sintaxis y sincronizar el código al guardar.

**Sin conexión.** Con Rust y las dependencias de Cargo en caché, puedes [reutilizar las cinco descargas verificadas](docs/lunarc.md#verificar-las-descargas-o-instalar-sin-conexión) con `./lunarc setup --offline`. Compruébalas sin ejecutar las herramientas con `./lunarc setup --verify`.

**Sincronización protegida.** En las plantillas de Luau, [`lunarc dev --safe-sync --build`](docs/lunarc.md#mantener-la-última-revisión-válida) mantiene en Rojo la última revisión válida si guardas un error de sintaxis o incumples una regla del lugar.

Puedes [comprobar tipos y pruebas antes de sincronizar](docs/lunarc.md#comprobar-tipos-y-pruebas-al-guardar) con `lunarc dev --safe-sync --with-types --with-tests`. Omite `--with-tests` si no has revisado el código de las pruebas, que puede acceder a tus archivos y a la red.

**Zed, Neovim y VS Code.** [Prepara el editor del juego](docs/editores.md) con `lunarc editor zed`, `lunarc editor neovim` o `lunarc editor vscode`. También puedes elegirlo en `new` e `init`. Cambia de lugar, localiza líneas de Studio y ejecuta pruebas sin salir del editor. Para revisar los archivos sin crearlos, añade `--print`. Si las definiciones apuntan a otro lugar, prueba [`lunarc editor status`](docs/editores.md#diagnosticar-el-editor). Desde Zed puedes [consultar el proyecto con un agente MCP](docs/agentes.md#conectar-el-agente-a-zed).

**Antes de compartir.** En proyectos de confianza, [`lunarc verify`](docs/lunarc.md#verificar-antes-de-compartir) comprueba tipos y pruebas, genera lugares temporales y revisa sus scripts sin sustituir los archivos de Studio. Las [reglas del lugar](docs/lunarc.md#reglas-para-el-lugar-empaquetado) ayudan a detectar eventos ausentes y copias de código privado fuera del servidor.

**Arranque en Studio.** Después de `lunarc build`, usa [`lunarc smoke prepare -o Arranque`](docs/arranque.md) y abre la copia en Play con un jugador. `lunarc smoke check Arranque --wait 75` comprueba el intercambio entre cliente y servidor. Puedes exigir objetos concretos, como una interfaz que crea el juego al inicio.

**Colocar modelos con IA.** [Prueba la plaza](docs/escenas.md) con `lunarc scene kit -o Taller` y abre `Taller/EMPIEZA.md`. Pide al agente «[coloca tres bancos entre las dos marcas](docs/escenas.md#colocar-una-fila-entre-dos-marcas) y oriéntalos hacia la fuente». Lunarc calcula cada posición, comprueba que todos caben y genera un plano. El [servidor de escenas](docs/escenas.md#dar-acceso-a-un-agente-de-ia) permite guardar revisiones locales con `--copies`. También puede [trabajar en una ventana de Studio](docs/escenas.md#trabajar-en-una-ventana-de-studio) en modo experimental. Por defecto solo permite consultas y propuestas. Para revisar el movimiento en 3D y decidir cada cambio desde Studio, usa el [complemento de colocación](docs/escenas.md#revisar-una-propuesta-dentro-de-studio).

**Interfaz en varias pantallas.** Genera un [comparador sin conexión](docs/interfaz.md) con `lunarc ui check --example -o Ejemplo`. El ejemplo trae dos avisos y devuelve 1. Para medir el contador del tutorial desde el cliente de Play, empieza por `lunarc ui probe Mision/Progreso`.

**Animaciones de Blender.** [Prueba un clip con un martín pescador](docs/animaciones.md). Crea `lunarc model new Ave.blend --template bird`, lista las acciones con `lunarc model motion Ave.blend --list` y verifica `lunarc model motion Ave.blend --action Aleteo --loop --in-place -o Aleteo.glb`. Puedes consultar un hueso con tu agente antes de importar el resultado en Studio.

**Blancos quemados y reflejos.** Si al salir al sol desaparecen las juntas de la pared, [prueba un cambio de luz a la vez](docs/iluminacion.md). Genera un patio sin scripts con `lunarc lighting kit -o TallerLuz` o consulta `lunarc skills show lunarc-lighting`. La IA puede revisar las mediciones sin recibir tus capturas. Si una malla parece de plástico, [mide la rugosidad y el metal](docs/iluminacion.md#revisar-el-glb-antes-de-entrar-a-studio) con `lunarc lighting pbr Mapa.glb --focus P1`.

**Rendimiento en Play.** [Compara el mismo recorrido](docs/rendimiento.md) antes y después de añadir modelos. Prueba `lunarc profile diff --example -o Datos` y abre `Datos/Comparar.html`. Comparte solo el resumen con tu agente mediante `--profile Datos`.

**Open Cloud.** Configura un [entorno de publicación](docs/open-cloud.md) y revisa el paquete con `lunarc publish --env staging --json`. La revisión es local y funciona sin clave. Puedes guardar una versión sin publicarla o publicar en el lugar elegido tras confirmar la huella del plan.

**Recursos del juego.** Con [`lunarc assets`](docs/open-cloud.md#sincronizar-recursos) revisa qué imágenes, audio y modelos faltan. Tras confirmar el plan genera un módulo tipado para Luau o TypeScript. Dos archivos idénticos comparten ID y puedes recuperar operaciones pendientes sin volver a enviarlos.

**Revisar el lugar.** [`lunarc inspect dist/main.rbxlx`](docs/lunarc.md#revisar-los-lugares-antes-de-abrir-studio) muestra los scripts empaquetados y su tamaño. Añade `--diff anterior.rbxlx --html > cambios.html` para investigar diferencias y copias en un [informe visual sin conexión](docs/lunarc.md#informe-visual-sin-conexión).

**Volver de Studio.** Guarda una copia con otro nombre y ejecuta [`lunarc syncback --input copia.rbxl`](docs/lunarc.md#revisar-cambios-guardados-en-studio) para revisar los cambios propuestos sin aplicarlos. Si conservas el lugar que abriste, añade `--base original.rbxlx` para [detectar conflictos con tus fuentes de Luau](docs/lunarc.md#comparar-los-scripts-con-el-original-y-con-linux). Puedes exportar un parche de Git con `--patch`.

**Depurar.** Prueba [`lunarc trace 'ServerScriptService.Main.main:5'`](docs/lunarc.md#ir-de-output-a-la-línea-original) para localizar una línea de Output en tus fuentes. También puedes pasar una traza completa con `lunarc trace < salida.txt`.

**Output en directo.** Con [`lunarc logs --follow`](docs/lunarc.md#seguir-output-en-directo) verás avisos, errores y líneas de código de Studio en tu terminal. Usa `--messages` para leer los mensajes en privado. Para un agente, empieza por `lunarc logs --level error --json | lunarc context --from -`.

**Agentes de IA.** Con [`lunarc agent`](docs/agentes.md) un agente puede consultar el proyecto, revisar recursos y planes de publicación y pedir una sola guía sin acceso a la terminal. Usa `lunarc new Isla --language luau --with-agent --client codex --yes` para configurarlo. Si eliges un registro o una entrega de Blender, también puede pedir solo las nuevas trazas o una pieza del mapa.

**Skills opcionales.** Busca entre [22 guías para desarrollar y probar juegos](docs/skills.md) con `lunarc skills search "diseño de niveles"`. Usa `lunarc new Isla --skills-pack design` para crear un juego con seis guías de diseño. Para un proyecto existente, prueba `lunarc skills install --only lunarc-studio`. Puedes elegir Codex, Claude Code, VS Code o Cursor.

**Ahorrar contexto.** `lunarc context` muestra las rutas de un juego sin ejecutar sus scripts. Para [resumir un informe](docs/contexto.md) usa `lunarc context --from informe.json`. Puedes instalar solo las guías de lectura, revisión y depuración con `lunarc skills install --pack lean`.

**Carpetas de Studio.** Si MCP muestra `upload_directories: []`, [revisa el modelo y los permisos](docs/studio.md#revisar-y-subir-un-modelo-desde-linux) con `lunarc mcp upload Faro.fbx --check`. Puedes comprobarlo sin subir el archivo.

## Modelar en Linux

Para comprobar el importador sin instalar Blender, abre [docs/calibracion.html](docs/calibracion.html) en tu navegador desde el clon. Guarda el [GLB de referencia](docs/assets/calibracion.glb), impórtalo en una copia de tu lugar y anota los resultados de las seis comprobaciones.

¿Cambian las texturas o la forma al importar? Genera un [patrón de calibración](docs/fidelidad.md#calibrar-el-importador) con `lunarc model new Patron.blend --template calibration` y `lunarc model map Patron.blend --compare -o Control`. Comprueba la escala, las UV y el relieve en una copia de Studio con `Control/Mapa.glb`.

Con [Blender 4 o posterior](docs/modelado.md), prueba un faro, un puente o una caja. Puedes revisar las mallas y comprobar que el archivo exportado conserva la geometría. Para abrir el [visor 3D portátil](docs/modelado.md#visor-3d-portátil) basta con un navegador con WebGL 2.

```bash
lunarc model new Faro.blend
lunarc model check Faro.blend
lunarc model export Faro.blend -o Faro.glb
lunarc model view Faro.glb -o Taller.html
```

### Pasar un mapa de Blender a Studio

Si el archivo abre en el interior y necesitas la calle, usa `lunarc model map Mundo.blend --list-scenes`. Para [extraer una pose fija](docs/mapas.md#elegir-una-escena-y-un-fotograma), añade `--scene Exterior --frame 34 --static-snapshot` al plan y a la exportación.

[Prepara una escena por zonas](docs/mapas.md), recorre una maqueta local de Roblox y comprueba las posiciones antes de publicar. Para empezar con tu propio archivo, omite el primer comando y sustituye `Costa.blend`.

```bash
lunarc model new Costa.blend --template island
lunarc model map Costa.blend --dry-run
lunarc model map Costa.blend -o Entrega
```

Abre `Entrega/Vista.html` y sigue `Entrega/IMPORTAR.md`. Para [diagnosticar cambios de forma o de textura](docs/fidelidad.md) añade `--compare` al último comando y abre `Entrega/Comparar.html`. Pulsa **Ampliar el detalle** para ubicar el mayor cambio. Con `--compare-mesh "07 Puerta"` puedes aislar una pieza de Costa en las tres vistas. Usa [`--compare-each "07 Puerta" "12 Banderín"`](docs/fidelidad.md#comparar-varias-piezas) para revisar ambas en la misma entrega. En el visor puedes [alinear una captura de Studio](docs/fidelidad.md#comparar-una-captura-de-studio) con Blender o el GLB. También puedes [fijar límites de diferencia](docs/fidelidad.md#comprobar-límites-de-diferencia) sin renderizar de nuevo.

Para probar un mapa con madera, estuco y agua procedurales, añade `--textured` al crear Costa y `--bake 1024` a los dos comandos `model map`. En el visor, **Albedo** muestra el color sin luces y **Materiales** permite guardar las imágenes por canal. Después de importar en Studio, guarda una copia y ejecuta `lunarc model verify Entrega --input Copia.rbxlx --check-textures` para localizar asignaciones que falten.

En un proyecto de Lunarc puedes añadir solo la [skill para llevar mapas a Studio](crates/lunarc/templates/skills/lunarc-blender-map/SKILL.md) con `lunarc skills install --only lunarc-blender-map`. Añade `--update` para renovar una copia anterior intacta.

## Usar un proyecto existente

Mantén `rbxtsc` disponible mientras validas tu juego en Studio. Desde el repositorio ejecuta lo siguiente.

```bash
./lunarc setup
proyecto=/ruta/a/una/copia-del-proyecto
./lunarc init "$proyecto" --dry-run
./lunarc init "$proyecto"
./lunarc list "$proyecto"
./lunarc dev "$proyecto"
```

`init` crea `lunarc.toml` una sola vez. Puedes reutilizar los proyectos de Rojo existentes o definir las rutas de todos los mapas en [un solo TOML](lunarc.example.toml). `dev` comparte un compilador entre los servidores de Rojo. `./lunarc build "$proyecto"` genera todos los lugares y `./lunarc build "$proyecto" isla` genera solo el mapa llamado `isla`.

Usa `lunarc doctor` para encontrar dependencias ausentes, mapas mal configurados o puertos ocupados. La [guía de Lunarc](docs/lunarc.md) explica cómo usar Distrobox, configurar los mapas, conectar Windows por SSH y comparar el rendimiento. Consulta el [historial de cambios de Lunarc](CHANGELOG.md) y la [política de versiones](docs/versions.md).

## Ideas para probar

El [laboratorio de ideas](docs/ideas.md) reúne experimentos y pruebas de aceptación. Si creaste la misión de saltos, prueba [`lunarc test --filter replay --seed 921`](docs/lunarc.md#reproducir-una-ronda-con-retrasos). Podrás reproducir una medalla duplicada en una ronda con mensajes que llegan tarde.

## Proyecto original

La información que sigue corresponde a Sloptor y a sus propias mediciones.

<h2 align="center">sloptor</h2>

<p align="center"><em>TypeScript to Luau, at native speed.</em></p>

<p align="center">
  <a href="https://github.com/howmanyslop/sloptor/releases/latest"><img src="https://img.shields.io/github/v/release/howmanyslop/sloptor" alt="latest release"></a>
  <a href="https://github.com/howmanyslop/sloptor/actions/workflows/ci.yaml"><img src="https://github.com/howmanyslop/sloptor/actions/workflows/ci.yaml/badge.svg" alt="ci"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT license"></a>
</p>

sloptor is a native TypeScript-to-Luau compiler for Roblox, written in Rust. It's a faster replacement for `rbxtsc`, the [roblox-ts](https://roblox-ts.com) compiler, with [Flamework](https://flamework.fireboltofdeath.dev) built in. It ports roblox-ts onto [tsrs](https://github.com/oxc-project/tsrs), a Rust port of [typescript-go](https://github.com/microsoft/typescript-go), with upstream-parity output and verified fork behavior.

sloptor started as a fork of [Coyenn/rotor](https://github.com/Coyenn/rotor), the Go rewrite of roblox-ts, and was called rotor until the rename. That's why the npm package and config file still say `rotor`.

📖 **[Documentation](https://docs.howmanysmall.com/sloptor/)** · 🤝 [Contributing](CONTRIBUTING.md) · 🗺️ [Roadmap](https://docs.howmanysmall.com/sloptor/roadmap/) · 📝 [Changelog](docs/sloptor-changelog.md)

## Install

```sh
mise use -g github:howmanyslop/sloptor@2.8.3   # or rokit, aftman, foreman
pnpm add -D @rotor-rbx/rotor                    # or npm, bun, yarn
```

Release archives, source builds, and every other option: [Install](https://docs.howmanysmall.com/sloptor/guide/install/).

## What it does

```sh
sloptor check ./my-game -w     # native TypeScript checking in watch mode
sloptor build ./my-game -w     # compile to Luau with incremental rebuilds
```

- **Compile and check**: compile TypeScript and TSX to Luau using your existing `tsconfig.json`, `@rbxts/*` packages, and supported transformer plugins. [Migrate from rbxtsc](https://docs.howmanysmall.com/sloptor/guide/migrate/).
- **Incremental builds**: watch source files, rebuild affected outputs, and build project references in dependency order.
- **Compiler outputs**: emit Luau, TypeScript declarations, and source maps. Integrate builds through the typed JavaScript `createBuildSession()` API.
- **Compiler extensions**: native Flamework and JECS transforms, plus compile-time [macros](https://docs.howmanysmall.com/sloptor/macros/) such as `$env`, `$file`, and `$keys`.

The public commands are `build`, `check`, `diagnostics`, `lsp`, `clean`, `schema`, `completion`, and `version`. Every command and flag: [Commands](https://docs.howmanysmall.com/sloptor/commands/).

## Benchmarks

A cold build of the 401-file benchmark project takes **72 ms** with sloptor and 1,519 ms with `rbxtsc`.

How much faster sloptor is than each roblox-ts compiler, as the geometric mean of median wall time over seven projects (1 to 401 files, 40 runs each):

| Scenario | vs `rbxtsc` | vs [rbxtsgo](https://github.com/plasma-node/rbxtsgo) | vs [rbxtsc-rs](https://github.com/michaelmitchell-bit/rbxtsc-rs) |
|----------|------------:|------------:|------------:|
| Cold build | **23.8×** | **1.64×** | **1.17×** |
| No-op rebuild | **24.3×** | **1.40×** | **1.97×** |

sloptor was the fastest tool on every project in both scenarios, and it used the least peak memory on every project. rbxtsc-rs failed every run of the `async` project, so its means cover six projects. Measured with sloptor 3.0.0-beta.6, rbxtsgo 0.1.1, rbxtsc-rs `3f53d66`, and rbxtsc 3.0.0 on an Apple M4 Pro with `--checkers 4`.

The `rbxtsc` gap is structural: sloptor runs Microsoft's native, parallel TypeScript compiler instead of the single-threaded JS one. Tune it with `--checkers` and `--builders` ([Building](https://docs.howmanysmall.com/sloptor/guide/building/)).

The [benchmarks page](https://docs.howmanysmall.com/sloptor/benchmarks/) has the per-project tables with CPU, memory, and instruction counts. [Why sloptor](https://docs.howmanysmall.com/sloptor/guide/why/) covers the feature differences, plus the cases where rbxtsgo is the better pick.

## Contributors

<a href="https://github.com/uproot"><img src="https://github.com/uproot.png" width="56" height="56" alt="uproot"></a>
<a href="https://github.com/Coyenn"><img src="https://github.com/Coyenn.png" width="56" height="56" alt="Coyenn"></a>

Contributions welcome — see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE). sloptor stands on [roblox-ts](https://github.com/roblox-ts/roblox-ts) (MIT) and [typescript-go](https://github.com/microsoft/typescript-go) (Apache-2.0) — see [credits](https://docs.howmanysmall.com/sloptor/architecture/#credits-and-licenses).
