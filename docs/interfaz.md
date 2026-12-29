# ¿Se puede jugar con esta interfaz en un móvil?

Un botón puede caber en escritorio y quedar bajo el borde de la cámara en un móvil girado. Para comprobarlo, Studio calcula la interfaz con las fuentes, restricciones y componentes del juego. Lunarc recoge las medidas de los controles que elijas. En Linux puedes comparar las pantallas sin conexión, ver dónde empieza el problema y pasarle a un agente solo el diagnóstico.

## Probarlo en un minuto sin Studio

Desde una carpeta con permiso de escritura, elige una carpeta de salida que aún no exista.

```bash
lunarc ui check --example --min-screens 4 --min-button 44 -o Ejemplo
```

El ejemplo devuelve **1** a propósito. Abre `Ejemplo/Comparar.html` en el navegador, activa **Solo con avisos** y selecciona los dos controles.

- **C1 · Comprar** sale 12 px por la derecha de la zona segura en el móvil horizontal. Compara con la tableta. Revisa si el marco del botón usa todo el ancho de pantalla o el del área disponible para el jugador.
- **C6 · Descripción** tiene `TextFits` desactivado en el móvil vertical. Prueba una altura automática y una traducción más larga. Comprueba que el botón de compra sigue accesible al crecer el texto.

Son datos simulados. Los 44 px son el mínimo elegido para este ejercicio. Puedes cambiarlo o prescindir de él.

## Medir el contador del tutorial

En un proyecto nuevo creado con `--template tutorial`, usa Luau o TypeScript. Desde el directorio del juego, ejecuta lo siguiente.

```bash
lunarc build
lunarc ui probe Mision/Progreso -o Medir.luau
```

