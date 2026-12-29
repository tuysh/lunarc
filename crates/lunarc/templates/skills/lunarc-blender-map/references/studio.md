# Montaje, colisiones y prueba de juego

- Antes de transferir la carpeta ejecuta `lunarc model verify Entrega`. Guarda la huella de `map.json` aparte. En destino puedes repetir con `--sha256 HUELLA`. Una conexión MCP remota no copia los GLB.
- Importa en un lugar de prueba con `File → Import`. Elige metros en `Scale Unit`, activa `Add to Workspace`, `Insert Using Scene Position`, `Set Pivot to Scene Origin` y `Anchored`. Desactiva `Merge Meshes` y `Upload to Roblox`. Conserva los identificadores de piezas y modelos.
- Revisa la selección con el `Comprobar.luau` de tu entrega de confianza o guarda una copia local. Desde Linux usa `lunarc model verify Entrega --input Copia.rbxlx`. Añade `--root Mundo` para limitar la búsqueda a un único modelo o `--zone Z002` para revisar solo una zona. Si todas las piezas comparten un cambio, revisa unidades y origen antes de moverlas una por una.
- Añade `--check-textures` con una entrega de v0.17.0 o posterior. Si faltan referencias o cambia el modo alfa, consulta [materiales](materiales.md). El verificador no descarga las imágenes de Roblox ni garantiza que los permisos, la imagen y el muestreo sean correctos.
- En Blender, vacíos Cube llamados `COL_Suelo` y `SPAWN_Inicio` definen cajas sólidas y apariciones. En Studio coloca el modelo `Colisiones` una vez con las coordenadas originales. Añade `--scope all` a la comprobación del lugar. `--scope markers` sirve para probar `Colisiones.rbxmx` por separado.
- Evita superficies de colisión dobles. Verifica puertas, escalones y uniones con el avatar más alto y el más pequeño. Haz la ruta de ida y vuelta y reaparece. Si hay streaming, vuelve desde lejos con dos clientes.

El verificador local lee posiciones, tamaños y propiedades de los objetos guardados. Solo en Studio puedes comprobar la presentación final de los recursos, las colisiones durante el movimiento y la experiencia completa. Una subida con MCP no coloca piezas en Workspace.

[Importador](https://create.roblox.com/docs/studio/importer) · [Streaming](https://create.roblox.com/docs/workspace/streaming)
