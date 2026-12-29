# Colocar modelos por relaciones espaciales

Pide «duplica el banco a la derecha del camino, deja un stud de margen y haz que mire hacia la fuente». Lunarc calcula la orientación y la altura, busca obstáculos y prepara un plano. El agente elige objetos y relaciones. Puede hacerlo sin escribir Luau ni construir un `CFrame`.

## Probar la plaza

Para ver el resultado, descarga el taller de escenas de la [versión v0.36.0](https://github.com/tuysh/lunarc/releases/tag/v0.36.0). Descomprime el ZIP y abre `EMPIEZA.md`. Puedes comparar los planos en tu navegador. Con [Lunarc y Lune instalados](portatil.md) también puedes crear el taller desde cero.

```bash
lunarc scene kit -o Taller
(cd Taller && sha256sum --check SHA256SUMS)
```

La carpeta nueva contiene la plaza antes y después de colocar uno o tres bancos, cinco peticiones JSON con sus planos SVG y el [complemento opcional para Studio](#revisar-una-propuesta-dentro-de-studio). Ninguno de los tres lugares incluye scripts. Para practicar, pide a la IA «explica por qué falla Choque.json y propón una posición que conserve mi distancia al camino».

Para reproducir la colocación paso a paso desde el terminal, empieza en otra carpeta vacía. No necesitas Blender, Studio ni una cuenta de Roblox.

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

Permite que Lunarc busque a lo largo del camino manteniendo el lado y el margen. Abre `Propuesta.svg`. La posición inicial está rayada. La flecha indica el frente elegido. Por defecto es −Z del pivote. La tabla muestra el centro de la envolvente del objeto en cada posición.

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

## Colocar una fila entre dos marcas

Pide a la IA «coloca tres copias del banco entre Inicio y Fin, todas mirando a la fuente. Enséñame primero dónde quedarían». Usa la plaza de `scene demo` o abre `Plaza.rbxlx` del taller. El agente puede encontrar las marcas con `lunarc_scene` y `{"under":"Plaza"}` y enviar a `lunarc_place` estos argumentos.

```json
{"object":"Banco","on":"Plaza","from":"Plaza/Inicio","to":"Plaza/Fin","count":3,"copy":"Banco Este","face":"Fuente"}
```

En el complemento, abre `Fila.json`. También puedes seleccionar una pieza, modelo o `Attachment` en el Explorador y pulsar **Inicio A** o **Fin B** para cambiar cada marca. Para reproducir el plano en el terminal usa el mismo lugar de partida.

```bash
lunarc scene place Banco --input Plaza.rbxlx --on Plaza \
  --from Plaza/Inicio --to Plaza/Fin --count 3 --copy "Banco Este" \
  --face Fuente --preview MiFila.svg --json
```

![Tres bancos equidistantes entre A y B, con el frente de cada uno orientado a la fuente](escenas/Fila.svg)

Las dos marcas se proyectan sobre la cara superior de la base. La fila reserva el mismo intervalo desde cada extremo y entre centros consecutivos. Las piezas pueden tener distinto ancho al girar. Cada flecha muestra el frente de un banco. El primero se llama `Banco Este 1` y el último `Banco Este 3`. Sin `count` ni `copy` se mueve el banco original al punto medio.

- Elige de 2 a 16 copias con `count` y `copy`. Puedes usar `with` para que cada modelo lleve consigo las colisiones. El límite es de 512 piezas para el total propuesto.
- `placements` enumera las rutas, los centros y los frentes. Los campos generales `destination`, `after` y `forward` describen la primera posición. `segment` contiene los extremos proyectados.
- Prueba `--count 5`. La segunda copia se cruza con la primera. `failedIndex` vale `2`, `blockers` identifica el obstáculo y no se emite una confirmación. Reduce la cantidad o cambia las marcas. `findFree` desplazaría piezas fuera del patrón y no está disponible para filas.
- Si caben todos, una sola confirmación guarda una revisión local o registra un cambio en el historial de Studio. Revisa el resultado completo antes de continuar.

## Dar acceso a un agente de IA

El servidor `lunarc-scene` se configura por separado del [MCP local del proyecto](agentes.md). Para trabajar con archivos locales no requiere un manifiesto. Los ejemplos imprimen la configuración para que puedas integrar únicamente la entrada elegida. Admiten `codex`, `zed`, `claude`, `cursor`, `vscode` y `json`.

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
| `lunarc_scene_apply` | `{"confirmation":"HUELLA"}` | Con `--copies`, guarda `Escena-….rbxlx` y continúa sobre esa revisión. Con [`--allow-edit`](#trabajar-en-una-ventana-de-studio), modifica la ventana elegida. |

`--copies` da permiso real de escritura en la carpeta indicada. La huella vincula la propuesta con el estado revisado. **El agente también ve la huella.** Si quieres aprobar cada cambio personalmente, conserva el modo de solo lectura y aplica desde la terminal. Los nombres y las rutas del lugar pueden llegar al chat. El servidor no admite comandos, fuentes Luau ni rutas de disco enviadas por el cliente.

Cada aplicación consume la propuesta de esa sesión. Si hay un error o una desconexión, comprueba los archivos y vuelve a explorar antes de repetir. Al reiniciar se abre el lugar indicado en `--input`. Para continuar una sesión anterior cambia esa opción a la revisión que quieras conservar.

La skill opcional se puede leer con `lunarc skills show lunarc-scene`. En un proyecto con `lunarc.toml`, revisa su instalación con `lunarc skills install --only lunarc-scene --dry-run`. Omite `--dry-run` para instalarla. El grupo `design` también la incluye.

## Revisar una propuesta dentro de Studio

Para que una persona decida cada cambio en Studio puedes usar el complemento local de Lunarc. Funciona sin servidor MCP, sin abrir puertos y sin claves. Es especialmente útil si `execute_luau` tiene permisos limitados. El complemento usa los permisos de plugin de Studio y requiere una acción manual para aplicar.

### Instalar el complemento opcional

Desde una carpeta nueva crea el archivo de código, un lugar de prueba y una petición. El complemento es el mismo para todos los proyectos. Las otras dos órdenes son para el ejemplo.

```bash
lunarc scene plugin -o LunarcScene.lua
lunarc scene demo -o Plaza.rbxlx
lunarc scene intent Banco --copy "Banco Este" --on Plaza \
  --beside Camino --side right --gap 1 --face Fuente --find-free -o Banco.json
```

1. Revisa `LunarcScene.lua`. El archivo contiene el panel, el cálculo geométrico y la operación con historial. Lunarc nunca lo instala por su cuenta.
2. Abre la carpeta de [plugins locales](https://create.roblox.com/docs/studio/plugins) desde el menú **Plugins** de Studio, mediante **Plugins Folder**. Copia allí el [archivo `.lua`](https://create.roblox.com/docs/release-notes/release-notes-659) revisado. En Vinegar y TuxBlox usa la carpeta del prefijo que abre esa instancia. Para un Studio remoto transfiere el archivo al equipo que ejecuta Studio. Una vez instalado, basta con compartir el JSON en cada propuesta.
3. Reinicia Studio y busca **Lunarc → Colocar** en la barra de plugins. Puedes desinstalarlo retirando el archivo con Studio cerrado. Para actualizar, genera otro archivo, compara el código y conserva una sola versión activa.

### Colocar el banco

1. Abre una copia de `Plaza.rbxlx` en edición y pulsa **Colocar**. Usa **Abrir JSON** para leer `Banco.json` desde el equipo de Studio. También puedes pegar la petición o pulsar **Ejemplo** con la plaza abierta.
2. Pulsa **Revisar**. La vista dibuja cajas de las piezas dentro de un [ViewportFrame](https://create.roblox.com/docs/reference/engine/classes/ViewportFrame) con su propia cámara. El verde indica la propuesta. El azul indica las referencias. Los obstáculos se muestran en naranja. Una flecha blanca marca el frente cuando se puede proyectar sobre X/Z. El panel no crea objetos temporales en Workspace.
3. Compara **Ver origen** y **Ver destino**. **Girar vista** y **Planta** cambian la cámara del panel. El encuadre se centra en el modelo en cada vista. Para medir el desplazamiento usa el plano SVG o las coordenadas.
4. Comprueba si la propuesta dice **Mover** o **Duplicar**, el nombre y la ventana. Pulsa **Aplicar en Studio** solo si coincide con el cambio deseado. Es una operación de edición real. Quedan activos el guardado automático y Team Create si los usas. Comprueba el lugar y usa **Deshacer** para revertir.

**Desde un agente de IA.** Pídele los argumentos JSON de `lunarc_place`. El complemento admite un objeto de hasta 12 KiB. Por ejemplo, pega lo siguiente para duplicar el banco cerca de la fuente.

```json
{"object":"Banco","copy":"Banco Este","on":"Plaza","near":"Fuente","face":"Fuente"}
```

`scene intent` prepara la petición sin explorar el lugar. El complemento resuelve las rutas en la ventana actual. No incluyas código, archivos de salida, una huella, `studio_id` ni la respuesta completa del agente. Al compartir peticiones, los nombres de los objetos sí son visibles.

**Desde el Explorador.** Con la entrada vacía selecciona el modelo y pulsa **Objeto**. Selecciona una base y pulsa **Apoyo**. Selecciona la fuente y pulsa **Cerca** y **Mira a**. **Frente** acepta una pieza o Attachment del modelo. **+Grupo** añade el segundo objeto. Cada botón actualiza el JSON. Para duplicar incluye `copy` antes de revisar. Si lo omites se mueve el original.

Cambiar el texto, cerrar el panel o iniciar Play invalida la revisión. Se comprueba otra vez la geometría antes de aplicar. Si el historial no está disponible, usa la alternativa con `--input` en un archivo local. La verificación automática simula los servicios de Studio. La apariencia y los permisos del complemento están pendientes de validación en Studio real.

## Trabajar en una ventana de Studio

La conexión directa es experimental. Necesitas el [perfil MCP de Studio](studio.md#elegir-la-conexión) del proyecto y una ventana en **modo edición**. Detén Play aunque esté en pausa. Usa una copia de prueba y conserva una versión anterior. Si estás en Team Create, los demás participantes pueden ver los cambios. Desactiva la sincronización que pueda sobrescribir los objetos mientras pruebas.

Abre `Plaza.rbxlx` en Studio. En la carpeta que contiene `lunarc.toml`, pide las ventanas disponibles y sustituye `ID` por el identificador íntegro de la correcta. Se exige el identificador aunque solo haya una ventana.

```bash
lunarc mcp test --require-tool execute_luau
lunarc mcp studios
ventana=ID
lunarc scene list --studio-id "$ventana"
accion=(scene place Banco --studio-id "$ventana" --on Plaza
        --beside Camino --side right --gap 1 --face Fuente --find-free)
lunarc "${accion[@]}" --preview Movimiento.svg --json
```

Este ejemplo **mueve el banco original**. Para duplicarlo añade `--copy "Otro banco"` al definir `accion`. Revisa el plano y comprueba la ventana. Si recibes `confirmation` y quieres ejecutar el cambio, repite la misma orden sin `--preview` y con la huella devuelta.

```bash
lunarc "${accion[@]}" --apply --confirm HUELLA --json
lunarc scene list --studio-id "$ventana" --find Banco
```

Comprueba `applied` y `history` con el valor `committed`. Revisa el resultado en 3D. Para revertir usa **Deshacer** en esa ventana. Lunarc no guarda ni publica el lugar. El guardado automático y la colaboración siguen las reglas de Studio.

### Permisos del agente

Elige una de estas configuraciones. Puedes añadir `--project RUTA` y `--timeout 45` a los comandos de escena. El tiempo predeterminado por sesión es de 30 segundos.

```bash
# Ver objetos y preparar propuestas
lunarc scene mcp --studio-id "$ventana" --config zed

# Autorizar cambios en esa ventana
lunarc scene mcp --studio-id "$ventana" --allow-edit --config codex
```

El servidor ofrece las mismas relaciones de la tabla anterior. Con `--allow-edit` el agente recibe la huella y puede aplicar la última propuesta sin otra aprobación. Cada petición de aplicación consume la propuesta. Para revisar personalmente cada cambio, omite ese permiso. Si el cliente también tiene el MCP general de Roblox o acceso al terminal, sus permisos son independientes. Puedes usar el servidor de escenas sin exponer `execute_luau` directamente al agente.

### Qué pasa si algo falla

1. Lunarc consulta `list_roblox_studios` y `get_studio_state`. Envía a `execute_luau` el cálculo incluido en Lunarc y los parámetros como datos. La consulta usa `Edit` y vuelve a comprobar el estado desde el motor. El código de la vista previa carece de la operación de escritura.
2. La confirmación depende del proyecto, la ventana, el objeto, las opciones y una huella de la geometría. Se recalcula antes del envío y dentro de Studio. Cambiar un tamaño, mover una pieza o sustituir el modelo invalida la operación. La huella cubre la geometría examinada y los objetos implicados. No cubre cada propiedad de la experiencia.
3. Si faltan permisos para identificar objetos, solo se permite previsualizar. Si Studio rechaza el inicio de [ChangeHistoryService](https://create.roblox.com/docs/reference/engine/classes/ChangeHistoryService), la colocación se detiene antes del movimiento. El acceso depende de la versión y los permisos del [MCP oficial](https://create.roblox.com/docs/studio/mcp). Puedes continuar con `--input` sobre un `.rbxlx`.
4. Si falla la comprobación tras mover, se intenta restaurar el modelo o retirar la copia y cancelar el registro. Un corte de conexión o un historial incierto exige revisar la ventana y el historial antes de repetir. Lunarc nunca reintenta la escritura por su cuenta.

Las pruebas automáticas ejecutan el Luau con Lune sobre una plaza real en formato XML y simulan las interfaces de Studio, el historial y el transporte. Queda por comprobar el acceso en una sesión real de Studio.

## Elegir el objeto y la relación

Las rutas parten de `Workspace`, sin el prefijo. Usa la ruta exacta devuelta por `scene list`. Si dos hermanos se llaman Pie, aparecen como `Banco/Pie#1` y `Banco/Pie#2`. Los caracteres `~`, `/` y `#` dentro del nombre se escriben `~0`, `~1` y `~2`. Usa comillas en la terminal. `--find` busca en los descendientes y `--under` restringe la búsqueda a una carpeta o modelo. Para paginar usa `--limit 12 --offset 12`.

| Intención | Opciones de `scene place OBJETO` |
| --- | --- |
| Mover el original | Omite `--copy`. El movimiento conserva las distancias entre las piezas. |
| Duplicar | `--copy "Otro banco"` crea un hermano nuevo. Los nombres repetidos se rechazan. |
| Apoyar sobre una pieza rectangular | `--on Base` centra la huella y alinea el eje vertical del pivote con la normal de la cara superior. Se admite una base inclinada. |
| Apoyar en una marca | `--on Base --at Marca` proyecta la referencia sobre la superficie. |
| Centrar entre dos referencias | `--on Plaza --from Plaza/Inicio --to Plaza/Fin` coloca el modelo en el punto medio. |
| Formar una fila | Añade `--copy Fila --count 3` al tramo. Se numeran las copias desde el inicio y se validan juntas. |
| Buscar cerca de un objeto | `--on Plaza --near Fuente --face Fuente` prueba las posiciones libres por distancia a la fuente. Equivale a `--at Fuente --find-free`. |
| Colocar al lado | `--on Base --beside Camino --side right --gap 1` mide un stud entre bordes. Los lados locales son `right` (+X), `left` (−X), `front` (−Z) y `back` (+Z). |
| Orientar | `--face Fuente` dirige el frente −Z del pivote. Usa `--turn 90` o `--turn 180` si la geometría mira por otro eje. Sin apoyo el objeto gira alrededor de su pivote. |
| Orientar una puerta | `--front Casa/Puerta --face Torre` toma como frente la dirección desde el centro de la casa hasta la puerta proyectada sobre el plano local X/Z. Admite una pieza o un Attachment del objeto principal. |
| Mover junto con otro objeto | `--with "Colisiones/02 Puente"` conserva el desplazamiento y la orientación relativos de ambos grupos. |
| Buscar sitio | `--find-free` prueba hasta 128 alternativas a lo largo del borde o 288 sobre la base. `--step` controla la separación en studs. La búsqueda es finita. Sin lado fijo se prueban las celdas de una cuadrícula de 17 × 17 desde la más cercana. |
| Conservar apoyos | `--keep-contacts` exige conservar el contacto con cada pieza externa detectada. Si se busca un sitio con `--find-free` o `--near`, descarta posiciones que separan esos contactos. |
| Encajar | `--snap Farol/Base --to Farola/Arriba` alinea ambos `Attachment`, que deben estar bajo piezas. `--opposed` gira el conector 180° sobre Y antes del encaje. |

Para pedir «cerca de la fuente y mirando hacia ella» usa `{"object":"Banco","on":"Plaza","near":"Fuente","face":"Fuente"}` con `lunarc_place`. Si el centro no da una dirección válida, Lunarc continúa con las otras posiciones. La distancia se mide hasta el centro proyectado de la referencia. Para controlar la separación entre bordes usa `beside`, `side` y `gap`.

Para probar el encaje en la plaza ejecuta lo siguiente.

```bash
lunarc scene place Farol --input Plaza.rbxlx --snap Farol/Base --to Farola/Arriba
```

## Mover también las colisiones de Blender

En la [maqueta de Costa](mapas.md#probar-con-dos-islas) el tablero del puente y su superficie transitable viven en dos modelos distintos. Para practicar usa una copia y ejecuta las órdenes desde la carpeta que contiene `Entrega`.

```bash
mapa="Entrega/Maqueta.rbxlx"
lunarc scene list --input "$mapa" --find Puente --json
lunarc scene list --input "$mapa" --under "Maqueta/02 Puente"
lunarc scene list --input "$mapa" --under "Colisiones/02 Puente"
lunarc scene place "Maqueta/02 Puente" --input "$mapa" \
  --with "Colisiones/02 Puente" --turn 90 --preview Ensayo.svg
```

![La rotación mueve juntas las cajas visibles del puente y las superficies de paso](escenas/Puente.svg)

La prueba gira el puente un cuarto de vuelta. **Ya no conecta las dos orillas**, aunque sigue cabiendo y las 21 piezas se mantienen juntas. Lunarc avisa de los dos contactos que se pierden. El naranja indica en qué piezas de las orillas apoyaba el puente.

Para evitar que el agente aplique este cambio pide «gira el puente solo si conserva los dos contactos». Puede usar `lunarc_place` con esta petición.

```json
{"object":"Maqueta/02 Puente","with":"Colisiones/02 Puente","turn":90,"keepContacts":true}
```

La terminal acepta `--keep-contacts` con la misma colocación. En este ejemplo devuelve `ok: false`, `reason: "lostContacts"` y las dos rutas, sin una confirmación que permita aplicarla.

- La herramienta reconoce la estructura de las maquetas de Lunarc con modelos de zona homónimos bajo `Maqueta` y `Colisiones` y marcadores `COL_` o `SPAWN_`. La respuesta sugiere `group` y `pairedWith`. Si se intenta mover solo una parte de la zona devuelve `linkedZone`. **El segundo grupo se debe indicar explícitamente**. En mapas reorganizados o en otros importadores hay que identificar manualmente los grupos.
- Revisa qué contiene cada modelo. Una zona puede incluir varios edificios, suelo, vegetación o apariciones. Si solo quieres mover una casa, sepárala con sus colisiones antes de continuar. `--with` admite dos objetos independientes sin relación de ascendencia. Con `--copy` deben tener padres distintos y ambos duplicados reciben el mismo nombre.
- La posición y la búsqueda toman en cuenta el conjunto de las piezas. El primer objeto determina el pivote de giro. La salida `forward` indica hacia dónde apunta el frente elegido, incluido `turn`. Para `--front` usa una marca apartada del centro. Si el modelo ya mira por el eje −Z, basta con `--face`.
- En Studio se solicita una sola entrada de historial para ambos grupos. En un lugar XML se comprueban los dos cambios antes de guardar la nueva copia. Editar la maqueta no cambia los GLB, `map.json`, el archivo Blender ni las mallas ya publicadas.
- En `scene list --json` y `lunarc_scene`, `support` indica si la forma es compatible con `on`. Comprueba que la superficie se pueda pisar en el juego. Una caja de la maqueta puede ser puramente visual.

## Proteger los contactos

Por defecto, una separación intencionada se puede aprobar. Por ejemplo, cuando encajas el farol en la farola tiene que dejar de tocar el suelo. Para ensayarlo usa el siguiente comando primero sin la última opción y después con ella.

```bash
lunarc scene place Farol --input Plaza.rbxlx \
  --snap Farol/Base --to Farola/Arriba --keep-contacts
```

- En una posición sin cruces, `contactCount` cuenta **piezas externas** con `CanCollide` que tocaban o solapaban una o más cajas del conjunto móvil con `CanCollide`. Dos patas sobre una misma losa cuentan como un contacto. Se comprueban las cajas orientadas con una tolerancia de 0,001 studs.
- Si se pierde alguno, `lostCount` indica cuántos y `lostContacts` recoge las primeras cinco rutas. El aviso también aparece en la consola, el plano y el complemento local generado con esta versión. Una copia deja intacto el objeto original y no admite `keepContacts`.
- Con `keepContacts` cada una de esas piezas tiene que seguir tocando alguna pieza móvil. Puede ser otra del mismo conjunto. Si el conjunto no tocaba ninguna al empezar, la opción no añade restricciones. Para exigir un apoyo nuevo usa `on`.
- Una punta, una esquina o un lateral que roce también cuenta. El cálculo no simula gravedad, materiales, grupos de colisión, mallas huecas, Terrain ni el espacio que necesita un avatar. Prueba el recorrido en Studio.

## Qué comprueba

- En local la herramienta lee copias `.rbxl` y `.rbxlx` de hasta 128 MiB. Para escribir una revisión necesitas `.rbxlx`. El original y los archivos existentes se conservan. Solo se ejecuta el código incluido en Lunarc.
- Un modelo puede tener `PrimaryPart`, un pivote desplazado o un centro implícito. El cálculo transforma sus piezas juntas. La nueva copia XML se abre otra vez para comprobar posiciones, tamaños y referencias de la pieza principal. Se rechazan enlaces simbólicos, objetos bloqueados y uniones detectadas con objetos externos. Para duplicar se requiere una jerarquía archivable sin scripts.
- La comprobación compara cajas orientadas por pieza, con una tolerancia de 0,001 studs. El contacto exacto es válido. Una pieza visible cuenta incluso con `CanCollide` desactivado. Las invisibles sin colisión se omiten como obstáculos. La huella completa debe caber en el apoyo.
- El terreno, la forma exacta de mallas, las uniones sólidas, los grupos de colisión, las animaciones y la accesibilidad de una ruta necesitan una prueba en Studio. El plano es una proyección sobre X/Z y puede recortar el entorno.
- Cada operación admite hasta 100 000 descendientes, 30 000 piezas en la escena, 512 en el modelo y tres millones de comparaciones. Divide un lugar grande si alcanzas un límite.
- `--json` devuelve `ok` y, según el caso, `reason`, `hint`, `blockers`, `confirmation` o `applied`. El código 0 indica éxito en la acción solicitada, el 1 una propuesta bloqueada y el 2 un problema de entrada o ejecución.
