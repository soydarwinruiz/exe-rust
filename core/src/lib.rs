// SPDX-License-Identifier: AGPL-3.0-or-later
//! Read-only archive inspection and streaming, non-overwriting backup.
use quick_xml::{events::Event, Reader};
use std::{collections::HashSet, error::Error, fs::File, io::{self, Read, Write}, path::Path};
use tempfile::NamedTempFile;
pub mod comparison;
use zip::ZipArchive;

pub type Result<T> = std::result::Result<T, Box<dyn Error + Send + Sync>>;
const MAX_ARCHIVE: u64 = 2 * 1024 * 1024 * 1024;
const MAX_TOTAL: u64 = 4 * 1024 * 1024 * 1024;
const MAX_XML: u64 = 32 * 1024 * 1024;
const MAX_ENTRIES: usize = 100_000;
const MAX_DEPTH: usize = 128;

#[derive(Debug, PartialEq, Eq)]
pub enum Format { Elpx, LegacyXml }
#[derive(Debug)]
pub struct Report {
    pub format: Format,
    pub entries: usize,
    pub archive_bytes: u64,
    pub unpacked_bytes: u64,
    pub pages: usize,
    pub blocks: usize,
    pub idevices: usize,
    pub resources: usize,
    pub verified: bool,
    pub warnings: Vec<String>,
}
impl std::fmt::Display for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "Formato: {:?}\nEntradas: {}\nTamaño comprimido: {} bytes\nTamaño expandido declarado: {} bytes", self.format, self.entries, self.archive_bytes, self.unpacked_bytes)?;
        if self.format == Format::Elpx {
            writeln!(f, "Páginas: {}\nBloques: {}\niDevices: {}\nRecursos: {}", self.pages, self.blocks, self.idevices, self.resources)?;
        } else { writeln!(f, "Proyecto legado: estructura interna no contabilizada.")?; }
        writeln!(f, "Lectura completa y CRC: {}", if self.verified { "sí" } else { "no (inspección rápida)" })?;
        for w in &self.warnings { writeln!(f, "Aviso: {w}")?; }
        write!(f, "No equivale a validación DTD ni garantiza importación en el editor.")
    }
}
fn invalid(message: impl Into<String>) -> Box<dyn Error + Send + Sync> {
    io::Error::new(io::ErrorKind::InvalidData, message.into()).into()
}

fn safe_name(name: &str) -> bool {
    let name = name.strip_suffix('/').unwrap_or(name);
    !name.is_empty() && name.split('/').all(|part| {
        !part.is_empty() && part != "." && part != ".." &&
        !part.ends_with(['.', ' ']) && !reserved_windows_name(part) &&
        !part.chars().any(|c| matches!(c, '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*') || c.is_control())
    })
}

fn reserved_windows_name(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") ||
        (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && matches!(stem.as_bytes()[3], b'1'..=b'9'))
}

#[derive(Default)]
struct Counts { pages: usize, blocks: usize, idevices: usize }
fn count_element(name: &[u8], counts: &mut Counts) {
    match name {
        b"odeNavStructure" => counts.pages += 1,
        b"odePagStructure" => counts.blocks += 1,
        b"odeComponent" => counts.idevices += 1,
        _ => {}
    }
}
fn scan_xml(xml: &[u8], format: &Format) -> Result<Counts> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().check_end_names = true;
    let mut depth = 0usize;
    let mut seen_root = false;
    let mut counts = Counts::default();
    let expected: &[u8] = match format { Format::Elpx => b"ode", Format::LegacyXml => b"instance" };
    loop {
        match reader.read_event()? {
            Event::Start(e) => {
                let name = e.local_name();
                if depth == 0 {
                    if seen_root || name.as_ref() != expected { return Err(invalid("Raíz XML no esperada")); }
                    seen_root = true;
                }
                depth += 1;
                if depth > MAX_DEPTH { return Err(invalid("XML demasiado profundo")); }
                count_element(name.as_ref(), &mut counts);
            }
            Event::Empty(e) => {
                let name = e.local_name();
                if depth == 0 {
                    if seen_root || name.as_ref() != expected { return Err(invalid("Raíz XML no esperada")); }
                    seen_root = true;
                }
                count_element(name.as_ref(), &mut counts);
            }
            Event::End(_) => { depth = depth.checked_sub(1).ok_or_else(|| invalid("Cierre XML sin apertura"))?; }
            Event::Text(t) if depth == 0 && !t.as_ref().iter().all(u8::is_ascii_whitespace) => return Err(invalid("Texto fuera de la raíz XML")),
            Event::CData(_) if depth == 0 => return Err(invalid("CDATA fuera de la raíz XML")),
            Event::Eof => break,
            _ => {}
        }
    }
    if !seen_root || depth != 0 { return Err(invalid("XML incompleto")); }
    Ok(counts)
}

