# De una acción de Blender a un clip de Roblox

Parte de un `.blend` de confianza. Lunarc puede medir una acción, hornear la mezcla de pistas NLA o recortar una toma larga. Genera un archivo por clip. Lo vuelve a abrir en un entorno limpio de Blender y comprueba si sobreviven la jerarquía, las poses y la superficie deformada. La [importación en Studio](#probar-en-studio) es la prueba final.

## Una vuelta de prueba

Necesitas Blender 4.0 o posterior en Linux. Comprueba la instalación con `lunarc model doctor`. Si usas una versión concreta, exporta `LUNARC_BLENDER` con la ruta absoluta del ejecutable. Los comandos de este ejemplo crean un martín pescador original con ocho huesos, una textura empaquetada y dos acciones. No requieren conexión ni una cuenta de Roblox.

```bash
lunarc model new Ave.blend --template bird
lunarc model motion Ave.blend --list
lunarc model motion Ave.blend --action Aleteo --loop --in-place --json > Prueba.json
lunarc context --from Prueba.json
lunarc context --from Prueba.json --focus J3
lunarc model motion Ave.blend --action Aleteo --loop --in-place --strict -o Aleteo.glb
lunarc model motion Ave.blend --action Saludo --loop --in-place --rig-only -o Saludo.fbx
```

En el primer clip las alas baten dos veces por segundo. En el segundo también se inclina la cabeza. Fíjate en el pico al llegar al fotograma 16. Al repetir el clip, el fotograma 31 coincide con el 1. Hay 30 intervalos de tiempo, de modo que una vuelta a 30 fps dura un segundo.

Sin `-o`, el comando prueba una exportación temporal a GLB. Puedes elegir FBX con `--format fbx`. Con `-o` usa el formato de la extensión y solo entrega un archivo nuevo si pasan las comprobaciones. Si elegiste `--strict`, cualquier aviso también impide guardar el resultado. El informe de una exportación verificada incluye el SHA-256 del archivo. El `.blend` no se guarda.

## Elegir qué conservar

| Necesidad | Opción |
| --- | --- |
| Conocer el contenido | `--list` enumera los esqueletos de la capa de vista, las acciones con canales de huesos, los rangos y las ranuras. Una acción listada puede pertenecer a otro rig. |
| Seleccionar el rig | `--scene "Exterior" --armature Martin` elige el objeto Armature por nombre. Si hay varios visibles, indica cuál usar. |
| Exportar solo una acción | `--action Saludo` desactiva las pistas NLA del rig en la copia. Al cambiar de acción, la base de los huesos se reinicia antes de aplicar las claves. Las restricciones y los controladores disponibles siguen influyendo. |
| Capturar lo que ocurre en la escena | `--timeline` conserva la combinación de acciones y NLA. Úsalo también para una acción que controla varias ranuras. |
| Recortar | `--frames 7,19` incluye ambos extremos y conserva la frecuencia de la escena. La toma resultante dura 0,4 s a 30 fps. |
| Personaje propio | `--target custom` es el valor inicial. Se comprueban los pesos, la raíz y la jerarquía de ese rig. |
| Avatar R15 | `--target r15` comprueba la [jerarquía de autoría](https://create.roblox.com/docs/avatar/character-bodies/specifications), empezando por `Root → HumanoidRootNode → LowerTorso`. No cambia los nombres ni adapta el movimiento. Las proporciones y los requisitos del Marketplace requieren otras comprobaciones. |
| Rig ya importado | `--rig-only -o Saludo.fbx` conserva huesos y movimiento. Verifica que el rig de destino tenga los mismos nombres, padres y pose de reposo. No se comprueban pesos ni superficie en este modo. |
| Una pose fija para el escenario | [`model map --frame 34 --static-snapshot`](mapas.md#elegir-una-escena-y-un-fotograma) permite congelar la geometría para el mapa. La animación se entrega por separado. |

### Comprobar el movimiento

- **Cierre.** `--loop` exige que las posiciones y rotaciones finales coincidan con las iniciales dentro de 1 mm y 0,5°. Revisa también la velocidad en la unión. Dos poses iguales pueden formar un tirón al enlazar las curvas.
- **Desplazamiento.** `--in-place` detecta si el hueso de referencia se aleja más de 1 mm en el plano horizontal de Blender durante las muestras. Permite el movimiento vertical. Por omisión mide la raíz. `--anchor LowerTorso` cambia la referencia. Si la animación debe avanzar, omite esta prueba. Revisa en Play si el controlador del personaje también aplica el desplazamiento.
- **Fidelidad.** `reimport.frames` mide el mayor error de posición y de rotación en fotogramas enteros. `between` recoge el de medios fotogramas. Los campos `frameMm` y `frameDegrees` indican dónde mirar. `jointMm` y `jointDegrees` señalan el hueso por índice a partir de 1 en `rig.joints`. Cero indica que no se registró un máximo positivo.
- **Superficie.** `surfaceMm` mide la separación máxima entre puntos de la malla deformada y los vértices más cercanos de la otra versión, en ambos sentidos. Las costuras pueden dividir un vértice en varios. Se muestrean hasta nueve poses y 1024 puntos por dirección y pose. El resultado no mide color, normales ni todos los puntos de cada triángulo.

Las comparaciones de reposo, pose y superficie que exceden 1 mm o 0,5° bloquean la salida. Una diferencia entre claves genera un aviso. Las mediciones usan metros según las unidades de la escena y comparan las rotaciones respecto al reposo de cada hueso. Si la unidad es `None`, Lunarc toma una unidad de Blender como un metro. La conversión a studs y el modo en que Studio reconstruye los ejes deben comprobarse con una referencia conocida.

En tomas cortas se comprueban todos los fotogramas y sus puntos medios. En las largas se eligen hasta 121 fotogramas distribuidos por la toma, los necesarios para revisar la superficie y los medios fotogramas siguientes. `sample.count` indica cuántos instantes se midieron. Los máximos siempre son de las muestras. Para estudiar un contacto de dos fotogramas repite con un recorte corto.

## Resolver un fallo

| Señal | Qué comprobar |
| --- | --- |
| `MOTION_NO_WEIGHTS` o `MOTION_INFLUENCES` | Asigna cada vértice a huesos deformantes. Usa hasta cuatro influencias. Revisa Limit Total y Normalize All en una copia y comprueba de nuevo la flexión de hombros y rodillas. |
| `MOTION_SHAPES`, `MOTION_STRETCH` | Se detectaron formas clave o cambios de escala. Mantén la animación facial y otras deformaciones en su flujo específico. Revisa especialmente los controles que estiran huesos. |
| `MOTION_LOOP`, `MOTION_SLIDE` | Revisa el intervalo y el movimiento de la raíz. El comando conserva las claves y no elimina desplazamientos. |
| `MOTION_TREE`, `MOTION_POSE` | Compara nombres, ejes de reposo, padres, escala de objetos y huesos conectados. Prueba el otro formato con el mismo intervalo. |
| `MOTION_SURFACE` | Aísla la pose indicada por `surfaceFrame`. Revisa pesos, Preserve Volume y el orden de modificadores. |
| `MOTION_INTERPOLATION` | Las claves coinciden peor entre fotogramas. Compara las curvas Bézier con el horneado del exportador. Si aumentas los fps, redistribuye las claves para mantener la duración. |
| `MOTION_TEXTURE`, `MOTION_MAPS` | Comprueba que las imágenes estén disponibles y que el material use un UV compatible. Los exportadores pueden empaquetar varios canales en una sola imagen. |

Lunarc revisa una armadura por archivo de salida, hasta 1024 huesos, 150 000 vértices por muestra y 20 000 triángulos de origen por malla. Para mantener la revisión acotada, divide tomas de más de 7200 intervalos o un millón de combinaciones de fotograma y hueso. El tiempo predeterminado es de 300 s. Puedes ampliarlo con `--timeout 900`. En Blender sin horneado GLB de la escena, prueba FBX para `--timeline`. Blender se inicia con las preferencias de fábrica y la ejecución automática de scripts desactivada. Un rig que depende de complementos o controladores Python puede necesitar un horneado previo en tu entorno.

## Probar en Studio

1. **Rig nuevo.** Abre una copia del lugar y usa [Import 3D](https://create.roblox.com/docs/studio/importer). Revisa el tipo de rig y la unidad de escala. Usa **Custom** para el ave. Revisa **Keep Zero Influence Bones** si la raíz u otros huesos no tienen pesos directos. Evita subir el recurso durante las pruebas. En las versiones que guardan clips durante la importación, búscalos en `ServerStorage/AnimSaves`.
2. **Rig existente.** Selecciónalo y abre **Animation Clip Editor → Import → From File**. Elige la pista y revisa **Rig Type**, **Rig Scale** y **Rest Pose Source**. Empieza con **Imported Rig** cuando coincidan los reposos. Si el rig de destino se importó con rotaciones de reposo a cero, compara **Imported Rig (Zeroed Rotations)** en una copia. Usar la primera pose como reposo puede cambiar las articulaciones si el clip empieza con el ala levantada.
3. **Validación.** Reproduce despacio. Observa un ciclo desde delante y otro de perfil. Comprueba la duración, el tamaño, el contacto de los pies o las alas, las manos en una herramienta y el giro del tronco. Prueba en Play con las prioridades y el controlador reales. Una previsualización correcta en Blender no garantiza el mismo resultado dentro del motor.
4. **Publicación.** Guardar el clip localmente y publicarlo como animación son operaciones distintas. Comprueba el propietario y los permisos del juego antes de publicar. Lunarc no lo hace en este flujo.

Referencias de Roblox · [Compatibilidad de FBX y glTF](https://devforum.roblox.com/t/4260501) · [Opciones de importación y reposo](https://devforum.roblox.com/t/4775593) · [Especificaciones de mallas](https://create.roblox.com/docs/art/modeling/specifications).

## Para agentes de IA

```bash
lunarc skills install --only lunarc-animation
lunarc model motion Ave.blend --list --json > Acciones.json
lunarc model motion Ave.blend --action Saludo --loop --json > Saludo.json
lunarc agent --config zed --motion Saludo.json
```

Ejecuta las órdenes de skills y agente en el proyecto. Usa el nombre de tu cliente. El [MCP de Lunarc](agentes.md#revisar-una-animación) lee el informe autorizado. Para revisar solo las acciones, cambia `Saludo.json` por `Acciones.json`. La herramienta no abre Blender ni recibe el `.blend`. Los nombres de acciones y huesos sí pueden llegar al cliente.
