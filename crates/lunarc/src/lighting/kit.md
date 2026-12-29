# Luz de mediodía · Lunarc __VERSION__

¿Se distinguen las siete estrías del primer panel? ¿Y los tres escalones al fondo? El objetivo es recuperar detalle al sol sin perder el camino en sombra. La esfera turquesa del centro debe servir para identificar un reflejo excesivo. La de metal debería seguir pareciendo metal.

El lugar es una maqueta sin scripts ni recursos externos. Los archivos Luau están separados. Para verificar el taller en Linux, abre una terminal aquí y ejecuta `sha256sum -c SHA256SUMS`.

## 1. Antes de abrir Studio

Lee [la guía para el agente](lunarc-lighting/SKILL.md). Puedes revisar [Informe.json](Informe.json) sin instalar nada. Con Lunarc y Lune, repite la medición en esta carpeta.

```sh
lunarc lighting audit --input Patio.rbxlx
```

Busca ocho piezas de plástico muy claro, una con `Reflectance` positivo, dos de neón, una luz local y un Bloom. Son pistas. No hay píxeles de la cámara en el archivo.

## 2. Encuadra la fachada

Abre una copia de `Patio.rbxlx` en Studio. Los tres paneles de izquierda a derecha usan RGB 255, 235 y 210 con el mismo relieve. En primer plano, dos esferas turquesas solo difieren en `Reflectance`. A la derecha están la marquesina, la puerta y la escalera.

Entra en Play, elige el cliente local y mira hacia la fachada desde el punto de aparición. Usa primera persona para que el avatar no tape los paneles. Espera a que cargue todo. Mantén quieta la cámara y conserva la calidad gráfica. Guarda un PNG antes de comenzar.

Si quieres medir los efectos que añade la cámara, revisa `Medir.luau` y ejecuta su contenido en la barra de comandos del cliente. Guarda la salida completa para `lunarc lighting audit --from Studio.log`. Para medir solo un modelo, selecciónalo en el Explorer del cliente y usa `MedirSeleccion.luau`.

## 3. Una hipótesis por intento

Revisa y ejecuta **un** archivo de `Ensayos/` en la barra de comandos del cliente de Play. Cada ensayo dura ocho segundos de simulación. Haz una captura durante la prueba. Espera el mensaje de restauración y comprueba la vista original antes de continuar. Si el cliente se interrumpe o una propiedad cambia por otra causa, detén Play. No insertes los ensayos como scripts en el lugar.

| Archivo | Cambio provisional | Qué mirar |
| --- | --- | --- |
| `correction.luau` | Apaga las correcciones de color activas | Juntas y detalle en la puerta |
| `exposure.luau` | Resta medio paso de exposición | Relieves frente a escalones |
| `sun.luau` | Reduce `Brightness` un 15 % | Diferencia entre sol y sombra |
| `bloom.luau` | Apaga los Bloom activos | Contorno de la baliza encendida |
| `rays.luau` | Apaga los rayos solares | Franjas al mirar hacia el sol |
| `glare.luau` | Anula `Glare` si hay bruma | Velo en torno al sol |
| `reflection.luau` | Pone a cero `Reflectance` de una pieza | Selecciona solo `Workspace.Reflejos.Brillante` y compara las tres esferas |

Los ensayos de posprocesado cubren `Lighting` y la cámara actual. La calidad gráfica puede ocultar efectos. Si no ves un cambio, repite con la misma cámara y otra calidad. No acumules correcciones.

## 4. Comprueba el resultado

Abre `Comparar.html` y elige tus dos PNG a la vez. Comprueba que A y B estén en el orden correcto. Mueve el divisor y arrastra un recuadro alrededor de la zona de interés. Copia el comando y ejecútalo en la carpeta de las capturas. También puedes medir directamente en la terminal.

```sh
lunarc lighting diff Antes.png Durante.png
lunarc lighting diff Antes.png Durante.png --region 80,40,200,120 --json
```

Sustituye la región del ejemplo por la esquina superior izquierda (X,Y) y tamaño (ancho,alto) en píxeles del panel en tu captura. Repite sobre la entrada en sombra y desde un ángulo rasante para los reflejos. Revisa [la lista de comprobación](lunarc-lighting/references/pruebas.md).

Explica qué detalle vuelve, cuál se pierde y qué conviene conservar. Si el interior se apaga, vuelve al valor inicial y compara el acabado de una sola pieza. En un proyecto real revisa también las texturas y el ciclo de día. Pide permiso antes de guardar un cambio permanente.
