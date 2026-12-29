# Zed, Neovim y VS Code en Linux

Abre la carpeta que contiene `lunarc.toml`. La configuración vive en el juego. Puedes compartirla en Git sin incluir rutas de instalación de tu equipo.

## Empieza con un juego

Pon `lunarc` en el `PATH` del editor. Puedes usar [`./lunarc setup --link`](lunarc.md) desde el repositorio o el [paquete portátil de Luau](portatil.md). Comprueba `lunarc --version` en la terminal del editor.

```bash
lunarc new Islas --language luau --template multiplace --editor zed --yes
cd Islas
lunarc sourcemap --place lobby --write
zed .
```

Para probar Neovim en ese mismo juego, ejecuta `lunarc editor neovim` y `nvim src/lobby/server/main.server.luau`. Revisa el archivo `.nvim.lua` antes de cargarlo con `:source .nvim.lua`. Ejecuta `:Lunarc` para ver las tareas o `:Lunarc map game` para cambiar de lugar.

- Si ya tienes `lunarc.toml`, usa `lunarc editor zed`, `lunarc editor neovim` o [`lunarc editor vscode`](lunarc.md#configurar-vs-code). Puedes preparar más de un editor.
- Si tienes un juego de Rojo sin manifiesto, revisa `lunarc init --language luau --editor neovim --dry-run` desde su carpeta. Quita `--dry-run` para importar.
- `new` e `init` ofrecen el editor al final del asistente. Pulsa Intro o pasa `--no-editor` para omitirlo. Con `--yes` solo se prepara el editor elegido explícitamente.

## Elegir un lugar

Cada juego tiene un único mapa activo en `.lunarc/sourcemap.json`. Describe las instancias de Roblox y los archivos que las originan. Si `lobby` y `game` tienen módulos distintos bajo la misma ruta de Roblox, «Ir a definición» debe seguir el del lugar seleccionado.

En Luau, el perfil de Zed o Neovim pide a `lunarc lsp --stdio --init-map` que prepare el primer mapa si solo hay un lugar y falta el archivo. Conserva el mapa existente, incluso si procede de [sincronización protegida](lunarc.md#mantener-la-última-revisión-válida). Con varios lugares elige uno antes de abrir el editor. Si Luau LSP avisa de que falta el archivo, genera el mapa. Reinicia el servidor si tu cliente no detecta el cambio.

| Objetivo | Paleta de tareas | Neovim | Terminal |
| --- | --- | --- | --- |
| Cambiar de lugar | Mapa del editor · game | `:Lunarc map game` | `lunarc sourcemap --place game --write` |
| Detectar altas y bajas de scripts Luau | Mantener mapa al guardar · game | `:Lunarc map-watch game` | `lunarc sourcemap --place game --write --watch` |
| Servir el juego por Rojo | Desarrollar · game | `:Lunarc dev game` | `lunarc dev game --build --sourcemap` |
| Conservar el último estado válido | Sincronización protegida · game | `:Lunarc safe game` | `lunarc dev game --build --sourcemap --safe-sync` |
| Traducir trazas en directo | Seguir trazas de Studio · game | `:Lunarc logs game` | `lunarc logs --follow --frames-only --place game` |

Detén la tarea que escribe el mapa antes de elegir otro lugar o iniciar un segundo seguimiento. `safe` está disponible para rutas de Luau definidas en el manifiesto, con la carpeta de fuentes separada de la raíz. Cambiar el mapa de autocompletado no cambia el lugar abierto en Studio.

## Diagnosticar el editor

Si «Ir a definición» sigue saltando al vestíbulo, averigua qué lugar está guardado y cuál esperabas abrir.

```bash
lunarc editor status
lunarc editor status --editor zed --place game
lunarc editor status --editor neovim --place game --json
```

En el ejemplo anterior sigue activo `lobby`. El segundo comando devuelve 1 y recomienda `lunarc sourcemap --place game --write`. Cuando quieras cambiar de lugar, ejecuta la recomendación y repite la comprobación. Si hay un proceso que mantiene el mapa, cambia primero su lugar o detenlo.

| Estado de `sourcemap` | Qué conviene hacer |
| --- | --- |
| `current` | El árbol coincide con Rojo. Si el editor aún muestra el otro lugar, revisa el registro del servidor de lenguaje y la detección de cambios. |
| `notNeeded` | No hay lugares en el manifiesto. |
| `missing` | Guarda un mapa con `lunarc sourcemap --place game --write`. Sustituye `game` por el alias de tu proyecto. |
| `missingOutput` | Compila el proyecto de TypeScript o espera a que termine `dev`. |
| `otherPlace` | Comprueba `activePlace` y `selectedPlace` antes de cambiar. |
| `ambiguous` | Varios alias usan el mismo archivo de Rojo. Indica `--place` para contrastar el árbol. El alias guardado sigue siendo desconocido. |
| `stale` | Cambió una instancia, su clase o su ruta. Si usas `--safe-sync`, corrige antes el error que retiene el mapa. |
| `invalid`, `unknown` | Examina la raíz y el formato del archivo antes de reemplazarlo. |
| `unreadable`, `unavailable` | Revisa el archivo, las rutas del proyecto y la instalación de Rojo con `lunarc doctor`. |

Lunarc compara la jerarquía en disco, incluidas las instancias duplicadas. Cambiar el cuerpo de un script o reordenar hermanos conserva el mapa. En TypeScript se lee la salida existente. Si cambiaste un `.ts` sin compilar, el diagnóstico puede seguir indicando `current`. Esta comprobación puede ejecutar Rojo y usar archivos temporales. No importa los ajustes en un editor ni compila el juego.

### Interpretar los archivos del perfil

- `current` indica coincidencia con el perfil generado. En JSON se admiten comentarios, sangría diferente y comas finales. El script `.nvim.lua` se compara como texto y nunca se ejecuta.
- `compatible` indica que se conservan los campos y tareas de Lunarc junto a ajustes propios. Las tareas se buscan por etiqueta. El orden de los argumentos de cada tarea sí importa. Revisa las entradas adicionales antes de confiar en un proyecto.
- `custom` indica diferencias que hay que revisar. Usa [la vista previa](#revisar-y-compartir-ajustes) para decidir qué integrar. `missing`, `invalid` y `unreadable` corresponden a archivos ausentes, JSON no válido y problemas de lectura.
- Los ajustes y el mapa deben ser archivos normales, sin enlaces, de hasta 1 MiB por archivo de configuración y 16 MiB para el mapa. La comparación espera hasta 15 segundos a Rojo.

El código 0 indica que el perfil solicitado, el mapa y las herramientas comprobadas están listos. Sin `--editor`, basta con que uno de los perfiles encontrados coincida. El código 1 indica puntos pendientes y el 2 un error de uso o de proyecto. `--json` incluye `next` con sugerencias. Los indicadores de herramientas comprueban la presencia de los ejecutables y, según el lenguaje, una declaración de `game` o la carpeta de paquetes `@rbxts`. Las extensiones instaladas, la confianza del proyecto y los cambios sin guardar se revisan dentro del editor.

Un agente puede hacer [la misma consulta por MCP](agentes.md#qué-puede-pedir-el-agente) sin recibir el contenido de los ajustes.

## Zed

1. Para Luau, instala la extensión [Luau de teapo](https://zed.dev/extensions/luau). El perfil usa el servidor y las definiciones que instala Lunarc. La extensión no necesita descargar otros tipos de Roblox.
2. Revisa `.zed/settings.json` y `.zed/tasks.json`. [Permite el proyecto](https://zed.dev/docs/worktree-trust) si confías en él. En modo restringido Zed espera tu decisión antes de arrancar el servidor.
3. Ejecuta `task: spawn` en la paleta y busca **Lunarc**. Para localizar una traza, selecciona una o más líneas de Output en un documento del juego y elige **Localizar línea de Studio**. Para consultar un script, ábrelo y elige **Localizar archivo activo**.

Las tareas entregan la selección y el nombre del archivo como datos mediante `LUNARC_EDITOR_SELECTION` y `LUNARC_EDITOR_FILE`. `trace --from-editor` y `why --from-editor` leen esas variables solo si se pide. El contenido de una traza no forma parte del comando del shell.

Git suele ignorar `.lunarc/`. Si mantienes tus propios ajustes, incluye `.lunarc/sourcemap.json` en `file_scan_inclusions` para que Zed avise al servidor de los cambios. Conserva tus demás patrones en esa lista. Revisa también `file_scan_exclusions` si ya excluyes la carpeta entera.

## Neovim 0.11 o posterior

La configuración usa las funciones integradas de Neovim. No instala plugins ni cambia `exrc`. Como `.nvim.lua` es código ejecutable, revísalo antes de cargarlo. Para comprobar el lanzador usa `:echo exepath('lunarc')`.

- `:Lunarc` abre el menú del juego. Con `:Lunarc dev ` y Tab puedes elegir el lugar. Las tareas se ejecutan con argumentos separados en la carpeta del juego. En una tarea continua, entra en modo terminal con `i` y usa Ctrl+C para detenerla.
- `:Lunarc trace ServerScriptService.Game.main:5` llena **quickfix** con las coincidencias en el juego de ejemplo. Pulsa Intro para ir a una línea y `:cnext` para avanzar. `:Lunarc trace` también admite pegar una traza a petición.
- `:Lunarc why` muestra dónde monta Rojo el archivo que estás editando. `:Lunarc check`, `:Lunarc analyze`, `:Lunarc test`, `:Lunarc watch` y `:Lunarc verify` permiten comprobar el código y el juego. Revisa primero las pruebas de proyectos importados.
- Si ya gestionas el servidor, establece `vim.g.lunarc_lsp = false` antes de cargar el archivo. Las tareas siguen disponibles. El perfil se limita a los archivos del proyecto y no asigna atajos.

En Linux, el perfil de Luau observa el archivo del mapa cada 400 ms y avisa al servidor cuando se reemplaza. No necesita recorrer los paquetes. Para ejecutar la prueba de navegación con dos mapas desde el repositorio, usa `LUNARC_NVIM=nvim node --test --test-name-pattern="real Neovim" test/lunarc.editor.test.js` después de `./lunarc setup`.

## TypeScript

Usa la [instalación completa](lunarc.md) y las dependencias del juego. `lunarc new IslaTS --language typescript --editor neovim --install --yes` prepara el proyecto, el perfil de Neovim y las dependencias de npm sin ejecutar scripts de instalación.

`lunarc lsp --stdio` inicia el servidor de diagnósticos de Sloptor. Lee los cambios sin guardar y resuelve las rutas del manifiesto con entradas temporales separadas de las de `dev`. Para autocompletar TypeScript puedes mantener el servidor de TypeScript de tu editor.

- En Zed, las tareas funcionan directamente. Para ver los diagnósticos de transformación instala la [extensión de desarrollo de Sloptor](../editors/zed/README.md) del repositorio. El perfil deja los errores de tipos al servidor habitual de Zed.
- En Neovim, Sloptor incluye los errores de tipos. Si otro servidor ya los entrega, usa `vim.g.lunarc_type_errors = false` antes de cargar el perfil.
- El mapa de Rojo describe el Luau generado. Compila primero para usar **Localizar archivo activo**. Si `dev` ya está compilando, usa `:Lunarc watch-dev` o la tarea **Pruebas al guardar con dev activo**.

## Revisar y compartir ajustes

```bash
lunarc editor zed --print
lunarc editor neovim --print
lunarc editor vscode --print
```

Cada propuesta es un objeto JSON cuyas claves son rutas relativas. Los archivos JSON contienen sus objetos o listas y `.nvim.lua` contiene el texto del script. Puedes comparar una propuesta de Neovim con el archivo local mediante `lunarc editor neovim --print | jq -rj '.".nvim.lua"' | diff -u .nvim.lua -`.

La generación conserva los archivos existentes. Si cambias los lugares, los nombres o el lenguaje, compara la propuesta, incorpora los cambios que necesites y vuelve a abrir el proyecto. Reinicia el servidor después de modificar `lunarc.toml` o la configuración del compilador. En proyectos importados añade `/.lunarc/` y `/.lunarc*.json` a `.gitignore`.

La selección `--editor` es independiente del [cliente de IA](agentes.md), del [MCP de Studio](studio.md) y de las [skills](skills.md). No abre conexiones con Studio ni publica el juego.
