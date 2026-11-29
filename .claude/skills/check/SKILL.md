---
name: check
description: Comprobación de calidad de Claw Control antes de dar algo por terminado o de hacer commit - cargo fmt, clippy con -D warnings y tests del workspace, igual que el CI. Úsala al acabar cualquier cambio de código.
---

# Check

Ejecuta, en este orden, desde la raíz del repo, y para en el primer fallo:

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

- `cargo fmt` corrige el formato; si cambió archivos, dilo.
- Si clippy o los tests fallan: arregla la causa, no silencies el aviso (`#[allow(...)]` solo con motivo escrito en un comentario).
- Informa en una línea por paso: OK o el error resumido.
- El CI (`.github/workflows/ci.yml`) además compila `cargo build --release -p claw-control`; ejecútalo solo si el cambio toca `crates/app` o dependencias.
