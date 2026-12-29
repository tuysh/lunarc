# Lunarc en Linux

Lunarc es el nombre provisional del fork de Sloptor. El comando `./lunarc` coordina el compilador de TypeScript a Luau y Rojo desde Linux. El archivo `lunarc.toml` reúne las opciones del proyecto y las de cada mapa.

## Preparar el entorno

Si vas a usar Luau y quieres empezar sin compilar el repositorio, sigue los pasos de la [edición portátil para Linux](portatil.md). Para usar TypeScript o compilar Lunarc, sigue con la instalación desde las fuentes.

Para compilar desde el repositorio necesitas Bash, Rust 1.100, Cargo, un compilador de C (`cc`), curl, unzip y las utilidades GNU. Elige qué instalar antes de comprobar los requisitos.

- **Solo Luau.** Usa `./lunarc setup --check --luau-only`. El gestor se compila sin Sloptor.
- **Luau y TypeScript.** La compilación de Sloptor necesita además CMake 3.18 o posterior y Make. Si usas Ninja, define `export CMAKE_GENERATOR=Ninja` antes de comprobar e instalar. Puedes indicar una ruta absoluta al ejecutable con `export CMAKE="/ruta/a/cmake"`. Instala también Node.js y npm para las dependencias de los juegos.

Desde la raíz del repositorio, elige una de estas opciones.

```bash
./lunarc setup --check            # Revisa la instalación completa sin compilar
./lunarc setup --check --luau-only # Revisa solo los requisitos de Luau
./lunarc setup                    # Rust instalado en el equipo
./lunarc setup --luau-only --link # Instala el gestor y las herramientas de Luau sin Sloptor
./lunarc setup --distrobox rust   # Rust dentro de un contenedor existente
./lunarc setup --link             # Crea ~/.local/bin/lunarc sin reemplazar otro lanzador
```

Con `--distrobox`, la compilación con Cargo se ejecuta en el contenedor. `--check` revisa el equipo local sin abrirlo. Comprueba dentro del contenedor los requisitos de compilación de la edición que quieras instalar. La carpeta del repositorio debe estar disponible en la misma ruta. El perfil `fastrel` compila con optimizaciones y sin LTO. El instalador utiliza tres trabajos de Cargo por defecto. Puedes cambiarlo con `CARGO_BUILD_JOBS`.

