# Recuperar detalle en blancos y controlar reflejos

Si al salir al sol desaparecen las juntas de una fachada, elige una de esas juntas como referencia. Comprueba también un escalón a la sombra y un detalle de un interior. La corrección debe conservar los tres.

## Practicar sin tocar el juego

```bash
lunarc lighting kit -o TallerLuz
cd TallerLuz
sha256sum -c SHA256SUMS
lunarc lighting audit --input Patio.rbxlx
```

Abre `EMPIEZA.md`. El patio tiene tres paneles con el mismo relieve y tonos 255, 235 y 210, un porche con tres escalones y dos esferas turquesas que solo difieren en `Reflectance`. Una tercera esfera de metal sirve de control. El lugar carece de scripts y recursos externos. El taller incluye las consultas, siete ensayos, un informe y una copia local de [la skill](../crates/lunarc/templates/skills/lunarc-lighting/SKILL.md). No cambia tu configuración.

## Darle la guía a una IA

La guía está disponible sin instalarla. Para leer solo el tema necesario o instalarla en un proyecto, vuelve a su carpeta y usa las órdenes que necesites.

```bash
lunarc skills show lunarc-lighting
lunarc skills show lunarc-lighting --reference materiales
lunarc skills install --only lunarc-lighting --dry-run
lunarc skills install --only lunarc-lighting
```

Prueba este encargo con un agente.

> Usa lunarc-lighting. Las juntas del muro desaparecen a mediodía y la madera parece barnizada. Separa las dos causas. Dime qué detalle comprobar, qué cambio temporal probar primero y cuándo revertirlo. Deja intactos el metal, el agua y la iluminación del interior. No guardes cambios ni ejecutes scripts sin permiso.

Para ahorrar contexto, pide solo una referencia por turno. Hay guías para [luz y cámara](../crates/lunarc/templates/skills/lunarc-lighting/references/luz.md), [materiales y mapas de Blender](../crates/lunarc/templates/skills/lunarc-lighting/references/materiales.md) y [cómo comprobar el resultado](../crates/lunarc/templates/skills/lunarc-lighting/references/pruebas.md).

## Distinguir las causas

Fija hora, cámara, campo de visión, calidad gráfica y resolución. Deja terminar la carga de texturas y evita transiciones, personajes y HUD en los recortes. Observa el objeto de frente y a ras de la superficie. Usa una copia privada para los ensayos.

| Qué ves | Prueba inicial | Qué debes proteger |
| --- | --- | --- |
| Fachada y otras superficies claras sin relieve | Aísla la corrección de color y, en otra toma, prueba medio paso menos de exposición. | Escalones y puertas en la sombra. |
| Solo fallan las caras al sol | Compara `Lighting.Brightness` un 15 % por debajo del original. | Volumen de las piezas y contraste exterior. |
| Un halo se extiende sobre el fondo | Aísla los Bloom de la cámara y de `Lighting`. Prueba después un umbral mayor en un solo efecto. | Silueta de lámparas y señales. |
| El velo aparece al mirar hacia el sol | Aísla los rayos solares. En otra toma prueba `Atmosphere.Glare` si hay `Haze`. | Cielo y ambiente elegidos para la zona. |
| El brillo se mueve con la cámara | Aísla `Reflectance` de una pieza. Comprueba rugosidad, metalicidad y variantes. | Piedra y madera mates, metal y agua con reflejos. |
| El destello sigue pintado en el mismo sitio | Inspecciona el color base y el horneado en Blender. | Color y detalle de la textura sin destellos horneados. |

## Medir el mapa y la cámara

```bash
lunarc lighting audit --input dist/main.rbxlx -o Lugar.json
lunarc lighting probe -o Medir.luau
lunarc lighting probe --selection -o MedirSeleccion.luau
```

La auditoría local usa Lune y lee un `.rbxl` o `.rbxlx` de hasta 128 MiB como datos. Los scripts del juego permanecen inactivos. El mapa guardado puede diferir del cliente, por ejemplo si un LocalScript añade otro Bloom al reaparecer.

Para ver los efectos activos, revisa `Medir.luau` y ejecuta su contenido en la barra de comandos del cliente de Play de Studio. Para centrarte en un modelo, selecciónalo en el Explorer del cliente y usa `MedirSeleccion.luau`. La selección limita las piezas y luces locales. Conserva los datos globales y de cámara. Se cuentan una sola vez los objetos de selecciones solapadas. La consulta lee el estado sin modificarlo.

