# Open Cloud desde Linux

Puedes [sincronizar imágenes, sonidos y modelos](#sincronizar-recursos) o seguir estos pasos para revisar una copia existente de un lugar y decidir si quieres guardarla o publicarla. Funciona con Luau y TypeScript, sin abrir Studio ni configurar MCP. Para validar un modelo usando los permisos de una sesión de Studio, consulta [la guía de MCP](studio.md#revisar-y-subir-un-modelo-desde-linux).

Desde un cliente de IA puedes consultar [`lunarc_assets` y `lunarc_publish`](agentes.md#qué-puede-pedir-el-agente) sin compartir la clave ni dar acceso a la terminal. Devuelven el resumen del plan local. Reserva la confirmación y la subida para tu terminal.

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

El nombre del entorno es libre y no concede permisos. `save`, el valor predeterminado, guarda una versión en Roblox sin publicarla. `publish` publica una versión del lugar. Ambos modifican Roblox al aplicar el plan. Usa un lugar separado de pruebas para los primeros ensayos. Revisa el ID aunque el nombre diga `staging`. Si dos entornos apuntan al mismo ID, afectan al mismo lugar. El plan lo indica con un aviso y enumera las coincidencias en `sharedWith`, aunque los mapas se llamen de otra manera. Un cambio en esas coincidencias invalida la huella.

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

## Sincronizar recursos

`lunarc assets` crea referencias para imágenes, audio y modelos. Funciona con una cuenta individual o con un grupo que gestione el juego. **Empieza con una carpeta pequeña** que solo incluya lo que tengas permiso para subir. Elige el ID del propietario, que es distinto del ID del lugar.

```toml
[assets]
owner = "group:123456"  # o "user:123456"
directory = "assets"    # opcional
# module = "src/shared/Assets.luau"
```

Por defecto se usa la carpeta `shared` dentro de `project.source` y el archivo se llama `Assets.luau` o `Assets.ts` según el lenguaje. Puedes elegir otro nombre con `module`. El directorio debe existir dentro de las fuentes. Si ya hay un archivo tuyo con ese nombre o editaste el módulo generado, Lunarc lo conserva.

### Revisar el plan

```bash
mkdir -p assets
# Copia en assets los archivos que quieras revisar
lunarc assets
lunarc assets --json
lunarc assets --all --json
lunarc assets --check
```

La revisión funciona sin conexión ni credenciales. `--all` añade al informe los contenidos que ya tienen ID. `--check` devuelve 1 si hay trabajo pendiente. Un plan normal puede terminar correctamente aunque prevea subidas. Mira `summary.uploads`, `items` e `ignored` en el JSON.

- Lunarc agrupa por SHA-256. Si `ui/Sol.png` y `cielo/Sol.png` son idénticos, comparten ID. Se usa el nombre base del primer archivo en orden de ruta, hasta 50 caracteres, para `displayName`. Revisa ese nombre antes de enviar.
- El plan anticipa un recurso nuevo por contenido desconocido. Cambiar bytes crea un ID distinto. Renombrar o quitar un archivo solo cambia el módulo si los demás contenidos ya se conocen. No se borran objetos de Roblox ni los recibos antiguos.
- Añade a Git **tanto el módulo como `lunarc.assets.lock.json`**. Conserva el inventario de ese propietario en todas las ramas y coordina las subidas entre máquinas. Un clon sin el inventario no sabe qué subió otro equipo. `--check` comprueba el estado local, sin consultar moderación ni permisos.

### Formatos admitidos

| Archivos | Tipo solicitado | Qué revisar |
| --- | --- | --- |
| `.png`, `.jpg`, `.jpeg` | `Image` | Ancho y alto menores de 8000 px. El ID corresponde a la imagen para usar en texturas. |
| `.wav`, `.ogg`, `.mp3`, `.flac` | `Audio` | Comprueba duración, derechos y cuota mensual antes de subir. La guía de Roblox fija un máximo de siete minutos. |
| `.glb`, `.fbx` | `Model` | GLB 2.0 con mallas y dependencias incluidas. En FBX incorpora las texturas. El resultado es un paquete. `MeshPart.MeshId` requiere el ID de una malla individual. |

Se comprueban cabeceras y ciertos límites locales. Roblox decide si acepta el contenido. El límite local es de 20 000 000 bytes por archivo y 4096 entradas por carpeta de trabajo, incluidos los subdirectorios. Se omiten nombres ocultos y se enumeran las extensiones ignoradas. Se rechazan enlaces, archivos especiales y rutas fuera del proyecto. Para importar un escenario con control de escala, materiales y colisiones, sigue la [guía de mapas](mapas.md). Un ID de paquete por sí solo no monta el escenario.

### Elegir la representación de un mapa de Blender

Puedes conservar la entrega completa de `lunarc model map` en `assets/Costa/`. Lunarc comprueba los GLB seleccionados contra los tamaños y las huellas de `map.json`, sin subir la guía, las páginas HTML ni la maqueta. Si existen tanto `Mapa.glb` como archivos en `zonas/`, elige una estrategia en la sección `[assets]` que ya tienes.

| Ajuste | Resultado para una isla con cuatro zonas |
| --- | --- |
| `map_mode = "combined"` | Un GLB para el mapa completo, si cabe en el límite por archivo. |
| `map_mode = "zones"` | Cuatro GLB. Cambiar una zona puede reutilizar los otros tres. |
| `map_mode = "both"` | Ambas representaciones. El mapa completo repite la geometría de las cuatro zonas. |

La elección se aplica a todas las entregas de la carpeta. El campo `maps` de `--json` indica qué se seleccionó y qué se dejó fuera. Un GLB suelto no requiere esta opción. Antes de subir, Lunarc comprueba que estén presentes el bloque binario y las texturas PNG o JPEG integradas, y revisa las referencias de los materiales. Para comprobar cómo se ven, abre la [comparación de la entrega](fidelidad.md#comparar-una-captura-de-studio).

### Crear y reanudar

Usa una [clave con permisos de recursos](https://create.roblox.com/docs/cloud/guides/usage-assets#security-permissions) restringida al propietario. En Creator Dashboard selecciona `assets` con las operaciones que necesites de lectura o escritura. Evita guardar la clave en la terminal, en el chat o en `lunarc.toml`. Usa el mismo procedimiento de [entrada privada](#guardar-o-publicar-una-versión) del ejemplo de publicación y sustituye la última orden del subshell por esta. El ejemplo permite como máximo dos subidas.

```bash
lunarc assets --apply --confirm "$plan" --max-uploads 2 --wait 15 --json
```

`--max-uploads` rechaza el plan entero si supera el límite. `--wait` añade hasta 300 segundos de espera **por operación**. Sin espera, una respuesta pendiente se guarda de inmediato y puedes consultarla después. Cada nueva aplicación requiere la huella del plan actual. El plan incluye los archivos, la carpeta, el propietario, el módulo y el estado del inventario. La huella de un archivo individual no sirve como confirmación del plan.

| Estado | Qué hacer |
| --- | --- |
| `planned` | Revisa el plan antes de aplicar. Aún no se ha modificado el juego. |
| `current` o `synced` | El módulo local está al día. Revisa el cambio en Git, ejecuta `lunarc verify` y prueba los permisos y la moderación en Studio. |
| `pending` | Revisa otro plan. Las operaciones conocidas se consultan por `GET`. Si hay archivos nuevos y solo quieres resolver las operaciones pendientes, usa `--pending-only`. |
| `queried` | Ya no quedan consultas pendientes en el inventario. Revisa `lunarc assets` para actualizar el módulo. |
| `rejected` | Hubo un rechazo explícito. Revisa el motivo o la cuota y prepara otro plan antes de volver a intentarlo. |
| `unconfirmed`, `interrupted` o `blocked` | Examina los recibos y el panel de Roblox. Si falta una respuesta, evita repetir la subida. |
| `resolved` | Cambió únicamente el inventario local. Vuelve a revisar el plan. |
| `invalid` | Corrige el archivo, destino, límites, huella o credencial indicados. |

El módulo anterior se conserva durante una sincronización incompleta. Para consultar solo operaciones ya registradas, incluso si la carpeta original cambió, usa esta pareja de comandos con el mismo propietario. El segundo requiere la huella de **esa consulta** y una clave de lectura si hay operaciones.

```bash
lunarc assets --pending-only --json
lunarc assets --pending-only --apply --confirm HUELLA_DE_CONSULTA --wait 15 --json
```

Si la nueva revisión ordinaria indica cero subidas, puedes usar `--max-uploads 0` al aplicarla. Si además no quedan operaciones pendientes, Lunarc regenera el módulo sin clave.

### Recuperar un envío sin respuesta

Una desconexión tras empezar un `POST` puede dejar un recurso creado sin un ID de operación local. Busca la huella `sha256` de la entrada `resolve` y verifica el propietario, contenido y resultado en Creator Dashboard. Si confirmas que se creó, vincula el ID correcto. El siguiente ejemplo solo modifica el inventario, sin llamar a Roblox.

```bash
lunarc assets --resolve SHA256=ID --json
lunarc assets --resolve SHA256=ID --apply --confirm HUELLA_DE_CORRECCION
```

Solo si comprobaste que **no se creó**, puedes preparar y confirmar la variante `--resolve SHA256=retry`. Libera esa entrada para un futuro plan, sin iniciar una subida. Si hay una operación pendiente, `retry` se rechaza. No borres el inventario para eludir el bloqueo.

### Usar el módulo

Las claves son rutas relativas con `/` y conservan las mayúsculas y la extensión. Para un script vecino al módulo, estas funciones reciben una de las rutas que existen. Si la carpeta está vacía, el tipo `AssetPath` es `never`.

```luau
local ids = require(script.Parent.Assets)
local function recurso(ruta: ids.AssetPath): string
    return ids[ruta]
end
local sol = recurso("ui/Sol.png")
```

```ts
import { Assets, type AssetPath } from "./Assets";
function recurso(ruta: AssetPath): string {
    return Assets[ruta];
}
const sol = recurso("ui/Sol.png");
```

El resultado tiene el formato `rbxassetid://123456`. Para automatizar una revisión, instala `lunarc skills install --only lunarc-assets` y usa `lunarc assets --json | lunarc context --from -`. El [resumen](contexto.md) omite rutas, IDs y huellas. Para aprobar el envío, consulta siempre el plan completo.