pub fn inspect(path: &Path, full: bool) -> Result<Report> {
    let mut file = File::open(path)?;
    inspect_file(&mut file, full)
}

fn inspect_file(file: &mut File, full: bool) -> Result<Report> {
    use std::io::Seek;
    file.rewind()?;
    let metadata = file.metadata()?;
    if !metadata.is_file() { return Err(invalid("Solo se admiten archivos regulares")); }
    let archive_bytes = metadata.len();
    if archive_bytes > MAX_ARCHIVE { return Err(invalid("Archivo superior al límite de 2 GiB")); }
    let mut archive = ZipArchive::new(&mut *file)?;
    let entries = archive.len();
    if entries > MAX_ENTRIES { return Err(invalid("Demasiadas entradas ZIP")); }
    let mut names = HashSet::new();
    let mut files = HashSet::new();
    let mut normalized_files = HashSet::new();
    let mut unpacked_bytes = 0u64;
    let mut resources = 0usize;
    let mut actual_total = 0u64;
    for i in 0..entries {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_owned();
        if !safe_name(&name) || !names.insert(name.trim_end_matches('/').to_lowercase()) {
            return Err(invalid(format!("Ruta ZIP insegura o duplicada: {name}")));
        }
        if entry.unix_mode().is_some_and(|m| m & 0o170000 == 0o120000) {
            return Err(invalid("El paquete contiene un enlace simbólico"));
        }
        let size = entry.size();
        unpacked_bytes = unpacked_bytes.checked_add(size).ok_or_else(|| invalid("Desbordamiento de tamaños"))?;
        if unpacked_bytes > MAX_TOTAL { return Err(invalid("Contenido expandido superior a 4 GiB")); }
        if !entry.is_dir() {
            if name.starts_with("content/resources/") { resources += 1; }
            normalized_files.insert(name.to_lowercase());
            files.insert(name);
            if full {
                let limit = (MAX_TOTAL - actual_total).min(size);
                let n = io::copy(&mut entry.by_ref().take(limit + 1), &mut io::sink())?;
                if n != size || n > limit { return Err(invalid("Longitud descomprimida inesperada")); }
                actual_total += n;
            }
        } else if size != 0 { return Err(invalid("Entrada de directorio con datos")); }
    }
    for name in &names {
        for (index, _) in name.match_indices('/') {
            if normalized_files.contains(&name[..index]) {
                return Err(invalid(format!("Una ruta ZIP usa un archivo como directorio: {name}")));
            }
        }
    }
    let (format, xml_name) = if files.contains("content.xml") {
        (Format::Elpx, "content.xml")
    } else if files.contains("contentv3.xml") {
        (Format::LegacyXml, "contentv3.xml")
    } else { return Err(invalid("No se encontró content.xml ni contentv3.xml")); };
    let mut xml = Vec::new();
    {
        let mut entry = archive.by_name(xml_name)?;
        if entry.size() > MAX_XML { return Err(invalid("XML superior a 32 MiB")); }
        let size = entry.size();
        entry.by_ref().take(MAX_XML + 1).read_to_end(&mut xml)?;
        if xml.len() as u64 != size || xml.len() as u64 > MAX_XML { return Err(invalid("Longitud XML inesperada")); }
    }
    let counts = scan_xml(&xml, &format)?;
    let mut warnings = Vec::new();
    if format == Format::Elpx {
        for required in ["index.html", "content.dtd", "screenshot.png"] {
            if !files.contains(required) { warnings.push(format!("Falta {required}; puede ser un paquete antiguo o incompleto.")); }
        }
        if counts.pages == 0 { warnings.push("No se detectaron páginas ODE.".into()); }
    } else { warnings.push("ELP legado: solo se inspecciona contentv3.xml; no se convierte el proyecto.".into()); }
    Ok(Report { format, entries, archive_bytes, unpacked_bytes, pages: counts.pages, blocks: counts.blocks, idevices: counts.idevices, resources, verified: full, warnings })
}

