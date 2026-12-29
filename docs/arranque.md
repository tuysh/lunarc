# Comprobar el arranque en Studio

`lunarc smoke` prepara una copia de un lugar para **Play con un jugador**. En Studio, dos scripts de prueba intercambian mensajes por un [RemoteEvent](https://create.roblox.com/docs/reference/engine/classes/RemoteEvent). Cada lado comprueba que el juego haya creado el objeto que esperas y registra si observó un error durante la prueba. Después, desde Linux puedes revisar el resultado en la terminal o con el [MCP de Lunarc](agentes.md).

La preparación funciona sin cuenta y conserva el paquete original. Para obtener evidencia del motor necesitas Roblox Studio. El comando no inicia Play, no publica una versión y no envía datos a Open Cloud.

## Primera prueba

Puedes usar [la misión de saltos](lunarc.md#tu-primera-misión). Trabaja con un proyecto de confianza. Revisa las pruebas y los scripts que se ejecutarán en Studio. Desactiva el acceso de Studio a servicios de producción y no uses datos reales de jugadores.

```bash
lunarc new Saltos --language luau --template tutorial --yes
cd Saltos
lunarc verify
lunarc build
lunarc smoke prepare -o Arranque \
  --expect-server Workspace/Meta \
  --expect-client PlayerGui/Mision
```

Elige una carpeta nueva en el proyecto. En un juego con varios lugares añade `--place MAPA`. La carpeta de prueba y el archivo de salida del lugar se interpretan desde la raíz del proyecto. Dentro de la carpeta nueva, un `.gitignore` local excluye la copia, su bloqueo y `smoke.json`. Tus notas siguen visibles para Git. Evita añadir registros con datos privados.

1. Abre **`Arranque/Play.rbxlx`** en una ventana de prueba. Si el lugar original es binario, abre `Play.rbxl`. Para abrir la copia al prepararla puedes añadir `--open --launcher vinegar`, `tuxblox` o la variante correspondiente de [Flatpak](studio.md#abrir-un-lugar-local).
2. Deja Rojo desconectado de esta ventana. Empieza una sesión de [Play](https://create.roblox.com/docs/studio/testing-modes) con un jugador. El modo Run no inicia el cliente. Espera a que aparezca la interfaz.
3. En Linux revisa el registro del servidor. La espera termina en cuanto hay un resultado o se alcanza el límite.

```bash
lunarc smoke check Arranque --wait 75
```

4. Termina la sesión de Play y cierra la copia sin guardarla. Para probar otro paquete, crea una carpeta nueva. Puedes borrar las copias de prueba cuando ya no necesites consultar los resultados.

**Ensayo de fallo.** Sin cambiar el código, prepara otra carpeta con `--expect-client PlayerGui/MisionAusente`. Al repetir el procedimiento, el servidor debería devolver `ok` y el cliente `missing`. Si tampoco aparece `Workspace/Meta`, revisa primero la ventana de Studio y el arranque del servidor.

## Qué mide

| Opción | Efecto |
| --- | --- |
| `--seconds 5` | Observa el intercambio durante al menos cinco segundos después de que se identifique el cliente. Admite de 1 a 30. Se concede hasta un minuto adicional para el arranque. |
| `--expect-server Workspace/Meta` | Comprueba una ruta al final del intervalo en el servidor. Admite Workspace, ReplicatedStorage, Lighting, SoundService, ServerScriptService y ServerStorage. |
| `--expect-client PlayerGui/Mision` | Comprueba una ruta en el cliente. Admite Workspace, ReplicatedStorage, Lighting, SoundService y el PlayerGui del jugador local. |

Indica **nombres de instancias** con las mayúsculas exactas, separados por `/`. Cada segmento debe identificar un único hijo directo. Puedes omitir una ruta o ambas. Sin rutas, el resultado mide el intercambio y los errores observados. Para comprobar el juego en sí, elige objetos que solo existan cuando tus propios scripts se hayan iniciado correctamente. La presencia de una interfaz por sí sola no confirma su legibilidad ni que responda al tacto. Con streaming, una pieza alejada puede faltar en el cliente aunque exista en el servidor.

La copia contiene un Script en ServerScriptService y un LocalScript en StarterPlayerScripts. Lunarc deja intacto [ReplicatedFirst](https://create.roblox.com/docs/reference/engine/classes/ReplicatedFirst) para conservar el comportamiento de la pantalla de carga. Los observadores comprueban el entorno de Studio. El servidor crea un canal temporal, requiere un único jugador, recibe la señal del cliente, responde con un identificador de sesión y exige la respuesta correspondiente. Solo registra estados de la prueba, sin identificadores de jugadores ni mensajes de error.

[LogService.MessageOut](https://create.roblox.com/docs/reference/engine/classes/LogService#MessageOut) permite detectar errores durante la observación. Puede perder mensajes, incluidos los anteriores a la conexión de cada script. Un error observado puede proceder de otro componente de Studio. Revisa [las trazas de Output](lunarc.md#seguir-output-en-directo) para localizar la causa. Sigue comprobando el movimiento, las colisiones, el aspecto visual y la replicación con varios jugadores en pruebas de juego específicas.

## Elegir un registro y repetir

`check` consulta el registro de Studio más reciente en las ubicaciones de Vinegar y TuxBlox. Con varias ventanas conviene elegir el archivo del servidor. `--file` parte del directorio de la terminal. Acepta texto por entrada estándar con `--file -`. Usa un registro de confianza que conserve las líneas completas y los saltos de línea originales.

```bash
lunarc logs --list
lunarc smoke check Arranque --launcher vinegar --wait 75 --json
lunarc smoke check Arranque --file Salida.log --json
lunarc smoke check Arranque --file Salida.log --json | lunarc context --from -
```

`--wait` acepta de 0 a 180 segundos con un archivo. La primera revisión examina los últimos 8 MiB del registro. Con entrada estándar el límite total es de 8 MiB. Las tres señales necesarias deben estar en la ventana leída. El resultado se refiere al registro, que puede haberse copiado o simulado. El identificador y las huellas sirven para relacionar los archivos con las sesiones. No autentican los mensajes del motor.

Una consulta sin cursor incluye lo que ya estaba escrito. Si repites Play en **la misma copia**, conserva el `nextCursor` de la sesión anterior. Antes o después de iniciar el segundo Play ejecuta lo siguiente sustituyendo `CURSOR` por ese valor.

```bash
lunarc smoke check Arranque --file Salida.log --cursor CURSOR --wait 75 --json
```

Si se perdió el cursor, se mezclaron sesiones o se inició otra prueba, crea una carpeta nueva y repite Play. No combines señales de registros distintos.

## Interpretar el resultado

`prepare --json` puede devolver `ok=true` por haber creado la carpeta. En ese momento `phase=prepared` y `passed=false`. Para dar el arranque por comprobado exige el mapa correcto en `place`, `state=passed`, `passed=true`, `phase=complete` y `roundTrip=true`. Confirma además las rutas que esperabas en la preparación. `serverPath` y `clientPath` indican si la prueba las exigió.

| `state` de `check` | Interpretación |
| --- | --- |
| `passed` | Hubo intercambio y ambos lados devolvieron `ok`. |
| `failed` | Hubo intercambio. Mira `server` y `client`. `error` indica un error observado, `missing` una ruta ausente y `ambiguous` un nombre repetido. |
| `incomplete` | `phase` indica si falta el servidor (`awaitingServer`), el cliente (`awaitingClient`), la confirmación (`awaitingResult`) o terminar de escribir una línea (`partialLine`). |
| `timeout` | El propio observador en Studio agotó el plazo. Si termina antes la espera local puedes volver a consultar. |
| `conflict` | Cambió el jugador, había varios o el canal recibió una respuesta inesperada. |
| `superseded` | Hay otra prueba posterior en el mismo registro. |
| `invalid` | Revisa el cursor, la secuencia de señales o los archivos de la prueba. |

`check` sale con código 0 al pasar, 1 si las señales no confirman el arranque y 2 ante un error local de lectura, de uso o de integridad.

## Usar otro equipo o un agente

Para Studio remoto transfiere la copia al equipo de pruebas y contrasta su SHA-256 con `trial.copySha256` del informe de preparación. Conserva `smoke.json` y la copia de Linux en su carpeta y lleva el registro del servidor a Linux para usar `--file`. El túnel de Rojo no transfiere esos archivos.

Si el agente tiene acceso autorizado al [MCP de Studio](https://create.roblox.com/docs/studio/mcp), pídele que compruebe `list_roblox_studios`, el `studio_id` y `get_studio_state` en una ventana de prueba. Usará las herramientas que anuncie esa instalación, como `open_place`, `start_stop_play` y `get_console_output`. Dale la ruta de la copia en el equipo de Studio. Evita interferir con otra sesión o guardar cambios. Los formatos de consola pueden variar. Para la verificación automática conserva el registro original del servidor.

Para que el agente solo **revise el resultado** basta con una copia local y su registro. Primero crea el archivo de registro o elige uno que ya exista.

```bash
lunarc agent --config codex --log Salida.log --smoke Arranque
lunarc skills install --only lunarc-playtest
```

Integra la entrada siguiendo [la guía de agentes](agentes.md#proyecto-existente). `lunarc_project` devuelve `smokeBound` y el alias `smokePlace`. `lunarc_smoke` acepta `{}` o `{"cursor":"CURSOR"}`. El agente ve estados, alias y opciones de comprobación. No recibe rutas de objetos, nombres de archivos del registro, identificadores de sesión ni mensajes de consola mediante esta herramienta. Si usas otra copia, actualiza la entrada y reinicia el servidor.

## Conservación del lugar

- `prepare` lee el lugar empaquetado de hasta 100 MiB. La copia también debe caber en ese límite. Vincula la prueba mediante SHA-256 al paquete, la configuración, los observadores y la copia. Los cambios en fuentes pendientes de compilar quedan fuera del paquete.
- En XML `.rbxlx` se insertan los observadores y los contenedores que falten, conservando los bytes originales. En binario `.rbxl` Lune vuelve a serializar el lugar. En ambos casos se revisan la jerarquía y los scripts al releerlo. Para preservar propiedades de Studio que Lune aún no conoce, prefiere XML.
- La copia es desechable. `lunarc publish` rechaza los scripts con el atributo reservado `LunarcSmoke`. Studio y otros programas pueden guardar o publicar esa copia. Usa siempre el lugar original para los cambios definitivos.
