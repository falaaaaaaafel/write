//! Uji beban sekali pakai: sanggupkah Loro menyimpan dokumen ratusan halaman?
//!
//! `uji-loro <pohon|teks> <jumlah paragraf>`: `pohon` memakai satu simpul LoroTree dan satu
//! LoroText per paragraf; `teks` memakai satu LoroText untuk seluruh dokumen.
use loro::*;
use std::time::{Duration, Instant};

const KATA: [&str; 12] = [
    "seedlings", "are", "placed", "along", "the", "shoreline", "where", "tides", "return", "before", "roots", "hold",
];

fn rss_mb() -> f64 {
    let s = std::fs::read_to_string("/proc/self/statm").unwrap();
    s.split(' ').nth(1).unwrap().parse::<f64>().unwrap() * 4096.0 / 1e6
}

/// Paragraf 42 kata: kira-kira 12 paragraf per halaman A4.
fn paragraf(i: usize) -> String {
    (0..42).map(|k| KATA[(i * 7 + k * 5) % 12]).collect::<Vec<_>>().join(" ")
}

fn gaya(doc: &LoroDoc) {
    let mut c = StyleConfigMap::new();
    for k in ["b", "i", "sz", "font"] {
        c.insert(k.into(), StyleConfig { expand: ExpandType::After });
    }
    doc.config_text_style(c);
}

fn median(mut v: Vec<Duration>) -> (Duration, Duration) {
    v.sort();
    (v[v.len() / 2], v[v.len() * 99 / 100])
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (jenis, n) = (a[1].as_str(), a[2].parse::<usize>().unwrap());
    let doc = LoroDoc::new();
    doc.set_peer_id(1).unwrap();
    gaya(&doc);
    let dasar = rss_mb();
    let t = Instant::now();
    let mut simpul = vec![];
    let mut kar = 0;
    if jenis == "pohon" {
        let tree = doc.get_tree("isi");
        tree.enable_fractional_index(0);
        for i in 0..n {
            let id = tree.create(None).unwrap();
            let m = tree.get_meta(id).unwrap();
            m.insert("jenis", "p").unwrap();
            m.insert("ppr", "<w:pPr><w:pStyle w:val=\"BodyText\"/></w:pPr>").unwrap();
            let tx = m.insert_container("teks", LoroText::new()).unwrap();
            let s = paragraf(i);
            kar += s.len();
            tx.insert(0, &s).unwrap();
            tx.mark(10..24, "b", true).unwrap();
            tx.mark(60..90, "i", true).unwrap();
            tx.mark(100..140, "sz", 28).unwrap();
            simpul.push(tx);
        }
    } else {
        let tx = doc.get_text("isi");
        for i in 0..n {
            let s = paragraf(i) + "\n";
            let o = tx.len_unicode();
            kar += s.len();
            tx.insert(o, &s).unwrap();
            tx.mark(o + 10..o + 24, "b", true).unwrap();
            tx.mark(o + 60..o + 90, "i", true).unwrap();
            tx.mark(o + 100..o + 140, "sz", 28).unwrap();
        }
        simpul.push(tx);
    }
    doc.commit();
    println!("{jenis}: {n} paragraf, {kar} karakter, kira-kira {} halaman", n / 12);
    println!("  bangun            {:?}, memori +{:.0} MB", t.elapsed(), rss_mb() - dasar);

    let mut undo = UndoManager::new(&doc);
    undo.set_merge_interval(0);
    undo.set_max_undo_steps(1000); // bawaannya hanya 100
    let tengah = if jenis == "pohon" { simpul[n / 2].clone() } else { simpul[0].clone() };
    let mut pos = if jenis == "pohon" { 30 } else { tengah.len_unicode() / 2 };
    let (mut tulis, mut baca) = (vec![], vec![]);
    for _ in 0..500 {
        let t = Instant::now();
        tengah.insert(pos, "x").unwrap();
        doc.commit();
        tulis.push(t.elapsed());
        pos += 1;
        let t = Instant::now();
        // Yang dibaca ulang setelah satu ketikan: paragraf itu saja bila per simpul.
        let d = if jenis == "pohon" { tengah.to_delta() } else { tengah.slice_delta(pos - 100, pos + 200, cursor::PosType::Unicode).unwrap() };
        std::hint::black_box(d);
        baca.push(t.elapsed());
    }
    println!("  satu ketikan      {:?} (median, p99)", median(tulis));
    println!("  baca paragrafnya  {:?} (median, p99)", median(baca));
    let mut ulang = vec![];
    for _ in 0..200 {
        let t = Instant::now();
        assert!(undo.undo().unwrap());
        ulang.push(t.elapsed());
    }
    println!("  undo              {:?} (median, p99)", median(ulang));

    let t = Instant::now();
    let mut runs = 0;
    for s in &simpul {
        if let LoroValue::List(l) = s.get_richtext_value() {
            runs += l.len();
        }
    }
    println!("  baca semua        {:?} ({runs} potongan)", t.elapsed());
    let t = Instant::now();
    let snap = doc.export(ExportMode::Snapshot).unwrap();
    println!("  ekspor snapshot   {:?}, {:.1} MB", t.elapsed(), snap.len() as f64 / 1e6);
    let sebelum = rss_mb();
    let t = Instant::now();
    let b = LoroDoc::new();
    gaya(&b);
    b.import(&snap).unwrap();
    println!("  impor snapshot    {:?}, memori +{:.0} MB", t.elapsed(), rss_mb() - sebelum);
}
