# Colocar modelos por relaciones espaciales

Pide «duplica el banco a la derecha del camino, deja un stud de margen y haz que mire hacia la fuente». Lunarc calcula la orientación y la altura, busca obstáculos y prepara un plano. El agente elige objetos y relaciones. Puede hacerlo sin escribir Luau ni construir un `CFrame`.

## Probar la plaza

Con [Lunarc y Lune instalados](portatil.md), empieza en una carpeta nueva. No necesitas Blender, Studio ni una cuenta de Roblox. El ejemplo crea un lugar XML sin scripts.

```bash
lunarc scene demo -o Plaza.rbxlx
lunarc scene list --input Plaza.rbxlx
lunarc scene list --input Plaza.rbxlx --under Banco
lunarc scene list --input Plaza.rbxlx --find Pie
```

Prepara la colocación con Bash. El primer intento devuelve 1 porque la farola ocupa el sitio. Abre `Choque.svg` en tu navegador.

```bash
banco=(scene place Banco --input Plaza.rbxlx --copy "Banco Este"
       --on Plaza --beside Camino --side right --gap 1 --face Fuente)
lunarc "${banco[@]}" --preview Choque.svg
```

![La farola atraviesa el centro del banco](escenas/Choque.svg)

Permite que Lunarc busque a lo largo del camino manteniendo el lado y el margen. Abre `Propuesta.svg`. La posición inicial está rayada. La flecha indica el frente del pivote. La tabla muestra el centro de la envolvente del objeto en cada posición.

```bash
lunarc "${banco[@]}" --find-free --preview Propuesta.svg --json
```

![El banco cabe en otra posición y mira hacia la fuente](escenas/Propuesta.svg)

Cuando estés de acuerdo, repite la misma propuesta sin `--preview` y pega el valor de `confirmation`. La huella cambia si se modifica cualquier byte del lugar, las opciones de colocación o la versión del cálculo.

```bash
lunarc "${banco[@]}" --find-free --apply --confirm HUELLA -o ConBanco.rbxlx
lunarc scene list --input ConBanco.rbxlx --under "Banco Este"
```

Abre `ConBanco.rbxlx` en Studio. Comprueba desde arriba y desde el punto de vista de un jugador que se pueda pasar sin tropezar. Para volver al estado anterior usa `Plaza.rbxlx`. Si Rojo genera el lugar, conserva la copia fuera de la salida de compilación. Un nuevo `build` puede reemplazar su propia salida. Este cambio no edita el código, el archivo de Blender ni el manifiesto de Rojo.

## Dar acceso a un agente de IA

El servidor `lunarc-scene` se configura por separado del [MCP local del proyecto](agentes.md). No requiere un manifiesto. Los ejemplos imprimen la configuración para que puedas integrar únicamente la entrada elegida. Admiten `codex`, `zed`, `claude`, `cursor`, `vscode` y `json`.

```bash
# Solo explorar y calcular propuestas
lunarc scene mcp --input Plaza.rbxlx --config zed

# También guardar revisiones verificadas en esta carpeta existente
mkdir Revisiones
lunarc scene mcp --input Plaza.rbxlx --copies Revisiones --config codex
```

Mantén en privado las rutas de la configuración. En Zed integra `lunarc-scene` en `context_servers`. En Codex integra la sección `[mcp_servers.lunarc-scene]`. Recarga el cliente. Comprueba las herramientas previstas desde la terminal con `--list` en vez de `--config CLIENTE`.

| Herramienta | Petición | Resultado |
| --- | --- | --- |
| `lunarc_scene` | `{}`, `{"find":"Banco"}` o `{"under":"Banco"}` | Rutas, clases, centro y tamaño de los objetos. |
| `lunarc_place` | `{"object":"Banco","on":"Plaza","beside":"Camino","side":"right","gap":1,"face":"Fuente","copy":"Banco Este","findFree":true}` | Propuesta, posiciones, número de intentos y bloqueos. |
| `lunarc_scene_apply` | `{"confirmation":"HUELLA"}` | Solo con `--copies`. Guarda la última propuesta válida en `Escena-….rbxlx` y sigue trabajando sobre esa revisión. |

`--copies` da permiso real de escritura en la carpeta indicada. La huella vincula la propuesta con el estado revisado. **El agente también ve la huella.** Si quieres aprobar cada cambio personalmente, conserva el modo de solo lectura y aplica desde la terminal. Los nombres y las rutas del lugar pueden llegar al chat. El servidor no admite comandos, fuentes Luau ni rutas de disco enviadas por el cliente.

