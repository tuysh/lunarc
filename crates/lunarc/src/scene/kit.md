# Un banco cerca de la fuente

Este taller de Lunarc v__VERSION__ permite probar una petición de IA sin escribir código ni calcular coordenadas. Empieza con los planos o abre una copia del lugar en Studio. Los dos lugares son de práctica y no contienen scripts. El complemento de Studio viene aparte y su instalación es opcional.

## 1. Compara los planos

Abre [Choque.svg](Choque.svg) y [Banco.svg](Banco.svg) en un navegador. Pide a tu agente «duplica el banco a la derecha del camino, a un stud del borde, mirando hacia la fuente». La farola ocupa el centro del primer intento. La opción `findFree` busca a lo largo del borde y conserva el margen.

| Petición | Qué comprobar |
| --- | --- |
| [Choque.json](Choque.json) | La farola bloquea la posición. No se debe habilitar la aplicación. |
| [Banco.json](Banco.json) | Se crea Banco Este y se conserva el banco original. |
| [Cerca.json](Cerca.json) | [El banco original se desplaza](Cerca.svg) y mira hacia la fuente. |
| [Encaje.json](Encaje.json) | [El farol se encaja](Encaje.svg) mediante dos Attachment. |

Para cada ejercicio empieza desde [Plaza.rbxlx](Plaza.rbxlx). [ConBanco.rbxlx](ConBanco.rbxlx) contiene el resultado del segundo ejercicio. El plano aproxima cada pieza por una caja. Comprueba el paso de un personaje en Studio.

## 2. Elige cómo probarlo

**En Studio con revisión manual.** Revisa [LunarcScene.lua](LunarcScene.lua). Si quieres usar el complemento, copia ese archivo en la carpeta de plugins locales de Studio y reinicia el editor. Con una copia de la plaza abierta en edición, elige **Lunarc → Colocar → Abrir JSON**. Carga una de las peticiones, pulsa **Revisar** y alterna entre origen y destino. **Aplicar en Studio** modifica la ventana actual. Usa **Deshacer** para volver. No necesitas conexión MCP ni una clave.

**En Linux desde el terminal.** Con [Lunarc y Lune instalados](https://github.com/tuysh/lunarc/blob/v__VERSION__/docs/portatil.md) abre una terminal en esta carpeta.

```bash
sha256sum --check SHA256SUMS
lunarc scene list --input Plaza.rbxlx
lunarc scene place Banco --input Plaza.rbxlx --on Plaza \
  --near Fuente --face Fuente --preview MiBanco.svg
```

Abre `MiBanco.svg` y compara con `Cerca.svg`. Si quieres guardar la copia, repite la orden con `--apply --confirm HUELLA -o MiPlaza.rbxlx` en lugar de `--preview MiBanco.svg`. Usa la huella de esa propuesta.

**Con un agente.** Usa `lunarc scene mcp --input Plaza.rbxlx --config zed` o sustituye `zed` por `codex`. La orden imprime la configuración del servidor de escenas de solo lectura. Pide al agente que explore la plaza, justifique la propuesta y te entregue solo los argumentos JSON de `lunarc_place` para revisarlos en el panel.

## 3. Prueba tu propia idea

Cambia de lado, elige otro punto de referencia y vuelve a revisar la propuesta. Si la posición queda fuera de la plaza, prueba otra relación. Lee la [guía de escenas y permisos](https://github.com/tuysh/lunarc/blob/v__VERSION__/docs/escenas.md) para mover dos grupos a la vez o trabajar desde una ventana remota.
