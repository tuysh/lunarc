# De Blender a Roblox Studio en Linux

Puedes crear un objeto, inspeccionarlo, generar una imagen y exportarlo sin abrir Studio. Con archivos GLB ya preparados puedes generar el [visor 3D](#visor-3d-portátil) incluso sin Blender. El flujo es local y no requiere una cuenta de Roblox.

## Preparar el equipo

Instala Blender 4.0 o posterior con soporte FBX, glTF y Cycles. En Ubuntu 24.04 puedes usar `sudo apt install blender python3-numpy`. Para una versión descomprimida, indica la ruta absoluta del ejecutable. Si ya tienes `blender` en el `PATH`, omite la primera línea.

```bash
export LUNARC_BLENDER="$HOME/Aplicaciones/blender/blender"
lunarc model doctor
```

Lunarc usa el Python de Blender y sus exportadores. La instalación normal de Lunarc no descarga Blender. El modo en segundo plano utiliza preferencias temporales, configuración de fábrica, ejecución automática de scripts desactivada y, desde Blender 4.2, el modo sin conexión. **Abre solo archivos de confianza.** Estas precauciones no aíslan Blender del resto del sistema de archivos.

## Trabajar con un mapa completo

Si ya tienes una escena en Blender, [prepara el mapa por zonas](mapas.md) con `lunarc model map Mundo.blend -o Entrega`. Para un archivo con varios estados, [elige escena y fotograma](mapas.md#elegir-una-escena-y-un-fotograma). Puedes probar un ejemplo de dos islas con `lunarc model new Mundo.blend --template island`. La maqueta de Roblox, los GLB y las indicaciones de importación se guardan en la carpeta nueva.

## Crear un modelo editable

Desde la terminal, dentro o fuera de un proyecto, crea una carpeta para las fuentes y otra para los resultados.

```bash
mkdir -p arte/fuentes arte/salidas
lunarc model new arte/fuentes/Faro.blend
lunarc model new arte/fuentes/Puente.blend --template bridge --palette alpine
lunarc model new arte/fuentes/Caja.blend --template crate --palette dusk
```

| Plantilla | Colección | Elementos editables |
| --- | --- | --- |
| `lighthouse` | `Lighthouse` | Escalinata, puerta, ojos de buey, barandilla, linterna y banderín |
| `bridge` | `Bridge` | Tablones, pilares, travesaños, cuerdas y anillos de latón |
| `crate` | `Crate` | Listones, herrajes, asas y una brújula en relieve |
| `island` | Partida, Puente, Faro y Bahía | Dos islas con vegetación, un recorrido y marcadores de colisión y aparición |
| `calibration` | Calibración | [Patrón de escala, UV, transparencia y relieve](fidelidad.md#calibrar-el-importador) con cuatro imágenes empaquetadas |
| `bird` | Escena principal | [Martín pescador](animaciones.md) con ocho huesos, dos acciones y una textura empaquetada |

Puedes combinar cualquiera de las seis plantillas con `harbor`, `alpine` o `dusk`. Cada malla tiene un nombre, un material y un mapa UV. Abre el `.blend` en Blender para modificarlo. Los comandos de Lunarc usan archivos de salida nuevos en carpetas existentes. Si ya hay un resultado con el mismo nombre, elige otro, por ejemplo `Faro-v2.glb`.

Desde v0.41.0, el explorador de archivos de las plantillas nuevas apunta a la carpeta del modelo. Así se evita guardar en esa vista la ruta personal del equipo que lo creó. Antes de compartir un archivo editado revisa también las imágenes externas y las rutas que hayas añadido.

### Probar vetas, pintura y relieve

Añade `--textured` a `model new` para editar los nodos en Blender. El faro incorpora estuco, pintura y vetas en la puerta. El puente y las cajas usan acabados de madera. La plantilla `island` también incluye agua en relieve. En `calibration`, el acabado se añade solo a la base. Las imágenes de referencia ya vienen incorporadas, incluso sin `--textured`. Los materiales de las otras piezas se mantienen sencillos.

```bash
lunarc model new arte/fuentes/Cedro.blend --template crate --textured
lunarc model map arte/fuentes/Cedro.blend --dry-run --bake 512
lunarc model map arte/fuentes/Cedro.blend -o arte/salidas/Cedro --bake 512 --compare
```

Prueba un cambio en el nodo **Tonos**. Exporta a una carpeta nueva y compara los resultados en `Comparar.html`. Para preparar la geometría detallada de un objeto suelto también se puede usar `model map`. Cambia el nombre de la carpeta de entrega en cada prueba.

## Conservar la animación de un rig

Crea un ave editable con `lunarc model new Ave.blend --template bird` o elige un `.blend` de confianza. Consulta [`model motion`](animaciones.md) para revisar una acción, comprobar el desplazamiento y exportar el modelo animado o el esqueleto para un rig existente.

## Revisar y exportar

```bash
lunarc model check arte/fuentes/Faro.blend
lunarc model check arte/fuentes/Faro.blend --collection Lighthouse --strict --json
lunarc model export arte/fuentes/Faro.blend -o arte/salidas/Faro.glb
lunarc model export arte/fuentes/Faro.blend -o arte/salidas/Faro.fbx
```

`check`, `export` y `preview` leen `.blend`, `.fbx` y `.glb`. Se evalúan las mallas visibles de la escena activa, con los modificadores del fotograma actual. Usa `--collection NOMBRE` para incluir solo una colección y sus subcolecciones. Los objetos ocultos en el visor o excluidos del render quedan fuera. Comprueba que el recuento coincide con lo que quieres llevar a Studio.

- El límite para una malla general es de [20 000 triángulos por malla](https://create.roblox.com/docs/art/modeling/specifications). El total del modelo puede ser superior. Define un presupuesto menor con `--max-triangles 5000` en `check` o `export`. Los accesorios y cuerpos de avatar tienen otros requisitos.
- Los errores incluyen mallas sin caras, texturas de archivo ausentes, escala cero y exceso de triángulos. Entre los avisos están las caras sin área, los bordes abiertos, la falta de UV, escalas negativas y varios materiales por malla. `--strict` convierte cualquier aviso en un fallo de revisión.
- En un `.blend`, el aviso `MATERIAL_PORTABILITY` identifica materiales que el exportador directo puede simplificar. Usa `--strict` para detenerte o [prepara una copia con horneado](fidelidad.md#qué-hace-el-horneado). Las instancias pendientes de Geometry Nodes bloquean la exportación directa.
- `model export` trabaja con mallas estáticas. Para conservar una animación esquelética utiliza [model motion](animaciones.md). Revisa las formas clave en su flujo específico de Blender. Las curvas y las instancias requieren conversión previa en una copia.
- Antes de guardar un GLB o FBX, Lunarc vuelve a abrir la exportación temporal. Compara el número de mallas, el total de triángulos y los límites espaciales. Si cambian los triángulos o los límites, o desaparecen todas las texturas, detiene la entrega. Es una revisión de geometría. Comprueba el aspecto final, los materiales, el pivote y las colisiones en el [importador de Studio](https://create.roblox.com/docs/art/modeling/3d-importer).

Con `--json` consulta `ok`, `meshes`, `meshCount`, `triangles`, `maxTriangles`, `armatures`, `bounds` e `issues`. Cada incidencia indica `severity`, `code`, `object` y `message`. Los límites y pivotes están en coordenadas de Blender, con Z vertical. En la exportación también encontrarás `reimport`, `output` y `bytes` cuando se haya generado el archivo. Los comandos de Blender admiten `--timeout` en segundos, con un valor inicial de 300 y `0` para desactivarlo.

## Renderizar una vista previa

```bash
lunarc model preview arte/fuentes/Faro.blend -o arte/salidas/Faro.png
lunarc model preview arte/salidas/Faro.glb --view front --transparent \
  --size 1024 --samples 64 -o arte/salidas/Faro-frente.png
```

La cámara ortográfica encuadra las mallas seleccionadas con iluminación de estudio en una escena temporal. Elige `iso`, `front`, `side` o `top`. El render usa Cycles en CPU. `--size` acepta entre 128 y 2048 píxeles por lado y `--samples` entre 1 y 512 muestras. Prueba `--size 384 --samples 8` para iterar con rapidez. En equipos sin OpenImageDenoise puedes subir el número de muestras para reducir el ruido. Una imagen ayuda a inspeccionar un problema incluso si la malla tiene avisos o errores.

## Visor 3D portátil

![Visor de Lunarc con el faro, la lista de mallas y las dimensiones del GLB](assets/modelado.png)

```bash
lunarc model export arte/fuentes/Puente.blend -o arte/salidas/Puente.glb
lunarc model export arte/fuentes/Caja.blend -o arte/salidas/Caja.glb
lunarc model view arte/salidas/{Faro,Puente,Caja}.glb -o arte/salidas/Taller.html
```

Abre el HTML en un navegador con WebGL 2. Puedes pasar un solo GLB o comparar varios en pestañas. El visor incorpora coordenadas, índices, nombres de malla, materiales y texturas compatibles. **Compartir el HTML también comparte la geometría y las imágenes incluidas.**

- Arrastra para girar, usa la rueda o dos dedos para cambiar el zoom y mantén Mayús mientras arrastras para desplazar. Con el lienzo enfocado también puedes usar las flechas, `+`, `-`, `R` para restablecer y Escape para soltar la selección.
- Selecciona una malla en el modelo o en la lista. **Aislar** centra la vista en esa pieza y muestra sus medidas. **Aristas** enseña la triangulación. **Piezas** distingue mallas que comparten colores. **Guardar PNG** descarga la vista actual.
- **Albedo** permite ver el color sin la luz de prueba. En [**Materiales**](fidelidad.md#recuperar-las-imágenes-para-studio) puedes descargar el color, las normales, la rugosidad y el metal. El visor usa iluminación propia y aproxima las transparencias por pieza. Los reflejos y las sombras del juego se revisan en Studio.
- Los GLB usan Y vertical. El botón **Metros** cambia a una referencia en studs usando [28 centímetros por stud](https://create.roblox.com/docs/physics/units). Comprueba la escala de importación de tu juego.
- El visor acepta triángulos estáticos sin compresión en GLB 2.0, con posiciones de precisión simple y un búfer binario interno. Las texturas deben ser PNG o JPEG integrados, con la primera UV sin transformar. No se solicitan archivos externos. Para mantener acotado el tamaño de la página, procesa hasta 80 MiB de archivos, dos millones de vértices, un millón de triángulos y 2048 primitivas por página. El límite de imágenes es 256 por página, hasta 4096 píxeles por lado y 67 108 864 píxeles en total. Divide el catálogo en varias páginas si hace falta. Sin WebGL 2 puedes leer los recuentos y las medidas.

## Llevar el modelo a Studio

Con el importador 3D puedes revisar escala, anclaje y colisiones. Para Open Cloud, consulta primero el tamaño, la huella del archivo y los [permisos de la ventana de Studio](studio.md#revisar-y-subir-un-modelo-desde-linux).

```bash
lunarc mcp upload arte/salidas/Faro.glb
lunarc mcp studios
lunarc mcp upload arte/salidas/Faro.glb --check
```

Ninguno de esos tres comandos publica el modelo. Si una carpeta compartida no aparece en la lista, revisa el [caso de `upload_directories` vacío](studio.md#si-studio-devuelve-una-lista-de-carpetas-vacía). Para que tu asistente conozca este flujo puedes [añadir solo la guía de modelado](skills.md) con `lunarc skills install --only lunarc-modeling`.