Puedes combinar `--link` y `--distrobox`. Con `~/.local/bin` en tu `PATH`, ejecuta `lunarc --version` desde cualquier carpeta. La versión de Lunarc sigue [SemVer 2.0.0](https://semver.org/lang/es/) desde `v0.1.0` y es independiente de la versión del compilador Sloptor.

En Linux x86_64 o aarch64, el instalador descarga Rojo 7.8.1, Lune 0.11.2 y [Luau Language Server 1.71.0](https://github.com/JohnnyMorganz/luau-lsp/releases/tag/1.71.0) desde sus repositorios oficiales, verifica sus sumas SHA-256 y deja las herramientas en `target/lunarc/bin`. También verifica las [definiciones de Roblox para juegos](https://github.com/JohnnyMorganz/luau-lsp/blob/af698a2473a0c79217164dc9608a607538aa0d62/scripts/globalTypes.None.d.luau). Cargo genera el gestor de proyectos `target/fastrel/lunarc` y, en una instalación completa, el compilador `target/fastrel/sloptor`. Si borras `target/`, repite el comando. Para probar otro compilador, usa `LUNARC_BIN=/ruta/al/sloptor`.

En una instalación ligera sin Sloptor, `new` propone Luau. `init` propone Luau si no encuentra `tsconfig.json`. Puedes indicar `--language` explícitamente. Para añadir TypeScript después, ejecuta `./lunarc setup` sin `--luau-only`. Los proyectos existentes conservan su lenguaje y un modo ligero posterior mantiene cualquier instalación previa de Sloptor. Con `--distrobox`, `--check` revisa los requisitos del equipo anfitrión. Comprueba Rust, Cargo y el enlazador dentro del contenedor.

El instalador también deja el plugin de Rojo en `target/lunarc/Rojo.rbxm`. Sigue la [guía del plugin para Studio](studio.md#preparar-el-plugin-de-rojo) para revisar su destino y realizar la copia.

### Verificar las descargas o instalar sin conexión

`./lunarc setup --verify` comprueba los archivos de Rojo, Lune, Luau Language Server, el plugin de Rojo y los tipos de Roblox. Coteja cada SHA-256 con el valor fijado en el repositorio. No ejecuta las descargas, no necesita Cargo y no escribe archivos. La comprobación abarca esas cinco descargas. Cargo compila Lunarc y Sloptor localmente.

Si una descarga se corrompe, `./lunarc setup` vuelve a obtenerla y verifica el archivo comprimido y el ejecutable antes de instalarlo. Repite las opciones originales de tu instalación. Por ejemplo, para preparar solo Luau usa `./lunarc setup --luau-only`.

Para trabajar sin red en un segundo clon, conserva las dependencias de Cargo en caché y reutiliza la carpeta `target/lunarc` de un clon de confianza con las mismas versiones y arquitectura. Las rutas relativas de `--tools-from` parten de tu terminal. Puedes copiar esa carpeta a una memoria USB.

```bash
herramientas="/ruta/al/primer clon/target/lunarc"
./lunarc setup --verify --tools-from "$herramientas"
./lunarc setup --offline --luau-only --tools-from "$herramientas" --link
./lunarc setup --verify
```

Si ya tienes las cinco descargas en este clon, basta con `./lunarc setup --offline --luau-only`. Omite `--luau-only` para compilar también Sloptor. Con `--offline`, Lunarc evita las descargas y pasa `--offline` a Cargo. Si falta la cadena de Rust o alguna dependencia, completa una instalación con conexión en ese entorno antes de viajar. Para Distrobox, prepara también el contenedor y su caché con antelación.

Con `--tools-from` sin `--offline`, las cinco descargas se leen de la carpeta indicada y Cargo puede acceder a la red. `--check` revisa los requisitos y, si eliges un origen local, las cinco descargas. Para confirmar que la caché de Cargo está completa, prueba la instalación con `--offline`. La instalación de paquetes npm de un juego TypeScript se gestiona por separado.

### Ensayar sin una cuenta

Después de instalar Lunarc, prueba el flujo completo de Luau en Linux desde cualquier carpeta. Funciona también con la instalación ligera y sin acceso a internet.

```bash
lunarc rehearse
lunarc rehearse --json > ensayo.json
```

El ensayo crea un perfil temporal, comprueba las cinco descargas y genera dos mapas. Ejecuta `verify` y arranca dos servidores reales de Rojo en puertos consecutivos libres de `127.0.0.1`. Guarda un error de sintaxis en un módulo compartido y consulta en ambos servidores qué código reciben los clientes. Después corrige el módulo y comprueba que llega la nueva versión.

El servidor MCP y el túnel SSH son simulados. El ensayo comprueba la negociación, la lista de herramientas y los reenvíos solicitados. Al simular un corte, confirma que se liberan ambos puertos y borra el proyecto temporal. Conserva intactos tu juego y las preferencias de tu cuenta. Para validar una conexión real sigue la [guía de Studio](studio.md).

Usa Ctrl+C para interrumpir el ensayo. Si el sistema impide ejecutar programas en la carpeta temporal, elige una carpeta privada con permisos de ejecución mediante `TMPDIR`. Si falla la etapa de herramientas, ejecuta `lunarc setup --verify` y revisa las descargas antes de volver a intentarlo.

El JSON contiene `ok`, `code`, `version`, `durationMs`, `simulated` y una lista `steps` con `id`, `ok` y `durationMs` por etapa. Omite rutas, puertos y mensajes locales. Busca el primer paso fallido entre `isolate`, `tools`, `project`, `verify`, `mcp`, `rojo`, `hold`, `recover`, `disconnect` y `cleanup`. El código de salida es 0 al completar el ensayo, 1 si falla una etapa y 130 al interrumpirlo.

### Ayuda y autocompletado

Con el lanzador `lunarc` en el `PATH` puedes consultar la ayuda sin abrir un proyecto.

```bash
lunarc help build
lunarc help mcp setup
lunarc dev --help
```

Para activar el autocompletado en la sesión actual, elige la línea de tu terminal.

| Terminal | Comando |
| --- | --- |
| Bash | `source <(lunarc completion bash)` |
| Zsh con `compinit` activo | `source <(lunarc completion zsh)` |
| Fish | `lunarc completion fish \| source` |

Para conservarlo usa `lunarc completion bash --install`, sustituyendo `bash` por el nombre de tu terminal. El comando indica el destino y, si hace falta, qué añadir a tu perfil. Los perfiles quedan intactos. La instalación de Bash necesita `bash-completion` activo para la carga automática. También hay scripts para Elvish, Nushell y PowerShell.

Prueba Tab después de `lunarc new --mcp ` o `lunarc dev --launcher `. Dentro de un proyecto también se sugieren los mapas para `dev`, `serve`, `build` y las opciones `--place`. En `build` se omiten los ya elegidos. Las sugerencias leen los nombres de `lunarc.toml` sin iniciar servidores, compilar ni ejecutar el código del juego.

## Crear un juego

Ejecuta `lunarc new` en la carpeta que guardará tus proyectos. El asistente pide el nombre, sugiere una carpeta y ofrece tres plantillas. Puedes crear un juego de un lugar, separar el lobby del juego o probar una misión de saltos. Después podrás elegir entre TypeScript y Luau.

Para TypeScript, instala Node.js y npm. Puedes instalar las dependencias del proyecto en el asistente o hacerlo después con `npm install --ignore-scripts`. Para repetir el proceso desde un script, especifica las opciones.

```bash
lunarc new islas --name "Islas del Sur" --template multiplace --install --yes
cd islas
lunarc list
lunarc check
lunarc dev --build
```

Abre `dist/lobby.rbxlx` o `dist/game.rbxlx` en Studio. Conecta el plugin de Rojo al puerto indicado por `lunarc list` y pulsa Play. Aparecerá una plataforma y verás el saludo del servidor y el del cliente en Output. Cambia `src/shared/config.ts` y comprueba el resultado en ambos lugares. Para concentrarte en uno, usa `lunarc dev lobby`.

La plantilla predeterminada `game` crea el mapa `main` en `dist/main.rbxlx`. `--port` selecciona el primer puerto y `--profile` ajusta el compilador. El asistente admite `--interactive` con entrada redirigida. Con `--yes` o sin terminal, Lunarc solo instala paquetes si indicas `--install`. Para crear los archivos sin acceso a la red usa `--no-install`. La carpeta de destino debe estar vacía, salvo por un posible `.git`.

Para consultar el proyecto desde un cliente MCP sin conceder acceso a la terminal, activa el [servidor local de Lunarc](agentes.md). Por ejemplo, `lunarc new Archipielago --language luau --with-agent --client claude --yes` prepara un proyecto para Claude Code. También admite Codex, VS Code y Cursor.

### Elegir guías para el asistente

Las [skills](skills.md) son opcionales y funcionan con o sin MCP. Prueba `lunarc skills search "primer minuto"` o `lunarc skills list --pack quality` para descubrir guías. En el asistente puedes pulsar Intro para omitirlas, responder «sí» para añadir las tres básicas o escribir el nombre de un grupo.

```bash
lunarc new bahia --language luau --skills-pack design --yes
cd bahia
lunarc skills install --pack systems --dry-run
lunarc skills install --only lunarc-network
lunarc context
```

Para [reducir el contexto](contexto.md) de una sesión, consulta primero el mapa con `lunarc context --place main`. También puedes resumir un informe existente con `lunarc context --from pruebas.json` sin ejecutar el proyecto.

### Revisar el proyecto antes de crearlo

`lunarc new --dry-run` muestra el asistente y permite probar una configuración sin instalar dependencias, crear el proyecto ni cambiar las preferencias de Studio. Puedes probarlo con opciones explícitas.

```bash
lunarc new islas --template multiplace --language luau --editor vscode \
  --mcp remote --host estudio --client codex --yes --dry-run
```

Verás las rutas relativas de los archivos, incluido el del cliente MCP. En la salida estándar se imprime exactamente el contenido previsto de `lunarc.toml` con los mapas, rutas y puertos. Para guardar solo el manifiesto, añade `> vista.toml` y elige un archivo nuevo fuera de la carpeta del juego. Las preguntas y los avisos se muestran por la salida de error. El destino SSH queda fuera de la propuesta.

Para crear el proyecto repite el comando sin `--dry-run`. La vista previa de TypeScript con `--install` muestra el paso de npm. Los archivos que produce npm dependen de la instalación y quedan fuera de la lista.

### Tu primera misión

Con la plantilla `tutorial` puedes modificar y probar un circuito de tres islas. Para empezar sin instalar paquetes de npm, elige Luau.

```bash
lunarc new saltos --template tutorial --language luau --yes
cd saltos
lunarc test
lunarc dev --build
```

Abre `dist/main.rbxlx`, conecta el plugin de Rojo al puerto de `main` y pulsa Play. Salta desde la isla de inicio al puente naranja y a la meta violeta. El contador muestra el progreso de cada jugador. Para repetir el recorrido, vuelve al inicio.

Detén Play y cambia `gap` en `src/shared/config.luau` de 4 a 6. Ejecuta `lunarc test` en otra terminal y comprueba los saltos en Play. Con 12, la prueba de distancias debe fallar. El intervalo de 1 a 8 studs es una decisión del ejercicio. La física de Roblox y la dificultad se comprueban en Studio.

Para el mismo ejercicio en TypeScript, usa `lunarc new saltos-ts --template tutorial --language typescript --install --yes`. Modifica `src/shared/config.ts` y, si tienes `dev` activo, espera a la recompilación y ejecuta `lunarc test --no-compile`.

Para la segunda misión, [reproduce una ronda con retrasos](#reproducir-una-ronda-con-retrasos). Tendrás que localizar el mensaje que duplicó una medalla antes de que Río llegara a la meta.

## Programar en Luau

Con las herramientas de `lunarc setup` instaladas, puedes crear, revisar y empaquetar un juego de Luau sin acceso a la red ni dependencias de Node.js.

```bash
lunarc new islas --name "Islas del Sur" --language luau --template multiplace --yes
cd islas
lunarc doctor
lunarc check
lunarc dev lobby --build
```

Abre `dist/lobby.rbxlx` en Studio y conecta Rojo. Al modificar `src/shared/config.luau`, ambos lugares usan el mismo módulo. Con `language = "luau"`, las rutas de cada tabla `paths` parten de `project.source`, que vale `src` por defecto. Rojo lee los archivos directamente. Omite `project.tsconfig`, `project.output` y la tabla `[compiler]`.

- `check` y `compile` usan el compilador de Lune para revisar la sintaxis de `.lua` y `.luau` sin ejecutarlos. Se omiten declaraciones `.d.luau`, enlaces simbólicos y carpetas de herramientas. Para comprobar tipos de Roblox, usa `lunarc analyze`.
- `check --watch` y `watch` revisan cambios al guardar. Con `--json` emiten eventos `buildStart`, `buildEnd` y `watching`, uno por línea. Un diagnóstico incluye archivo, línea y mensaje. La columna se indica como 1 porque Lune solo informa de la línea. Si cambias de rama y `project.source` desaparece, verás `MissingSource`. El análisis se reanuda al recuperar la carpeta.
- `build` comprueba la sintaxis antes de empaquetar. `dev` mantiene Rojo y el diagnóstico en vivo. De forma predeterminada Rojo sincroniza incluso los cambios con errores. Con [`--safe-sync`](#mantener-la-última-revisión-válida) puedes retener los borradores con errores. `serve` abre solo Rojo.
- Para importar Luau existente, usa `lunarc init --language luau`. Se conservan todos los proyectos de Rojo de la raíz, incluido `default.project.json`. Si tienes un proyecto de Rojo sin carpeta `src`, la comprobación parte de `.`. Ajusta `project.source` para limitar su alcance.
- Sin proyectos de Rojo, `init` reconoce `src/server`, `src/client` y `src/shared`. Si faltan los tres, monta `src` en `ServerStorage.Source`. Revisa las rutas antes de sincronizar para mantener privado el código del servidor.

## Trabajar en una sola terminal

Desde un proyecto con varios lugares, puedes elegir uno para la sesión. El ejemplo abre Rojo y mantiene actualizado el árbol de instancias del editor.

```bash
lunarc dev lobby --build --sourcemap
lunarc dev lobby --auto-port
lunarc dev lobby 45001 --tunnel --host estudio
```

Ejecuta una de las líneas y detén la sesión con Ctrl+C. Sin alias, `dev` abre todos los lugares.

- `--build` comprueba y empaqueta cada lugar seleccionado antes de arrancar los servidores. Muestra la ruta absoluta del archivo que debes abrir en Studio. El lugar en disco es una instantánea inicial. Para actualizarlo, repite el empaquetado al terminar la sesión.
- `--open` incluye el empaquetado y [abre un lugar en Studio local](studio.md#abrir-un-lugar-local). Por ejemplo, `lunarc dev lobby --open --launcher tuxblox`.
- `--sourcemap` actualiza `.lunarc/sourcemap.json` al cambiar el árbol. Selecciona un único lugar para el editor.
- `--auto-port` elige puertos temporales solo para los que ya estén ocupados en Linux. Usa los puertos que muestra la sesión. `lunarc list` y `doctor --live` siguen consultando el TOML original. Puedes trabajar así en dos copias del juego.
- `--tunnel` espera a que cada mapa de Rojo responda antes de iniciar SSH. Si se interrumpe el túnel, también se detienen el compilador y los servidores. Consulta la [guía de Studio remoto](studio.md#studio-en-otro-equipo).

`serve` admite las mismas opciones salvo `--build`, `--open`, `--launcher`, `--safe-sync`, `--with-types` y `--with-tests`. Utiliza los archivos existentes sin arrancar el compilador.

### Mantener la última revisión válida

Si prefieres terminar una función antes de que Rojo reciba el cambio, inicia un proyecto de Luau con sincronización protegida.

```bash
lunarc new islas --language luau --template tutorial --yes
cd islas
lunarc dev main --safe-sync --build --sourcemap
```

Para probarla, escribe `if then` al principio de `src/shared/config.luau` y guarda. Lunarc indica el archivo y la línea, y Rojo sigue sirviendo la revisión anterior. Corrige la sintaxis y vuelve a guardar. Verás el número de la nueva revisión en la terminal. La sesión conserva el puerto y la conexión con el plugin.

En cada revisión, Lunarc copia la carpeta de fuentes, comprueba la sintaxis y empaqueta temporalmente los mapas seleccionados. Revisa los scripts del lugar y las [reglas de cada mapa](#reglas-para-el-lugar-empaquetado). Solo actualiza los proyectos servidos si pasan todos. Si falla la revisión inicial, detiene el arranque antes de abrir los puertos. Cuando llega otra edición durante la comprobación, vuelve a revisar los archivos. `--sourcemap` sigue la revisión válida y apunta a tus archivos originales.

- Selecciona Luau con una subcarpeta de fuentes, por ejemplo `src`, y declara las rutas en `[rojo.MAPA.paths]`. Guarda los lugares de `--build` fuera de la carpeta de fuentes. Los archivos de `dist/` solo se escriben al arrancar con `--build` o `--open`.
- Se excluyen las carpetas de herramientas como `.git`, `.lunarc` y `node_modules`. Los enlaces simbólicos, archivos especiales y proyectos de Rojo anidados impiden validar una revisión. Para TypeScript o proyectos `.project.json` usa `lunarc dev`.
- La copia y el empaquetado añaden trabajo al guardar. Lunarc mantiene temporalmente hasta dos revisiones y la candidata en una carpeta privada. Ctrl+C elimina las copias. Usa `TMPDIR` fuera de las fuentes y con espacio para los lugares temporales.
- Para llevar cambios de Studio a las fuentes, guarda una copia del lugar y revisa [`syncback`](#revisar-cambios-guardados-en-studio). Los cambios que hagas en las copias temporales se perderán al cerrar la sesión.
- La sincronización protegida básica omite el análisis de tipos y la ejecución de pruebas. Puedes activarlos por separado. Usa `lunarc verify` para revisar el proyecto completo y comprueba el funcionamiento en Play.

### Comprobar tipos y pruebas al guardar

Con las plantillas de Luau puedes elegir qué debe pasar antes de enviar cada revisión. Detén la sesión anterior con Ctrl+C y elige una de estas opciones.

```bash
# Revisa las referencias y tipos de cada mapa sin ejecutar las pruebas
lunarc dev --safe-sync --with-types

# Ejecuta las pruebas de un proyecto de confianza al guardar
lunarc dev --safe-sync --with-tests

# Combina ambas comprobaciones y genera el lugar inicial y el mapa del editor
lunarc dev main --safe-sync --with-types --with-tests --build --sourcemap
```

En la [primera misión](#tu-primera-misión), prueba la tercera orden. En `src/shared/config.luau`, cambia `gap = 4` por `gap = 12`. Es un número válido, pero `tests/route.test.luau` detecta que la separación supera el límite de la misión. Rojo conserva la última revisión aprobada. Guarda `gap = 6` y comprueba el nuevo número de revisión sin reconectar el plugin.

- `--with-types` usa el mismo analizador que [`lunarc analyze`](#tipos-de-roblox-y-mapas-del-editor). Revisa cada mapa seleccionado con su propio árbol de instancias. Mantiene las rutas relativas de las fuentes y las configuraciones de Luau de la raíz y las carpetas intermedias. Los diagnósticos señalan los archivos originales.
- `--with-tests` requiere una carpeta `tests/` separada de las fuentes con al menos una prueba `.test.luau` o `.test.lua`. Tras validar todos los mapas, ejecuta el conjunto una sola vez por revisión, en orden y hasta el primer fallo. Cada archivo tiene 30 segundos. Modificar solo una prueba o sus datos también inicia una revisión.
- **Ejecuta solo pruebas de confianza.** Lune tiene acceso al sistema y a la red. Las pruebas reciben una copia desechable de `project.source` y `tests/`. Los archivos escritos con rutas relativas en esa copia se descartan. Si necesitas otros archivos del proyecto o servicios compartidos, usa [`lunarc test --watch`](#probar-al-guardar) en otra terminal. Guarda los datos de prueba en `tests/` y los lugares y `TMPDIR` fuera de ambas carpetas.
- En Linux, un guardado posterior cancela las pruebas en curso y valida la edición más reciente. Al arrancar por primera vez, Lunarc espera a que pase la revisión antes de escribir el lugar, iniciar Rojo o abrir Studio y SSH. Si falla, corrige el problema y vuelve a iniciar la sesión. Una vez conectado, basta con guardar la corrección.

## Tipos de Roblox y mapas del editor

`lunarc analyze` usa Luau Language Server y las definiciones de la API de Roblox para comprobar cada lugar de un proyecto Luau. Revisa los scripts montados por Rojo que están dentro de `project.source`. Un módulo compartido se comprueba en el contexto de cada lugar. Para limitar la revisión al lobby, ejecuta `lunarc analyze --place lobby`. La primera línea `--!strict` activa el modo estricto en los scripts de la plantilla. Para cambiar las definiciones usa `LUNARC_LUAU_TYPES=/ruta/absoluta/globalTypes.d.luau`.

El análisis funciona sin red tras instalar las herramientas. El aviso del servidor sobre `didChangeWatchedFiles` se refiere a la vigilancia del editor. La comprobación desde la terminal usa una instantánea del árbol. En TypeScript, sigue comprobando los tipos del código fuente con `lunarc check`.

```bash
lunarc sourcemap --place lobby                 # Imprime el árbol de instancias en JSON
lunarc sourcemap --place lobby --write         # Actualiza .lunarc/sourcemap.json
lunarc sourcemap --place lobby --write --watch # Repite cuando cambia el árbol
```

Si solo hay un lugar, puedes omitir `--place`. Los archivos se expresan desde la raíz del juego. El editor puede leer `.lunarc/sourcemap.json` directamente. Excluye `.lunarc/` de Git al importar un proyecto. En TypeScript, el mapa describe los archivos Luau generados. Añade `--no-compile` si ya tienes el compilador activo en otra terminal. El modo `--watch` de este comando vigila el árbol de Rojo. Mantén `lunarc dev` o `lunarc watch` para recompilar los cambios de TypeScript.

### Configurar Zed o Neovim

Crea un juego con `lunarc new isla --language luau --editor zed` o usa `lunarc editor neovim` desde un juego existente. La [guía de editores](editores.md) explica cómo abrir las tareas, seguir el mapa de Rojo y localizar las líneas de Studio en el código. El asistente también ofrece estas opciones al importar con `init`.

Si el editor muestra definiciones de otro lugar, ejecuta [`lunarc editor status --editor zed --place game`](editores.md#diagnosticar-el-editor). Sustituye el editor y el lugar por los tuyos. Añade `--json` para comprobar los estados en un script.

### Configurar VS Code

Con `lunarc` en el `PATH` del editor, abre la carpeta que contiene `lunarc.toml`. Para incluir la configuración al crear un juego, usa `lunarc new isla --language luau --editor vscode`. En un proyecto existente puedes revisar la propuesta antes de crear los archivos.

```bash
lunarc editor vscode --print       # Imprime JSON sin escribir archivos
lunarc editor vscode               # Crea los archivos que falten en .vscode/
```

En la paleta de VS Code busca **Tareas → Ejecutar tarea** y elige una opción de Lunarc.

- **Desarrollar** empaqueta el lugar elegido, mantiene Rojo y actualiza el mapa del editor. Con **Mapa del editor** puedes generar el mapa una sola vez. Si cambias de lugar, termina la sesión anterior antes de iniciar otra.
- **Sincronización protegida** ejecuta esa sesión con `--safe-sync` en mapas de Luau con rutas en el TOML.
- **Comprobar** y, en Luau, **Analizar tipos de Roblox** envían diagnósticos al panel de problemas. **Localizar archivo activo** muestra sus rutas en Roblox. En TypeScript, primero genera el Luau con una compilación o una sesión de desarrollo.
- **Empaquetar** y **Pruebas** son las tareas predeterminadas de compilación y pruebas. Revisa los scripts de un proyecto importado antes de ejecutar las pruebas. La tarea **Pruebas al guardar** se inicia manualmente y permanece activa. Si usas TypeScript con `dev`, selecciona **Pruebas al guardar con dev activo**.

Puedes compartir `.vscode/tasks.json`, `.vscode/settings.json` y `.vscode/extensions.json`. Las extensiones recomendadas son [Luau Language Server](https://marketplace.visualstudio.com/items?itemName=JohnnyMorganz.luau-lsp) y [Rojo](https://marketplace.visualstudio.com/items?itemName=evaera.vscode-rojo). Las tareas usan `lunarc` y se inician a petición. Si ya tienes archivos personalizados o añades mapas al TOML, integra manualmente los cambios que muestre `--print`. La opción independiente [`--client vscode`](studio.md) crea el archivo local de conexión MCP, que contiene rutas de tu equipo.

### Averiguar dónde aparece un archivo

```bash
lunarc why src/shared/config.luau
lunarc why src/shared/config.ts --no-compile --json
lunarc why --instance ReplicatedStorage/Shared/config --place lobby
```

La primera consulta muestra la ruta y la clase de la instancia en cada lugar que monta el archivo. La segunda busca el Luau que corresponde a un archivo TypeScript. Si usas directorios personalizados, especifica `project.source` y `project.output`. La tercera recorre el camino inverso y muestra los archivos que originan esa instancia. Separa nombres con `/` para conservar los puntos dentro de cada nombre.

Con `--project CARPETA` la ruta del archivo parte de esa carpeta. `--json` devuelve un arreglo `mounts`, con el alias del lugar, la ruta por segmentos, la clase y los archivos. Cuando no hay coincidencias devuelve código 1. La consulta cubre montajes directos de Rojo. Los módulos que importan ese código y las instancias creadas durante la ejecución quedan fuera del árbol.

### Ir de Output a la línea original

Pega una ubicación del panel Output de Studio o pasa una traza completa por la entrada estándar. Si usas VS Code, la tarea **Lunarc · Localizar línea de Studio** pide una línea y muestra las coincidencias en la terminal.

```bash
lunarc trace "Script 'ServerScriptService.Main.main', Line 8"
lunarc trace 'Players.Jugador.PlayerScripts.Main.main:4'
lunarc trace --place lobby --json < salida.txt
```

Lunarc busca los scripts en el árbol actual de Rojo sin volver a compilar. Reconoce líneas de pila y ubicaciones `ruta:línea` o `ruta:línea:columna`. Si un nombre contiene puntos, usa barras para distinguir `ReplicatedStorage/Shared/a.b` de `ReplicatedStorage/Shared/a/b`. Si la ruta es ambigua, verás todas las coincidencias. Usa `--place` para elegir un mapa o `--project` para indicar la carpeta del juego.

En las rutas de jugadores, Lunarc busca `PlayerScripts`, `PlayerGui` y `Backpack` en `StarterPlayer.StarterPlayerScripts`, `StarterGui` y `StarterPack` respectivamente. Son orígenes probables. Si el juego clona, mueve o renombra un script durante Play, comprueba la correspondencia en Studio.

Para TypeScript usa la instalación completa y activa `"sourceMap": true` en `compilerOptions` de `tsconfig.json`. Las plantillas nuevas ya lo incluyen. Ejecuta `lunarc build` antes de reproducir el problema y conserva los archivos `.luau.map` de esa compilación. Estos mapas pueden incluir el código fuente completo. Mantén `out/` fuera de Git. Son distintos del árbol de instancias de `lunarc sourcemap`.

Las líneas y columnas empiezan en 1. Si falta la columna se usa el primer segmento con correspondencia en esa línea. Cuando el mapa V3 contiene una copia de la fuente, Lunarc la compara con el archivo actual. Si cambió, falta el mapa o no hay correspondencia, se conserva la ubicación de Luau y se explica el motivo. La traza de Studio por sí sola no identifica la compilación.

En JSON, `frames` contiene las ubicaciones reconocidas y `matches` los resultados por mapa. `generated` conserva la ubicación de Luau, `source` la ubicación original y `reason` indica el motivo si no se pudo traducir. El informe omite el texto de los errores. El código de salida es 1 si alguna ubicación reconocida no tiene script local y 2 si no se reconoce ninguna ubicación o hay un problema de configuración.

### Seguir Output en directo

Desde tu juego, inicia Play en Studio. En otra terminal sigue el registro local. Para probar sin Studio puedes pasar una traza de ejemplo por la entrada estándar.

```bash
lunarc logs --list
lunarc logs --follow --launcher vinegar --place main
lunarc logs --follow --launcher tuxblox --tail 0 --messages
lunarc logs --file copias/Studio.log --project ../Islas --json
printf '%s\n' '[FLog::Error] Error: ServerScriptService.Main.main:5: ejemplo' | lunarc logs --file -
```

- **Origen.** Elige el [archivo de Studio](https://en.help.roblox.com/hc/en-us/articles/360016022492-How-to-Retrieve-Roblox-Studio-Logs) más reciente por fecha de modificación entre los nombres `*_Studio_*.log`. Busca en `appdata/Roblox/logs` de [Vinegar](https://github.com/vinegarhq/vinegar/blob/617dc5ffedb8e21cad57f64609bca8fcf4e4cf5e/cmd/vinegar/app_wine.go#L75) y `RobloxStudio/logs` de [TuxBlox](https://tuxblox.net/docs/troubleshooting/logs). También puedes especificar `vinegar-flatpak` o `tuxblox-flatpak`. Si hay varias ventanas, identifica la correcta con `--list` y usa `--file`. El nombre del registro no identifica el lugar.
- **Lectura.** Busca las últimas 200 líneas físicas dentro de los 8 MiB finales. Cambia el número con `--tail` hasta 10 000. En una consulta devuelve los últimos 50 eventos que pasan los filtros. `--limit` acepta de 1 a 10 000. Sin `--messages` muestra niveles y ubicaciones, omite los mensajes informativos sin ubicación y deja fuera el texto de consola. Los mensajes pueden contener datos privados. Se recortan a 1 024 caracteres y se omiten líneas de más de 64 KiB.
- **Seguimiento.** `--follow` mantiene la ruta aunque se vacíe o se reemplace el archivo. Espera al final de cada línea. Para cambiar de sesión con otro nombre, vuelve a iniciar el comando. El seguimiento termina con Ctrl+C, al llegar a `--limit` eventos o al agotar `--timeout` segundos. Usa `--tail 0` para empezar solo con líneas nuevas.
- **Filtros.** `--level warning` incluye avisos y errores. Con `--level error` también se conserva la pila de un error si se reconoce el bloque en ese hilo. `--frames-only` exige una ubicación de script. El formato del registro puede cambiar entre versiones. Si te faltan líneas de pila, amplía `--tail` para incluir el inicio del error.
- **Código.** Con proyecto, Lunarc consulta Rojo al encontrar trazas y usa las mismas reglas que [`trace`](#ir-de-output-a-la-línea-original). `--place` limita la búsqueda de rutas, sin filtrar los mensajes por juego. `--no-map` permite leer el archivo sin ejecutar Rojo. En [Zed, Neovim y VS Code](editores.md), **Seguir trazas de Studio** abre un seguimiento por mapa sin mostrar mensajes. Con el registro de otro equipo usa una copia o canaliza las líneas con `--file - --jsonl`. Lunarc no inicia una sesión remota.

Para un agente automatizado, separa una consulta breve del seguimiento durante una reproducción.

```bash
set -o pipefail
lunarc logs --level error --tail 500 --json | lunarc context --from - --max-bytes 600
lunarc logs --follow --tail 0 --frames-only --timeout 20 --limit 8 --jsonl
```

`--json` produce un único informe. `ok` confirma que se pudo leer, incluso si hay errores del juego. `trimmed` indica que hay líneas anteriores fuera de la ventana, `limited` que se omitieron eventos y `oversized` cuenta las líneas demasiado largas. Cada elemento de `events` lleva un nivel. Si hay ubicación, incluye los mismos campos que `trace` y una fila relativa a la ventana leída. `--jsonl` entrega cada evento en su propia línea. En seguimiento o con una tubería y `--jsonl`, `--limit` termina al llegar al número pedido. Un seguimiento sin resultados no demuestra que haya terminado una partida sin errores.

## Comprobar el arranque en Play

Después de `lunarc build`, puedes pedirle a Studio que ejecute una copia con dos observadores. En la misión de saltos usa `lunarc smoke prepare -o Arranque --expect-server Workspace/Meta --expect-client PlayerGui/Mision`. Inicia Play con un jugador en `Arranque/Play.rbxlx` y ejecuta `lunarc smoke check Arranque --wait 75`. La [guía de arranque](arranque.md) explica cómo leer el resultado, repetir una sesión y dar acceso al agente.

## Comparar una interfaz en móvil y escritorio

Ejecuta `lunarc ui probe Mision/Progreso -o Medir.luau` para el contador del tutorial. Usa la consulta en el cliente de Play con dos tamaños de pantalla y guarda las líneas `LunarcUI1` en `Medidas.log`. `lunarc ui check Medidas.log --min-screens 2 -o Pantallas` compara las medidas. La [guía de interfaz](interfaz.md) enseña a identificar texto que no cabe, botones fuera de la zona segura y recortes en una lista. Para probar el visor sin Studio, usa `lunarc ui check --example -o Ejemplo`. Devuelve 1 por dos avisos deliberados.

## Comparar el rendimiento en Play

[Revisa los blancos al sol y los reflejos](iluminacion.md) con `lunarc lighting audit --input dist/main.rbxlx`. Para entrenar al agente en una maqueta usa `lunarc lighting kit -o TallerLuz` y la skill opcional `lunarc-lighting`.

[Compara los fotogramas lentos, la física y la memoria](rendimiento.md) con `lunarc profile probe` y `lunarc profile diff Base.log Nueva.log -o Datos`. Para explorar el informe con dos versiones simuladas usa `lunarc profile diff --example -o Ejemplo`. El agente puede revisar un único `profile.json` con `lunarc agent --profile Datos`.

## Probar módulos sin abrir Studio

Todas las plantillas incluyen `tests/config.test.luau`. Lune ejecuta cada archivo `.test.luau` o `.test.lua` de `tests/` y sus subcarpetas en un proceso separado. Los archivos se ordenan por ruta. Se omiten enlaces simbólicos.

```bash
lunarc test --list             # Ver qué se ejecutaría
lunarc test                    # Ejecutar todas las pruebas
lunarc test --filter config    # Filtrar por texto de la ruta
lunarc test --timeout 10 --json
```

En TypeScript, `test` compila una vez y utiliza el Luau generado. Si ya tienes `dev` activo, usa `lunarc test --no-compile` para probar la última salida. En Luau, importa tus módulos directamente desde `src`. Para empezar, prueba cálculos, reglas y datos que no dependan de servicios en vivo de Roblox.

El tiempo límite predeterminado es de 30 segundos por archivo. Usa `--timeout 0` para desactivarlo. En JSON, `passed` y `failed` resumen la ejecución y `tests` detalla la ruta, el resultado, la duración y hasta 64 KiB de salida por archivo. Las pruebas que agotan el tiempo devuelven el código 124 en el informe. Un fallo de compilación impide ejecutar las pruebas.

En Linux, `test` y `verify` ejecutan cada archivo de prueba en un grupo de procesos propio. Cuando el archivo termina, se agota el tiempo o pulsas Ctrl+C, Lunarc cierra también los auxiliares que siguen dentro de ese grupo. Si necesitas mantener un servicio entre pruebas, arráncalo por separado. Los procesos que se desvinculan deliberadamente del grupo quedan fuera de esta limpieza. Las pruebas mantienen acceso a tus archivos y a la red.

### Probar al guardar

Para ejecutar pruebas automáticamente en un proyecto de confianza, deja abierta una segunda terminal. Usa uno de estos comandos.

```bash
lunarc test --watch
lunarc test --watch --filter replay --seed 921
lunarc test --watch --no-compile    # TypeScript con dev activo
```

Lunarc ejecuta la selección al arrancar y cada vez que cambian las fuentes o los archivos de `tests/`, incluidos los datos de prueba. Si sigues editando durante una ejecución, agrupa los guardados pendientes y vuelve a probar cuando termina. Descubre pruebas nuevas, vuelve a leer `lunarc.toml` al editarlo y sigue esperando cambios incluso si falla una prueba o la compilación. Ctrl+C detiene la sesión.

En TypeScript se compila una vez por ejecución. Si ya tienes `dev` activo, añade `--no-compile` para observar la salida de ese compilador, normalmente `out/`. Un error de tipos puede dejar intacta la salida anterior. Consulta el diagnóstico de `dev` al editar. En Luau, se observa la carpeta de fuentes definida en el proyecto.

Elige carpetas sin enlaces simbólicos. Guarda informes y archivos temporales fuera de las carpetas observadas para evitar repeticiones. Con `--json` cada ejecución emite un objeto en una línea. Si falla la lectura del manifiesto o la selección de pruebas durante la sesión, la línea contiene `ok` con el valor `false`, `error` y `tests` vacío. Usa `--list` por separado para revisar qué se ejecutaría.

### Reproducir una secuencia de prueba

Con `--repeat` se ejecuta la selección una vez por semilla, en procesos nuevos. La primera semilla vale 1 si omites `--seed`. Con TypeScript se compila una sola vez para todas las repeticiones.

```bash
lunarc test --filter route --seed 921 --repeat 20 --fail-fast
lunarc test --filter route --seed 922
```

El primer comando prueba las semillas de 921 a 940 y se detiene en el primer fallo. Si, por ejemplo, falla la semilla 922, el segundo comando repite esa secuencia. En JSON cada entrada indica `seed` e `iteration`. El campo `stoppedEarly` indica si quedaron pruebas sin ejecutar.

La prueba debe usar la variable `LUNARC_SEED`. La plantilla `tutorial` incluye un ejemplo que genera contactos con las plataformas. En tus propias pruebas puedes inicializar la secuencia con estas líneas.

```luau
local process = require("@lune/process")
math.randomseed(tonumber(process.env.LUNARC_SEED) or 1)
```

Para repetir un caso también deben coincidir los datos, la versión de Lune y el orden de las llamadas aleatorias. Si interviene el tiempo, pasa a tu módulo un reloj de prueba.

**Ejecuta pruebas solo en proyectos de confianza.** Un script de Lune puede acceder a los archivos y a la red del equipo. `--list` permite revisar la selección sin ejecutar el proyecto. Reserva las verificaciones del personaje, la física y la replicación para Play en Studio.

### Reproducir una ronda con retrasos

La plantilla `tutorial` incluye una segunda misión local. Se puede jugar a detectar el error sin una cuenta de Roblox. Los dos jugadores son ficticios y las medallas solo existen en el proceso de prueba.

```bash
lunarc new saltos --language luau --template tutorial --yes
cd saltos
lunarc test --filter replay --seed 921
lunarc test --filter replay --seed 921 --repeat 20 --fail-fast
```

El reloj virtual de `tests/support/timeline.luau` ordena las entregas sin esperar tiempo real. Lee los eventos de `tests/traces/ronda.json` y simula conexiones, retrasos y mensajes duplicados. Una copia que llega después de una desconexión se descarta incluso si el jugador ha vuelto a conectarse. La prueba llama a la función de progreso del juego y comprueba que Sol y Río reciben una medalla cada uno.

Prueba a quitar `and previous ~= 2` en `tests/replay.test.luau` y repite la primera semilla. Con los datos originales debes detectar la medalla duplicada de Sol en la copia 2 del evento 8 a los 106 ms. Restaura la condición y repite las 20 semillas. Para practicar en TypeScript, usa la misma plantilla con `--language typescript --install`.

Para probar otras reglas, copia el módulo del reloj a tu carpeta de pruebas y adapta la función que recibe los mensajes. Los datos del ejemplo tienen `version` 1 y una lista `events` de 1 a 2000 entradas en orden de tiempo. En cada evento indica `atMs`, `player` y `op` (`connect`, `send` o `disconnect`). Para un envío usa `data` con tu mensaje. Puedes ajustar tres parámetros.

| Campo | Efecto |
| --- | --- |
| `copies` en el envío | De 1 a 8 entregas independientes, contando la original |
| `delayMs` en el envío | Retraso fijo de 0 a 60 000 ms |
| `jitterMs` en la ronda | Cada copia suma un retraso entre cero y este máximo, de hasta 60 000 ms, según la semilla |

El módulo devuelve una lista con el tiempo virtual, el índice del evento original y el número de copia. Los mensajes se marcan como `receive` o `drop`. Si coinciden los tiempos, se conserva el orden del archivo y después el de copia. La simulación trata los mensajes como datos. No captura tráfico, no contacta con Roblox y deja las pruebas fuera de los lugares empaquetados por la plantilla.

## Verificar antes de compartir

Ejecuta `lunarc verify` en un proyecto de confianza. En Luau comprueba la sintaxis de las fuentes y analiza los tipos de Roblox por mapa. En TypeScript comprueba los tipos y compila una vez para todos los mapas. Después ejecuta las pruebas de Lune y, si pasan, empaqueta e inspecciona cada lugar en una carpeta temporal. Los archivos de salida de Studio quedan intactos. En TypeScript se actualizan el Luau generado y la caché de compilación.

```bash
lunarc verify
lunarc verify --timeout 15 --max-bytes 200000 --json
lunarc verify --skip-tests  # Para un proyecto que aún no tiene pruebas
```

El comando exige al menos una prueba salvo que indiques `--skip-tests`. Usa `--timeout` en segundos por prueba, con 30 por defecto y 0 para desactivar el límite. `--max-bytes` limita los bytes de código **por lugar**, incluidas las dependencias. El comando falla si una fase devuelve errores. Para conservar los lugares, ejecuta `lunarc build` cuando quieras actualizar tus salidas.

En JSON, `ok`, `code` y `durationMs` resumen la ejecución. En `steps` cada entrada identifica la operación con `kind` y el proyecto, archivo o mapa con `target`. Las entradas de `inspect` incluyen `summary`, con las mismas cantidades que `lunarc inspect --summary --json`. Revisa `output` y `error` antes de publicar el informe. Pueden contener mensajes de las herramientas y de tus pruebas.

Los [perfiles de editor](editores.md) incluyen **Lunarc · Verificar juego**. En los proyectos nuevos de TypeScript también puedes usar `npm run verify`.

### Reglas para el lugar empaquetado

Puedes declarar en `lunarc.toml` qué debe existir en el archivo que recibirá Studio. `lunarc verify` aplica las reglas después de inspeccionar el lugar temporal. Para probarlo en la plantilla `tutorial`, cambia `"config"` por `"configX"` en la última regla, comprueba el aviso de instancia ausente y recupera el nombre original.

Este ejemplo se puede añadir al final del manifiesto de la plantilla `multiplace`.

```toml
[[contract.require]]
path = ["ReplicatedStorage", "Shared", "config"]
class = "ModuleScript"

[[contract.require]]
place = "game"
path = ["ServerScriptService", "Game", "main"]
class = "Script"
private = true
enabled = true

[[contract.forbid]]
place = "lobby"
path = ["ServerScriptService", "Game"]

[[contract.budget]]
place = "lobby"
max_bytes = 500000
max_shared_bytes = 250000
```

Cada regla se aplica a todos los mapas salvo que declares `place`. Un alias desconocido produce un error al leer el manifiesto. Las rutas contienen los nombres exactos desde el servicio, sin el prefijo `game`. Por ejemplo, `["ReplicatedStorage", "Chat.v2", "Enviar"]` identifica tres instancias, incluso si el nombre del segundo elemento contiene un punto.

- `require` pide una ruta única. Puedes comprobar cualquier clase con `class`, por ejemplo `"RemoteEvent"`. Con `enabled` compruebas si un `Script` o `LocalScript` está activado.
- `private = true` exige un script en `ServerScriptService` o `ServerStorage`. Falla también si el mismo lugar contiene una copia exacta de su código no vacío fuera de esos servicios, aunque se llame de otra forma. Esta comprobación no detecta código modificado ni copias en otros mapas. Mantén las credenciales fuera de los scripts.
- `forbid` comprueba que la ruta no exista en ninguna rama, incluso con hermanos del mismo nombre.
- `budget` admite uno o ambos límites en bytes de código. `max_bytes` incluye las dependencias y `max_shared_bytes` usa los mismos contenedores que [`inspect --shared`](#revisar-los-lugares-antes-de-abrir-studio). Comprueba tiempos y memoria por separado en Play.

Para revisar una copia guardada desde Studio, usa el archivo directamente. `contract` solo lee el manifiesto y el lugar. No ejecuta los scripts ni las pruebas y conserva la copia. Si hay varios mapas, indica cuál corresponde al archivo. La ruta de `--input` se interpreta desde tu terminal.

```bash
lunarc verify
lunarc contract --place game --input "copia de Studio.rbxlx"
lunarc contract --place lobby --input dist/lobby.rbxlx --json
```

En JSON, `summary` agrupa las cantidades y `issues` indica la sección, el número de regla desde 1 y el motivo. Si hay demasiados detalles, `summary.truncated` vale `true` y `summary.violations` conserva el total. En `verify --json` busca los pasos `contract` de cada mapa con reglas. Un incumplimiento devuelve código 1. Si faltan reglas para el mapa elegido en `lunarc contract`, el comando avisa y devuelve código 2.

Estas reglas describen las instancias guardadas. Para las que se crean al iniciar la partida, usa Play en Studio.

## Conectar Studio

Para guardar o publicar un lugar ya empaquetado puedes usar [Open Cloud](open-cloud.md) sin abrir Studio. Para probar una partida o modificar el lugar en el editor, sigue estos pasos.

Tanto `new` como `init` ofrecen usar el servidor MCP integrado de Roblox Studio con Vinegar, TuxBlox o un equipo remoto por SSH. Puedes omitir la conexión y configurarla luego con `lunarc mcp setup`. La [guía de Studio](studio.md) explica cómo preparar cada entorno, conectar Codex, Claude Code, Cursor o VS Code y reenviar los puertos de Rojo.

## Diagnosticar un proyecto

Usa `lunarc doctor` en la raíz de un juego o `./lunarc doctor /ruta/al/juego` desde el fork. El informe revisa la disponibilidad de las herramientas, la configuración, las declaraciones de tipos de Roblox instaladas y los puertos. Identifica problemas de MCP sin abrir una conexión. Fuera de un proyecto, `lunarc doctor` revisa el equipo.

```bash
lunarc doctor --json            # Informe para el editor o CI
lunarc doctor --strict          # Los avisos también hacen fallar el comando
lunarc doctor --live            # Consulta el nombre y la versión de cada Rojo en marcha
lunarc doctor --share           # Resumen JSON para compartir al pedir ayuda
lunarc list --json              # Alias, archivos de salida, dirección y puertos
lunarc check --watch --json     # Diagnósticos de TypeScript al guardar
```

Un puerto ocupado produce un aviso en `doctor`, algo esperable si ya tienes `dev` abierto. Antes de arrancar otra sesión, elige un puerto libre con `lunarc dev main 45001` o detén la sesión anterior. Si faltan tipos, instala las dependencias en la raíz del juego. `doctor` no ejecuta scripts ni instala paquetes.

Con `dev` en marcha puedes ejecutar `lunarc doctor --live --strict` en otra terminal. En Linux, `--live` comprueba si la sesión mantiene bloqueados los archivos temporales de compilación de TypeScript en la raíz del juego. Si no detecta un bloqueo, conserva el aviso. Antes de retirar un archivo, revisa si hay otra sesión abierta o si el sistema de archivos admite bloqueos. El diagnóstico deja los archivos intactos.

Para adjuntar un diagnóstico a una incidencia usa `lunarc doctor --share > informe.json`. El archivo incluye la versión de Lunarc, sistema operativo, arquitectura, lenguaje y estado de las comprobaciones. Sustituye los alias de mapas por números y omite los mensajes, las rutas, los destinos y los puertos. Puedes combinarlo con `--live` o `--strict`. Revisa el archivo antes de compartirlo. La salida completa de `--json` puede contener datos locales.

## Importar un juego

Para importar TypeScript, instala primero las dependencias. Conserva `roblox-ts@3.0.0` y sus comandos habituales. Usa una **copia de trabajo** para el desarrollo con Lunarc. Tanto Lunarc como rbxtsc escriben en las rutas de salida de ese proyecto. Evita ejecutar dos compiladores sobre la misma carpeta.

Para previsualizar la importación en una carpeta sin manifiesto, ejecuta lo siguiente.

```bash
lunarc init ./mi-juego --language luau --dry-run --yes
lunarc init ./mi-juego --language luau --yes
```

La primera orden imprime en la salida estándar el TOML que crearía la segunda. Los mapas, puertos, destinos y avisos aparecen en la salida de error. El ensayo no configura Studio, ni escribe archivos de cliente o preferencias. Si ya existe un lugar como `main.rbxlx`, la importación escoge otro destino libre como `main.lunarc-1.rbxlx`. El destino queda fijo en el manifiesto para las compilaciones siguientes.

La previsualización señala carpetas y scripts en el primer nivel de las fuentes para los que no encuentra rutas directas. Es una aproximación. En proyectos TypeScript con archivos de Rojo propios, revisa la salida del compilador con `lunarc why ARCHIVO` tras importar.

## Un archivo para todos los mapas

Desde el fork, indica la carpeta del proyecto. Si ya tienes un `lunarc.toml`, omite el paso de inicialización.

```bash
proyecto=/ruta/a/tu/copia
./lunarc init "$proyecto"
./lunarc list "$proyecto"
./lunarc build "$proyecto"
./lunarc dev "$proyecto"
```

`init` crea `lunarc.toml` sin sobrescribir un archivo existente. Detecta los archivos `*.project.json` y `*.project.jsonc` de la raíz. Si dos archivos tienen el mismo nombre de mapa, indica rutas y nombres distintos en el TOML. Si hay varios mapas y usas TypeScript, Lunarc reserva `default.project.json` o `default.project.jsonc` para resolver las importaciones del compilador.

Con ambas extensiones se admiten comentarios y comas finales. En TypeScript, Lunarc crea una copia temporal en JSON estricto para el compilador cuando hace falta. Rojo lee siempre el archivo original. Si modificas el árbol durante una sesión, reinicia `dev` para regenerar la copia.

Sin proyectos de Rojo, `init` detecta `src/server`, `src/client` y `src/shared` en ambos lenguajes y monta cada carpeta en su servicio. Si faltan las tres, el destino predeterminado es `ServerStorage.Source` para Luau y `ReplicatedStorage.TS` para TypeScript. Revisa los módulos privados y las rutas de salida antes de conectar Studio.

### Reutilizar proyectos de Rojo

Cada tabla `[rojo.nombre]` identifica un mapa. Puedes usar cualquier nombre formado por letras, números, guiones y guiones bajos. La clave `parallel` está reservada.

```toml
[project]
name = "archipielago"
source = "src"
output = "out"

[compiler]
incremental = true
profile = "balanced"
threads = 4

[rojo]
parallel = true

[rojo.puerto]
project = "entrada.project.json"
output = "mapas/Puerto.rbxlx"
port = 34872

[rojo.isla]
project = "aventura.project.json"
output = "mapas/Isla.rbxlx"
port = 34873
```

| Comando | Resultado |
| --- | --- |
| `./lunarc list "$proyecto"` | Lista los mapas, las salidas y los puertos. |
| `./lunarc build "$proyecto"` | Compila TypeScript una vez y empaqueta todos los mapas. |
| `./lunarc build "$proyecto" isla puerto` | Empaqueta solo la selección. Con `parallel = false` sigue el orden indicado. |
| `./lunarc compile "$proyecto"` | Genera Luau sin empaquetar lugares. |
| `./lunarc check "$proyecto"` | Comprueba tipos sin generar Luau. Admite `--watch` y `--json`, incluso con `dev` activo. |
| `./lunarc watch "$proyecto"` | Recompila al guardar, sin abrir servidores. |
| `./lunarc dev "$proyecto"` | Arranca un compilador en modo watch y un servidor local por mapa. |
| `./lunarc dev "$proyecto" isla` | Arranca el compilador y solo el servidor de la isla. |
| `./lunarc serve "$proyecto" puerto 35000` | Sirve la salida existente del puerto. Sustituye el puerto de red para esta sesión. |

Puedes omitir la ruta desde cualquier subcarpeta del juego. Por ejemplo, en `src/isla/server` ejecuta `lunarc build isla` o `lunarc mcp status`. Lunarc usa el `lunarc.toml` más próximo y detiene la búsqueda al llegar a un directorio con `.git`. Una carpeta explícita tiene prioridad. `new` e `init` siempre respetan el destino elegido. Detén las sesiones con Ctrl+C y reinicia el comando si modificas el TOML.

### Definir los mapas directamente en el TOML

El [ejemplo completo](../lunarc.example.toml) funciona sin archivos `.project.json`. En cada mapa usa `paths` o `project`. Para definir una distribución propia, sustituye la tabla de la isla del ejemplo anterior por esta.

```toml
[rojo.isla]
output = "mapas/Isla.rbxlx"
port = 34873

[rojo.isla.paths]
"ReplicatedStorage.Shared" = "shared"
"ServerScriptService.Isla" = "isla/server"
"StarterPlayer.StarterPlayerScripts.Isla" = "isla/client"
```

La izquierda es la ruta dentro de Studio. En TypeScript la derecha se resuelve desde `project.output`, que por defecto es `out`. Por ejemplo, los módulos de `src/isla/server` se compilan en `out/isla/server` y se montan en `ServerScriptService.Isla`. Lunarc incorpora `include` y los paquetes de `node_modules/@rbxts` al árbol de Rojo de TypeScript. Si necesitas propiedades de servicios o recursos adicionales, apunta al `.project.json` correspondiente.

### Valores por defecto y compatibilidad

- Las rutas de archivos se interpretan desde el directorio del TOML. Un mapa sin `paths` ni `project` busca `nombre.project.json` y después `nombre.project.jsonc`. La salida predeterminada es `nombre.rbxlx`. También se admite `.rbxl`. Los puertos omitidos se asignan en el orden del archivo a partir de 34872, saltando los ya declarados. No se admiten puertos ni destinos repetidos.
- `rojo.parallel` se aplica al empaquetado y vale `false` si se omite. Los servidores siempre se ejecutan simultáneamente en `127.0.0.1`. `dev` y `serve` sin nombre abren todos los mapas.
- Con un `tsconfig.json` existente, omite `source`, `output` e `incremental` para mantener sus valores. Puedes indicar otro archivo con `project.tsconfig`. Si defines `source`, sustituye `rootDir` e `include`. `output` sustituye `outDir`. Para `paths` con una salida distinta de `out`, indica esa salida en el TOML.
- Sin `tsconfig.json`, Lunarc prepara una configuración estricta para Roblox con `src`, `out` y compilación incremental. El proyecto debe tener sus paquetes instalados, incluidos los tipos de Roblox. Los JSON auxiliares se crean durante la ejecución y se retiran al terminar.
- `compiler.profile` admite `balanced` (ajustes nativos), `low-memory` (un trabajador) y `performance` (hasta 16 según las CPU disponibles). `threads` tiene prioridad y configura tanto el grupo de análisis como el número de verificadores. Los perfiles mantienen la comprobación de tipos.
- El compilador combina las rutas de los mapas cuando falta el proyecto `default`. Si dos mapas asignan carpetas distintas al mismo destino, especifica un proyecto común con `compiler.rojo = "compilador.project.json"`. Rojo sigue empaquetando la distribución individual de cada mapa.
- `bench` mantiene su caso de prueba independiente para comparar las mismas entradas con rbxtsc.

## Proyectos sin lunarc.toml

En estos ejemplos, la copia de trabajo tiene `tsconfig.json`, un `default.project.json` que asigna los módulos del compilador y dos archivos de Rojo, `game.project.json` y `lobby.project.json`. Los nombres son parámetros. Cada proyecto puede elegir los suyos.

```bash
proyecto=/ruta/a/tu/copia
./lunarc dev "$proyecto" game 34881
```

`dev` hace una compilación inicial antes de abrir Rojo para que existan las rutas que necesita. Arranca el modo `watch` y mantiene Rojo en `127.0.0.1`. Si termina uno de los procesos, cierra el otro. Detén la sesión con Ctrl+C.

Para conectar también el lobby, abre otra terminal y usa el mismo árbol de Luau ya generado.

```bash
./lunarc serve "$proyecto" lobby 34880
```

Si solo necesitas archivos o diagnósticos, puedes ejecutar cada operación por separado.

| Comando | Resultado |
| --- | --- |
| `./lunarc build "$proyecto"` | Genera Luau y el runtime usando la configuración existente. |
| `./lunarc build "$proyecto" game` | Compila y genera solo `game.rbxlx`. |
| `./lunarc build "$proyecto" lobby` | Compila y genera solo `lobby.rbxlx`. |
| `./lunarc build "$proyecto" game lobby` | Una compilación y dos tareas de Rojo. |
| `./lunarc watch "$proyecto" --checkers 2` | Prueba dos verificadores de tipos. |
| `./lunarc watch "$proyecto" --use-polling` | Usa sondeo sin avisos nativos, por ejemplo en carpetas compartidas. |

Para el empaquetado, los nombres de lugar se refieren a archivos `NOMBRE.project.json` en la raíz del proyecto. Si falla el compilador, el comando se detiene antes de llamar a Rojo.

## Revisar los lugares antes de abrir Studio

Desde la carpeta del juego, usa `inspect` para revisar el archivo que generó Rojo. Funciona tanto con `.rbxlx` como con `.rbxl`. Lune lee las instancias sin ejecutar el código del juego.

```bash
lunarc inspect dist/game.rbxlx
lunarc inspect dist/game.rbxlx --diff anterior.rbxlx
lunarc inspect dist/game.rbxlx --shared --max-bytes 150000 --json
```

En JSON, `scripts` conserva cada ruta por segmentos, las clases de los contenedores, el tipo de script, su estado de ejecución cuando procede, la sintaxis, los bytes y una huella SHA-256 del código. El informe omite el texto del código fuente. Las rutas incluyen nombres de instancias. `summary` agrupa las cantidades por clase y servicio. Con `--summary` se omiten las listas de scripts y cambios en el JSON.

Con `--diff`, el primer archivo es el actual y la referencia es el anterior. El campo `changes` contiene altas, bajas, ediciones y posibles movimientos. El orden de los hermanos puede cambiar sin alterar el resultado. Solo se infiere un movimiento si una misma huella, clase y configuración de ejecución aparecen una sola vez en cada inventario. Si hay copias ambiguas, se muestran como altas y bajas. Separa las ediciones de código de los cambios de nombre para facilitar la revisión.

`--shared` limita la revisión a `ReplicatedStorage`, `ReplicatedFirst`, `StarterPlayer`, `StarterGui`, `StarterPack` y `Workspace`. Esto describe el contenedor del script en el archivo. En Play debes comprobar qué instancias se replican, qué código recibe el cliente y cuánto ocupa en memoria. `--max-bytes` limita los bytes del código fuente de los scripts seleccionados, sin contar recursos ni compresión.

Para integración continua, un error de sintaxis en la selección actual o superar el límite de bytes devuelve código 1. Si añades `--fail-on-change` a `--diff`, también falla ante cambios. Los argumentos inválidos o un archivo ilegible devuelven código 2.

### Informe visual sin conexión

Para revisar una versión, guarda la salida de `--html` en un archivo nuevo. La terminal sustituye el archivo de destino si ya existe. Puedes abrirlo directamente en el navegador, sin servidor ni conexión a Internet.

```bash
lunarc inspect dist/main.rbxlx --html > inventario.html
lunarc inspect dist/main.rbxlx --diff anterior.rbxlx --max-bytes 150000 --html > cambios.html
lunarc inspect dist/main.rbxlx --shared --summary --html > resumen.html
```

- En **Cambios** ordena por **Mayor aumento** para encontrar el script que más creció. Despliega su nombre para ver los campos modificados o su ubicación anterior.
- En **Inventario** filtra por servicio, clase, nombre o ruta. **Con errores** limita la lista a problemas de sintaxis. Para guardar un PDF, usa **Imprimir**. Se incluyen todas las filas que coinciden con los filtros, aunque ocupen varias páginas.
- En **Copias** despliega un script para consultar las instancias con la misma huella SHA-256. En `summary`, `duplicateGroups` cuenta los grupos de código idéntico no vacío y `duplicateBytes` suma las copias adicionales. Por ejemplo, tres scripts idénticos de 200 bytes aportan un grupo y 400 bytes repetidos. Comprueba si las copias tienen responsabilidades distintas antes de unificarlas.

El HTML detallado contiene nombres de instancias y huellas del código. Para compartir solo cantidades por clase y servicio, usa `--summary --html`. El informe utiliza JavaScript integrado y limita su ejecución al programa del visor. El código de los scripts del juego queda fuera del archivo. Si la revisión devuelve código 1, el informe sigue disponible.

En este ejemplo de la misión de saltos, `gap` pasó de 4 a 6 studs. El lugar sigue teniendo 3622 bytes de código. La comparación por huellas localiza el cambio en el módulo compartido `config`.

![El inspector muestra tres scripts y un cambio en ReplicatedStorage, dentro de Shared](assets/inspector.png)

### Revisar cambios guardados en Studio

Guarda una copia con otro nombre en Studio antes de volver a ejecutar `build`. Si guardas encima de la salida de Rojo, la siguiente compilación puede sustituir tus cambios.

```bash
lunarc syncback --input "copias/Isla editada.rbxl" --place isla
lunarc syncback --input "copias/Isla editada.rbxl" --place isla --json --fail-on-change
```

Sin `--base`, `syncback` ejecuta `rojo syncback --dry-run --list` y muestra qué archivos o carpetas escribiría o eliminaría Rojo. Lunarc siempre usa la vista previa. Revisa los cambios y traslada manualmente los que quieras conservar. La propuesta depende de las rutas y reglas de sincronización de Rojo. Para comparar los scripts del lugar completo, usa `inspect --diff`.

Indica la ruta de la copia desde la carpeta actual. Si el proyecto tiene varios mapas, elige uno con `--place`. Las rutas de `writes` y `removals` se interpretan desde `base`, la carpeta del proyecto de Rojo relativa al juego. En TypeScript se compara con el Luau ya generado, sin volver a compilar ni traducir a TypeScript. Con `--fail-on-change`, el proceso devuelve 1 si hay cambios propuestos. Comprueba que el JSON contenga `dryRun` y `changed` para distinguir este caso de un fallo de Rojo.

### Comparar los scripts con el original y con Linux

En un proyecto de Luau, conserva **el archivo exacto que abriste en Studio**. Por ejemplo, al terminar `lunarc build`, copia `dist/main.rbxlx` a `original.rbxlx`. Guarda la edición de Studio como `copia.rbxl`. Si vuelves a compilar después de editar las fuentes locales, el nuevo lugar deja de representar el punto de partida.

```bash
lunarc syncback --base original.rbxlx --input copia.rbxl
lunarc syncback --base original.rbxlx --input copia.rbxl --json
```

Esta comparación lee los scripts de ambos lugares sin ejecutarlos y busca la fuente correspondiente en el árbol actual de Rojo. Acepta archivos `.rbxl` y `.rbxlx` en cualquier combinación. Si hay varios mapas, indica `--place MAPA`. Un cambio exclusivo de Linux se conserva y queda fuera de la propuesta. Al empaquetar, Rojo convierte los saltos de línea de Windows (CRLF) al formato de Linux (LF). Lunarc tiene en cuenta esa conversión y conserva el formato del archivo local al generar el parche. Si un archivo mezcla LF y CRLF, revísalo manualmente.

| Resultado | Qué hacer |
| --- | --- |
| Listo | El código local coincide con el original. Puedes revisar la edición de Studio en un parche. |
| Ya incorporado | Tu fuente ya contiene la edición de Studio. No hace falta aplicarla de nuevo. |
| Conflicto | Linux y Studio cambiaron el mismo script de formas distintas. Compara las dos versiones a mano. |
| Por revisar | Comprueba altas, bajas, rutas ambiguas, clases, ejecución, sintaxis y enlaces. Lunarc solo propone cambios de texto para una ruta de fuente inequívoca. |

**El parche contiene código fuente.** Guárdalo en privado. Para generarlo necesitas Git y una carpeta temporal fuera de las fuentes. Este ejemplo solo muestra el contenido y comprueba si Git lo podría aplicar.

```bash
parche=$(mktemp)
lunarc syncback --base original.rbxlx --input copia.rbxl --patch > "$parche" &&
  test -s "$parche" &&
  git apply --check "$parche" &&
  less "$parche"
```

Si aparece un conflicto o un cambio por revisar, la salida del parche queda vacía. Con todas las ediciones ya incorporadas también se obtiene un archivo vacío. Tras revisar un parche con cambios, puedes aplicarlo tú mismo con `git apply "$parche"` y comprobar el proyecto con `lunarc verify`. Si cambias las fuentes durante la revisión, vuelve a generar el parche. Elimina el archivo temporal al terminar.

La comparación se limita a los scripts, sus rutas, las clases y las propiedades de ejecución `Disabled` y `RunContext`. Para cambios de modelos, objetos y otros atributos, revisa también la vista previa de Rojo sin `--base`. En TypeScript usa esa vista previa para comparar el Luau generado.

Con `--base ORIGINAL --json`, el informe incluye `dryRun`, `place`, `scope` con valor `scripts`, `compared` (rutas distintas), `changed`, `ready`, `alreadyApplied`, `blocked` y `changes`. Cada cambio incluye `path` como lista de nombres, `file` relativo al juego o `null` y `status`. Los estados `ready` y `alreadyApplied` permiten exportar. Bloquean la exportación `conflict`, `added`, `removed`, `ambiguous`, `properties`, `invalidSyntax`, `unmapped` y `unsupportedText`. Con bloqueos se devuelve 1. `--fail-on-change` también devuelve 1 si hay cualquier cambio entre los lugares. Elige `--patch` o `--json` por separado.

### Comparar la estructura entre compiladores

Si tienes dos copias compiladas del mismo proyecto, una con rbxtsc y otra con Lunarc, puedes comprobar lo que empaquetó Rojo.

```bash
./lunarc compare /ruta/referencia/game.rbxlx /ruta/candidato/game.rbxlx
./lunarc compare /ruta/referencia/lobby.rbxlx /ruta/candidato/lobby.rbxlx
```

Lune carga el código de cada script sin ejecutarlo. El comando compara rutas, clases de los scripts y sus contenedores, contexto de ejecución y estado de activación. Una diferencia en el inventario o un error de sintaxis detienen la comprobación. Dos programas pueden pasarla y comportarse de forma distinta durante la partida.

## Conectar Studio desde Windows

Con las dos sesiones anteriores activas y acceso SSH al equipo Linux, puedes abrir los dos puertos desde PowerShell en Windows. Sustituye el usuario y el host por los de tu equipo.

```powershell
ssh -NT -o ExitOnForwardFailure=yes -L 127.0.0.1:34881:127.0.0.1:34881 -L 127.0.0.1:34880:127.0.0.1:34880 usuario@equipo-linux
```

Para probar un solo lugar, conserva únicamente su opción `-L`. Deja la terminal abierta. En Studio abre una copia local del lugar, conecta el plugin de Rojo a `localhost` con el puerto correspondiente y revisa los cambios propuestos. Comprueba el arranque en Play y la salida de cliente y servidor. Repite una edición local y una compartida en el juego y el lobby. Anota cualquier diferencia frente a rbxtsc antes de sustituir el flujo habitual. La comprobación local de los puertos y las pruebas de Lune cubren solo parte de este recorrido.

## Comparar el fork con rbxtsc

El medidor requiere Linux con `/proc`, GNU time en `/usr/bin/time`, Node.js 22.12 o posterior y las dependencias del juego instaladas. La configuración del caso de prueba está separada del compilador.

```bash
./lunarc bench ../objetos-perdidos benchmarks/lunarc/objetos-perdidos.json
```

El resultado por defecto se guarda en un archivo nuevo `target/lunarc/bench-*.json`. Usa `--report ruta.json` para elegir un archivo nuevo o `--runs 1` para una prueba rápida. La comparación de referencia emplea diez rondas.

- Se copian una vez los archivos de entrada y las dependencias instaladas. Cada compilador recibe una copia nueva para la compilación limpia y otra para `watch` en cada ronda. El orden se alterna. Las copias y la validación quedan fuera de los tiempos.
- La medición limpia abarca el proceso del compilador hasta su salida. El pico RSS se toma en KiB con GNU time. Se excluyen las salidas anteriores y las cachés del proyecto. La caché del sistema operativo se mantiene. Las tareas de Rojo se cronometran por separado. `totalMs` mide el tiempo de la compilación y todas las tareas de Rojo en la misma ronda.
- En `watch`, el tiempo local va desde guardar el TypeScript hasta observar el nuevo texto en el archivo Luau. La edición posterior cambia solo un tipo compartido y se mide hasta que terminan los diagnósticos. El RSS se lee 300 ms después de cada fase. El contador del fork indica archivos procesados. Solo la edición local exige una escritura observable.
- En la primera ronda se ejecuta cada comprobación de importaciones y cada prueba de Lune por separado, sobre la salida de su propio compilador. El medidor verifica que los módulos y los lugares conserven su contenido. También introduce un tipo incompatible, exige un diagnóstico en un consumidor concreto y revierte el error. Nunca invoca `npm test` ni los scripts de compilación del juego.
- El informe incluye las muestras, las medianas, las versiones, las revisiones de Git, las huellas del binario y de las entradas y las diferencias de archivos sin la cabecera del compilador. Un cambio textual requiere revisión y puede ser compatible en ejecución. Las pruebas fallidas y las rutas faltantes o adicionales producen un estado de salida distinto de cero.

### Resultados iniciales con Objetos Perdidos

El 27 de diciembre de 2026 se hicieron diez rondas por compilador en elementary OS 8, Intel Core Ultra 5 225U, 14 procesadores lógicos y 7,24 GiB de RAM. Se usaron Sloptor 3.0.3 con los cambios de Lunarc (`6ccd4d3c`, Rust 1.100.1, perfil `fastrel`, `--no-fast`) y Objetos Perdidos (`bbde9cad`). Ambos árboles tenían cambios locales. Las herramientas fueron Node.js 26.14.0, TypeScript 5.5.3, Rojo 7.8.1 y Lune 0.11.2.

| Mediana | rbxtsc 3.0.0 | Lunarc |
| --- | ---: | ---: |
| Compilación limpia | 11 510,62 ms | 814,66 ms |
| Pico de RAM durante la compilación | 591,42 MiB | 256,15 MiB |
| Rojo, juego | 113,62 ms | 113,91 ms |
| Rojo, lobby | 34,10 ms | 34,70 ms |
| Proceso completo con ambos lugares | 11 657,72 ms | 975,31 ms |
| Guardado local hasta la escritura de Luau | 1 609,03 ms | 95,22 ms |
| Tipo compartido hasta terminar los diagnósticos | 7 794,50 ms | 528,85 ms |
| RAM en espera al iniciar | 588,90 MiB | 151,29 MiB |
| RAM en espera tras editar un archivo | 797,98 MiB | 105,85 MiB |
| RAM en espera tras editar el tipo compartido | 1 127,00 MiB | 120,89 MiB |

El tiempo de compilación bajó un 92,9 % y el pico de RAM un 56,7 %. Siete de diez ediciones locales tardaron menos de 100 ms, con un intervalo de 87,21 a 125,40 ms. Lunarc procesó un archivo por edición local y 278 por cambio compartido. Una prueba adicional de 30 guardados consecutivos, alternando escritura directa y reemplazo del archivo, registró entre 103 y 106 MiB en espera.

Los dos compiladores pasaron las 22 comprobaciones del proyecto y detectaron el error de tipo en un consumidor. Coincidieron las rutas de los 616 módulos. En 210 cambió el texto aun omitiendo la cabecera. Entre las diferencias hay llamadas a métodos privados, bucles, desestructuración y paso de argumentos variables. El comando `compare` pudo cargar los scripts de los lugares empaquetados y verificó sus ubicaciones, clases y opciones de ejecución en ambas versiones (610 scripts en el juego y 65 en el lobby).

Tras corregir los avisos de Clippy, se repitió la validación con el binario final. Produjo los mismos 616 módulos y ambos archivos de lugar, byte por byte, que la versión de Lunarc de la tabla. Pasó las 22 pruebas. En diez sesiones adicionales de `watch` de Lunarc, la mediana local fue de 94,27 ms y ocho guardados quedaron por debajo de 100 ms. Esta serie se contabilizó por separado.

**Decisión provisional.** Mantener rbxtsc como referencia. Queda comprobar la sincronización por SSH desde Windows con el servidor en Fedora y revisar el comportamiento en Studio, especialmente el flujo de entrada desde el lobby, los eventos entre cliente y servidor y los cambios de escena.

### Usar otro proyecto

Copia [el ejemplo](../benchmarks/lunarc/objetos-perdidos.json) y adapta estos campos. Usa proyectos de confianza porque los compiladores y las pruebas ejecutan código local.

| Campo | Cómo elegirlo |
| --- | --- |
| `inputs` | Nombres de primer nivel necesarios para compilar y validar, incluidos `node_modules` y los archivos de configuración. Omite salidas y cachés. Los enlaces deben ser relativos y resolverse dentro de la copia. |
| `outDir` y `places` | Directorio de salida de primer nivel y nombres base de los proyectos de Rojo. |
| `validationScripts` | Nombres de scripts simples de `package.json` con comandos directos `node archivo.mjs` o `lune run ruta` separados por `&&`. |
| `local` | Fuente, reemplazo único, archivo generado y marcador nuevo visible en Luau. |
| `shared` | Cambio válido en un tipo que consuman otros módulos. |
| `negative` | Cambio inválido, archivo dependiente y código de diagnóstico esperado. Es opcional y se aplica después de la edición compartida. |
| `checkers` | Número opcional de verificadores. Omítelo para usar la configuración del compilador. |

## Alcance del fork

El modo de proyecto único en Linux observa los directorios de fuentes TypeScript con el sistema de notificaciones que ya usaban las soluciones de Sloptor. Espera 6 ms tras el último evento antes de recorrer el árbol. Si otra escritura llega durante el recorrido, lo repite. El límite para agrupar cambios es de 500 ms. El sondeo adaptativo sigue cubriendo directorios nuevos, externos o sin permisos de vigilancia, con 50 ms de espera tras detectar un cambio. La comparación de archivos determina qué se procesa.

La caché de la sesión conserva los árboles sintácticos vinculados de la primera carga. Se verifica el texto mediante el sistema de archivos del compilador y se comparan las opciones de análisis antes de reutilizar un archivo. Los tipos y los diagnósticos se vuelven a calcular para los archivos seleccionados. Las versiones editadas se liberan al acabar cada compilación. El coste es conservar en memoria la primera carga durante toda la sesión.

Se mantiene la [licencia MIT](../LICENSE) de Sloptor y la atribución a sus autores. El código incorporado de [tsrs](../third_party/tsrs/MIRROR.md) conserva su licencia Apache-2.0 y sus avisos. No se ha modificado el espejo generado. El principal coste de mantenimiento del fork es comprobar que las actualizaciones de tsrs respeten la duración de los datos que almacena la caché.

### Comprobaciones del entorno

```bash
node --test test/lunarc.test.js test/lunarc.manifest.test.js
cargo test --locked --profile fastrel -p rotor_cli --bin sloptor
TSRS_ARENA_POISON=1 cargo test --locked --profile fastrel -p rotor_compile --lib watch_cache
cargo test --locked --profile fastrel -p rotor_compile --lib -- tests::incremental:: tests::solution_cache::
npm ci --prefix testdata/diff/project --ignore-scripts
cargo test --locked --profile fastrel -p rotor_transformer --test diff
```

Las metas provisionales son reducir al menos un 80 % la mediana de compilación limpia y un 50 % su pico de RAM, escribir el Luau de una edición local en menos de 100 ms y mantener todas las pruebas que pasan con rbxtsc. La decisión de adopción requiere además verificar el juego y el lobby en Studio.
