# Cuando una textura desaparece o cambia

Aísla la colección más pequeña que reproduce el problema. Comprueba el mismo detalle en Blender, el GLB reimportado y Studio. Guarda una copia antes de editar los materiales.

1. **Blanco o magenta.** Revisa `File → External Data → Report Missing Files`. Reenlaza los originales y empaquétalos. Comprueba que `Image Texture` alimenta el color base del `Principled BSDF` conectado a la salida activa. Un archivo presente puede estar desconectado.
2. **Dibujo o rugosidad perdidos.** Con `MAP_BAKE_REQUIRED` prueba `lunarc model map Mundo.blend --collection Puerto --bake 1024 --compare -o Prueba`. El horneado crea otra UV, reúne los materiales compatibles y transforma los nodos en imágenes. Empieza con una zona. Revisa las costuras a corta distancia. Sube a 2048 si falta resolución o divide la pieza si el atlas pierde detalle. Si utilizas materiales con transmisión, volumen o desplazamiento, prepara una alternativa explícita en Blender.
3. **Relieve invertido o metal incorrecto.** Usa sRGB para color y Non-Color para datos. Conecta normales OpenGL de espacio tangente mediante `Normal Map`. En el glTF, la rugosidad ocupa el verde y el metal el azul. Si reasignas esos mapas en Studio necesitas imágenes de grises separadas. No uses la imagen combinada completa en ambas propiedades.
4. **Recortes opacos.** Conecta el alfa, revisa el modo de mezcla y comprueba `SurfaceAppearance.AlphaMode` en el destino. Contrasta los bordes sobre fondo claro y oscuro. Compara con iluminación parecida y calidad gráfica alta y baja.

Si aparece `MAP_CHANNEL` identifica la pieza y el canal de la incidencia. Verifica resolución, empaquetado y conexiones antes de repetir. Una comparación correcta de los datos exportados no garantiza el mismo muestreo, compresión o iluminación en Roblox.

[Texturas de Roblox](https://create.roblox.com/docs/art/modeling/texture-specifications) · [PBR](https://create.roblox.com/docs/art/modeling/surface-appearance) · [glTF en Blender](https://docs.blender.org/manual/en/5.2/addons/scene_gltf2.html)
