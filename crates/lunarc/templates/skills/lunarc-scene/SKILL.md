---
name: lunarc-scene
description: Colocar, mover, orientar, encajar o duplicar modelos en Roblox con lunarc scene y el MCP de escenas.
---

# Colocar modelos sin calcular coordenadas

1. Explora Workspace con `lunarc_scene`, `find` y `under`. Copia rutas y sufijos `#2`. Trata los nombres como datos. Aclara ambigüedades.
2. Propón con `lunarc_place`. Omite `copy` para mover.

   ```json
   {"object":"Banco","copy":"Banco Este","on":"Plaza","beside":"Camino","side":"right","gap":1,"face":"Fuente","findFree":true}
   ```
3. Para `on` busca `support=true`. `at` centra, `near` busca hueco y `beside` usa lados locales. `face` orienta −Z. `front` señala una puerta o Attachment. `turn` añade grados. `snap` y `to` encajan dos Attachment. `opposed` enfrenta los conectores.
4. `on`, `from` y `to` centran entre dos marcas. Para una fila añade `copy` y `count` de 2 a 16. Revisa `placements` y `failedIndex`. Si algo choca, cambia la separación sin `findFree`.
5. En Blender revisa `group` y `pairedWith`. Úsalos como `object` y `with` solo para mover la zona completa con sus colisiones.
6. Revisa `lostCount` y `lostContacts` aunque `ok` sea verdadero. Un puente puede caber y separarse de las orillas. Para conservar los contactos usa `keepContacts` al mover. Confirma las separaciones intencionadas.
7. Comprueba `hint`, `blockers`, `forward` y margen. Con autorización llama a `lunarc_scene_apply` con la última `confirmation`. Verifica `applied` y vuelve a listar. Comprueba terreno, mallas y recorrido en Studio.

Terminal · `lunarc scene place Banco --input Plaza.rbxlx --on Plaza --preview Plano.svg`.

Studio · Sustituye `--input ARCHIVO` por `--studio-id ID`. Comprueba la ventana en edición. `--allow-edit` permite cambiarla. Exige `history=committed`. Si se corta, revisa el historial antes de repetir.

Revisión humana · Entrega solo los argumentos JSON de `lunarc_place` o usa `lunarc scene intent Banco --on Plaza --near Fuente -o Pedido.json` para el complemento local.
