# eXe Rust Lab

Port experimental e independiente de eXeLearning para Windows, basado en Rust y Tauri 2.

**Versión 0.1.0 — experimental, no estable.** El editor conserva el modo web estático de upstream (JavaScript/TypeScript); el motor Rust permite inspeccionar paquetes ELPX y ELP con contentv3.xml, verificar su lectura y crear copias sin sobrescribir. La edición, los exportadores y las actividades todavía no se han portado a Rust; no se garantiza paridad con el original.

- [Compilación y pruebas](https://github.com/soydarwinruiz/exe-rust/actions)
- [Instaladores experimentales](https://github.com/soydarwinruiz/exe-rust/releases)
- [Código original fijado](https://github.com/exelearning/exelearning/tree/037791672013ce73d592351c8ed9197dc4113ec4)

## Windows: compilar localmente

Instalar Git, Bun, Python 3, Rust estable MSVC, Visual Studio Build Tools con Desktop development with C++ y WebView2.
```powershell
cargo install tauri-cli --version '^2' --locked
.\prepare.ps1
.\build.ps1
```
El instalador se genera en src-tauri/target/release/bundle/nsis/. Usar copias de proyectos; no reemplazar eXeLearning oficial.

```powershell
cargo test --manifest-path core/Cargo.toml
cargo run --release --manifest-path core/Cargo.toml -- inspect archivo.elpx
cargo run --release --manifest-path core/Cargo.toml -- verify archivo.elpx
cargo run --release --manifest-path core/Cargo.toml -- backup archivo.elpx copia.elpx
```

CI compila el editor estático en Ubuntu, prueba el motor en Windows y Linux, empaqueta NSIS y comprueba instalación y apertura en Windows. Solo publica una pre-release con SHA-256 cuando esas etapas pasan. Esta comprobación de arranque no certifica la edición ni la exportación. No hay firma Authenticode ni actualización automática todavía.

Licencia AGPL-3.0-or-later. Proyecto no oficial. Ver LICENSE, LICENSE-NOTICE.md y MIGRATION.md.
