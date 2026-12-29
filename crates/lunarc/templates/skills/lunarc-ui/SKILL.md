---
name: lunarc-ui
description: Diseñar interfaces de Roblox para móvil, teclado y mando. Usar al mejorar HUD, menús, controles táctiles, navegación, legibilidad, traducción o accesibilidad.
---

# Probar una interfaz mientras se juega

Empieza por la decisión que debe tomar el jugador. Dibuja sus estados de reposo, foco, espera, éxito, error y recuperación. Elige una acción primaria por pantalla.

- Sitúa el HUD sin ocultar el objetivo ni competir con el joystick, el salto y las zonas seguras del dispositivo. Combina anclas, disposición automática y límites de tamaño. Prueba textos largos, pantalla estrecha y cambio de orientación.
- Usa `GuiButton.Activated` en botones y una misma acción lógica para las entradas equivalentes. Comprueba navegación con mando, foco inicial y retorno del foco al cerrar un diálogo. Al alternar entre táctil y mando actualiza las pistas visibles.
- Expresa cada estado con texto o forma además de color. Repite la prueba con sonido desactivado, texto más grande y movimiento reducido. Evita que un cambio de tamaño oculte el botón para salir.
- Prueba dos pulsaciones rápidas durante una espera. Conserva la validación de la operación en el servidor aunque el botón esté temporalmente desactivado.

Entrega las rutas de los componentes y una tabla por dispositivo con la acción, el resultado observado y el bloqueo pendiente. Marca qué comprobaste en emulación. [Entrada en Roblox](https://create.roblox.com/docs/input).
