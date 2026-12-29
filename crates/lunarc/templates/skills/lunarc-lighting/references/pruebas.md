# Verificar que vuelve el detalle

Antes de cambiar algo, guarda una copia del lugar y tres encuadres reproducibles en Play. Anota hora, resolución, cámara, campo visual y calidad gráfica. En los tres pares compara el mismo objeto desde el mismo punto. Evita el HUD, movimiento, selección y transiciones. Espera a que carguen las texturas y se estabilice la iluminación.

| Vista | Detalle que debería seguir visible | Señal de regresión |
| --- | --- | --- |
| Fachada blanca a mediodía | Juntas, biseles y señales | La pared se funde en una sola mancha |
| Lateral en sombra | Silueta y textura de la puerta | El borde se pierde con el fondo |
| Interior con ventana | Escalón o interruptor | La corrección exterior oculta el camino |

1. Guarda la evidencia inicial. Para consultar el mapa sin ejecutarlo usa `lunarc lighting audit --input Mapa.rbxlx --json`. Para medir los efectos activos del cliente usa `lunarc lighting probe -o Medir.luau`. Revisa el archivo, ejecuta el contenido en la barra de comandos del cliente de Play y guarda la salida. Lee `lunarc lighting audit --from Studio.log --json`. Compara los dos orígenes por separado.
2. Cambia una sola propiedad en una copia y repite cada captura. Anota qué se mantiene y qué cambia. Si un ajuste no ayuda, revierte antes de probar otro.
3. Con dos PNG SDR de las mismas dimensiones, ejecuta `lunarc lighting diff Antes.png Despues.png --region 80,40,200,120 --json`. Sustituye los números por la esquina izquierda superior X,Y y el ancho y alto de la zona en píxeles. Para seleccionar sin calcular coordenadas, crea `lunarc lighting viewer -o Comparar.html` y abre las dos capturas en el visor local. Sin región se compara todo el cuadro. Repite sobre una zona oscura. La proporción de píxeles casi blancos o negros y los percentiles son indicios. Una pared gris uniforme puede tener menos blanco y seguir sin detalle. Comprueba los pares antes casi blancos que recuperan al menos 16 niveles de diferencia de luma y los que se funden en negro. El ruido y el movimiento también pueden marcar bordes.
4. Para reflejos, compara además un par frontal y un par rasante. Mantén agua, metal y una lámpara como controles. Para halos, revisa si recuperas el borde sin perder la señal luminosa. Repite con menor calidad de gráficos y con el ciclo de día activo.
5. Informa de la vista, el síntoma, el cambio reversible y el detalle que vuelve a verse. Si solo hay un mapa o cifras, indica qué falta comprobar. No declares una mejora visual basándote en un porcentaje.

## Pruebas temporales en Studio

Con permiso, genera `lunarc lighting trial exposure --seconds 12 -o Ensayo.luau`. Revisa el código y ejecútalo en la barra del cliente de Play sobre una copia. No lo guardes como script del juego. Por defecto dura ocho segundos de simulación y permite entre tres y treinta. Toma una captura durante la prueba. Deja que termine y revisa el mensaje de restauración. Si un valor cambió por fuera, no lo sobrescribe. Ante una interrupción o aviso, detén Play.

Cambia `exposure` por `sun` para probar un 15 % menos de `Brightness`. Para aislar una familia de efectos usa `bloom`, `correction` o `rays`. Usa `glare` para la atmósfera con bruma y `reflection` para poner a cero el `Reflectance` de una sola pieza seleccionada. Los ensayos no reemplazan las texturas.

Puedes ensayar sin tocar el proyecto en `lunarc lighting kit -o TallerLuz`. Abre `EMPIEZA.md` y compara paneles, escalones y esferas. El lugar carece de scripts.
