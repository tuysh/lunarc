---
name: lunarc-playtest
description: Preparar una prueba de juego de Roblox y documentar resultados reproducibles. Usar con sesiones de Studio, dos clientes, emulación de dispositivos o errores al reaparecer.
---

# Observar a una persona jugar

Define una sola hipótesis y el hecho visible que la refutaría. Por ejemplo, al reaparecer se conserva la misión y solo el jugador que recogió la llave puede abrir la puerta. Da un objetivo sin revelar la solución.

1. Registra versión del juego, mapa, modo de entrada y estado inicial con datos ficticios. Reproduce la lógica pura con `lunarc test --filter NOMBRE --seed 71` si hay una prueba aplicable y confías en el proyecto.
2. En Studio verifica la perspectiva del cliente y del servidor por separado. En **Server & Clients** usa dos jugadores. Prueba incorporación tardía, dos acciones simultáneas, muerte y reaparición. Contrasta el inventario del servidor con la interfaz de ambos.
3. En una pantalla estrecha repite la acción sin teclado. Anota el instante del primer bloqueo y qué intentó hacer la persona. Si no tienes una sesión real, deja esta fila pendiente.
4. Reduce cada fallo a pasos mínimos con resultado esperado, observado, frecuencia y primera línea de código pertinente. Si hay traza, pasa solo ese fragmento a `lunarc trace`.

Entrega una fila por escenario con estado comprobado, fallido o pendiente. Distingue la simulación local, la emulación de Studio y la observación en dispositivo real. [Modos de prueba](https://create.roblox.com/docs/studio/testing-modes).