pub fn backup(source: &Path, destination: &Path) -> Result<Report> {
    let parent = destination.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let mut input = File::open(source)?;
    if !input.metadata()?.is_file() { return Err(invalid("Solo se admiten archivos regulares")); }
    if input.metadata()?.len() > MAX_ARCHIVE { return Err(invalid("Archivo superior a 2 GiB")); }
    let mut temp = NamedTempFile::new_in(parent)?;
    let bytes = io::copy(&mut Read::by_ref(&mut input).take(MAX_ARCHIVE + 1), &mut temp)?;
    if bytes > MAX_ARCHIVE { return Err(invalid("Archivo superior a 2 GiB")); }
    temp.flush()?;
    temp.as_file().sync_all()?;
    let report = inspect(temp.path(), true)?;
    temp.persist_noclobber(destination)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::{write::SimpleFileOptions, ZipWriter};
    fn fixture(path: &Path, entries: &[(&str, &[u8])]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in entries {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }
    const XML: &[u8] = br#"<?xml version="1.0"?><!DOCTYPE ode SYSTEM "content.dtd"><ode xmlns="http://www.intef.es/xsd/ode" version="2.0"><odeNavStructures><odeNavStructure><odePagStructures><odePagStructure><odeComponents><odeComponent><htmlView><![CDATA[<p>Texto</p>]]></htmlView></odeComponent></odeComponents></odePagStructure></odePagStructures></odeNavStructure></odeNavStructures></ode>"#;
    #[test] fn reads_modern_project() {
        let d = tempfile::tempdir().unwrap(); let p = d.path().join("p.elpx");
        fixture(&p, &[("content.xml", XML), ("index.html", b"hello"), ("content/resources/p.png", b"fake")]);
        let r = inspect(&p, true).unwrap();
        assert_eq!((r.pages,r.blocks,r.idevices,r.resources), (1,1,1,1)); assert!(r.verified); assert_eq!(r.warnings.len(), 2);
    }
    #[test] fn reads_legacy_xml() {
        let d = tempfile::tempdir().unwrap(); let p = d.path().join("p.elp");
        fixture(&p, &[("contentv3.xml", b"<instance/>")]);
        assert_eq!(inspect(&p, false).unwrap().format, Format::LegacyXml);
    }
    #[test] fn rejects_unsafe_paths() {
        for s in ["../a", "a/../../b", "/tmp/a", "C:/a", "a\\b", "a//b", "a:stream", "a/./b", ""] { assert!(!safe_name(s), "{s}"); }
        assert!(safe_name("content/resources/a.png")); assert!(safe_name("content/"));
    }
    #[test] fn rejects_malformed_xml() {
        for xml in [b"<ode>".as_slice(), b"<ode></bad>", b"<bad/>", b"<ode/><ode/>"] { assert!(scan_xml(xml, &Format::Elpx).is_err()); }
    }
    #[test] fn backup_preserves_bytes_and_existing_destination() {
        let d = tempfile::tempdir().unwrap(); let p = d.path().join("p.elpx"); let q = d.path().join("copy.elpx");
        fixture(&p, &[("content.xml", XML)]);
        backup(&p, &q).unwrap(); assert_eq!(std::fs::read(&p).unwrap(), std::fs::read(&q).unwrap());
        std::fs::write(&q, b"do not overwrite").unwrap(); assert!(backup(&p, &q).is_err()); assert_eq!(std::fs::read(&q).unwrap(), b"do not overwrite");
    }
    #[test] fn rejects_conflicting_paths() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("p.elpx");
        fixture(&p, &[("content.xml", XML), ("Asset.png", b"a"), ("asset.png", b"b")]);
        assert!(inspect(&p, false).is_err());
        fixture(&p, &[("content.xml", XML), ("content", b"a"), ("content/resources/p.png", b"b")]);
        assert!(inspect(&p, false).is_err());
    }
    #[test] fn rejects_windows_reserved_and_ambiguous_names() {
        for s in ["con.txt", "aux", "images/LPT1.jpg", "a. ", "x./file.png", "bad?name.png", "NUL.txt", "a|b"] {
            assert!(!safe_name(s), "{s}");
        }
        assert!(safe_name("images/concept.png"));
        assert!(safe_name("images/Área de ciencias.png"));
    }
    #[test] fn catches_crc_damage_without_overwriting() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("p.elpx");
        let mut zip = ZipWriter::new(File::create(&p).unwrap());
        let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        zip.start_file("content.xml", options).unwrap();
        zip.write_all(XML).unwrap();
        zip.start_file("content/resources/proof.txt", options).unwrap();
        zip.write_all(b"CRC_TEST_PAYLOAD_923771").unwrap();
        zip.finish().unwrap();
        let mut bytes = std::fs::read(&p).unwrap();
        let start = bytes.windows(b"CRC_TEST_PAYLOAD_923771".len()).position(|w| w == b"CRC_TEST_PAYLOAD_923771").unwrap();
        bytes[start] ^= 1;
        std::fs::write(&p, bytes).unwrap();
        assert!(inspect(&p, false).is_ok());
        assert!(inspect(&p, true).is_err());
        let dest = d.path().join("copy.elpx");
        assert!(backup(&p, &dest).is_err());
        assert!(!dest.exists());
    }
    #[test] fn rejects_non_project() {
        let d = tempfile::tempdir().unwrap(); let p = d.path().join("p.zip");
        fixture(&p, &[("index.html", b"hello")]); assert!(inspect(&p, false).is_err());
        assert!(backup(&p, &d.path().join("copy.zip")).is_err()); assert!(!d.path().join("copy.zip").exists());
    }
}
