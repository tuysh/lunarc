# Llevar el mapa a Roblox Studio

Esta carpeta contiene geometría local. Las coordenadas de los GLB están en metros. `map.json` indica centros y tamaños en studs. Lunarc conserva un mismo origen para todas las zonas.

Antes de copiar los archivos, ejecuta `lunarc model verify .` desde esta carpeta y conserva la huella de `map.json` por separado. En el equipo de destino, si tienes Lunarc, repite con `lunarc model verify . --sha256 HUELLA`.

Si hay un `Comparar.html`, ábrelo sin conexión. Alterna entre las tres cámaras, amplía las costuras y mira la diferencia de opacidad. Son dos renders en Blender de la escena evaluada y de la reimportación. En Studio revisa también `SurfaceAppearance`, el color, las normales, la rugosidad, el metal y el modo alfa. La iluminación y la compresión pueden cambiar el aspecto.

## 1. Probar la distribución

Abre `Maqueta.rbxlx` como un lugar independiente. Usa una copia. El modelo `Maqueta` representa cada malla mediante una caja aproximada. La maqueta contiene únicamente instancias de Roblox y no necesita identificadores de recursos ni scripts.

<!-- LUNARC_MARKERS -->

## 2. Importar la geometría

Trabaja en otro lugar vacío o en una copia de seguridad. Usa **File → Import** y selecciona una sola de las opciones siguientes. Si importas el GLB completo y las zonas a la vez se duplicará el escenario.

<!-- LUNARC_FILES -->

En la cola de importación aplica los mismos ajustes a todos los archivos.

- Desactiva **Upload to Roblox** durante las pruebas locales. Antes de publicar confirma el propietario y los permisos de la experiencia.
- Activa **Add to Workspace**, **Insert Using Scene Position**, **Set Pivot to Scene Origin** y **Anchored**.
- En **Scale Unit** elige metros. Mantén **Merge Meshes** desactivado. Conserva los prefijos de nombre de las piezas. No muevas una zona al origen manualmente.

## 3. Comprobar el montaje

Selecciona el mapa o varias zonas importadas. Si quieres una comprobación automática, lee `Comprobar.luau` y pega su contenido en la barra de comandos de Studio en modo edición. Examina las mallas seleccionadas y avisa en Output de diferencias en centro, dimensiones y anclaje. No cambia el lugar. Con una sola zona es normal que el resto del mapa aparezca pendiente. Si se perdieron nombres, mide dos hitos manualmente y compara con `map.json`.

<!-- LUNARC_SIZE -->

También puedes guardar una copia del lugar en modo de edición y comprobarla con `lunarc model verify . --input Copia.rbxlx`. Usa `--zone Z001` para una zona y `--scope all` si también insertaste los marcadores. Si hay un desplazamiento o una escala común, comprueba el origen y las unidades antes de mover piezas. El archivo guardado permite revisar el montaje, pero los recursos visuales y las colisiones en movimiento requieren una prueba en Studio.

Añade `--check-textures` para detectar propiedades sin asignar y recortes que usan otro modo alfa. Se revisa la presencia de referencias, sin descargar recursos. Si falta una imagen, abre **Materiales** en `Vista.html` cuando esté disponible y busca la pieza por su identificador. Guarda las imágenes necesarias y asígnalas a las propiedades que indica el visor. Usa **Transparency** para que la parte transparente se vea a través de la malla. **Overlay** muestra el color de la pieza en esos puntos.

Comprueba uniones, colisiones, escalones y recorridos con un avatar. Repite la entrada y la reaparición con streaming si lo utilizas. La iluminación, el terreno nativo, los scripts y la jugabilidad se preparan en Studio. Un archivo local no concede permisos sobre un recurso de Roblox.

[Importador de Studio](https://create.roblox.com/docs/studio/importer) · [Unidades](https://create.roblox.com/docs/physics/units)
