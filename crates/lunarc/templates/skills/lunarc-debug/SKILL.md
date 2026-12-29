---
name: lunarc-debug
description: Depurar una prueba intermitente, un error de Output en Studio o un fallo de CI con poco contexto. Usar para aislar trazas, reproducir semillas y comprobar una corrección.
---

# Reproducir antes de editar

Registra mapa, revisión, cliente o servidor y primera acción que falla. Conserva la salida original en privado. Para errores de Studio pasa solo la primera traza relevante por entrada estándar a `lunarc trace --place MAPA` y comprueba si coincide con la versión del código que estaba ejecutándose.

1. Para una ejecución previa lee `lunarc context --from pruebas.json`. Busca el primer fallo, nombre de prueba y semilla. Si la salida estaba recortada o falló la preparación, revisa el paso original antes de concluir que fue la prueba.
2. Usa `lunarc test --list` para localizar la ruta. En un proyecto de confianza reproduce con `lunarc test --filter FRAGMENTO --seed N` cuando exista semilla. Comprueba que la prueba consume `LUNARC_SEED`. Una semilla no controla la red ni el reloj real.
3. Aísla una causa por intento. Escribe una comprobación que falle con el caso observado. Cambia el mínimo necesario en la fuente y repite exactamente el caso. Después prueba semillas vecinas con `--repeat 5 --fail-fast` y comprueba el conjunto afectado.
4. Si solo sucede en Studio, describe los pasos y el estado de ambos lados de la conexión. Mantén el fallo como pendiente hasta probarlo en condiciones equivalentes.

Entrega la ruta y línea, el dato que explica la causa y la prueba antes y después. Evita volcar el registro completo.
