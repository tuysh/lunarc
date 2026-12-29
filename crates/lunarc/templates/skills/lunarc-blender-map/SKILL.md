---
name: lunarc-blender-map
description: Pasar un mapa de Blender a Roblox Studio. Usar con escenas .blend, zonas GLB, escala, colisiones, streaming o secciones desplazadas al importar.
---

# De Blender a un lugar jugable

1. Trabaja sobre una copia de confianza. Elige dos hitos y una medida conocida en studs. Agrupa las mallas estáticas en colecciones por zona. Mantén un origen común y separa personajes, puertas animadas, scripts e iluminación.
2. Usa vacíos de tipo Cube llamados `COL_Suelo` o `SPAWN_Inicio` para superficies de colisión y aparición. Revisa `lunarc model map Mundo.blend --dry-run`. Si las zonas cuelgan de una colección, añade `--collection Mundo`. Para una unidad por stud usa `--studs-per-unit 1`. Evita convertir dos veces.
3. Corrige los avisos en la copia y repite con `-o Entrega` en lugar de `--dry-run`. Comprueba centros, tamaños y resultados de reimportación en `map.json`. Abre `Maqueta.rbxlx` por separado. Las cajas aproximan la geometría.
4. En una copia de Studio usa **File → Import**. Elige `Mapa.glb` o las zonas, nunca ambos. Desactiva **Upload to Roblox** para probar. Activa **Add to Workspace**, **Insert Using Scene Position**, **Set Pivot to Scene Origin** y **Anchored**. Usa metros y desactiva **Merge Meshes**.
5. Compara los hitos. Ofrece revisar la selección con `Comprobar.luau`. Sigue `IMPORTAR.md` para aplicar los volúmenes sin duplicar colisiones. Prueba con un avatar en las uniones, escaleras, reaparición y límites de streaming.
6. Distingue las comprobaciones locales de la partida real. No publiques recursos ni modifiques lugares compartidos sin autorización. Una subida MCP no coloca las piezas en Workspace.

[Importador](https://create.roblox.com/docs/studio/importer) · [Unidades](https://create.roblox.com/docs/physics/units)
