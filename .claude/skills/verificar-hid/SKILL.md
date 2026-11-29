---
name: verificar-hid
description: Contrasta byte a byte un comando HID del mando de la MSI Claw con las fuentes de docs/protocolo-hid.md antes de enviarlo o de añadirlo al código. Úsala siempre que se cree o cambie un comando HID (modo, RGB o cualquier report al interfaz MI_01).
---

# Verificar un comando HID

Regla del proyecto: **sin fuente, no se envía**. Y **nunca** firmware.

1. **Identifica el comando**: qué hace, a qué interfaz va (`MI_01` normalmente), tipo de report (output/feature) y los bytes exactos, en hex.
2. **Descarta firmware**: si el comando o su contexto en la fuente habla de firmware, bootloader, flash, DFU o actualización, **para y pregunta al usuario**. No sigas.
3. **Busca la fuente** en la tabla de `docs/protocolo-hid.md`. Lee el código o la documentación original de al menos una de ellas y localiza el mismo comando.
4. **Compara byte a byte** en una tabla:

   | Byte | Nuestro | Fuente | Significado |
   |---|---|---|---|

   Cualquier diferencia sin explicar = no verificado.
5. **Registra** en `docs/protocolo-hid.md`: el comando, los bytes, la fuente (archivo, línea o commit, enlace) y su licencia y crédito. No copies código: describe el protocolo con tus palabras.
6. **Veredicto**: `VERIFICADO (fuente X)` o `NO VERIFICADO (motivo)`. Si no está verificado, el comando no se usa en código que se ejecute contra el mando.
