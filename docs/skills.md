# Skills opcionales para tu juego

Las skills son guías de texto para que un asistente conozca las herramientas del proyecto. Lunarc incluye tres en el ejecutable. Puedes leerlas incluso antes de crear tu juego, sin conexión a Internet ni cuenta de Roblox.

```bash
lunarc skills list
lunarc skills show lunarc-studio
```

| Guía | Cuándo usarla |
| --- | --- |
| [lunarc-dev](../crates/lunarc/templates/skills/lunarc-dev/SKILL.md) | Buscar una instancia de Rojo, depurar Luau o TypeScript y ejecutar pruebas locales. |
| [lunarc-studio](../crates/lunarc/templates/skills/lunarc-studio/SKILL.md) | Elegir la ventana de Studio y diagnosticar permisos de MCP, incluso cuando `upload_directories` aparece vacío. |
| [lunarc-modeling](../crates/lunarc/templates/skills/lunarc-modeling/SKILL.md) | Preparar mallas, escala, UV, materiales y archivos FBX o GLB. |

## Al crear o importar

Los asistentes de `new`, `init` y `mcp setup` ofrecen añadir las guías al final. Pulsa Intro para omitirlas o usa `--no-skills` para saltar la pregunta. `--yes` por sí solo deja las skills desactivadas. La selección de MCP y la de skills son independientes.

```bash
# Examina nombres y rutas sin crear archivos
lunarc new Isla --language luau --skills --dry-run --yes
# Para Codex, sin activar Studio MCP
lunarc new Isla --language luau --skills --yes
# Para el mismo cliente que usará MCP
lunarc new Puerto --language luau --mcp vinegar --client cursor --skills --yes
# Indica un cliente aunque no utilices MCP
lunarc init MiJuego --skills-client claude --yes
```

Al aceptar, se usa el cliente MCP elegido en ese comando. Si no has indicado ninguno, el asistente te pregunta. En un guion no interactivo con `--skills` se usa Codex por defecto. `--skills-client` elige explícitamente otra carpeta y habilita la instalación.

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

Sin `--only` se incluyen las tres. Cada carpeta contiene un `SKILL.md` legible. No se ejecutan scripts, se guardan preferencias personales ni se conceden permisos. Reabre el proyecto si tu cliente no detecta la guía. En algunos clientes tendrás que habilitar Agent Skills y confiar en el espacio de trabajo. Puedes probar con «Usa lunarc-studio y explícame por qué Studio muestra una lista de carpetas vacía. No publiques nada».

`status` devuelve `0` si todas las copias seleccionadas coinciden, o `1` si alguna falta (`missing`), es distinta (`custom`) o hay un enlace o ruta incompatible (`blocked`). `install` comprueba el conjunto antes de escribir y respeta tanto las diferencias como los enlaces. Las guías idénticas permanecen intactas (`current`). Si hay conflictos puedes instalar una distinta con `--only`.

### Actualizar una guía

Si una guía coincide exactamente con la huella de una versión anterior de Lunarc, `status` devuelve `1` y marca la guía como `outdated`. Puedes actualizar esa copia intacta con consentimiento explícito.

```bash
lunarc skills install --only lunarc-modeling --update --dry-run
lunarc skills install --only lunarc-modeling --update
```

La opción `--update` también crea las guías seleccionadas que falten. Las copias personalizadas se conservan. Puedes comparar una guía en Bash con `diff -u .agents/skills/lunarc-studio/SKILL.md <(lunarc skills show lunarc-studio)`.

Las guías se pueden versionar con el juego. Para dejar de usar una, mueve su carpeta individual fuera del directorio de skills. Las herramientas que Roblox Studio ofrece mediante `skill` se consultan por separado en el servidor [MCP de Studio](studio.md).