Guarda la salida con todas las líneas `LUNARC_LIGHT_1` de la última medición, en orden. Se admite un registro local de hasta 32 MiB. Si falta el final, repite la consulta. Para un cliente de Studio que capture el valor devuelto en vez de la consola, genera la consulta con `--return` y guarda el texto devuelto con sus saltos de línea.

```bash
lunarc lighting audit --from Studio.log --json -o Cliente.json
lunarc context --from Cliente.json --max-bytes 900
lunarc agent --config zed --lighting Cliente.json
```

En [el servidor MCP](agentes.md#conservar-detalle-en-fachadas-blancas), `lunarc_lighting` recibe `{}` y devuelve un resumen del archivo autorizado. Acepta también `Lugar.json`, el archivo del mapa, un registro `.log` o `.txt` y el informe de dos capturas. La herramienta no ejecuta ensayos, escribe archivos ni comparte imágenes, nombres de piezas, rutas de texturas o conversaciones del registro.

### Qué significan las cifras

- Cada Bloom se cuenta si está activo y tiene intensidad y tamaño positivos. Varios efectos se pueden combinar. El umbral mínimo y la intensidad máxima pueden proceder de efectos distintos.
- La consulta recorre hasta 100 000 instancias de Workspace o de la selección. Excluye terreno y piezas totalmente transparentes. Puede incluir objetos fuera de cámara u ocultos tras otros. El cliente solo conoce las zonas cargadas.
- Las piezas de plástico claro tienen los tres canales de color en 240 o más y no muestran una textura o variante reconocida por la consulta. Una sustitución del material puede cambiar el acabado.
- Una fuente de rugosidad o metalicidad asignada a `SurfaceAppearance` puede fallar al cargar o contener datos equivocados. Revisa los mapas reales sobre sus UV. Si la consulta carece de acceso, trata esas fuentes como desconocidas.

## Revisar el GLB antes de entrar a Studio

Si solo brilla una pieza, compara primero el material de origen. En el repositorio puedes ensayar con [el patrón de Blender](assets/calibracion.glb).

```sh
lunarc model view docs/assets/calibracion.glb -o Vista.html
lunarc lighting pbr docs/assets/calibracion.glb -o Materiales.json
lunarc context --from Materiales.json --focus P6
lunarc lighting pbr docs/assets/calibracion.glb --focus Z001_0006 --json
```

En **Materiales** de `Vista.html`, elige el número de pieza `P6`. También sirve su identificador de entrega si es único. En este modelo, ambos seleccionan el relieve. Cada superficie aparece por separado como `S1`, `S2`… El orden `P` depende del GLB. Vuelve a comprobarlo después de exportar.

| Qué observas | Qué verificar |
| --- | --- |
| P4 · La brújula tiene una mediana de luminancia lineal de 0,024 y un p95 de 0,745. | Busca las marcas claras en la textura antes de oscurecer todo el objeto. |
| P5 · Solo parte de la rejilla supera el corte de transparencia. | Comprueba la máscara y el modo alfa de Studio. Los huecos quedan fuera de la medición de color. |
| P6 · El 5.º y el 95.º percentil de rugosidad son 0,271 y 0,922. La metalicidad pasa de 0 a 1. | Conserva las dos zonas al separar los canales de la textura. Revisa la orientación de las normales con luz rasante. |

**Leer el resultado.** El resumen indica medianas. Con `--focus` verás los percentiles 5, 50 y 95. `Y` mide la luminancia relativa del albedo lineal antes de iluminar, con la textura, el tinte del material y el color por vértice. Una fachada clara puede quedar bien expuesta y una oscura puede tener reflejos intensos. La rugosidad y la metalicidad incorporan los factores de glTF. Si el canal azul da 1 y `metallicFactor` da 0, el resultado es 0. Comprueba las [imágenes separadas](fidelidad.md#recuperar-las-imágenes-para-studio) antes de cambiar la luz.

**Qué se mide.** Lunarc reparte hasta 8192 muestras por superficie según el área de los triángulos transformados, con un máximo total de 2 097 152. Lee la primera UV, aplica la repetición y el filtro de ampliación del material y convierte el color de sRGB a lineal antes de interpolar. Descarta recortes y puntos transparentes. Los semitransparentes cuentan una vez, sin componerlos sobre el fondo. Las superficies ocultas por otras piezas también cuentan. Las marcas diminutas pueden quedar entre muestras.

**Alcance.** Usa un GLB 2.0 estático de hasta 80 MiB con triángulos sin compresión e imágenes PNG o JPEG integradas. Hornea transformaciones de textura y UV adicionales. Se señala la presencia de normales, emisión o extensiones del material sin simular su iluminación. Comprueba las asignaciones en `SurfaceAppearance` y repite las vistas en Studio. [El agente puede consultar una sola pieza](agentes.md#consultar-el-material-de-una-pieza).

## Probar un cambio temporal

```bash
lunarc lighting trial exposure --seconds 12 -o Ensayo.luau
```

Revisa el archivo y, con autorización, ejecuta su contenido en la barra del **cliente local de Play** sobre una copia. No lo añadas como script del lugar. Los ensayos rechazan el modo edición, el servidor y las ejecuciones simultáneas en el mismo contexto. Guarda una captura durante la prueba y espera el mensaje de restauración. El temporizador usa segundos de simulación, ocho por defecto y entre tres y treinta. Si otra lógica ha cambiado el valor, el ensayo lo respeta y avisa. Si se interrumpe, detén Play.

Elige una hipótesis. `exposure` resta 0,5 EV y `sun` reduce `Brightness` un 15 %. `bloom`, `correction` y `rays` aíslan cada familia de efectos activa en `Lighting` y la cámara actual. `glare` prueba la atmósfera con bruma. `reflection` requiere seleccionar una sola pieza y lleva temporalmente su `Reflectance` a cero. Si el material sigue brillando, comprueba los mapas antes de cambiar la luz global.

## Comparar las capturas

Si necesitas las coordenadas, ejecuta `lunarc lighting viewer -o Comparar.html` o abre el comparador incluido en el taller. Elige los dos PNG a la vez. Comprueba el orden de antes y después. Arrastra el divisor para ver el cambio y dibuja un recuadro sobre la imagen. Puedes ajustar los campos numéricos con el teclado. La selección usa la resolución original aunque reduzcas la ventana.

El HTML funciona sin red, no guarda las imágenes y prepara el comando con `--region` y `--json`. Ejecútalo dentro de la carpeta de las capturas. Si los archivos comparten nombre o usan caracteres especiales, el visor te propondrá nombres para dos copias. La terminal valida los PNG y calcula las métricas. El visor usa la interpretación de color del navegador.

```bash
lunarc lighting diff Antes.png Durante.png
lunarc lighting diff Antes.png Durante.png --region 120,60,220,140 -o Fachada.json
lunarc lighting diff Antes.png Durante.png --region 620,280,180,160 -o Entrada.json
```

Cambia los números por `X,Y,ancho,alto` de cada zona, en píxeles desde la esquina superior izquierda. Guarda PNG SDR sRGB estáticos de 8 bits por canal, de igual tamaño y perfil, con recortes opacos. Límites por imagen de 24 megapíxeles, 32 768 píxeles por lado y 64 MiB por archivo. La herramienta no alinea encuadres, convierte perfiles ni descuenta el cielo de forma automática.

- **Casi blanco** cuenta los píxeles con los tres canales en 250 o más. **Casi negro** exige los tres canales en 5 o menos. **Algún canal** detecta también saturación de colores como el rojo.
- **Luma** usa los canales codificados y los pesos de Rec. 709. Los percentiles 5, 50 y 95 resumen tonos oscuros, medios y claros del recorte. No miden la luminancia física del lugar.
- **Pares vecinos** compara píxeles contiguos en horizontal o vertical dentro del recorte. Si los dos estaban casi blancos, cuenta cuántos pares ahora difieren en al menos 16 niveles de luma sobre 255. También detecta pares con esa separación que quedan casi negros. El umbral sirve para el diagnóstico. Ruido, cambios de cámara o movimiento pueden crear diferencias.
- Menos blanco puede indicar que has recuperado detalle o que has convertido una pared blanca plana en una gris plana. Mira las juntas y los escalones. Comprueba una calidad inferior y el ciclo completo de día antes de conservar el cambio.

Anota la vista, la propiedad y su valor inicial, el cambio probado, el detalle recuperado y cómo volver atrás. Si solo tienes cifras o el mapa local, indica qué queda pendiente de ver en Studio.
