---
name: lunarc-release
description: Revisar una versión de un juego de Roblox antes de abrir una beta o publicar. Usar para controles de calidad, regresiones y preparación de una reversión.
---

# Decidir si una versión está lista

Identifica revisión de Git, mapas, experiencia de destino y propietario. Prepara el informe sin publicar, subir recursos ni modificar permisos.

1. Comprueba cambios pendientes con `git status --short`. En un proyecto de confianza ejecuta `lunarc doctor --strict` y `lunarc verify`. Registra si se omitieron pruebas y qué mapas y contratos se comprobaron. Una compilación correcta no acredita una sesión de juego.
2. Prueba en una copia aislada el ingreso, la primera acción, reaparición, reconexión, dos clientes y un dispositivo táctil. Verifica las referencias entre mapas y el acceso a recursos desde el propietario correcto. Usa datos ficticios.
3. Enumera cambios persistentes. Comprueba si la versión anterior puede leer los datos nuevos. Ante una migración irreversible, define el procedimiento de recuperación antes de recomendar la salida.
4. Define qué observar tras el despliegue, quién puede intervenir y qué señal justificaría volver a la revisión anterior. Identifica la revisión recuperable por mapa y cómo comprobar que el juego vuelve a funcionar.

Entrega una decisión razonada con bloqueos, pruebas pendientes y pasos de recuperación. Distingue las tareas propuestas de las ejecutadas y deja la publicación para una acción expresamente autorizada.