Cada aplicación consume la propuesta de esa sesión. Si hay un error o una desconexión, comprueba los archivos y vuelve a explorar antes de repetir. Al reiniciar se abre el lugar indicado en `--input`. Para continuar una sesión anterior cambia esa opción a la revisión que quieras conservar.

La skill opcional se puede leer con `lunarc skills show lunarc-scene`. En un proyecto con `lunarc.toml`, revisa su instalación con `lunarc skills install --only lunarc-scene --dry-run`. Omite `--dry-run` para instalarla. El grupo `design` también la incluye.

## Elegir el objeto y la relación

Las rutas parten de `Workspace`, sin el prefijo. Usa la ruta exacta devuelta por `scene list`. Si dos hermanos se llaman Pie, aparecen como `Banco/Pie#1` y `Banco/Pie#2`. Los caracteres `~`, `/` y `#` dentro del nombre se escriben `~0`, `~1` y `~2`. Usa comillas en la terminal. `--find` busca en los descendientes y `--under` restringe la búsqueda a una carpeta o modelo. Para paginar usa `--limit 12 --offset 12`.

| Intención | Opciones de `scene place OBJETO` |
| --- | --- |
| Mover el original | Omite `--copy`. El movimiento conserva las distancias entre las piezas. |
| Duplicar | `--copy "Otro banco"` crea un hermano nuevo. Los nombres repetidos se rechazan. |
| Apoyar sobre una pieza rectangular | `--on Base` centra la huella y alinea el eje vertical del pivote con la normal de la cara superior. Se admite una base inclinada. |
| Apoyar en una marca | `--on Base --at Marca` proyecta la referencia sobre la superficie. |
| Colocar al lado | `--on Base --beside Camino --side right --gap 1` mide un stud entre bordes. Los lados locales son `right` (+X), `left` (−X), `front` (−Z) y `back` (+Z). |
| Orientar | `--face Fuente` dirige el frente −Z del pivote. Usa `--turn 90` o `--turn 180` si la geometría mira por otro eje. Sin apoyo el objeto gira alrededor de su pivote. |
| Buscar sitio | `--find-free` prueba hasta 128 alternativas a lo largo del borde o 288 sobre la base. `--step` controla la separación en studs. La búsqueda es finita. |
| Encajar | `--snap Farol/Base --to Farola/Arriba` alinea ambos `Attachment`, que deben estar bajo piezas. `--opposed` gira el conector 180° sobre Y antes del encaje. |

Para probar el encaje en la plaza ejecuta lo siguiente.

```bash
lunarc scene place Farol --input Plaza.rbxlx --snap Farol/Base --to Farola/Arriba
```

## Qué comprueba

- La herramienta lee copias `.rbxl` y `.rbxlx` de hasta 128 MiB. Para escribir una revisión necesitas `.rbxlx`. El original y los archivos existentes se conservan. Solo se ejecuta el código incluido en Lunarc.
- Un modelo puede tener `PrimaryPart`, un pivote desplazado o un centro implícito. El cálculo transforma sus piezas juntas. La nueva copia XML se abre otra vez para comprobar posiciones, tamaños y referencias de la pieza principal. Se rechazan enlaces simbólicos, objetos bloqueados y uniones detectadas con objetos externos. Para duplicar se requiere una jerarquía archivable sin scripts.
- La comprobación compara cajas orientadas por pieza, con una tolerancia de 0,001 studs. El contacto exacto es válido. Una pieza visible cuenta incluso con `CanCollide` desactivado. Las invisibles sin colisión se omiten como obstáculos. La huella completa debe caber en el apoyo.
- El terreno, la forma exacta de mallas, las uniones sólidas, los grupos de colisión, las animaciones y la accesibilidad de una ruta necesitan una prueba en Studio. El plano es una proyección sobre X/Z y puede recortar el entorno.
- Cada operación admite hasta 100 000 descendientes, 30 000 piezas en la escena, 512 en el modelo y tres millones de comparaciones. Divide un lugar grande si alcanzas un límite.
- `--json` devuelve `ok` y, según el caso, `reason`, `hint`, `blockers`, `confirmation` o `applied`. El código 0 indica éxito en la acción solicitada, el 1 una propuesta bloqueada y el 2 un problema de entrada o ejecución.
