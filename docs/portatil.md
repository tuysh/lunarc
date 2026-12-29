# Instalar Lunarc para Luau en Linux

La edición portátil incluye el gestor estático, el lanzador de Bash, las 20 skills, los scripts de revisión, la integración con Blender y el [MCP local de Lunarc](agentes.md). Puedes crear proyectos y consultar las guías al extraer el paquete. El instalador añade Rojo, su plugin, Lune, Luau LSP y los tipos de Roblox.

| Si quieres… | Usa… |
| --- | --- |
| Crear juegos de Luau sin compilar el repositorio | El paquete de Linux de esta página. |
| Elegir Luau y compilar el gestor en tu equipo | [Instalación ligera desde el código](lunarc.md#preparar-el-entorno) con `./lunarc setup --luau-only`. |
| Compilar TypeScript con Sloptor y traducir las trazas al TypeScript original | [Instalación completa](lunarc.md#preparar-el-entorno) desde el repositorio con `./lunarc setup`. |

## Descargar y comprobar

1. Ejecuta `uname -m`. Los paquetes son para `x86_64` y `aarch64` (ARM64).
2. En [GitHub Releases](https://github.com/tuysh/lunarc/releases) descarga el `.tar.gz` de tu arquitectura y el archivo con el mismo nombre terminado en `.sha256`. Los archivos automáticos *Source code* contienen las fuentes.
3. Entra en la carpeta de descargas. Estos comandos usan la versión `v0.31.0`. Ajusta la versión si elegiste otra. Extrae en una carpeta nueva.

```bash
version=v0.31.0
paquete="lunarc-$version-linux-$(uname -m)"
sha256sum --check "$paquete.tar.gz.sha256" &&
  mkdir -p "$HOME/.local/opt" &&
  mkdir "$HOME/.local/opt/$paquete" &&
  tar -xzf "$paquete.tar.gz" -C "$HOME/.local/opt/$paquete" --strip-components=1 &&
  cd "$HOME/.local/opt/$paquete" &&
  sha256sum --check SHA256SUMS
```

Continúa solo si ves que las huellas coinciden. Usa la versión y las sumas del repositorio de confianza. El archivo de huellas permite detectar daños en la descarga. La comprobación interna verifica los archivos del paquete antes de iniciar el gestor.

## Instalar y probar

Necesitas Linux, Bash, utilidades GNU, tar, gzip, certificados HTTPS, curl y unzip. El gestor se compila con musl y las herramientas auxiliares mantienen sus propios requisitos de sistema. Para la edición portátil puedes prescindir de Rust, Cargo, Node.js y npm.

```bash
./lunarc --version
./lunarc setup --check
./lunarc setup --link
./lunarc setup --verify
export PATH="$HOME/.local/bin:$PATH"
lunarc doctor --json
```

Si ya tienes otro `~/.local/bin/lunarc`, `--link` lo conserva. En ese caso ejecuta `./lunarc setup` sin el enlace y, desde la carpeta del paquete, usa `export PATH="$PWD:$PATH"`. Comprueba qué versión está activa con `command -v lunarc` y `lunarc --version`. Mantén la carpeta completa. El gestor necesita los scripts que lo acompañan.

Para configurar un equipo sin red, lleva el paquete y una copia de `target/lunarc` de otra instalación verificada de la misma arquitectura. Desde el paquete extraído usa `./lunarc setup --offline --tools-from /ruta/a/la/copia --link` y `./lunarc setup --verify`. El instalador verifica las cinco descargas antes de usarlas. Si falla la comprobación del gestor, verifica el archivo descargado y vuelve a extraerlo en una carpeta nueva.

Para crear tu primera misión, sal del directorio de instalación.

```bash
mkdir -p "$HOME/Juegos"
cd "$HOME/Juegos"
lunarc new Saltos --template tutorial --with-agent --client codex --yes
cd Saltos
lunarc verify
lunarc agent --list
```

También puedes [configurar Zed, Neovim o VS Code](editores.md) en la carpeta del juego. Por ejemplo, `lunarc editor zed` usa los tipos y el servidor de Luau del paquete.

El ejemplo deja preparado el cliente de Codex. Puedes omitir `--with-agent --client codex` o elegir `claude`, `vscode` o `cursor`. Para escoger la plantilla, el cliente, las skills y la conexión con Studio de forma interactiva, usa `lunarc new`.

En proyectos de terceros revisa las pruebas antes de ejecutarlas. Para jugar en el motor abre `dist/main.rbxlx` tras ejecutar `lunarc build`. Para verificar el arranque del servidor y el cliente, prepara [una copia para Play](arranque.md). Para [medir el contador en varias pantallas](interfaz.md), genera la consulta con `lunarc ui probe Mision/Progreso`. Sigue [la guía de Studio](studio.md) para elegir Vinegar, TuxBlox o un equipo por SSH. [Blender](modelado.md) se instala por separado.

## Comprobar la edición desde un agente

`lunarc doctor --json` y la herramienta MCP `lunarc_project` incluyen `installation`. Un gestor portátil devuelve este objeto.

```json
{ "portable": true, "luauDefault": true, "typescriptTraces": false }
```

`luauDefault` indica el lenguaje propuesto en `new`. Al importar con `init`, la presencia de `tsconfig.json` conserva la propuesta de TypeScript. `typescriptTraces` se refiere a la traducción de las ubicaciones generadas al TypeScript original. Usa `lunarc doctor` en la carpeta del proyecto para comprobar si los programas necesarios están disponibles.

## Actualizar sin perder cambios

Extrae el nuevo paquete en su propia carpeta. Puedes reutilizar las descargas de la versión anterior mediante `--tools-from` si las huellas coinciden. Si han cambiado, repite `setup` con conexión y sin `--tools-from`. Prueba la nueva versión con `./lunarc rehearse`. Cambia tu `PATH` cuando quieras usarla. Si el cliente MCP guardó la ubicación anterior, revisa `lunarc mcp status --check-clients` y [repara sus rutas](studio.md#si-cambias-el-proyecto-o-lunarc-de-carpeta) en el juego.

## Generar los paquetes desde las fuentes

Este paso solo lo necesita quien vaya a compilar su propia distribución. Desde un clon de confianza, prepara Python 3.11 o posterior, Rust 1.100 o posterior con Cargo y el objetivo musl correspondiente.

```bash
rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
python3 scripts/lunarc/portable/build.py --arch x86_64
python3 scripts/lunarc/portable/build.py --arch aarch64
```

Los archivos se guardan en `target/portable/`. Elige otra carpeta con `--out` para repetir una compilación. La opción `--offline` requiere los objetivos de Rust y las dependencias de Cargo en caché. El resultado JSON identifica el archivo, el tamaño, la arquitectura, la versión y la huella SHA-256.

El empaquetador comprueba las cabeceras ELF sin ejecutar el binario, incorpora los avisos de los crates usados por Cargo y el texto de licencias de la biblioteca estándar de Rust. Incluye además los avisos de [musl](https://github.com/ifduyue/musl/blob/v1.2.5/COPYRIGHT) y la licencia de [usage](https://github.com/jdx/usage/blob/facfe1a78b411582e1fd8f2598222685ab92637e/LICENSE). Antes de distribuir una nueva versión revisa esos avisos, prueba la instalación en un entorno limpio y vuelve a ejecutar [el ensayo](lunarc.md#ensayar-sin-una-cuenta).
