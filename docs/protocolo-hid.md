# Protocolo HID del mando de la MSI Claw

> En construcción (fase 1). Aquí se documenta cómo se habla con el mando,
> a partir de proyectos abiertos. No se copia código: se reimplementa.

## Dispositivo

| Interfaz | Función |
|---|---|
| `VID_0DB0 PID_1901 MI_00` | Mando Xbox 360 (XInput) |
| `VID_0DB0 PID_1901 MI_01` | HID definido por el fabricante: canal de configuración (modo, RGB) |
| `VID_0DB0 PID_1901 MI_02` | Teclado / ratón / consumer: por aquí llega el botón MSI |

## Comportamiento conocido

- Cambiar de modo (comandos SWITCH_MODE + RESET) **provoca una desconexión USB**
  y el mando se vuelve a enumerar. La app debe tolerar la reconexión.

## Fuentes a estudiar

| Proyecto | Lenguaje | Licencia | Qué aporta |
|---|---|---|---|
| Driver `hid-msi` del kernel Linux (parches en LKML) | C | GPL-2.0 (por confirmar) | Modos, RGB, vibración, teclas M |
| InputPlumber | Rust | por confirmar | Soporte de la Claw |
| Handheld Daemon (hhd) | Python | por confirmar | Soporte de la Claw |
| Handheld Companion | C# | por confirmar | Soporte de la Claw en Windows |

## Reglas

- **Nunca** se escribe firmware en el mando.
- Cada comando que se envíe se contrasta antes con al menos una fuente.
