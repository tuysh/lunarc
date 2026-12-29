---
name: lunarc-blender-map
description: Pasar un mapa de Blender a Roblox Studio y diagnosticar texturas perdidas, materiales, cambios de forma, escala, colisiones o zonas desplazadas.
---

# De Blender a Studio

1. Trabaja sobre una copia de confianza. Anota dos hitos y una medida en studs. Guarda capturas. Conserva el origen y agrupa mallas estáticas por colecciones. Separa rigs y animaciones.
2. Ejecuta `lunarc model map Mundo.blend --dry-run`. Si procede añade `--collection Mundo` o `--studs-per-unit 1`. Comprueba las piezas ocultas. Consulta [formas](references/formas.md) si cambian una curva, silueta, normal o modificador.
3. Revisa las imágenes y los canales de cada material. Studio espera un material y una UV por malla. Con `MAP_BAKE_REQUIRED` consulta [materiales](references/materiales.md) y prueba `--bake 1024` en la copia. El horneado es una aproximación.
4. Repite sin `--dry-run` y añade `-o Entrega --compare`. En `Comparar.html` usa **Ampliar el detalle** y revisa costuras en las tres vistas. Para aislar una pieza repite en otro destino con `--compare-mesh ID`. En `Vista.html` revisa Albedo y Materiales por pieza. El HTML incluye las imágenes. `Maqueta.rbxlx` usa cajas para ensayar el recorrido.
5. Sigue `IMPORTAR.md` en una copia de Studio. Importa `Mapa.glb` o las zonas, nunca ambos. Desactiva la subida. Usa metros, conserva la posición de escena y evita fusionar mallas. Revisa `SurfaceAppearance` y opacidad. En `Comparar.html` usa **Añadir captura de Studio** y alinea los dos hitos.
6. Sigue [montaje y pruebas](references/studio.md) y ejecuta `lunarc model verify Entrega --input Copia.rbxlx --check-textures`. Acota un fallo con `lunarc context --from Entrega/map.json --focus Z002_0001`. Prueba con un avatar. Para tolerancias visuales consulta la guía de materiales.

Separa resultados de Blender, de la copia guardada y de Studio real. Informa de diferencias y zonas pendientes. No prometas una conversión idéntica ni publiques recursos sin autorización.
