# Versiones de Lunarc

Lunarc usa [Versionado Semántico 2.0.0](https://semver.org/lang/es/). Las etiquetas empiezan por `v` y coinciden con `lunarc --version`. El compilador conserva su versión propia y su [historial de Sloptor](../CHANGELOG.md).

La interfaz pública de Lunarc comprende los comandos del lanzador Linux, las opciones de `lunarc.toml` y los campos documentados de las salidas JSON. Durante la serie `0.x`, las novedades se agrupan en versiones menores y las correcciones compatibles en versiones de parche.

## [v0.1.0](https://github.com/tuysh/lunarc/tree/v0.1.0) · 28 de diciembre de 2026

- Creación interactiva y por parámetros de juegos TypeScript de uno o dos lugares, con cliente, servidor, módulos compartidos y configuración de editor.
- Importación de proyectos existentes sin sobrescribir su configuración y coordinación de varios mapas desde `lunarc.toml`.
- Integración opcional con el MCP de Studio mediante Vinegar, TuxBlox o SSH. Incluye configuración local de clientes, una prueba de conexión y túneles para Rojo.
- Instalación de herramientas en Linux con enlace opcional en `~/.local/bin`, diagnóstico de dependencias y puertos, comprobación de tipos al guardar y salida JSON para herramientas.
- Compilación, sincronización local con Rojo, empaquetado de lugares, comparación de scripts con Lune y medición de rendimiento frente a rbxtsc.

Revisa la [guía de Linux](lunarc.md) y la [configuración de Studio](studio.md) para empezar.
