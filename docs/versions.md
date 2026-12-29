# Versiones de Lunarc

Consulta el [historial de cambios](../CHANGELOG.md) para saber qué incluye cada versión y qué está en desarrollo. El compilador conserva su [historial independiente de Sloptor](sloptor-changelog.md).

Lunarc usa [Versionado Semántico 2.0.0](https://semver.org/lang/es/). La interfaz pública comprende los comandos del lanzador Linux, las opciones de `lunarc.toml` y los campos documentados de las salidas JSON.

- La serie `0.x` indica desarrollo inicial. Las novedades se agrupan en versiones menores y las correcciones compatibles en versiones de parche. Los cambios que requieren adaptar un proyecto se indican en el historial.
- La rama `dev` reúne los cambios en curso. Las versiones verificadas en `main` tienen una etiqueta `vX.Y.Z` que coincide con el número de `lunarc --version`.
- Para actualizar [una instalación portátil](portatil.md#actualizar-sin-perder-cambios), verifica y extrae el paquete de tu arquitectura en una nueva carpeta.
- Para actualizar un clon de `main`, ejecuta `git pull --ff-only` y `./lunarc setup` en la carpeta de Lunarc. El enlace existente en `~/.local/bin` seguirá funcionando.

## Al preparar una versión

Documenta cada cambio que afecte a los usuarios en la sección **Sin publicar** del [historial](../CHANGELOG.md). Al estabilizar una versión, agrupa esas entradas bajo su etiqueta y la fecha de publicación, actualiza los enlaces de comparación y comprueba que la versión de `crates/lunarc/Cargo.toml` coincide con la etiqueta. Actualiza el ejemplo de descarga de [la edición portátil](portatil.md#descargar-y-comprobar) y comprueba con `python3 test/lunarc.portable.py` que coincida con la versión del paquete. Conserva las etiquetas publicadas para poder reproducir instalaciones anteriores.
