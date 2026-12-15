# eXe Rust Lab

Port experimental e independiente de eXeLearning para Windows, basado en Rust y Tauri 2.

**Versión 0.2.0 — primera edición pública prevista, de alcance limitado.** El editor conserva el modo web estático de upstream (JavaScript/TypeScript); el motor Rust permite inspeccionar paquetes ELPX y ELP con contentv3.xml, verificar su lectura y crear copias sin sobrescribir y comparar dos archivos de proyecto por huella SHA-256 de cada recurso. La edición, los exportadores y las actividades todavía no se han portado a Rust; no se garantiza paridad con el original.

- [Compilación y pruebas](https://github.com/soydarwinruiz/exe-rust/actions)
- [Instaladores publicados](https://github.com/soydarwinruiz/exe-rust/releases)
- [Código original fijado](https://github.com/exelearning/exelearning/tree/037791672013ce73d592351c8ed9197dc4113ec4)

## Novedad: comparador de proyectos

En **Motor Rust → Comparar versiones de proyectos**, selecciona la versión anterior y luego la nueva. El informe muestra cambios en páginas, bloques, iDevices y recursos, y clasifica cada archivo como agregado, eliminado, modificado o idéntico, independientemente de fechas o compresión del ZIP. Permite guardar un informe TXT sin sobrescribir archivos. Es una comparación de paquetes, no un historial automático ni un diff pedagógico de texto. Funciona sin red y no altera los originales.

## Novedad: auditor de recursos y tamaño

En **Motor Rust → Auditar recursos y tamaño**, selecciona un ELPX para conocer el tamaño expandido de sus recursos, los archivos más pesados y los grupos de recursos de contenido idéntico. El informe TXT es exportable y no modifica el proyecto. Los bytes repetidos no son una estimación del ahorro comprimido ni implican que se puedan borrar archivos. Los ELP antiguos se auditan solo dentro de resources/.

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
cargo run --release --manifest-path core/Cargo.toml -- compare anterior.elpx nueva.elpx informe.txt
cargo run --release --manifest-path core/Cargo.toml -- audit proyecto.elpx auditoria.txt
```

CI compila el editor estático en Ubuntu, prueba el motor en Windows y Linux, empaqueta NSIS y comprueba instalación, inicialización del editor, edición, guardado ELPX, reapertura y verificación de integridad. Publica 0.2.0 con SHA-256 únicamente cuando esas etapas pasan; no sobrescribe versiones existentes. La prueba de ida y vuelta no certifica todos los iDevices ni formatos de exportación. No hay firma Authenticode ni actualización automática todavía.

Licencia AGPL-3.0-or-later. Proyecto independiente, no afiliado al proyecto eXeLearning original. Ver LICENSE, LICENSE-NOTICE.md y MIGRATION.md.
