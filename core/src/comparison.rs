// SPDX-License-Identifier: AGPL-3.0-or-later
//! Compare decompressed bytes, not ZIP timestamps or compression settings.
//! No extraction, modification, merge or semantic diff of project XML.
use super::{inspect_file, invalid, Report, Result};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs::File, io::{Read, Seek, Write}, path::Path};
use tempfile::NamedTempFile;
use zip::ZipArchive;

type Fingerprint = (u64, [u8; 32]);
struct Snapshot {
    report: Report,
    fingerprints: BTreeMap<String, Fingerprint>,
}
fn snapshot(path: &Path) -> Result<Snapshot> {
    let mut file = File::open(path)?;
    let mut report = inspect_file(&mut file, false)?;
    file.rewind()?;
    let mut zip = ZipArchive::new(file)?;
    if zip.len() != report.entries { return Err(invalid("El archivo cambió durante la lectura")); }
    let mut fingerprints = BTreeMap::new();
    let mut buffer = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i)?;
        if entry.is_dir() { continue; }
        let name = entry.name().to_owned();
        if !super::safe_name(&name) || name.len() > 4096 { return Err(invalid("Ruta ZIP insegura o demasiado larga")); }
        let size = entry.size();
        let mut hasher = Sha256::new();
        let mut read = 0u64;
        loop {
            let n = entry.read(&mut buffer)?;
            if n == 0 { break; }
            read = read.checked_add(n as u64).ok_or_else(|| invalid("Desbordamiento de tamaño"))?;
            total = total.checked_add(n as u64).ok_or_else(|| invalid("Desbordamiento de tamaño"))?;
            if read > size || total > super::MAX_TOTAL { return Err(invalid("Longitud ZIP inesperada")); }
            hasher.update(&buffer[..n]);
        }
        if read != size { return Err(invalid("Longitud ZIP inesperada")); }
        if fingerprints.insert(name, (size, hasher.finalize().into())).is_some() {
            return Err(invalid("Archivo duplicado"));
        }
    }
    if total != report.unpacked_bytes { return Err(invalid("El contenido ZIP cambió durante la lectura")); }
    report.verified = true;
    Ok(Snapshot { report, fingerprints })
}

#[derive(Debug)]
pub struct Comparison {
    pub before: Report,
    pub after: Report,
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
    pub unchanged: usize,
}
pub fn compare(before: &Path, after: &Path) -> Result<Comparison> {
    let a = snapshot(before)?;
    let b = snapshot(after)?;
    let mut result = Comparison { before: a.report, after: b.report, added: vec![], removed: vec![], changed: vec![], unchanged: 0 };
    for (name, hash) in &a.fingerprints {
        match b.fingerprints.get(name) {
            None => result.removed.push(name.clone()),
            Some(other) if hash != other => result.changed.push(name.clone()),
            Some(_) => result.unchanged += 1,
        }
    }
    for name in b.fingerprints.keys() {
        if !a.fingerprints.contains_key(name) { result.added.push(name.clone()); }
    }
    Ok(result)
}
impl Comparison {
    pub fn render(&self, limit: usize) -> String {
        use std::fmt::Write as _;
        let mut s = format!("COMPARACIÓN DE PROYECTOS · eXe Rust Lab\n\nAntiguo → nuevo\nFormato: {:?} → {:?}\nTamaño ZIP: {} → {} bytes\nTamaño expandido: {} → {} bytes\n", self.before.format, self.after.format, self.before.archive_bytes, self.after.archive_bytes, self.before.unpacked_bytes, self.after.unpacked_bytes);
        if self.before.format == super::Format::Elpx && self.after.format == super::Format::Elpx {
            let _ = writeln!(s, "Páginas: {} → {}\nBloques: {} → {}\niDevices: {} → {}\nRecursos: {} → {}", self.before.pages, self.after.pages, self.before.blocks, self.after.blocks, self.before.idevices, self.after.idevices, self.before.resources, self.after.resources);
        }
        let _ = writeln!(s, "\nAgregados: {} · Eliminados: {} · Modificados: {} · Iguales: {}", self.added.len(), self.removed.len(), self.changed.len(), self.unchanged);
        for (heading, entries) in [("AGREGADOS", &self.added), ("ELIMINADOS", &self.removed), ("MODIFICADOS", &self.changed)] {
            let _ = writeln!(s, "\n{heading}");
            for name in entries.iter().take(limit) { let _ = writeln!(s, "  {name}"); }
            if entries.len() > limit { let _ = writeln!(s, "  … {} más", entries.len() - limit); }
            if entries.is_empty() { let _ = writeln!(s, "  (ninguno)"); }
        }
        for (label, report) in [("Antiguo", &self.before), ("Nuevo", &self.after)] {
            for warning in &report.warnings { let _ = writeln!(s, "\nAviso ({label}): {warning}"); }
        }
        s.push_str("\nComparación de archivos por SHA-256 del contenido descomprimido. Los cambios de compresión o fecha ZIP no cuentan. Un cambio de content.xml no es un diff semántico de actividades. No se modifica ningún proyecto.\n");
        s
    }
    pub fn save_report(&self, destination: &Path) -> Result<()> {
        let parent = destination.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
        let mut temp = NamedTempFile::new_in(parent)?;
        temp.write_all(self.render(usize::MAX).as_bytes())?;
        temp.flush()?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(destination)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::{write::SimpleFileOptions, ZipWriter, CompressionMethod};
    fn fixture(path: &Path, deflate: bool, items: &[(&str, &[u8])]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        let mode = if deflate { CompressionMethod::Deflated } else { CompressionMethod::Stored };
        let opt = SimpleFileOptions::default().compression_method(mode);
        zip.start_file("content.xml", opt).unwrap();
        zip.write_all(b"<ode><odeNavStructure/></ode>").unwrap();
        for (name, bytes) in items {
            zip.start_file(*name, opt).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }
    #[test]
    fn reports_added_removed_changed_and_identical() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.elpx"); let b = d.path().join("b.elpx");
        fixture(&a, false, &[("old.txt", b"old"), ("edit.txt", b"one"), ("same.txt", b"same")]);
        fixture(&b, true, &[("new.txt", b"new"), ("edit.txt", b"two"), ("same.txt", b"same")]);
        let result = compare(&a,&b).unwrap();
        assert_eq!(result.added, vec!["new.txt"]);
        assert_eq!(result.removed, vec!["old.txt"]);
        assert_eq!(result.changed, vec!["edit.txt"]);
        assert_eq!(result.unchanged, 2);
        assert!(result.before.verified && result.after.verified);
        let report = d.path().join("report.txt");
        result.save_report(&report).unwrap();
        assert!(std::fs::read_to_string(&report).unwrap().contains("edit.txt"));
        assert!(result.save_report(&report).is_err());
    }
    #[test]
    fn compression_changes_are_ignored() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.elpx"); let b = d.path().join("b.elpx");
        fixture(&a, false, &[("x.txt", b"hello")]);
        fixture(&b, true, &[("x.txt", b"hello")]);
        let r = compare(&a,&b).unwrap();
        assert_eq!(r.unchanged, 2);
        assert!(r.added.is_empty() && r.removed.is_empty() && r.changed.is_empty());
    }
    #[test]
    fn invalid_project_fails() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.elpx"); let b = d.path().join("b.elpx");
        fixture(&a, false, &[]);
        std::fs::write(&b, b"not a zip").unwrap();
        assert!(compare(&a,&b).is_err());
    }
}