1. Revisa `Medir.luau`. La consulta comprueba que está en el cliente de Studio durante Play. Lee las medidas una vez y escribe una línea en Output. No instala scripts ni lee el valor de `Text`.
2. Abre `dist/main.rbxlx` o el lugar sincronizado por Rojo. En **Play** con un jugador, salta a la meta. Espera a que aparezca el mensaje de victoria. Si usas un tutorial de antes de v0.27.0, comprueba si la ruta es `Mision/TextLabel`.
3. Selecciona la vista **Cliente**. Pega la consulta completa en la barra de comandos de Studio y ejecútala. En Output, copia la línea desde `LunarcUI1` hasta la última llave del JSON, sin los campos de hora, origen ni ubicación. Guárdala en un archivo de texto UTF-8, `Medidas.log`.
4. Usa el [simulador de dispositivos](https://create.roblox.com/docs/studio/device-simulator) de Studio para cambiar al móvil vertical, móvil horizontal y tableta. En cada tamaño, lleva el juego al mismo estado, espera a que termine el diseño y vuelve a ejecutar la consulta. Añade una línea por tamaño a `Medidas.log`.
5. Si Studio está en otro equipo, basta con transferir esas líneas. En Linux, ejecuta el comando y abre `Pantallas/Comparar.html`.

```bash
lunarc ui check Medidas.log --min-screens 4 -o Pantallas
```

Al cambiar el diseño, vuelve a medir con las mismas rutas, orientación, idioma y estado. Guarda el nuevo informe en otra carpeta. Conserva el anterior para poder comprobar el cambio.

## Recorrer varias pantallas en una sola partida

Si Studio permite [controlar el simulador desde Luau](https://create.roblox.com/docs/reference/engine/classes/StudioDeviceSimulatorService), puedes medir la ventana actual, un móvil vertical y horizontal y, opcionalmente, una tableta. Elige una escena quieta. Los cambios de orientación o dispositivo pueden hacer que el juego reconstruya la interfaz o reaccione a otra modalidad de entrada.

1. En Linux, genera `lunarc ui devices -o Dispositivos.luau`. Revisa el contenido y ejecútalo en la barra de comandos de Studio. La consulta solo lee los ID del simulador. Elige un móvil y una tableta de la lista local.
2. Sustituye los dos valores de ejemplo por los ID exactos, incluidos los espacios. Omite `--tablet` si quieres tres mediciones.
3. En Play, usa el **cliente** con el simulador desactivado. Revisa y ejecuta `Recorrido.luau` una vez. Espera a que termine sin tocar el simulador. Guarda las líneas `LunarcUI1` juntas en `Recorrido.log`.
4. Compara con `lunarc ui check Recorrido.log --min-screens 4 -o Pantallas`. Usa 3 si has omitido la tableta. En ambos casos se comprueban los tamaños realmente recibidos.

```bash
lunarc ui sweep Mision/Progreso --phone 'ID del móvil' --tablet 'ID de tableta' -o Recorrido.luau
```

El recorrido espera un cambio de tamaño y tres mediciones iguales seguidas en la orientación solicitada, con la proporción de la resolución del simulador. Cada línea incluye un identificador aleatorio temporal del recorrido, su posición y el número de pantallas previstas. Si solo copias algunas líneas, `ui check` exige todos los tamaños previstos incluso si omites `--min-screens`. No mezcles líneas de distintas ejecuciones. Si dos dispositivos tienen el mismo tamaño, compáralos por separado con `ui probe --label`. Si un ID falta o ya hay un dispositivo activo, se detiene antes de hacer cambios. Tras empezar, intenta detener su simulación incluso si falla una medición. Solo entrega resultados después de comprobar la vuelta a la ventana normal. Si cierras Play a mitad o falla la restauración, comprueba la barra del simulador. Con una interfaz animada, una versión anterior de Studio o permisos insuficientes, usa la consulta individual `ui probe`.

### Usar el MCP de Studio

Añade `--return` a `ui devices`, `ui probe` o `ui sweep` para generar Luau que devuelve un resultado en lugar de imprimirlo. Un agente con acceso al [MCP de Studio](studio.md) puede pasar el código revisado a [`execute_luau`](https://create.roblox.com/docs/studio/mcp) en el cliente de la sesión elegida con `datamodel_type` igual a `Client`. Confirma la ventana y acuerda el cambio temporal de dispositivo antes de usar `sweep`. Pasa el texto devuelto, con sus saltos de línea y sin el envoltorio JSON del protocolo, a `lunarc ui check - --min-screens 4` si usaste tableta, 3 si solo usaste el móvil o 1 para una medida individual. El MCP local de Lunarc solo consulta informes ya guardados.

## Elegir los controles de tu juego

Empieza en el `ScreenGui` que aparece bajo `Players → tu jugador → PlayerGui`. Usa los nombres exactos de cada instancia, separados por `/`. En este ejemplo se miden dos botones y un texto.

```bash
lunarc ui probe Puerto/Puesto/Comprar Puerto/Puesto/Salir \
  'Puerto/Puesto/Descripción' --label 'Móvil horizontal' -o Movil.luau
lunarc ui check Escritorio.log Movil.log --min-screens 2 --min-button 44 --json -o Tienda
```

- Elige de 1 a 12 controles. Se permiten contenedores `Folder` y `GuiObject` entre el `ScreenGui` y el control. Omite `PlayerGui/`. Una ruta admite hasta 160 bytes. Evita nombres duplicados, barras en los nombres y datos de personas.
- Sin `--label`, el tamaño da nombre a la pantalla y puedes repetir la misma consulta. Para comparar dos estados del mismo tamaño, genera una consulta por etiqueta. Cada etiqueta debe ser única y admite hasta 32 bytes. Dos etiquetas con las mismas dimensiones cuentan como un solo tamaño en `--min-screens`.
- Usa las mismas rutas en el mismo orden. Se admiten entre 1 y 6 mediciones en total. Puedes combinar registros con líneas `LunarcUI1`, registros de Studio con `[FLog::Output]` y un JSON de medición sin prefijo por archivo. El máximo es 16 MiB entre todas las entradas y 32 KiB por medición. Con `lunarc ui check -` puedes leer de una tubería.
- Elige una carpeta nueva bajo un directorio existente, sin enlaces simbólicos. El informe y el comparador contienen los nombres elegidos. Evita versionarlos si son privados. `ui.json` contiene el resultado del análisis. Conserva las líneas de entrada para volver a calcularlo con otros umbrales.

## Leer el resultado

| Código de salida | Estado de `ui check --json` | Interpretación |
| --- | --- | --- |
| 0 | `clear` | Las comprobaciones elegidas pasaron en las mediciones recibidas. |
| 1 | `review` | Al menos un control requiere revisión o faltan tamaños distintos. Se genera el informe. |
| 2 | `invalid` | Hay datos incoherentes, una línea incompleta u otro error de lectura o escritura. Repite la medición afectada. Los errores de sintaxis de la CLI se muestran en la terminal. |

Cada ruta recibe un identificador en el orden de la consulta, de `C1` a `C12`. `issues[].screen` empieza por 1. Las cajas de `views` se expresan como `[x, y, ancho, alto]` en píxeles de UI desde la esquina superior izquierda de la pantalla completa. `edges` indica cuánto sobresale cada borde en el orden izquierda, arriba, derecha, abajo. Las comparaciones geométricas admiten medio píxel para evitar ruido de redondeo.

| Aviso | Qué revisar |
| --- | --- |
| `unsafe` | La caja sale de la zona segura de la interfaz de Roblox. Un fondo decorativo puede hacerlo a propósito. Prueba el control que recibe el toque. |
| `clip`, `scroll` | Hay recorte por la pantalla o un contenedor. En una lista, mide de nuevo tras desplazarte y comprueba que se puede alcanzar la acción. |
| `text`, `empty` | El texto no cabe según `TextFits` o una dimensión vale cero. Revisa textos largos, `AutomaticSize` y los límites del contenedor. |
| `disabled`, `size` | El botón tiene `Active` o `Interactable` desactivado o algún lado es menor que `--min-button`. El umbral predeterminado es 0 y el máximo 512. |
| `overlap` | Se cruzan las partes visibles de dos botones activos seleccionados. Prueba qué botón responde en la intersección. |
| `missing`, `ambiguous`, `hidden` | Revisa nombres, hermanos duplicados, visibilidad y el momento de la medición. |
| `rotated`, `unsupported` | Hay una rotación o un tipo de objeto que el comparador no puede medir. Revísalo en Play. |
| `coverage` | Faltan tamaños distintos para alcanzar `--min-screens`. El valor predeterminado es 1. |

### Contrastar con una captura

Amplía una pantalla y añade un PNG o JPEG de **toda el área de juego**, sin el marco de Studio. Se admite hasta 12 MiB, 32 megapíxeles y una diferencia de proporción del 0,5 %. El navegador superpone las medidas a la imagen y la descarta al cerrar. **Guardar informe** descarga medidas y avisos. Las imágenes quedan fuera del archivo y del MCP.

La consulta usa [GetInsetArea](https://create.roblox.com/docs/reference/engine/classes/GuiService#GetInsetArea) para trasladar [AbsolutePosition](https://create.roblox.com/docs/reference/engine/classes/GuiBase2d#AbsolutePosition) desde el origen de la interfaz a la pantalla completa una vez. Se comprueban [ClipToDeviceSafeArea](https://create.roblox.com/docs/reference/engine/classes/ScreenGui#ClipToDeviceSafeArea), [ClipsDescendants](https://create.roblox.com/docs/reference/engine/classes/GuiObject#ClipsDescendants), [AbsoluteWindowSize](https://create.roblox.com/docs/reference/engine/classes/ScrollingFrame#AbsoluteWindowSize) y [TextFits](https://create.roblox.com/docs/reference/engine/classes/TextLabel#TextFits).

Las cajas rectangulares dejan fuera el orden visual, las oclusiones de otros objetos, la transparencia por píxel, la legibilidad, el foco y la respuesta real al tacto. Prueba esos aspectos en Play y en hardware representativo. Una captura de emulación sigue siendo una medición en emulación.

## Ayuda de un agente

```bash
lunarc context --from Pantallas/ui.json --focus C1 --max-bytes 512
lunarc agent --config codex --ui Pantallas
lunarc skills show lunarc-ui
```

El [MCP local](agentes.md#revisar-la-interfaz) expone `lunarc_ui` solo si autorizas `--ui`. El resumen contiene etiquetas de pantalla e identificadores. Al pedir `{"focus":"C1"}` el agente también recibe la ruta del control si cabe en el presupuesto. El estado general incluye el resto de la revisión. El agente puede consultar todos los controles uno a uno. Elige nombres neutros y trata las etiquetas como datos del juego.

Las consultas vuelven a calcular los avisos desde las medidas y rechazan conclusiones contradictorias. El archivo se puede editar. Ni la marca de ejemplo ni un resultado favorable acreditan el origen de los datos.
