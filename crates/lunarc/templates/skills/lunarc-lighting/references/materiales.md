# Cuando todo parece de plástico

Mueve solo la cámara. Un brillo que viaja al cambiar el ángulo apunta a una reflexión. Una mancha que permanece pintada sobre el objeto también puede proceder del color base horneado. Compara la misma pieza al sol y a la sombra junto a una de referencia.

## Piezas nativas

- Aísla una copia de la pieza problemática. Anota `Material`, `MaterialVariant`, `Reflectance`, color y transparencia. Prueba a llevar solo su `Reflectance` a cero y vuelve al original. La respuesta depende del material. Un valor cero permite otras fuentes de brillo.
- Usa el material acorde al objeto. Compara una única muestra de piedra, tela o madera con la original. Comprueba las variantes y sustituciones de `MaterialService`. `Plastic` en la propiedad no confirma qué superficie se ve.
- Si la pintura blanca carece de detalle y no hay textura, compara una muestra ligeramente menos clara en el mismo tono con su original. Conserva nieve, señales, marcas de juego y contraste de lectura.

## Mallas y PBR

1. Examina los píxeles que cubren las UV. El tinte de una malla, un texel máximo o una ruta de textura no describen el resultado. Revisa por separado `ColorMap`, `RoughnessMap`, `MetalnessMap` y `NormalMap`. El albedo no debe contener destellos de la iluminación de Blender.
2. En rugosidad, negro es liso y blanco es rugoso. Si la fuente es un mapa de brillo o `glossiness`, invierte una sola vez. En una copia de madera mate prueba una zona con mayor rugosidad manteniendo el resto fijo. En metalicidad, madera, piedra y pintura opaca suelen ser negras. El metal expuesto puede ser blanco. Separa las zonas en lugar de promediar una máscara mixta.
3. Para una textura metálica y rugosa de glTF, multiplica **verde por roughnessFactor** y **azul por metallicFactor** en datos lineales. Un canal azul blanco con factor cero sigue dando cero. Si falta la textura, usa los factores. No vuelvas a multiplicar mapas ya separados y ajustados. En Blender lee las máscaras como datos sin color. Roblox usa normales tangentes OpenGL. Revisa la orientación del canal verde sin invertir dos veces.
4. Verifica las asignaciones de `SurfaceAppearance` después de la importación. Una fuente asignada no confirma la carga ni el contenido. Si hay emisión, prueba `EmissiveStrength` y su máscara sin apagar todas las luces. Revisa transparencias y bordes.
5. Si varios materiales fallan, compara el entorno reflejado y `EnvironmentSpecularScale`. A cero se pierde la contribución del mapa metálico. Conserva un objeto de metal como control. Evita compensar una textura equivocada apagando los reflejos del juego.

## Si tienes el GLB estático

- Pide `lunarc_pbr` con `{"focus":"P1"}` o usa `lunarc lighting pbr Mapa.glb --focus P1`. Elige la pieza en **Materiales** del visor o usa su código de entrega, por ejemplo `Z001_0004`. El orden puede cambiar al exportar de nuevo.
- Compara los percentiles 5, 50 y 95 por superficie. El albedo describe el material sin luz. Las cifras de rugosidad y metal ya incluyen los factores. Si los extremos difieren, localiza la zona sobre la textura.
- En el patrón de calibración, la brújula P4 tiene luminancia lineal mediana 0,024 y p95 de 0,745. Comprueba que sigan viéndose las marcas. En P6, la rugosidad va de 0,271 a 0,922 entre p05 y p95 y hay metal junto al acabado mate. Una corrección global estropearía el contraste.
- Son muestras del área de la malla sin oclusión de cámara. Confirma el resultado en Studio con una vista frontal y otra rasante.

[SurfaceAppearance](https://create.roblox.com/docs/reference/engine/classes/SurfaceAppearance) · [Texturas PBR](https://create.roblox.com/docs/art/modeling/surface-appearance) · [Materiales glTF](https://registry.khronos.org/glTF/specs/2.0/glTF-2.0.html#materials)
