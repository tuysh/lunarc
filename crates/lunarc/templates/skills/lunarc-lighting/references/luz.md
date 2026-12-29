# Distinguir exposición, halo y luz ambiental

Trabaja sobre una copia en Studio. Bloquea el ciclo de día y los cambios de cámara solo en la prueba, con permiso. Guarda los valores que puedan cambiar. Comprueba si un LocalScript recrea efectos al iniciar Play o reaparecer.

## Si el blanco pierde su relieve

- Usa una pared clara con juntas, una superficie gris y una referencia de color en el mismo encuadre. Si solo falla la pared, inspecciona primero su material y su textura.
- Aísla los `ColorCorrectionEffect` activos en hijos directos de `Lighting` y de la cámara actual. Se combinan y pueden recortar la separación entre tonos claros. Guarda `Brightness`, `Contrast`, `Saturation` y `TintColor`. Restaura cada efecto antes de juzgar otro. Revisa también el ajuste de tono de `ColorGradingEffect` en `Lighting`.
- Para comprobar exposición, resta **0,5** al valor actual de `ExposureCompensation`, dentro de −5 a 5. Haz una segunda captura. Ese cambio afecta a la escena entera antes del mapeo tonal. Un paso negativo completo divide por dos la exposición. No copies el valor del ensayo al juego por defecto.
- Si solo las caras al sol pierden detalle, vuelve al estado inicial y reduce provisionalmente `Lighting.Brightness` un 15 %. Distingue ese valor de `ColorCorrectionEffect.Brightness`. Compara sombras e interiores y revisa luces locales superpuestas.
- Una escena sin separación en las sombras también puede tener demasiado relleno. Revisa `Ambient`, `OutdoorAmbient` y `EnvironmentDiffuseScale` por separado. Con `GlobalShadows=false`, `OutdoorAmbient` se ignora. Mantén visibles puertas, escalones y señales.

## Si la luz invade los bordes

Compara el contorno de una ventana o una lámpara. Desactiva el conjunto de `BloomEffect` activos para aislar el halo. Pueden acumularse entre `Lighting` y `Workspace.CurrentCamera`. Restaura sus estados y prueba uno cada vez. Sube `Threshold` para excluir materiales menos luminosos, baja `Intensity` si todo el halo domina o reduce `Size` si se extiende demasiado. Preserva la intención de las luces de misión.

Si el velo aparece mirando hacia el sol, prueba `SunRaysEffect` por separado. En `Atmosphere`, `Glare` requiere `Haze` mayor que cero. La dirección del sol no prueba que sea visible. Puede estar bajo el horizonte o tras una pared. Cambiar de estilo de iluminación o aplicar una corrección global afecta a todo el juego.

[Iluminación](https://create.roblox.com/docs/reference/engine/classes/Lighting) · [Bloom](https://create.roblox.com/docs/reference/engine/classes/BloomEffect) · [Corrección](https://create.roblox.com/docs/reference/engine/classes/ColorCorrectionEffect) · [Atmósfera](https://create.roblox.com/docs/reference/engine/classes/Atmosphere)
