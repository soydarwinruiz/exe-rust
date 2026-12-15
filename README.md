# eXe Rust Lab

Port experimental e independiente de eXeLearning para Windows, basado en Rust y Tauri 2.

**Versión 0.1.0: desarrollo, no estable.** El editor conserva el modo web estático de upstream (JavaScript/TypeScript); el motor Rust incorpora inspección de paquetes ELPX/ELP (contentv3.xml), verificación y copias sin sobrescribir. No se promete compatibilidad completa, mejoras de rendimiento medidas ni sustitución de los exportadores.

Upstream: https://github.com/exelearning/exelearning/tree/037791672013ce73d592351c8ed9197dc4113ec4

Licencia AGPL-3.0-or-later. Proyecto no oficial.

## Windows

Instalar Git, Bun, Rust estable MSVC, Visual Studio Build Tools con Desktop development with C++ y WebView2.
```powershell
cargo install tauri-cli --version '^2' --locked
.\prepare.ps1
.\build.ps1
```
El instalador experimental, si la compilación pasa, se encuentra en src-tauri/target/release/bundle/nsis/. Usar copias de proyectos; no reemplazar eXeLearning oficial.

```powershell
cargo test --manifest-path core/Cargo.toml
cargo run --release --manifest-path core/Cargo.toml -- inspect archivo.elpx
cargo run --release --manifest-path core/Cargo.toml -- verify archivo.elpx
cargo run --release --manifest-path core/Cargo.toml -- backup archivo.elpx copia.elpx
```

Las pruebas de CI deben pasar antes de generar binarios. No se distribuye una versión estable hasta verificar la edición, importación/exportación, persistencia y seguridad en WebView2. Ver MIGRATION.md.
