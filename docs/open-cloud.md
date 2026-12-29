# Open Cloud desde Linux

Usa este flujo para revisar una copia existente de un lugar y decidir si quieres guardarla o publicarla. Funciona con Luau y TypeScript, sin abrir Studio ni configurar MCP. Para validar un modelo usando los permisos de una sesión de Studio, consulta [la guía de MCP](studio.md#revisar-y-subir-un-modelo-desde-linux).

## Elegir el destino

Añade estos apartados a `lunarc.toml` **en la raíz del juego**. Sustituye los números de ejemplo por los **ID de lugar** que ves en Creator Dashboard. Cada clave de `places` es un alias de `[rojo]`. Para varios mapas usa, por ejemplo, `places = { lobby = 111111, game = 222222 }`.

```toml
[publish.staging]
mode = "save"
places = { main = 111111 }

[publish.prod]
mode = "publish"
places = { main = 333333 }
```

El nombre del entorno es libre y no concede permisos. `save`, el valor predeterminado, guarda una versión en Roblox sin publicarla. `publish` publica una versión del lugar. Ambos modifican Roblox al aplicar el plan. Usa un lugar separado de pruebas para los primeros ensayos. Revisa el ID aunque el nombre diga `staging`. Si dos entornos apuntan al mismo ID, afectan al mismo lugar.

## Revisar sin conexión

Para el ejemplo usa la plantilla de un solo mapa. Ejecuta las pruebas y crea el paquete en un proyecto de confianza. `verify` trabaja con copias temporales. `build` escribe el paquete en la ruta configurada.

```bash
lunarc verify
lunarc build main
lunarc publish --env staging --place main
lunarc publish --env staging --place main --json
```

Con varios destinos en el entorno es obligatorio elegir uno. Puedes llamar a `lunarc publish CARPETA --env staging` desde fuera del juego. Si falta el archivo, la revisión devuelve un error y deja las fuentes intactas.

- **Qué se revisa.** El archivo `.rbxl` o `.rbxlx` ya existente. Lunarc limita el tamaño a [100 MiB](https://create.roblox.com/docs/projects/place-files), evita enlaces, toma una copia temporal privada y la deserializa con Lune. Aplica las [reglas del lugar](lunarc.md#reglas-para-el-lugar-empaquetado) sin ejecutar los scripts del juego. El servicio puede imponer límites adicionales.
- **Qué se confirma.** `file.sha256` identifica los bytes. `confirmation` identifica el plan, incluidas las reglas, el archivo, la ruta, el entorno, el mapa, el ID y el modo. Si algo cambia al aplicar, vuelve a revisar el plan. Un cambio de código que aún no se ha empaquetado queda fuera del archivo. Verifica la revisión de Git y compila de nuevo si corresponde.
- **Materiales y formas.** `studioOnly` cuenta las clases que [la API no actualiza](https://create.roblox.com/docs/cloud/guides/usage-place-publishing#limitations). Entre ellas están `SurfaceAppearance`, `EditableImage`, `EditableMesh` y los derivados de `PartOperation` y `BaseWrap`. Si cambiaste alguna, publica desde Studio. El aviso indica presencia en el paquete, sin comparar con Roblox. También puedes ver el aviso al guardar en `staging`.
- **Qué falta por comprobar.** La vista previa no consulta la cuenta, la propiedad del lugar ni su última versión remota. Coordina el cambio con el equipo y anota una versión recuperable del [historial de Roblox](https://create.roblox.com/docs/projects/version-history).

## Guardar o publicar una versión

Instala `curl` en el equipo que hará el envío. Crea una [clave de Open Cloud](https://create.roblox.com/docs/cloud/auth/api-keys) restringida al destino. Según la [guía oficial de publicación](https://create.roblox.com/docs/cloud/guides/usage-place-publishing), guardar necesita `universe-places:write` y publicar necesita `universe:publish`. Para publicar, crea la clave desde tu cuenta de usuario, incluso si el juego pertenece a un grupo. Las claves de grupo no admiten el permiso de publicación. Configura los permisos de consulta correspondientes para leer la operación.

Usa un gestor de secretos o el entorno de un proceso de confianza. Evita guardar claves en el juego, los argumentos, el historial de la terminal o el chat. Este ejemplo de Bash pide la clave en un subshell y no la muestra. Pega la huella del **plan** que acabas de revisar. El ejemplo supone el entorno `staging` de arriba.

```bash
(
  set +x
  read -r -p 'Huella del plan revisado > ' plan || exit 1
  read -r -s -p 'Clave temporal de Roblox > ' ROBLOX_API_KEY || exit 1
  printf '\n'
  export ROBLOX_API_KEY
  lunarc publish --env staging --place main --apply --confirm "$plan" --wait 15
)
```

Lunarc vuelve a revisar el paquete y el contrato. Tras confirmar la huella, envía la copia verificada a `https://apis.roblox.com/assets/v1/assets/ID` con un único `PATCH` multipart. El campo `published` depende del modo. `curl` omite su configuración personal y rechaza redirecciones. La clave se pasa por entrada estándar. La huella no identifica a la persona que aprobó el plan. Un proceso que posea la clave y acceso al proyecto puede calcularla, así que limita el acceso a las credenciales.

## Consultar sin repetir el envío

Una operación pendiente ya se ha entregado al servicio. Conserva su ID. Con `ROBLOX_API_KEY` disponible para la consulta, usa los mismos `--env` y `--place`. No necesitas tener el archivo en disco.

```bash
lunarc publish --env staging --place main --operation operations/ID --wait 30 --json
```

`--wait` añade hasta 300 segundos de consultas con intervalos crecientes. El valor predeterminado es cero. Esta consulta usa `GET` y nunca vuelve a subir el paquete. El resultado remoto puede cambiar después de terminar el comando.

| Estado JSON | Interpretación |
| --- | --- |
| `planned` | Revisión local correcta. Ninguna escritura remota. |
| `pending` | Se conoce la operación. Consulta más tarde con `--operation`. |
| `saved` | Roblox confirmó el ID y la revisión guardada sin publicar. |
| `published` | Roblox confirmó el ID y la revisión publicada. |
| `invalid` o `unavailable` | Revisa el plan, la configuración o las herramientas. Comprueba `uploadAttempted` si falló una consulta posterior. |
| `failed`, `mismatch` o `unconfirmed` | Hubo un rechazo, una discrepancia o falta una confirmación. Comprueba la operación o Creator Dashboard antes de decidir qué hacer. |

## Uso con agentes

Instala `lunarc skills install --only lunarc-release --update` en el proyecto. Empieza con `--json` y sin clave. Pide al agente que resuma `target`, `file`, `rules`, `studioOnly` y `confirmation` y contraste el destino con tu petición. Una autorización para revisar nunca implica publicar. Solicita el envío de un plan concreto solo si quieres que lo ejecute.

El código de salida es 0 para una lectura correcta, incluido `pending`, 1 para un resultado remoto fallido o incierto y 2 para errores de argumentos, credenciales o revisión local. Comprueba `state` además de `ok`. Conserva `operation` y `revisionId` como cadenas. Si faltó la respuesta después de enviar, repetir `--apply` puede crear otra versión. No automatices reintentos de escritura.
