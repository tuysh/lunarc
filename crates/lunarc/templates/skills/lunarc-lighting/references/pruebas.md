# Verificar que vuelve el detalle

Antes de cambiar algo, guarda una copia del lugar y tres encuadres reproducibles en Play. Anota hora, resolución, cámara, campo visual y calidad gráfica. En los tres pares compara el mismo objeto desde el mismo punto. Evita el HUD, movimiento, selección y transiciones. Espera a que carguen las texturas y se estabilice la iluminación.

| Vista | Detalle que debería seguir visible | Señal de regresión |
| --- | --- | --- |
| Fachada blanca a mediodía | Juntas, biseles y señales | La pared se funde en una sola mancha |
| Lateral en sombra | Silueta y textura de la puerta | El borde se pierde con el fondo |
| Interior con ventana | Escalón o interruptor | La corrección exterior oculta el camino |

1. Guarda la evidencia inicial. Para consultar el mapa sin ejecutarlo usa `lunarc lighting audit --input Mapa.rbxlx --json`. Para medir los efectos activos del cliente usa `lunarc lighting probe -o Medir.luau`. Revisa el archivo, ejecuta el contenido en la barra de comandos del cliente de Play y guarda la salida. Lee `lunarc lighting audit --from Studio.log --json`. Compara los dos orígenes por separado.
2. Cambia una sola propiedad en una copia y repite cada captura. Anota qué se mantiene y qué cambia. Si un ajuste no ayuda, revierte antes de probar otro.
3. Con dos PNG SDR de las mismas dimensiones, ejecuta `lunarc lighting diff Antes.png Despues.png --region 80,40,200,120 --json`. Sustituye los números por la esquina izquierda superior X,Y y el ancho y alto de la zona en píxeles. Sin región se compara todo el cuadro. Repite sobre una zona oscura. La proporción de píxeles casi blancos o negros y los percentiles son indicios. Una pared gris uniforme puede tener menos blanco y seguir sin detalle.
4. Para reflejos, compara además un par frontal y un par rasante. Mantén agua, metal y una lámpara como controles. Para halos, revisa si recuperas el borde sin perder la señal luminosa. Repite con menor calidad de gráficos y con el ciclo de día activo.
5. Informa de la vista, el síntoma, el cambio reversible y el detalle que vuelve a verse. Si solo hay un mapa o cifras, indica qué falta comprobar. No declares una mejora visual basándote en un porcentaje.
