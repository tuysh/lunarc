# Roblox Studio desde Linux

Rojo sincroniza el código de cada lugar. El servidor [MCP integrado en Studio](https://create.roblox.com/docs/studio/mcp) permite que un cliente de IA inspeccione y modifique el lugar abierto. Puedes usar Rojo sin MCP y decidir más tarde si quieres habilitarlo.

El [MCP de Lunarc](agentes.md) se ejecuta en Linux y solo ofrece consultas locales. Con `--with-agent --client vscode` puedes usarlo por sí solo o añadirlo a una conexión de Studio. El perfil de Studio y las rutas de sus clientes se revisan con `lunarc mcp status --check-clients`.

## Preparar el plugin de Rojo

`lunarc setup` descarga el [plugin oficial de Rojo 7.8.1](https://github.com/rojo-rbx/rojo/releases/tag/v7.8.1) al directorio de herramientas de Lunarc y comprueba su SHA-256. Para ver su ruta y las carpetas locales que Lunarc ha detectado, ejecuta `lunarc studio plugin`. Con `--json` puedes consultar las rutas desde otra herramienta.

1. Si ya tienes Rojo en Studio, confirma la versión instalada para evitar duplicados. Lunarc solo detecta archivos locales cuyo nombre comienza por `Rojo`.
2. En la pestaña **Plugins** de Studio abre la carpeta de plugins. Comprueba la ruta real, sobre todo en prefijos antiguos de Vinegar. Para TuxBlox suele ser `~/.tuxblox/RobloxStudio/Plugins`.
3. Indica una carpeta existente. La primera orden comprueba el destino y la segunda copia el archivo. Reinicia Studio si estaba abierto.

```bash
plugins="$HOME/.tuxblox/RobloxStudio/Plugins"
lunarc studio plugin --dir "$plugins"
lunarc studio plugin --dir "$plugins" --install
```

La copia se comprueba de nuevo antes de instalarla. Una versión local distinta, varios archivos de Rojo o un enlace en el destino impiden la instalación. Se conserva el archivo existente. Si usas Studio en otro equipo, puedes transferir tú mismo el `Rojo.rbxm` indicado por `lunarc studio plugin` a la carpeta local de plugins de ese equipo.

## Abrir un lugar local

Una vez completada la configuración inicial del lanzador, puedes probar qué archivo se abriría y qué comando se usaría. Ninguno de estos comandos necesita un cliente de IA. Elige la variante de tu instalación.

```bash
lunarc studio open --place lobby --launcher vinegar --dry-run
lunarc studio open --place lobby --launcher tuxblox
lunarc dev lobby --open --sourcemap --launcher vinegar-flatpak
```

Con `studio open` elige un archivo de salida ya generado. Si solo tienes un lugar, omite `--place`. Con `--dry-run --json` puedes consultar la ruta, su existencia, el puerto configurado y el comando sin abrir nada. `dev --open` genera el lugar inicial y abre Studio una vez que Rojo responde. Al detener `dev` con Ctrl+C, la ventana del lanzador se mantiene independiente. En Studio conecta el plugin a la dirección que indica la terminal. Guarda tus cambios de Studio en una copia antes de volver a empaquetar.

| `--launcher` | Cómo se abre el lugar |
| --- | --- |
| `vinegar` | [`vinegar run`](https://github.com/vinegarhq/vinegar/blob/617dc5ffedb8e21cad57f64609bca8fcf4e4cf5e/cmd/vinegar/app.go#L166) con la ruta de Wine en la unidad `Z:` |
| `vinegar-flatpak` | `org.vinegarhq.Vinegar` con el archivo compartido por el portal |
| `tuxblox` | [`TuxBloxLauncher --open-file`](https://tuxblox.net/docs/advanced/command-line/launcher) con la ruta de Linux. Puedes elegir la ubicación mediante `TUXBLOX_ROOT` |
| `tuxblox-flatpak` | `net.tuxblox.TuxBlox` con el archivo compartido por el portal |

Las variantes Flatpak usan [`--file-forwarding`](https://docs.flatpak.org/en/latest/flatpak-command-reference.html#flatpak-run) para compartir el archivo seleccionado con lectura y escritura temporales. Se necesita un portal de documentos funcional. Si el prefijo de Wine usa otra unidad o el portal falla, abre una copia desde Studio. En una instalación local de Vinegar o TuxBlox ya configurada con `lunarc mcp setup`, puedes omitir `--launcher`. Un perfil remoto requiere abrir el lugar en el otro equipo.

## Elegir la conexión

En una terminal, `lunarc new` e `init` ofrecen las cuatro opciones. Para cambiar la elección entra en la carpeta de tu proyecto y ejecuta `lunarc mcp setup`. Si trabajas desde el fork, también puedes usar `./lunarc mcp setup /ruta/al/proyecto`. Ninguno de estos pasos inicia Studio ni abre una sesión SSH.

El asistente busca los archivos de Vinegar y TuxBlox y el cliente SSH local sin ejecutar los programas. Las instalaciones detectadas se indican junto a cada opción. Siempre puedes elegir un proveedor que vayas a instalar más tarde. La primera opción sigue siendo **Sin MCP por ahora**. Puedes practicar con [`lunarc new --dry-run`](lunarc.md#revisar-el-proyecto-antes-de-crearlo) y comprobar la conexión real más adelante con `lunarc mcp test`.

| Opción | Preparación | Comando sin preguntas |
| --- | --- | --- |
| Sin MCP | Útil para empezar solo con Rojo | `lunarc mcp setup --mcp none --yes` |
| Vinegar | Instala y abre Studio al menos una vez | `lunarc mcp setup --mcp vinegar --yes` |
| TuxBlox | Localiza `studio-mcp` en el lanzador | `lunarc mcp setup --mcp tuxblox --yes` |
| Otro equipo | Comprueba SSH desde Linux | `lunarc mcp setup --mcp remote --host estudio --remote-os windows --yes` |

Puedes pasar los mismos parámetros al crear un juego.

```bash
lunarc new taller --name "Taller de islas" --mcp vinegar --client codex --install --yes
cd taller
lunarc build
lunarc mcp status
```

**En Studio**, abre un lugar de prueba y ve a Assistant → … → Manage MCP Servers → Enable Studio as MCP server. Usa solo clientes y proyectos de confianza. Un cliente con acceso a Studio puede cambiar objetos y ejecutar código. Revisa los permisos, las ediciones y las propuestas de sincronización de Rojo.

Antes de abrir el cliente, puedes ejecutar `lunarc mcp test` para probar la conexión durante un máximo de 15 segundos. Lunarc inicia el transporte configurado, negocia el protocolo, consulta la lista de herramientas y cierra la sesión. La prueba no ejecuta herramientas ni modifica el lugar. Una respuesta correcta confirma que el servidor ofrece herramientas. Verifica en Studio que la ventana activa sea la adecuada.

```bash
lunarc mcp test --timeout 30 --json
lunarc mcp test --require-tool list_roblox_studios
```

Con `--require-tool`, la prueba busca el nombre exacto en todas las páginas de `tools/list`. Si falta, devuelve código 1. Con `--json` puedes ver también las herramientas que sí anunció el servidor. Esta consulta permite detectar una configuración que apunta a otro proveedor. El nombre por sí solo no autentica al servidor.

## Conectar el cliente

En el asistente puedes crear el archivo del cliente o elegir la configuración manual. `--client` solo crea archivos nuevos. Si el archivo ya existe, copia únicamente la entrada `roblox-studio` que muestra `lunarc mcp config` dentro de la sección correspondiente. Conserva los demás servidores.

| Cliente | Archivo en el proyecto | Entrada para integrar |
| --- | --- | --- |
| Codex | `.codex/config.toml` | `lunarc mcp config --format codex` |
| Claude Code | `.mcp.json` | `lunarc mcp config --format claude` |
| VS Code | `.vscode/mcp.json` | `lunarc mcp config --format vscode` |
| Cursor | `.cursor/mcp.json` | `lunarc mcp config --format cursor` |

En **Zed**, usa `lunarc mcp config --format zed`. Abre la configuración personal con `zed: open settings file` e integra `roblox-studio` en `context_servers`. Esta entrada apunta al juego desde el que ejecutaste la orden. Desactívala si trabajas en otro proyecto. El [agente local de Lunarc](agentes.md#conectar-el-agente-a-zed) funciona por separado. Los comandos de reparación automática de clientes dejan intactos los ajustes de Zed.

Reinicia el cliente o recarga la ventana, y acepta la configuración del proyecto si confías en ella. El cliente ejecuta `lunarc mcp run` por **stdio**. No hace falta iniciar manualmente ese proceso. En Studio comprueba el indicador de conexión. Si hay varias ventanas, pide al cliente que consulte `list_roblox_studios` y use el `studio_id` del lugar correcto.

### Si cambias el proyecto o Lunarc de carpeta

Desde la carpeta nueva, comprueba las rutas antes de abrir el cliente. Si moviste el juego tendrás que elegir el perfil de nuevo. Lunarc no reutiliza un destino SSH de otra ruta.

```bash
lunarc mcp status
lunarc mcp setup                            # si falta el perfil, elige configuración manual del cliente
lunarc mcp repair --client vscode            # revisa la propuesta
lunarc mcp repair --client vscode --apply    # actualiza las dos rutas y reinicia VS Code después
lunarc mcp status --check-clients
```

Sustituye `vscode` por `codex`, `cursor` o `claude` según el archivo que uses. La reparación automática requiere un archivo idéntico al que genera Lunarc con las rutas anteriores. Si incluye Studio, configura primero un perfil activo para esa carpeta. Si solo incluye el MCP local de Lunarc, puedes repararlo sin un perfil de Studio. Si añadiste un comentario, otro servidor o cualquier ajuste, conserva el archivo y combina la entrada de `lunarc mcp config --format vscode` a mano.

`status` y `doctor` comprueban las entradas `roblox-studio` y `lunarc` de los cuatro archivos de la tabla. Admiten comentarios en JSON, omiten enlaces simbólicos y limitan la lectura a 1 MiB por archivo. No prueban los comandos del cliente. En `mcp status --json`, cada elemento de `clients` indica el cliente, el archivo relativo, el estado y si coincide con la plantilla (`generated`). El campo opcional `servers` vale `local` para Lunarc y `both` para los dos servidores. `enabled` y `ready` siguen describiendo solo el perfil de Studio.

Con `--check-clients` el comando también falla si detecta `projectMoved`, `launcherMoved`, `disabled`, `linked` o `unreadable`. Las rutas vigentes (`current`) y los comandos externos (`external`) no provocan errores. Revisa los comandos externos por tu cuenta. Si ningún archivo contiene la entrada, no necesitas crear uno para usar la configuración manual.

### Datos locales

- Lunarc guarda una preferencia privada por ruta canónica del proyecto bajo `$XDG_CONFIG_HOME/lunarc/studio/` o `~/.config/lunarc/studio/`. `lunarc mcp status` muestra dónde está el archivo. Cada desarrollador puede elegir su propio entorno. No se guardan claves ni contraseñas.
- Las entradas de los clientes contienen rutas absolutas del lanzador y del proyecto. Las plantillas las excluyen de Git. Al importar un proyecto, revisa el archivo antes de añadirlo a Git.
- Para desconectar el proyecto usa `lunarc mcp setup --mcp none --yes`, quita la entrada del cliente y desactiva el servidor en Studio si has terminado. El comando no interrumpe sesiones ya abiertas.

## Vinegar

Lunarc detecta primero la instalación nativa y después Flatpak. Puedes forzar una con `--vinegar native` o `--vinegar flatpak`. El [comando exec de Vinegar](https://github.com/vinegarhq/vinegar/blob/617dc5ffedb8e21cad57f64609bca8fcf4e4cf5e/cmd/vinegar/main.go) ejecuta el servidor con el Wine y el prefijo configurados por el lanzador.

Busca `deployment/StudioMCP.exe` bajo el [directorio de datos de Vinegar](https://github.com/vinegarhq/vinegar/blob/617dc5ffedb8e21cad57f64609bca8fcf4e4cf5e/internal/dirs/dirs.go). En Linux suele ser `~/.local/share/vinegar` y en Flatpak `~/.var/app/org.vinegarhq.Vinegar/data/vinegar`. También reconoce el antiguo árbol `versions/version-*/StudioMCP.exe`. Si falta el comando `exec`, actualiza Vinegar. Comprueba que Studio se abrió con esa misma instalación.

## TuxBlox

Sigue la [guía de TuxBlox](https://tuxblox.net/docs/using-tuxblox/studio-mcp) para preparar el servidor de Studio. Lunarc busca el ejecutable `studio-mcp` en las [ubicaciones de TuxBlox](https://tuxblox.net/docs/advanced/files-and-folders). Comprueba primero `~/.tuxblox`, después la carpeta de datos de la AppImage (`$XDG_DATA_HOME/tuxblox` o `~/.local/share/tuxblox`) y finalmente `~/.var/app/net.tuxblox.TuxBlox/data/tuxblox` para Flatpak. Si defines `TUXBLOX_ROOT` con una ruta absoluta, limita la búsqueda a esa carpeta.

Para indicar una instalación concreta, usa **Settings → Advanced → Copy MCP Gateway Location** y pega la ruta completa entre comillas. La opción `--gateway` tiene prioridad sobre la detección automática.

```bash
lunarc mcp setup --mcp tuxblox --gateway "/ruta/a/TuxBlox/studio-mcp" --client vscode --yes
```

## Studio en otro equipo

1. Desde Linux, comprueba que `ssh estudio` llega al equipo que ejecuta Studio. Puedes usar `usuario@equipo` o un alias de `~/.ssh/config`. Comprueba la identidad del equipo y configura la autenticación por clave o agente. El cliente MCP usa SSH sin terminal ni preguntas. Si necesitas otro puerto, usa `--ssh-port 2222` o decláralo en el alias.
2. Abre Studio con el **mismo usuario del equipo remoto**. Activa el servidor MCP. En Windows el comando remoto usa el `mcp.bat` oficial en `%LOCALAPPDATA%\Roblox` desde `cmd.exe`. También hay opciones `--remote-os macos`, `vinegar` para la instalación nativa y `tuxblox` para la ruta predeterminada.
3. Configura el cliente y ejecuta `lunarc dev --tunnel`. Si necesitas un lugar inicial, añade `--build` y abre una copia del archivo generado en el equipo con Studio.

```bash
lunarc mcp setup --mcp remote --host estudio --remote-os windows --client codex --yes
lunarc dev --tunnel
```

El túnel solicita un reenvío inverso de cada puerto de Rojo en la interfaz `127.0.0.1` remota hacia el mismo puerto en `127.0.0.1` de Linux. Mantén `GatewayPorts no` en el servidor SSH y permite el reenvío remoto. En Studio conecta el plugin a `127.0.0.1` con el puerto indicado por `dev`. El túnel transporta Rojo. El cliente MCP abre su propia conexión SSH cuando la necesita.

Para servir solo un mapa, ejecuta `lunarc dev lobby 45001 --tunnel`. Ctrl+C detiene todos los procesos de esa sesión. Si ya tienes `lunarc dev lobby 45001` activo, abre solo el túnel desde otra terminal con `lunarc tunnel --place lobby --port 45001`. Si el servidor rechaza el reenvío, comprueba su configuración y que el puerto remoto esté libre.

**Solo Rojo, sin MCP.** Ejecuta `lunarc dev --tunnel --host estudio`, o bien `lunarc tunnel --host estudio` en otra terminal si ya tienes `dev` activo. Un alias temporal y su puerto SSH opcional (`--ssh-port 2222`) se aplican a esa sesión. El perfil de MCP permanece intacto.

Antes de abrir el túnel, Lunarc consulta `/api/rojo` en la interfaz local y coteja el nombre del proyecto de cada mapa. Puedes revisar los puertos del manifiesto con `lunarc doctor --live`. La comprobación detecta errores de configuración. Dos copias del mismo proyecto pueden compartir nombre. Usa un equipo y un servidor de confianza. Rojo valida el puerto de la cabecera HTTP `Host`, así que el puerto de cada mapa debe coincidir a ambos lados del túnel.

Si solo puedes abrir SSH **desde Windows hacia Linux**, usa el [reenvío local de Rojo desde PowerShell](lunarc.md#conectar-studio-desde-windows).

## Mover objetos desde Linux

Ejecuta `lunarc mcp studios` y después `lunarc scene list --studio-id ID` para explorar una ventana en edición. [Prueba la plaza desde la terminal o un agente](escenas.md#trabajar-en-una-ventana-de-studio). La integración directa es experimental. El agente necesita `--allow-edit` para cambiar el lugar desde el servidor de escenas. Si Studio deniega el historial de cambios, usa una copia local en formato XML.

## Revisar en 3D sin conectar al agente

Con `lunarc scene plugin -o LunarcScene.lua` puedes generar el [complemento local de colocación](escenas.md#revisar-una-propuesta-dentro-de-studio). La IA entrega una petición JSON y la persona que tiene abierto Studio revisa la vista 3D, aplica el cambio y lo puede deshacer. También permite crear la propuesta desde el Explorador.

## Revisar y subir un modelo desde Linux

Desde el proyecto, separa la inspección local, la consulta de permisos y la subida. El archivo se interpreta desde el directorio de la terminal. Puedes indicar el proyecto después del archivo. Las consultas usan el mismo transporte configurado para Vinegar, TuxBlox o SSH.

```bash
# Funciona incluso sin un proyecto o una conexión
lunarc mcp upload "modelos/Faro.glb"

# Solo lecturas en Studio
lunarc mcp studios
lunarc mcp upload "modelos/Faro.glb" --check --studio-id "$VENTANA"
```

El primer comando revisa la extensión FBX o GLB, la cabecera y el tamaño local de hasta 20 MB. Muestra la huella SHA-256 del archivo. Los otros dos comandos enumeran ventanas y consultan los permisos de la experiencia. Reemplaza `$VENTANA` por el ID actual de Studio, no por el ID del lugar. Con una sola ventana, `--check` puede seleccionarla por ti. Abre primero un lugar de la experiencia publicada. Si hay varias ventanas con el mismo nombre, comprueba también el ID del lugar.

Para ver la petición propuesta sin enviarla, da el propietario correcto del juego y la ruta absoluta del modelo en el equipo de Studio. Por ejemplo, si el propietario es un grupo y Studio se ejecuta en Windows, sustituye los valores del ejemplo antes de continuar.

```bash
VENTANA='ID de la ventana'
PROPIETARIO='group:123456'
RUTA_STUDIO='C:\Modelos\Puerto\Faro.glb'
lunarc mcp upload "modelos/Faro.glb" --check --json \
  --studio-id "$VENTANA" --owner "$PROPIETARIO" --studio-path "$RUTA_STUDIO"
```

Con una cuenta personal usa `user:ID`. La vista JSON indica `mode` (`preview`, `check` o `upload`), `model.sha256`, `permissions`, `request`, `uploadAttempted` y `receipt`. Las rutas locales y el destino son privados. Evita pegar esta salida en un informe público. `permissions.uploadDirectories` puede indicar `empty`, `listed` o `unknown`. En modo `check`, `ok` indica que terminó la revisión sin detectar una denegación. Solo Studio puede confirmar el acceso a un archivo durante una subida.

La ruta de Studio debe tener el mismo nombre de archivo y la misma extensión. Lunarc no envía bytes por SSH, no mueve modelos a carpetas aprobadas ni puede comprobar que la copia en otro equipo coincida con el original. Si trabajas con dos archivos, compara ambas huellas con `sha256sum` en Linux o `Get-FileHash` en PowerShell. Con `--sha256 HUELLA`, Lunarc comprueba que la copia **local** coincide con la revisión que aprobaste. También vuelve a leerla justo antes de enviar la petición.

**El siguiente paso puede crear un recurso permanente.** Verifica el propietario, el nombre y la experiencia. Solo cuando quieras publicar ese modelo, usa `--apply` en lugar de `--check`. Indica el ID de ventana, el propietario y la ruta completa incluso con una sola ventana. Sustituye `HUELLA` por la huella revisada.

```bash
lunarc mcp upload "modelos/Faro.glb" --apply --sha256 HUELLA \
  --studio-id "$VENTANA" --owner "$PROPIETARIO" --studio-path "$RUTA_STUDIO"
```

La herramienta intenta un solo `POST` mediante `open_cloud_invoke`. Studio gestiona las credenciales. Lunarc admite el campo de archivos como mapa o como lista de descriptores según el esquema MCP. Si no lo reconoce, detiene el envío y puedes consultar `rbx-open-cloud-usage` en tu cliente. El nombre predeterminado es el del archivo sin extensión. Puedes usar `--name` y `--description` al revisar y al enviar.

Un recibo `operations/ID` indica que la [API de recursos](https://create.roblox.com/docs/cloud/guides/usage-assets) está procesando la solicitud. Consulta el estado sin volver a subir el archivo.

```bash
lunarc mcp operation operations/ID --studio-id "$VENTANA" --json
```

Comprueba `receipt.done` y `receipt.assetId`. La moderación y la inserción en el lugar son pasos independientes. Si se interrumpe la conexión durante la subida, revisa Creator Dashboard antes de iniciar otra. El tiempo de espera es de 30 segundos por sesión. Puedes ajustarlo con `--timeout` entre 1 y 120.

## Si Studio devuelve una lista de carpetas vacía

En algunos equipos, `get_permissions` devuelve `"upload_directories": []` incluso con carpetas compartidas. La [respuesta del DevForum](https://devforum.roblox.com/t/studio-mcp-returns-empty-uploaddirectories-even-after-i-add-my-fbx-folders/5040645/2) documenta casos de subida correcta con la lista vacía. La lista sola no confirma ni descarta el acceso.

1. Comprueba la ventana y abre un lugar de la experiencia publicada. En **MCP Permissions** revisa `asset:read`, `asset:write` y **Local file access**. Guarda con **Save**. Studio controla los [permisos por usuario y experiencia](https://create.roblox.com/docs/studio/mcp-open-cloud).
2. Comprueba la ruta absoluta que ve Studio, con el prefijo, las mayúsculas y las subcarpetas exactas. Wine y Flatpak pueden mostrar rutas distintas. Una sesión SSH no comparte con Studio los archivos de Linux.
3. Si quieres publicar ese archivo y has confirmado el propietario, pide al cliente un único intento mediante `open_cloud_invoke` y `POST /assets/v1/assets`, con los dos permisos y el archivo en el campo multipart `fileContent`. **Puede crear un recurso permanente a nombre de un grupo.** Evita usar una subida como prueba de conexión. Si recibes una operación, comprueba su estado antes de intentarlo de nuevo.
4. Si ves `is not a file or inside a directory shared with the Assistant`, detente. Comprueba la ruta y el juego. Con **Add files** puedes autorizar solo el FBX concreto en vez de dar acceso a toda una carpeta. El caso del foro no garantiza que Studio recorra subcarpetas.

La [skill opcional de Studio](skills.md) enseña este flujo al cliente. Puedes leerla con `lunarc skills show lunarc-studio`.

## Diagnóstico rápido

`lunarc mcp status` verifica los ejecutables en Linux sin abrir una conexión. En modo remoto verifica que existe `ssh`. Puedes leer el resultado con `--json`. Si el cliente se queda esperando, comprueba que el perfil corresponde a la carpeta abierta, que no hay mensajes de bienvenida en la salida estándar del shell remoto y que Studio acepta conexiones. Si el ejecutable funciona pero no hay herramientas, revisa el indicador de Studio y reinicia el cliente.
