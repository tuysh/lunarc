# Experimentos para mejorar el desarrollo de Roblox en Linux

Estas propuestas quedan abiertas a pruebas. Para consultar los comandos disponibles, revisa la [guía de uso](lunarc.md) y el [historial de cambios](../CHANGELOG.md).

## Experimentos incorporados

En `v0.3.0` puedes probar la [instalación ligera](lunarc.md#preparar-el-entorno), [trabajar desde una terminal](lunarc.md#trabajar-en-una-sola-terminal) y [averiguar dónde aparece un archivo](lunarc.md#averiguar-dónde-aparece-un-archivo). Las pruebas de desarrollo cubren dos copias del juego con puertos en conflicto, interrupciones de SSH y la limpieza de procesos. El [diagnóstico para compartir](lunarc.md#diagnosticar-un-proyecto) permite omitir información local al pedir ayuda.

## Del primer comando a Play

| Experimento | Cómo comprobar su utilidad |
| --- | --- |
| Una primera misión jugable | Crear un circuito de tres plataformas. Cambiar la separación en un módulo compartido y comprobar con Lune que cada salto siga dentro del límite elegido. Validar el recorrido en Play. |
| Vista previa de importación | Mostrar el TOML y las carpetas sin montar antes de crear archivos. Comparar el resultado con una importación real y verificar que el ensayo dejó intacto el directorio. |

## Entender un juego sin abrir Studio

- **De una traza al editor.** Pegar la traza de Output, localizar el script en el árbol de Rojo y traducir la línea de Luau a TypeScript cuando haya un mapa de fuentes. Probar nombres con puntos, rutas repetidas y lugares distintos. Si hay ambigüedad, mostrar las coincidencias.
- **Contratos de publicación.** Declarar qué módulos y eventos deben estar en cada contenedor. Mover un módulo privado a `ReplicatedStorage` en un lugar de prueba y comprobar que la revisión falla antes de publicar. Las instancias creadas durante la partida requieren pruebas en Studio.
- **Presupuesto por lugar.** Medir los bytes de código compartido y detectar dependencias duplicadas entre mapas. Comprobar que el informe atribuye un aumento al módulo correcto. Medir el rendimiento y la memoria en Play por separado.
- **Volver a jugar una partida a partir de datos.** Usar un reloj virtual y una semilla para repetir una secuencia de acciones. Introducir una recompensa duplicada y verificar que la misma semilla reproduce el fallo en Lune.
- **Ensayo de redes inestables.** Inyectar retrasos, duplicados y desconexiones en una interfaz de transporte de prueba. Confirmar que una compra simulada se registra una sola vez. Contrastar después los resultados con el comportamiento de Roblox.

## Trabajar entre equipos

- **Sincronizar la última revisión válida.** Servir a Rojo una copia temporal del último código que pasó las comprobaciones. Provocar un error de sintaxis, verificar que el juego conserva la revisión anterior y corregir el archivo sin reiniciar la sesión.
- **Traer de vuelta cambios de Studio.** Previsualizar `rojo syncback --dry-run --list` contra una copia del lugar guardado. Revisar los cambios propuestos sin escribir sobre las fuentes ni sobre el Luau generado por TypeScript.
- **Ensayo de desconexión.** Arrancar dos servidores de Rojo y un servidor MCP de prueba en el propio equipo, interrumpir el túnel y comprobar que todos los procesos y puertos se liberan. El resultado debe identificar qué fase falló.
- **Historial visual de un lugar.** Comparar los inventarios de dos compilaciones en un informe local. Detectar script añadido, movido, desactivado o editado sin incluir su código fuente en el informe.
