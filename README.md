# Claw Control

App ligera para Windows que sustituye las funciones de MSI Center M que se usan
de verdad en la MSI Claw 8 AI+ A2VM:

1. Cambiar el modo del mando al instante (XInput / DInput / escritorio) con aviso en pantalla.
2. Luces RGB según el modo.
3. Avisos de actualizaciones de BIOS, firmware ME, drivers y MSI Center M.

El firmware del mando **no** se toca nunca: eso sigue siendo cosa de MSI Center M.

## Estructura

```
crates/core      Lógica pura y testeable (protocolo, modos, API de MSI)
crates/platform  Adaptadores de Windows (HID, botón MSI, reconexión USB)
crates/app       Ejecutable: bandeja, aviso en pantalla y ajustes (Slint)
docs/            Protocolo HID y notas
```

## Desarrollo

```powershell
cargo test --workspace     # tests
cargo run -p claw-control  # ejecutar en modo debug
```

GitHub Actions compila `claw-control.exe` en cada push a `main`.

## Créditos

El protocolo del mando se ha estudiado en proyectos abiertos; ver
[docs/protocolo-hid.md](docs/protocolo-hid.md).

## Licencia

[MIT](LICENSE).
