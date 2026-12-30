# Revisar formas y texturas de Blender en Roblox

Si una pared llega blanca o desaparecen árboles, empieza por localizar **en qué paso cambió el mapa**. Conserva una copia del archivo editable y toma capturas de las piezas difíciles. Elige una medida conocida, como la altura de una puerta en studs. Usa los mismos dos puntos de referencia durante todo el proceso.

![Comparación de una textura de cuadros en Blender y en la reimportación del GLB](assets/fidelidad.png)

## Una prueba pequeña primero

Necesitas [Blender 4 o posterior](modelado.md#preparar-el-equipo), con glTF y Cycles para hornear o comparar. Los ejemplos usan un archivo de confianza y una colección llamada `Puerto`. Si no tienes esa colección, cambia el nombre u omite `--collection Puerto`. Los nombres de carpeta de salida deben ser nuevos.

```bash
lunarc model doctor
lunarc model map Mundo.blend --collection Puerto --dry-run
lunarc model map Mundo.blend --collection Puerto --bake 1024 --compare -o Prueba
lunarc context --from Prueba/map.json
lunarc model verify Prueba
```

1. Revisa el inventario de `--dry-run`. Si hay errores de material o geometría, resuélvelos antes de preparar todo el mapa. La revisión previa no renderiza, hornea ni guarda la entrega.
2. `--bake 1024` autoriza el horneado de las mallas identificadas. Lunarc conserva las imágenes directas de las mallas que ya encajan en glTF. Puedes omitir el horneado cuando la revisión no lo pida.
3. Abre `Prueba/Comparar.html` sin conexión. Mueve el separador sobre las uniones, amplía los bordes y cambia entre las dos vistas oblicuas y la superior. La vista de diferencias resalta los cambios. Pulsa **Ampliar el detalle** para centrar el cuadrado con la mayor diferencia. Comprueba que las caras ocultas en esas vistas estén bien en Blender y Studio.
4. Repite el proceso con el mapa y la escala elegidos. Para mapas grandes usa `--zones-only` y, si hace falta, `--timeout 900`. Añade `--strict` si quieres que también los avisos detengan la entrega.
5. Sigue [la guía de importación](mapas.md#importar-en-studio) con la subida a Roblox desactivada. Guarda una copia del lugar y [comprueba el montaje desde Linux](mapas.md#comprobar-una-copia-guardada). Conserva las capturas de Studio y contrasta el mismo detalle en la copia guardada.

## Calibrar el importador

**Sin instalar Blender.** Abre [docs/calibracion.html](calibracion.html) desde el clon local. En GitHub verás el código. Elige **Guardar GLB** para copiar el [archivo de referencia](assets/calibracion.glb) y sigue la guía en una copia de tu lugar. Registra los seis resultados y, si quieres, el lado del cubo y la distancia entre los centros de los postes. La tolerancia del 1 % es orientativa. **Guardar informe** exporta las observaciones en Markdown sin subir nada. Al recargar se borran las respuestas.

**Con Blender.** Para editar el patrón o comparar capturas, genera tu propia carpeta de control.

Antes de mover un mapa grande, comprueba qué conserva Studio con una escena de tamaño conocido. Desde v0.20.0 puedes crear este patrón de 13 mallas con imágenes empaquetadas. La primera prueba no necesita horneado. Usa una carpeta de trabajo nueva.

```bash
lunarc model new Patron.blend --template calibration
lunarc model map Patron.blend -o Control --compare --strict
lunarc model verify Control
```

![Patrón con cubo, postes, brújula, muestras de color, cúpula, tres relieves simulados y rejilla](assets/calibracion.png)

Abre `Control/Comparar.html` y selecciona **Planta**. Sigue [los pasos del importador](mapas.md#importar-en-studio) en una copia de Studio con `Control/Mapa.glb`. Usa metros y conserva la posición de escena. Desactiva la subida y la fusión de mallas. Mira desde arriba con la regla abajo. La imagen de esta guía es un render de Blender. El brillo y el tono dependen de la iluminación.

| Comprueba | Qué deberías ver | Si cambia en Studio |
| --- | --- | --- |
| Escala | Conjunto de 8 × 2 × 4 studs (X, Y, Z). Cubo de 1 × 1 × 1. Una marca larga por stud y cuatro intervalos por unidad. | Si todas las medidas tienen el mismo factor, comprueba las unidades antes de retocar las piezas. |
| Posiciones | Centros de los postes en (−3, 1.25, −1) y (3, 1.25, −1) studs. Distan 6 studs. | Si mantienen la distancia y se desplazan juntos, comprueba el origen de inserción. |
| Orientación y color | Punta roja hacia los postes (−Z). Flecha X hacia la rejilla (+X). Cuatro colores y cuatro grises de oscuro a claro. | Si solo gira el dibujo, revisa las UV. Para cambios de tono comprueba **Albedo**, tinte y espacio de color. |
| Transparencia | Se ve la placa dorada a través de tres ranuras. | Revisa el alfa de `ColorMap` y el modo `Transparency` de la rejilla. |
| Relieve | De izquierda a derecha, una cúpula de malla y tres simuladas. Solo la primera sobresale al mirar de perfil. La primera y la segunda responden a la luz desde el mismo lado. | Si la segunda parece hundida, revisa la [orientación de las normales](#si-el-relieve-se-ve-al-revés). |
| Rugosidad y metal | La tercera muestra es mate y la cuarta metálica. | Con iluminación lateral y reflejos visibles, revisa las imágenes de grises separadas en `RoughnessMap` y `MetalnessMap`. |

Guarda una copia del lugar como `Prueba.rbxlx` y ejecuta `lunarc model verify Control --input Prueba.rbxlx --check-textures`. Comprueba las referencias y el montaje. Para revisar los píxeles, [superpón una captura de Studio](#comparar-una-captura-de-studio) y alinea los dos postes. Una asignación presente puede contener una imagen equivocada.

Si el patrón también falla, corrige primero el ajuste que comparten las importaciones y prueba otra vez. Si el patrón se ve bien, vuelve a tu mapa y [compara la pieza afectada](#ampliar-una-pieza). El resultado del patrón solo cubre estos materiales y medidas. Para practicar el horneado, crea otra variante con `--textured` y expórtala a otra carpeta con `--bake 512`. Solo la base necesita un atlas.

## Cuando falta una textura

| Síntoma o aviso | Paso siguiente |
| --- | --- |
| Blanco o magenta, `MISSING_TEXTURE` | Usa **File → External Data → Report Missing Files**. Reenlaza las imágenes y empaquétalas. Revisa qué nodos alimentan el material activo. |
| `MAP_BAKE_REQUIRED` | El informe señala la malla y el motivo. Puede haber un patrón procedural, varias UV, coordenadas fuera de 0–1, operaciones intermedias o varios materiales. Hornea primero esa zona y amplía las uniones. |
| `MAP_SHADER` | Comprueba que la salida de superficie use un Principled BSDF directo. Revisa la capa UV que solicita cada nodo, incluidos los grupos. Elimina la ambigüedad entre salidas de Cycles y Eevee en la copia. Para UDIM, secuencias o vídeo prepara imágenes fijas por canal. Prepara a mano efectos como transmisión, volumen o desplazamiento. |
| `MAP_SAMPLING` | Revisa el espacio de color, los bordes de las UV, la interpolación y los colores de vértice. Compara el material en el dispositivo objetivo. |
| `MAP_CHANNEL` | Identifica la pieza y el canal. Revisa resolución, componentes, factores y empaquetado. Para rugosidad y metal usa mapas de grises o selecciona el componente apropiado. |
| El GLB tiene el dibujo, Studio no | Comprueba la asignación de `SurfaceAppearance` a cada `MeshPart`, el tinte, el modo alfa, el acceso al recurso y la calidad gráfica. Evita asignar la imagen de glTF con metal y rugosidad combinados a las dos propiedades de Studio. |

Roblox recomienda [un material y una UV por malla](https://create.roblox.com/docs/art/modeling/texture-specifications). Usa color en sRGB y mapas de datos con **Non-Color**. Conecta las normales OpenGL en espacio tangente mediante **Normal Map**. En [glTF](https://docs.blender.org/manual/en/5.2/addons/scene_gltf2.html), el verde contiene rugosidad y el azul metal. En Studio revisa [las propiedades de cada superficie](https://create.roblox.com/docs/art/modeling/surface-appearance) por separado.

### Si el color se oscurece

Las imágenes de color base y emisión de [glTF](https://github.com/KhronosGroup/glTF/blob/main/specification/2.0/Specification.adoc#materials) se interpretan en sRGB. Si una imagen de Blender usa valores lineales, copiar los mismos bytes puede oscurecer el resultado. Conservar el número de píxeles y la UV por sí solo no detecta ese cambio.

![El mismo azulejo en Blender, el GLB anterior oscurecido y la copia corregida](assets/color-lineal.png)

En esta vista oblicua del azulejo de prueba, la diferencia media de color pasó del 18,51 % al 0,87 %. Se usó una textura de 128 × 128 con `Non-Color` conectada al color base. Los tres renders se hicieron en Blender 4.3.2. Cada material puede dar resultados distintos.

- Si el original ya tiene el aspecto deseado, conserva su espacio de color. Ejecuta `lunarc model map Mundo.blend --dry-run`. La línea **Conversión a sRGB sin cambiar las UV** cuenta las piezas que se pueden adaptar sin crear un atlas.
- Para una imagen lineal de 8 bits conectada directamente al color o a la emisión, Lunarc convierte el RGB en una copia temporal. Mantiene la resolución, las UV y el alfa. Si el mismo nodo alimenta la rugosidad o el metal, esos canales siguen leyendo los datos originales. En el informe, `appearance.srgbMeshes` cuenta las mallas y `meshes[].appearance.toSRGB` indica los canales.
- Esta ruta admite `Non-Color`, `Raw` y `Linear Rec.709` con espacio de trabajo lineal Rec.709 y alfa recto o desactivado. Si la malla requiere horneado por otro motivo, Cycles evalúa el material completo. Sigue el diagnóstico para otros espacios de color e imágenes en coma flotante. Revisa a mano los valores HDR fuera de 0–1.
- Contrasta el albedo y la emisión por separado. Al convertir valores de 8 bits puede haber redondeo y cambios de filtrado en los bordes. Usa `--compare-mesh` con el nombre de la pieza. Evita volver a aplicar una corrección de gamma en Studio.

### Si la madera refleja como plástico

Prueba `lunarc lighting pbr Entrega/Mapa.glb --focus P1`. Elige la pieza en **Materiales** de `Vista.html`. Compara la rugosidad y la metalicidad con los mapas separados y revisa si el color por vértice multiplica el albedo. En la vista por piezas se oculta ese tinte para distinguir la geometría. [Prueba con el relieve de calibración](iluminacion.md#revisar-el-glb-antes-de-entrar-a-studio).

### Si el relieve se ve al revés

En `Vista.html` alterna entre **Albedo** y la vista iluminada. Si el dibujo sigue alineado y solo cambian los relieves, revisa `NormalMap` y las costuras en vez de volver a pintar el color. Usa una luz lateral y comprueba un detalle cuyo relieve conozcas, como el marco de una puerta. Si la imagen original viene de DirectX, convierte el canal verde a la convención OpenGL una sola vez en una copia.

Desde v0.19.0, `model map` incluye las [tangentes de glTF](https://github.com/KhronosGroup/glTF/blob/main/specification/2.0/Specification.adoc#meshes) en las piezas que llevan un mapa de normales. Las tangentes orientan el relieve sobre cada triángulo. Lunarc comprueba su número, longitud, perpendicularidad y signo antes de reimportar. Si `MAP_CHANNEL` indica tangentes no válidas, busca caras sin área o islas UV colapsadas y vuelve a desplegarlas. El visor utiliza las tangentes guardadas y estima la orientación con las UV para archivos anteriores. Studio puede recalcularlas durante la importación.

### Qué hace el horneado

Lunarc evalúa los modificadores y genera una UV de destino con **Smart UV Project** en una copia temporal de la malla. Cycles en CPU captura los valores de color, rugosidad, metal, emisión y opacidad necesarios sin incorporar la luz de la escena. Las normales usan la pasada de normales tangentes. Una máscara independiente se combina con el color. La malla resultante tiene un material y una UV. El original se conserva.

Las resoluciones admitidas son 128, 256, 512, 1024 y 2048 píxeles por lado y malla. Si ves costuras o falta detalle, aumenta la resolución de prueba o divide la pieza donde tenga sentido. Hace falta una capa UV libre para el atlas. Una UV nueva no recupera una asignación de imagen que ya faltaba en el original. Comprueba los motivos dependientes de cámara, tiempo, coordenadas o atributos de instancia.

El color y el índice del objeto se mantienen durante el horneado y en el render de referencia. Si varias piezas usan un único material con **Object Info → Color**, revisa al menos dos piezas de colores distintos. **Random** puede cambiar al duplicar el objeto. Fija el valor por pieza antes de exportar. Los efectos que dependen de la cámara o del rayo y las propiedades personalizadas del objeto o la instancia requieren preparar un valor o una textura fija en la copia. Lunarc los señala con `MAP_SHADER`.

Lunarc lee las imágenes PNG o JPEG integradas en el GLB generado y compara resolución y huellas de píxeles por canal a 8 bits, además de factores de material. En una malla horneada esa comprobación compara el atlas con lo guardado en el GLB. El aspecto del atlas frente al original se revisa con las vistas.

## Recuperar las imágenes para Studio

![Vista de materiales con imágenes de color, normales, rugosidad y metal](assets/materiales.png)

En `Vista.html` selecciona la zona, elige una pieza y pulsa **Albedo** para verla sin la luz de prueba. Si el dibujo ya está mal aquí, revisa las UV y el GLB antes de ajustar Studio. Abre **Materiales** y busca la pieza por nombre o identificador. Los botones guardan las imágenes localmente sin publicar recursos.

| Archivo o indicación | Uso en [SurfaceAppearance](https://create.roblox.com/docs/reference/engine/classes/SurfaceAppearance) |
| --- | --- |
| `ColorMap` | Color original del GLB con su alfa. Revisa el tinte y el factor de opacidad que indica el visor. |
| `NormalMap` | Archivo original cuando existe. Comprueba el sentido del relieve y su intensidad. |
| `RoughnessMap` y `MetalnessMap` | PNG de grises obtenidos de los canales verde y azul, respectivamente, con el factor de cada propiedad ya aplicado. |
| `EmisionRGB` | Referencia de color. Para `EmissiveMaskContent` prepara una máscara de grises y ajusta `EmissiveTint` y `EmissiveStrength`. |

Para color, rugosidad y metal constantes el visor puede generar una muestra plana. Si falta una normal no inventa relieve. Para recortes en el color usa `AlphaMode.Transparency`. Con `Overlay` aparece el color de la malla y con `Opaque` se ignora el alfa.

Después de importar, prueba `lunarc model verify Entrega --input Copia.rbxlx --check-textures`. `MAP_TEXTURE` indica una asignación ausente. `MAP_ALPHA` pide revisar la imagen y el modo de transparencia. Esta comprobación es local y [tiene límites](mapas.md#comprobar-una-copia-guardada). Mide la apariencia final y el rendimiento en Studio.

Si no hay `Vista.html` por el tamaño del mapa, puedes generar un visor por zona con `lunarc model view Entrega/zonas/Z003.glb -o Faro.html`. Revisa los [límites del visor](modelado.md#visor-3d-portátil) y recuerda que compartir el HTML incluye las imágenes y los datos de las mallas.

## Cuando falta una pieza o cambia su forma

- **Instancias.** Una malla con Geometry Nodes puede mostrar cientos de árboles y devolver solo el terreno al pedir su geometría. Prueba `--realize-instances --dry-run`. Lunarc añade un modificador final temporal a las mallas afectadas. Revisa `realizedInstances`, el consumo de memoria y el número de triángulos antes de exportar. Para otros tipos de instancia prepara una copia con geometría real en Blender.
- **Curvas y letras.** Prueba `--convert-curves` en curvas, superficies y texto estáticos. Revisa la resolución, la fuente, las tapas, el bisel y la silueta. Mantén aparte las animaciones, los rigs y las formas clave.
- **Subdivisión.** Con `MAP_VIEWPORT` iguala los niveles y la visibilidad de los modificadores en la copia. La exportación y el comparador usan la geometría evaluada de la vista activa. El render de producción de tu archivo puede usar otra configuración.
- **Inclinación heredada.** Al girar una pieza dentro de un grupo con escalas distintas por eje puede aparecer una cizalla. Al separarla del padre, una combinación de rotación y escala puede perder esa inclinación. Conserva la jerarquía. Desde v0.18.0, tanto las referencias de Cycles como el horneado conservan la matriz mundial completa.
- **Caras y normales.** Desde v0.41.0 la copia triangulada conserva las diferencias entre caras contiguas, incluso en biseles muy pequeños. En una cara de sombreado plano cuyos vértices se apartan del mismo plano, usa la normal de cada triángulo. Las diagonales de caras coplanares permanecen continuas. Las superficies suaves conservan las normales de cada esquina. Vuelve a generar las entregas afectadas. Con `MAP_WINDING` o `MAP_NORMALS` revisa la orientación, las normales personalizadas y las escalas negativas. Con `MAP_SHAPE` o `MAP_TRIANGLES` revisa la triangulación de los polígonos no planos. Usa `MAP_UV` para localizar una pérdida de coordenadas de textura.
- **Solo cambia en Studio.** Prueba las distancias de cámara, las opciones de detalle y la iluminación. Revisa el tamaño con el avatar y examina las colisiones aparte. Una caja de `Maqueta.rbxlx` solo aproxima la forma. La geometría detallada está en los GLB.

Después de reimportar cada GLB, Lunarc empareja los triángulos orientados aunque cambie el orden de los vértices. Compara las posiciones de las esquinas en metros, las normales y las UV disponibles. La tolerancia de posición por coordenada es el mayor valor entre 0,000005 m y la mayor coordenada absoluta de la pieza multiplicada por 0,0000005. La desviación máxima admitida es 0,5° en normales y 0,00002 en coordenadas UV. Con horneado se verifica la forma antes y después de crear el atlas y luego la nueva UV frente a la reimportada.

## Interpretar la comparación

Con `--compare` se renderizan seis imágenes en Cycles a 640 × 640 píxeles, con 12 muestras por píxel y tres cámaras ortográficas. Cada par usa el mismo encuadre y luz de prueba. Se compara la selección evaluada con el GLB reimportado, o con el conjunto de zonas si solo se exportaron por separado. No se incluyen los efectos del compositor ni el mundo de la escena original.

En `map.json`, `visual` contiene la diferencia media absoluta por vista. Para el color se multiplica RGB por la opacidad antes de comparar. La opacidad se mide también por separado. Solo cuentan píxeles visibles en al menos una de las dos imágenes. Los valores van de 0 a 1. El visor los expresa en porcentaje. Una vista vacía no tiene una medida válida. Puede haber diferencias por muestreo incluso si los materiales coinciden.

**Antes de compartir.** Desde v0.19.0, Lunarc retira de los renders de `model preview` y `Comparar.html` los campos de texto, EXIF y fecha del PNG que pueden incluir la ruta del `.blend`. Si generaste la comparación con una versión anterior, vuelve a crearla antes de enviarla. Revisa por separado las imágenes originales, los GLB y `Vista.html`. Pueden incluir nombres y metadatos de las texturas de origen.

### Localizar un cambio pequeño

Con **Ampliar el detalle** ves el cuadrado de 48 × 48 píxeles de mayor diferencia. Lunarc examina todas las posiciones posibles. Para cada píxel toma el mayor de dos valores, la diferencia media de los tres canales de color premultiplicado y la diferencia de opacidad. Calcula el promedio del cuadrado completo, incluido el fondo, para que un único píxel del borde no domine el resultado. Las coordenadas `detail.x` y `detail.y` parten de la esquina superior izquierda de la imagen de 640 × 640.

Si el albedo coincide y el reflejo cambia, mira la pieza en **Aristas** en `Vista.html`. En el [taller del remolcador](https://github.com/tuysh/lunarc/releases/tag/v0.41.0), el borde de la cubierta tenía una cara de 11 vértices en distintos planos. Con una sola normal para toda la cara, el mayor cambio local del reverso era del 8,34 % tanto a 1024 como a 2048 píxeles. Con la normal de cada triángulo bajó al 0,062 % a 1024 píxeles. Son medidas de esa pieza reimportada en Blender 4.3.2 con la cámara fija. Antes de ampliar una textura comprueba también el sombreado y la diagonal elegida.

### Comprobar límites de diferencia

Puedes establecer porcentajes máximos sobre una entrega existente, sin instalar Blender ni repetir el render. Este ejemplo usa 2 % para color, 0,5 % para opacidad y 5 % para detalle. Los tres son opcionales. Ajusta las tolerancias según la resolución, el material y una prueba que hayas revisado. Una textura lisa y una verja muy fina pueden necesitar límites distintos.

```bash
lunarc model verify Prueba --max-color-error 2 --max-opacity-error 0.5 --max-detail-error 5
lunarc model verify Prueba --max-detail-error 5 --json | lunarc context --from -
```

Se informa de la peor vista de cada medición solicitada. Si una vista supera el límite o no contiene píxeles visibles, la comprobación devuelve código 1 y conserva la entrega. La igualdad se acepta. En `map.json`, `visual` almacena fracciones. En el informe de verificación, `visualCheck.results` expresa los resultados en porcentajes. El detalle requiere una comparación generada con Lunarc v0.18.0 o posterior.

Los límites cubren las tres vistas de Blender de cada selección generada con `--compare`, `--compare-mesh` o `--compare-each`. Si añades `--input` para examinar una copia de Studio, los resultados de ese montaje se muestran por separado. Puedes [fijar la huella del manifiesto](mapas.md#comprobar-una-copia-guardada) al automatizar la comprobación de una entrega conocida.

### Ampliar una pieza

Una media baja puede esconder un cartel mal colocado o una puerta pequeña sin textura. Prueba la variante con materiales de Costa.

```bash
lunarc model new Costa.blend --template island --textured
lunarc model map Costa.blend --bake 512 --compare -o General --timeout 900
lunarc context --from General/map.json --focus Z003_0007
lunarc model map Costa.blend --bake 512 --compare-mesh "07 Puerta" -o Detalle --timeout 900
```

Elige el nombre exacto de la malla o su identificador en esa selección, por ejemplo `--compare-mesh Z003_0007`. Esta opción activa la comparación. Las tres cámaras muestran la pieza aislada y `visualFocus` identifica el objeto en `map.json`. El inventario y los GLB mantienen todo el mapa seleccionado. La medida solo describe la pieza aislada.

Usa `--compare-mesh` una sola vez. Si la opción aparece dos veces, incluso con `--dry-run`, Lunarc devuelve el código 2 antes de abrir Blender. Para comparar el mapa completo usa `--compare` sin filtros de pieza.

### Comparar varias piezas

Para comprobar la puerta del faro y su banderín en la misma entrega, indica sus nombres exactos o sus ID. Usa la misma escena, instante y colección en el plan y la entrega. Los ID pueden cambiar cuando cambie la selección.

```bash
lunarc model map Costa.blend --bake 512 --compare-each "07 Puerta" "12 Banderín" --dry-run --json > Plan.json
lunarc context --from Plan.json
lunarc model map Costa.blend --bake 512 --compare-each "07 Puerta" "12 Banderín" --timeout 1200 -o Piezas
lunarc model verify Piezas --max-color-error 2 --max-detail-error 5
lunarc context --from Piezas/map.json --focus Z003_0007
```

`--compare-each` admite entre 2 y 8 piezas distintas. El plan identifica cada pieza en el orden solicitado, sin renderizar. Un nombre ambiguo o repetido, incluso si se eligió también por ID, detiene la entrega. Evita mezclar esta opción con `--compare-mesh`. Lunarc exporta el mapa y hornea los materiales una vez. Para cada pieza añade seis renders. Si se agota el tiempo, amplía `--timeout` o elige menos piezas.

En `Comparar.html` usa **Pieza** y las flechas para cambiar de objeto sin perder el ángulo. En `map.json`, `visualComparisons` guarda `id`, `name` y las tres medidas en `views` de cada pieza. Con límites activos, `model verify` informa del peor ángulo de cada métrica **por pieza** en `visualCheck.meshes`. El total `visualCheck.failures` incluye todas las piezas y cada incidencia identifica `mesh` y `view`. Un fallo de una sola pieza basta para devolver código 1. Para comprobar estas entregas usa Lunarc v0.41.0 o posterior.

Una comprobación de geometría correcta y un porcentaje bajo tampoco garantizan la misma iluminación, compresión, transparencia o simplificación en Roblox. Solo una prueba en Studio, con el nivel de calidad y el dispositivo de destino, permite juzgar ese resultado.

## Comparar una captura de Studio

Usa `Comparar.html` de una entrega de confianza generada con `--compare` o `--compare-mesh` desde v0.19.0, o con `--compare-each` desde v0.41.0. Puedes abrirla en Linux o en el equipo de Studio. El visor funciona sin red. No requiere MCP.

1. Elige **Oblicua**, **Reverso** o **Planta**. En una copia de Studio, encuadra los mismos dos hitos. Para una pieza aislada, aparta de la vista los elementos que la tapan. Puedes hacerlo a mano o usar el [encuadre opcional](#repetir-el-encuadre-en-studio).
2. Captura solo el área 3D sin paneles, menús ni contornos de selección. En el visor, pulsa **Añadir captura de Studio** y elige un PNG o JPEG de hasta 16 MiB, 16 777 216 píxeles y 8192 píxeles por lado.
3. En **Superponer**, arrastra la captura o usa las flechas sobre la imagen. Mantén Mayús para moverla de diez en diez. Ajusta su tamaño hasta que coincidan dos referencias separadas. **Centrar** restaura el tamaño y la posición iniciales. Cambiar el zoom amplía las dos imágenes juntas.
4. Alterna **Blender** y **GLB** como referencia. Usa **Deslizar** para detectar dobles bordes y **En paralelo** para comparar los materiales. Si Blender y el GLB coinciden y solo cambia Studio, revisa primero el importador, `SurfaceAppearance`, los permisos y la calidad gráfica.
5. **Volver a las mediciones** conserva la captura en esa pestaña. Un punto verde indica qué vistas tienen imagen. Usa **Quitar** para descartarla. Recargar o cerrar la página descarta las capturas. El archivo HTML y `map.json` permanecen intactos.

El visor permite una captura por pieza y ángulo, con un límite total de 50 331 648 píxeles. Al cambiar de pieza conserva la vista elegida y recupera el ajuste de su captura. La comparación con Studio es visual. Las cifras y los límites de `model verify` siguen correspondiendo a los renders de Blender. No mezcles esas mediciones con las diferencias debidas a la proyección, iluminación o compresión del juego.

### Repetir el encuadre en Studio

Roblox ofrece la [cámara ortográfica](https://create.roblox.com/docs/workspace/camera) como función beta de Studio. Si está disponible, se encuentra en **File → Beta Features → Orthographic Camera**. El juego puede seguir usando perspectiva. Puedes usar la alineación manual sin activar la beta.

En **Encuadrar en Studio**, revisa el comando de la vista elegida. Si decides usarlo, ejecútalo en la barra de comandos de **una copia en modo edición** con el mapa en su posición original. El botón de copiar solo coloca texto en el portapapeles. Si el navegador no permite la copia, selecciona el código y cópialo manualmente.

El comando imprime en **Output** una orden para restaurar la cámara antes de cambiarla. Conserva la primera orden si pruebas varios ángulos y ejecútala en la misma ventana al acabar. Solo se ajustan la proyección, el encuadre y el foco de la cámara actual. El comando se detiene fuera de edición y cuando no detecta la función. No envía capturas ni publica recursos.

En cada entrada de `visual`, `studioCamera` recoge la matriz `cframe`, el punto de enfoque `focus` y la amplitud `span` en studs. La conversión de ejes es `X, Z, −Y`. El comando aplica la amplitud al [lado corto de la ventana](https://create.roblox.com/docs/reference/engine/enums/OrthographicMode) para que quepa el encuadre cuadrado. En una ventana panorámica se verá más escenario a los lados. El botón se omite si el tamaño queda fuera del [intervalo admitido](https://devforum.roblox.com/t/studio-beta-build-2d-isometric-and-top-down-games-with-orthographic-camera/4966772).

## Consultar la skill por tema

```bash
lunarc skills show lunarc-blender-map --reference materiales
lunarc skills show lunarc-blender-map --reference formas
lunarc skills show lunarc-blender-map --reference studio
```

En un proyecto de Lunarc, `lunarc skills install --only lunarc-blender-map --update` instala la [guía](../crates/lunarc/templates/skills/lunarc-blender-map/SKILL.md) y sus tres referencias o renueva una versión anterior intacta. Se conservan las personalizaciones locales.
