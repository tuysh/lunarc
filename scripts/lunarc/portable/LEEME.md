# Lunarc para Luau en Linux

Conserva esta carpeta completa. Puedes moverla antes de crear accesos directos. El gestor ya está compilado para la arquitectura de `PORTABLE.json`. Incluye la CLI, asistentes, guías, integración con Blender y servidor MCP de Lunarc. No incluye archivos de cuentas ni proyectos personales.

## Preparación

Primero coteja el SHA-256 del archivo descargado con la [versión publicada](https://github.com/tuysh/lunarc/releases). En una carpeta nueva, desde el directorio del paquete extraído, comprueba los archivos y prepara las herramientas del juego.

```bash
sha256sum --check SHA256SUMS
./lunarc --version
./lunarc setup --check
./lunarc setup
./lunarc setup --verify
export PATH="$PWD:$PATH"
```

Usa Linux con Bash, utilidades GNU, certificados HTTPS, curl y unzip. La descarga obtiene Rojo, su plugin, Lune, Luau LSP y definiciones de tipos para Roblox. Las herramientas auxiliares tienen sus propios requisitos de sistema. No hacen falta Rust ni Node.js para crear un juego de Luau. Si ya tienes las cinco descargas verificadas para tu arquitectura, puedes usar `./lunarc setup --offline --tools-from /ruta/a/target/lunarc` en lugar de `./lunarc setup`.

Puedes añadir `--link` a `setup` para crear `~/.local/bin/lunarc`. Respeta los enlaces y programas existentes. Si cambias de versión, extrae la nueva carpeta junto a la anterior y pruébala antes de actualizar tu `PATH`.

## Probar el flujo

```bash
cd ..
lunarc new Saltos --template tutorial --yes
cd Saltos
lunarc verify
lunarc agent --list
lunarc agent --config codex
```

Si quieres el asistente interactivo, usa `lunarc new`. Puedes elegir Vinegar, TuxBlox o un Studio remoto y, por separado, el [MCP local de solo lectura](https://github.com/tuysh/lunarc/blob/main/docs/agentes.md). Las pruebas ejecutan código del proyecto. Revísalo antes de aceptar ejecutar pruebas de terceros.

Para usar Blender instala Blender 4 o posterior. Para TypeScript, Sloptor y la traducción a fuentes TypeScript instala la [edición completa desde el repositorio](https://github.com/tuysh/lunarc/blob/main/docs/lunarc.md). En un juego de TypeScript existente, la edición portátil puede mostrar el Luau generado.

El paquete incluye el texto de licencia del proyecto en `LICENSE` y los avisos de las dependencias en `licenses/`.
