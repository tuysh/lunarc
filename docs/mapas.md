# Pasar un mapa de Blender a Roblox Studio

Lunarc prepara mallas estáticas, comprueba la posición de cada pieza y genera una maqueta de Roblox con cajas para ensayar el recorrido. Puedes hacer todo el trabajo de preparación en Linux. La importación final de los GLB y la prueba con un avatar se hacen en Studio.

![Vista del mapa Costa en el visor local con los cuatro sectores, dimensiones en studs y centro de la escena](assets/mapas.png)

## Probar con dos islas

Necesitas [Blender 4 o posterior con glTF](modelado.md#preparar-el-equipo). Usa una carpeta de trabajo vacía. Si ya tienes un mapa de confianza, trabaja sobre una copia, omite `new` y cambia el nombre del archivo en los demás comandos.

```bash
lunarc model doctor
lunarc model new Costa.blend --template island
lunarc model map Costa.blend --dry-run
lunarc model map Costa.blend -o Entrega --strict
lunarc context --from Entrega/map.json
```

En Costa hay una zona de partida con dos cajas, un puente, el faro y la bahía. El mapa completo mide aproximadamente 92,86 × 44,13 × 50 studs en X, Y, Z. Abre `Entrega/Vista.html` para girar el mapa, ver cada zona y comprobar las medidas. Pulsa en una pieza para consultar su centro y elige **Aislar** para ver sus dimensiones. Puedes alternar entre metros y studs.

Si quieres probar materiales procedurales y revisar cómo cambia una pieza al hornearla, [crea la variante con `--textured`](fidelidad.md#ampliar-una-pieza). En esta versión de Costa, ocho mallas necesitan un atlas. Con `--bake 512` se guardan 24 canales de textura entre las ocho piezas.

Para que tu asistente conozca este procedimiento puedes instalar solo la [skill lunarc-blender-map](../crates/lunarc/templates/skills/lunarc-blender-map/SKILL.md) dentro de un proyecto de Lunarc.

```bash
lunarc skills show lunarc-blender-map
lunarc skills install --only lunarc-blender-map
```

Una petición de ejemplo sería «Usa lunarc-blender-map con la colección Mundo de costa.blend. Comprueba que la puerta mide seis studs, identifica zonas duplicadas y prepara una carpeta nueva para Studio. No publiques recursos».

## Elegir una escena y un fotograma

Supón que el archivo abre en un interior. En la escena exterior, el puente baja en el fotograma 34 y una señal se vuelve visible. Puedes extraer el paseo con el puente en esa posición sin volver a guardar el `.blend`.

```sh
lunarc model map Puerto.blend --list-scenes
lunarc model map Puerto.blend --scene "Exterior del puerto" --collection Paseo \
  --frame 34 --static-snapshot --dry-run --json > Plan.json
lunarc context --from Plan.json
```

`--list-scenes` indica la escena activa, el intervalo de reproducción, el fotograma guardado, los objetos y los marcadores de tiempo. Admite `--json` para [compartir el inventario con un agente](agentes.md#localizar-una-escena-en-blender). El nombre de `--scene` es exacto. Si omites la escena se usa la activa. Si omites `--frame` se mantiene el instante guardado de esa escena. El fotograma se evalúa antes de buscar la colección.

**Revisa qué se va a perder.** `--static-snapshot` acepta guardar únicamente la geometría de ese instante, incluidas las transformaciones de los padres y los modificadores evaluados. Conserva el `.blend` para seguir animando. El mapa carece de pistas, pesos y esqueleto. Ante rigs y formas clave se mantiene el aviso `RIGGED`, que bloquea la entrega con `--strict`. Elegir un fotograma por sí solo mantiene la protección habitual. Para simulaciones que dependen del recorrido de la línea de tiempo, guarda antes la caché en una copia y comprueba el resultado.

Si el inventario es correcto, conserva los mismos argumentos y cambia `--dry-run` por el destino. Añade `--bake` si el material lo necesita.

```sh
lunarc model map Puerto.blend --scene "Exterior del puerto" --collection Paseo \
  --frame 34 --static-snapshot --bake 512 --compare -o Entrega
lunarc model verify Entrega
```

En `Plan.json` y `Entrega/map.json` comprueba estos datos.

| Campo | Significado |
| --- | --- |
| `scene`, `viewLayer`, `frame` y `subframe` | Escena, capa de vista e instante que Blender evaluó. |
| `sourceObjects` | Objetos únicos de la colección y sus descendientes. Sin `--collection`, los de la escena. |
| `omittedObjects` | Objetos que quedaron fuera del inventario de mallas y marcadores. Incluye objetos ocultos, luces, cámaras y padres auxiliares. |
| `hiddenObjects` | Parte de los omitidos que está oculta por la vista o el render. No se suma de nuevo. |
| `animatedObjects` y `staticSnapshot` | Objetos seleccionados con animación, rig, formas clave o padres animados y permiso para congelar la pose. |

Si el cubo solo aparece en el fotograma 34, `MAP_EMPTY` en el 1 deja un informe con cero mallas y devuelve código 1. `MAP_COLLECTION` indica una colección ausente u oculta en esa escena. No se crea una carpeta de entrega vacía. Cuando no encuentres un objeto, revisa también su visibilidad en el render y la capa de vista.

### Comparar dos posiciones del mapa

```sh
lunarc model map Puerto.blend --scene "Exterior del puerto" --collection Paseo --frame 1 --static-snapshot -o Barcos
lunarc model map Puerto.blend --scene "Exterior del puerto" --collection Paseo --frame 34 --static-snapshot -o Peatones
lunarc model view Barcos/Mapa.glb Peatones/Mapa.glb --aligned -o Puente.html
```

Al cambiar entre las dos pestañas el visor conserva el centro, la rotación, el desplazamiento y el zoom. Si ambos archivos se llaman igual los numera en el orden del comando. Para que el puente cambie de posición respecto a la orilla, usa el mismo origen y escala en ambos GLB. Al aislar una pieza el visor ajusta el encuadre a la selección. Un visor con `--aligned` compara el espacio de los modelos, sin corregir ni modificar sus coordenadas.

## Preparar tu escena

1. Identifica dos hitos alejados y una medida conocida. Conserva el origen de la escena y la posición relativa de las zonas. Una colección hija por barrio o isla permite cambiar una zona sin exportar manualmente las demás.
2. Coloca en cada colección sus mallas y sus subcolecciones. Se usa la escena seleccionada y la visibilidad de su capa de vista. Las colecciones ocultas para render, los objetos ocultos y las luces o cámaras no generan mallas. Una pieza vinculada a dos zonas detiene la preparación para evitar duplicaciones.
3. Si tu árbol empieza por `Mundo` y contiene `Puerto`, `Bosque` y `Faro`, usa `--collection Mundo`. Cada colección hija visible forma una zona. Las mallas sueltas del nivel elegido se agrupan en otra zona. Los identificadores se asignan según el orden de nombres de las colecciones y objetos de esta exportación.
4. Comprueba UV, texturas y orientación de normales. Usa un material por malla cuando sea posible. El límite habitual es de 20 000 triángulos por malla. Puedes fijar uno menor con `--max-triangles 5000`. Para reducir el tamaño divide el mapa por zonas coherentes con el recorrido.
5. Conserva el archivo original si hay rigs, animaciones o formas clave. Para conservar una animación esquelética, [exporta la acción aparte](animaciones.md). Para una pose fija, [elige el fotograma](#elegir-una-escena-y-un-fotograma). En la copia estática puedes probar `--convert-curves` para curvas, superficies y texto o `--realize-instances` para instancias de Geometry Nodes en mallas. Revisa el número de triángulos, el fotograma activo y las diferencias de subdivisión entre la vista y el render.

Para [comprobar formas, UV y materiales](fidelidad.md) usa `--compare` en una exportación. Si aparece `MAP_BAKE_REQUIRED`, revisa los materiales indicados y prueba primero con una colección pequeña.

```bash
lunarc model map Mundo.blend --collection Puerto --bake 1024 --compare -o Prueba
lunarc model verify Prueba
lunarc context --from Prueba/map.json --focus Z001
```

Para [comparar varias piezas](fidelidad.md#comparar-varias-piezas) sin repetir la exportación sustituye `--compare` por `--compare-each A B` con sus nombres o ID. El plan con `--dry-run` permite confirmar la selección antes de renderizar.

### Escala, ejes y pivotes

Con unidades métricas o imperiales Lunarc toma la escala de la escena en metros por unidad. En una escena sin unidades se utiliza un metro por unidad. La conversión sigue la [referencia física de Roblox](https://create.roblox.com/docs/physics/units) de 28 cm por stud. Si acostumbráis a modelar con una unidad de Blender por stud, indica ese criterio explícitamente.

```bash
lunarc model map Mundo.blend --collection Mundo --studs-per-unit 1 --dry-run
lunarc model map Mundo.blend --collection Mundo --studs-per-unit 1 -o MiMapa
```

El valor explícito sustituye la conversión calculada. Con un factor `s`, el punto de Blender `(x, y, z)` pasa a `(x × s, z × s, −y × s)` en studs. Un poste situado en `(20, 50, 60)` con factor uno tendrá su referencia en `(20, 60, −50)`. El GLB siempre se escribe en metros. En Studio selecciona metros también al usar `--studs-per-unit 1`.

Lunarc evalúa los modificadores y las transformaciones de los padres en copias temporales. Las rotaciones y escalas quedan incorporadas a la geometría y se conserva la posición de cada origen. La jerarquía original se mantiene en el archivo editable de Blender. Después de exportar, vuelve a abrir cada GLB, compara sus límites y triángulos y revisa la posición de las mallas. `map.json` incluye el centro de la caja envolvente y el pivote de cada pieza. Pueden ser diferentes.

### Definir colisiones y apariciones

En Blender añade un vacío mediante **Add → Empty → Cube**. Nómbralo según su función y ajusta su posición y escala. El lado de la caja antes de aplicar la transformación mide dos veces el tamaño de visualización del vacío.

| Ejemplo | Resultado en Roblox |
| --- | --- |
| `COL_Suelo` | Pieza anclada y sólida sobre la que se puede caminar. |
| `COL_Rampa` | Caja girada que conserva la inclinación. Usa varios tramos para un puente curvo. |
| `SPAWN_Inicio` | `SpawnLocation` neutral. Mantén la cara superior horizontal y el eje Z hacia arriba. |

Los prefijos se aplican solo a vacíos de tipo cubo. Las mallas visibles se siguen exportando como geometría. Evita transformaciones reflejadas o con cizallamiento en estos marcadores. Para la maqueta, los lados de cada marcador deben medir entre 0,001 y 2048 studs.

Cuando hay al menos un `COL_`, los bloques que representan las mallas en la maqueta son visuales y solo los marcadores definen las colisiones. Cubre todo el recorrido, incluido el suelo bajo cada aparición. Sin `COL_` se usan las cajas de las mallas como aproximación sólida. Una caja que rodea una casa también puede cerrar su puerta. Es preferible marcar por separado suelo, laterales y dintel.

### Probar la escalera del faro

En una nueva escena de Costa, prueba la subida desde el puente hasta la puerta cerrada. En la maqueta debes pisar los cuatro volúmenes de `COL_Peldaño_0` a `COL_Peldaño_3`. En la copia con las mallas importadas revisa también los bordes de las piedras. Si la piedra y su caja están activas para colisión a la vez, prueba cada una por separado.

En v0.19.0 los marcadores de la plantilla usan la profundidad, la anchura y la altura de cada escalón. Con las unidades predeterminadas sus superficies superiores quedan en Y = 2,071, 2,929, 3,786 y 4,929 studs. El rellano llega al umbral. La puerta es decorativa. Comprueba la subida y la bajada con los avatares de tu juego.

La corrección solo se aplica al crear una isla nueva. Para conservar un mapa anterior, abre una copia y compara sus cuatro vacíos con los de otra escena creada con `lunarc model new Referencia.blend --template island`. Ajusta esos vacíos a tu geometría antes de volver a exportar. `model verify` compara el lugar guardado con los marcadores declarados. Una coincidencia indica que se respetó el montaje, aunque una caja mal situada en Blender seguirá mal situada en Studio.

## Revisar la carpeta nueva

| Archivo | Uso |
| --- | --- |
| `IMPORTAR.md` | Instrucciones adaptadas a esa entrega, con las dimensiones esperadas. |
| `Vista.html` | Visor con texturas y un panel para recuperar mapas PBR, disponible si la entrega cabe en los [límites del visor](modelado.md#visor-3d-portátil). El HTML contiene la geometría y las imágenes. |
| `Comparar.html` | Tres pares de renders del original y del GLB reimportado por selección, con mediciones, zoom y vista de diferencias. **Ampliar el detalle** enfoca la región con mayor cambio. Con `--compare-mesh` las vistas aíslan una sola pieza. Repetir la opción da un error antes de abrir Blender, también con `--dry-run`. Para comparar otra pieza por separado elige una carpeta de salida distinta. |
| `Maqueta.rbxlx` | Lugar independiente con bloques aproximados para probar escala, aparición y colisiones sin recursos publicados. |
| `Colisiones.rbxmx` | Modelo con los marcadores definidos en Blender. Solo aparece si hay marcadores. |
| `Mapa.glb` | Todas las mallas en un único archivo, salvo si usaste `--zones-only`. |
| `zonas/Z001.glb` y siguientes | Cada zona con mallas en el sistema de coordenadas del mapa. Con una sola zona basta `Mapa.glb`. |
| `map.json` | Correspondencia entre zonas y archivos, mallas, ejes, medidas, avisos, comprobaciones y huellas SHA-256. Las medidas en `studs` y en las mallas de `zones` usan ejes de Roblox. Los límites de origen usan ejes de Blender. |
| `Comprobar.luau` | Comprobador opcional de solo lectura para la barra de comandos de Studio. |

`--dry-run` revisa la escena sin exportar ni verificar una reimportación. `--strict` detiene la entrega si hay avisos. Sin esta opción siguen bloqueando los errores de geometría o pérdidas detectadas. En Linux la carpeta nueva aparece una vez completada la preparación. Usa otro nombre para una segunda versión.

Para un mapa grande, `--zones-only` evita el GLB conjunto. El tiempo de Blender se puede ampliar con `--timeout 900`. Si cambia el orden de nombres, coteja de nuevo las zonas en `map.json`. Los códigos de una entrega no son identificadores permanentes.

Para [colocar objetos por referencias](escenas.md), usa `lunarc scene list --input Maqueta.rbxlx` y explora el árbol antes de elegir el apoyo. Cada pieza de la maqueta aproxima el volumen de una malla. Un cambio en una copia de la maqueta solo afecta a esa copia. Para modificar los objetos importados trabaja sobre el lugar de Studio guardado después de la importación.

Si mueves una zona de la maqueta, [incluye sus colisiones con `--with`](escenas.md#mover-también-las-colisiones-de-blender). En Costa, `Maqueta/02 Puente` y `Colisiones/02 Puente` tienen que moverse juntos. Para orientar el frente de una casa hacia otro objeto usa una pieza de la puerta con `--front` y la referencia con `--face`.

## Importar en Studio

1. Abre `Maqueta.rbxlx` por separado. Prueba el recorrido y registra dos referencias de posición. La maqueta y `Colisiones.rbxmx` no llevan scripts. La primera representa la geometría con cajas y sirve para comprobar el diseño general.
2. En una copia de prueba del lugar de destino, usa **File → Import**. Elige `Mapa.glb` o los GLB de `zonas/`. Usar las dos opciones a la vez duplica el escenario.
3. En el [importador de Studio](https://create.roblox.com/docs/studio/importer) desactiva **Upload to Roblox** para iterar sin añadir el modelo al inventario. Activa **Add to Workspace**, **Insert Using Scene Position**, **Set Pivot to Scene Origin** y **Anchored**. Usa metros para **Scale Unit** y deja **Merge Meshes** desactivado. Conserva los nombres de las piezas.
4. Selecciona los modelos importados. Si quieres comprobarlos, revisa el contenido de `Comprobar.luau` y pégalo en la barra de comandos con Studio en modo edición. El informe de Output compara centros, tamaños, anclaje y asignaciones de textura previstas. Usa una tolerancia de 0,05 studs o el 0,1 % de la diagonal de cada pieza, lo que sea mayor. Los objetos sin identificador y las zonas sin seleccionar quedan pendientes.
5. Si preparaste colisiones, copia el modelo `Colisiones` desde la maqueta conservando su posición o inserta `Colisiones.rbxmx` una vez. Comprueba las posiciones del inventario JSON después de insertar. En las mallas que ya están cubiertas por cajas revisa `CanCollide` para evitar dobles superficies.
6. Prueba la primera aparición, el salto, las pendientes y las uniones. Recorre el mapa en ambos sentidos con dos clientes y vuelve a aparecer. Si usas [streaming](https://create.roblox.com/docs/workspace/streaming), revisa las entradas desde lejos. Comprueba texturas, iluminación y materiales en el dispositivo de destino.

Una subida de Open Cloud crea un recurso permanente cuando se acepta. La colocación en Workspace es un paso aparte. Si quieres usar MCP, revisa primero [la ventana y los permisos de Studio](studio.md#revisar-y-subir-un-modelo-desde-linux). Para pasar archivos desde Linux a otra computadora, copia la carpeta de entrega explícitamente. La conexión SSH para MCP no comparte archivos.

Si el resultado en Studio difiere del original, [añade una captura local](fidelidad.md#comparar-una-captura-de-studio) a `Comparar.html` y alterna entre Blender y el GLB. El comando de encuadre es opcional y cambia la cámara del editor. `Comprobar.luau` sigue siendo una comprobación de solo lectura.

Para comprobar las vistas de la exportación sin volver a renderizar, prueba `lunarc model verify Prueba --max-color-error 2 --max-detail-error 5` sobre una carpeta `Prueba` generada con `--compare`. Los [límites de diferencia](fidelidad.md#comprobar-límites-de-diferencia) se expresan en porcentaje y se aplican en cada vista.

## Comprobar una copia guardada

Antes de trasladar la carpeta, ejecuta `lunarc model verify Entrega` y guarda aparte la huella de `map.json`. En destino puedes repetir el comando con `--sha256 HUELLA`. Lunarc comprueba tamaños y huellas de los archivos del inventario. Esta parte funciona sin Blender, Studio ni conexión. Una carpeta y su inventario pueden cambiar juntos. Usa una huella que hayas obtenido por una vía de confianza.

Para revisar el montaje, guarda una copia local del lugar o modelo de Studio y usa [Lune](https://lune-org.github.io/docs/). Se aceptan `.rbxl`, `.rbxlx`, `.rbxm` y `.rbxmx` de hasta 512 MiB. Lunarc lee los datos sin ejecutar los scripts de la copia. Prueba los ejemplos que correspondan a tu entrega.

```bash
lunarc model verify Entrega --input Copia.rbxlx
lunarc model verify Entrega --input Copia.rbxlx --check-textures
lunarc model verify Entrega --input Barrio.rbxm --zone Z002
lunarc model verify Entrega --input Copia.rbxlx --root Mundo --scope all
lunarc model verify Entrega --input Entrega/Colisiones.rbxmx --scope markers
```

Por defecto se revisan las mallas (`--scope meshes`). `--scope markers` solo examina colisiones y apariciones. `--scope all` incluye las dos clases de piezas. El valor de `--root` debe coincidir con un nombre único. Los prefijos de zona y malla se buscan también en el modelo padre del importador. El resultado indica piezas ausentes, repetidas, sin anclar o con dimensiones o centros incorrectos. Los marcadores también deben mantener su orientación y propiedades de juego.

Con `--check-textures` y una entrega de v0.17.0 en adelante, se comprueba que las piezas encontradas tengan referencias en los canales de imagen previstos por `zones[].meshes[].textureChannels`. Las propiedades constantes no requieren textura. Se revisan el color, las normales, la rugosidad, el metal, la máscara de emisión y el modo alfa cuando corresponde. Se admite `TextureID` para color si falta `SurfaceAppearance`. Para entregas anteriores vuelve a generar el mapa o usa la verificación sin esta opción. No se aplica a `--scope markers`.

El informe identifica referencias ausentes o problemas con el modo alfa. [Recupera los mapas de la pieza](fidelidad.md#recuperar-las-imágenes-para-studio) si hace falta. Una referencia guardada puede apuntar a una imagen equivocada o sin permisos. Lunarc no consulta Roblox ni lee las imágenes alojadas allí.

Si varias piezas muestran la misma transformación, el informe estima un factor y un desplazamiento en studs. Revisa primero las unidades y la posición de escena. Una comprobación satisfactoria no examina píxeles, caras de los recursos alojados en Roblox ni la experiencia en movimiento. Para revisar esos aspectos vuelve a Studio.
