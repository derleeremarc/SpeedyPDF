//! Erzeugt die vom App-Icon abgeleiteten Grafiken.
//!
//! Das App-Icon selbst (assets/speedypdf.svg/.ico/-256.png, Android-Launcher-Icons,
//! Play-Store-Icon, Website-Icons) kommt fertig aus dem Design und wird nur kopiert.
//! Dieses Werkzeug baut daraus:
//! - Windows-Dateisymbol für PDFs (assets/pdf-document.ico/-256.png): Blatt + App-Icon als Plakette
//! - Android-Monochrom-Ebene für „Designte Symbole“ (ic_launcher_monochrome.png)
//! - Play-Store-Feature-Grafiken (android/store/feature-graphic-de/en.png)
use resvg::tiny_skia::{Pixmap, PixmapPaint, Transform};
use std::path::Path;

fn tree(svg: &str) -> resvg::usvg::Tree {
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    resvg::usvg::Tree::from_data(svg.as_bytes(), &opt).expect("SVG parsen")
}

fn render(tree: &resvg::usvg::Tree, size: u32) -> Pixmap {
    let mut pixmap = Pixmap::new(size, size).unwrap();
    let scale = size as f32 / tree.size().width();
    resvg::render(tree, Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap
}

fn ico_entry(pm: &Pixmap) -> ico::IconDirEntry {
    let mut rgba = Vec::with_capacity((pm.width() * pm.height() * 4) as usize);
    for p in pm.pixels() {
        let c = p.demultiply();
        rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    ico::IconDirEntry::encode(&ico::IconImage::from_rgba_data(pm.width(), pm.height(), rgba)).unwrap()
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let assets = root.join("assets");
    let svg = std::fs::read_to_string(assets.join("speedypdf.svg")).expect("SVG lesen");
    let full = tree(&svg);

    // Windows-Dateisymbol für PDFs: weißes Blatt + App-Icon als Plakette unten links
    let doc = tree(&std::fs::read_to_string(assets.join("pdf-document.svg")).expect("pdf-document.svg"));
    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
        let mut page = render(&doc, size);
        // kleine Größen: Plakette relativ größer, sonst ist sie nicht erkennbar
        let f = if size <= 24 { 0.58 } else if size <= 48 { 0.48 } else { 0.42 };
        let b = ((size as f32) * f).round() as u32;
        let badge = render(&full, b);
        page.draw_pixmap(0, (size - b) as i32, badge.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        if size == 256 {
            page.save_png(assets.join("pdf-document-256.png")).unwrap();
        }
        dir.add_entry(ico_entry(&page));
    }
    dir.write(std::fs::File::create(assets.join("pdf-document.ico")).unwrap()).unwrap();

    // Android-Monochrom-Ebene: aus der Vordergrund-Ebene alles Rote durchsichtig machen.
    // Übrig bleiben Katze/Rahmen, Blatt und die Schrift „PDF“ (das rote Schild wird zum Loch).
    let res = root.join("android/app/src/main/res");
    for dpi in ["mdpi", "hdpi", "xhdpi", "xxhdpi", "xxxhdpi"] {
        let d = res.join(format!("mipmap-{dpi}"));
        let fg = Pixmap::load_png(d.join("ic_launcher_foreground.png")).expect("Vordergrund-PNG");
        let mut mono = Pixmap::new(fg.width(), fg.height()).unwrap();
        for (src, dst) in fg.pixels().iter().zip(mono.pixels_mut()) {
            let c = src.demultiply();
            let (r, g, b) = (c.red() as f32, c.green() as f32, c.blue() as f32);
            // Abstand zum Icon-Rot #C62828, weich ausgeblendet (Kantenglättung bleibt erhalten)
            let dist = ((r - 198.0).powi(2) + (g - 40.0).powi(2) + (b - 40.0).powi(2)).sqrt();
            let keep = ((dist - 40.0) / 60.0).clamp(0.0, 1.0);
            let a = (c.alpha() as f32 * keep).round() as u8;
            *dst = resvg::tiny_skia::ColorU8::from_rgba(255, 255, 255, a).premultiply();
        }
        mono.save_png(d.join("ic_launcher_monochrome.png")).unwrap();
    }

    // Play Store: Feature-Grafik 1024×500 (Deutsch/Englisch) mit dem App-Icon links
    let store = root.join("android/store");
    let tpl = std::fs::read_to_string(store.join("feature-template.svg")).expect("feature-template.svg");
    for (lang, l1, l2) in [
        ("de", "PDFs ansehen, markieren, beschriften –", "sortieren und zusammenfügen."),
        ("en", "View, highlight and annotate PDFs –", "sort pages and merge files."),
    ] {
        let svg = tpl.replace("{LINE1}", l1).replace("{LINE2}", l2);
        let t = tree(&svg);
        let mut pm = Pixmap::new(1024, 500).unwrap();
        resvg::render(&t, Transform::identity(), &mut pm.as_mut());
        let icon = render(&full, 236);
        pm.draw_pixmap(70, 132, icon.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        pm.save_png(store.join(format!("feature-graphic-{lang}.png"))).unwrap();
    }
    println!("Abgeleitete Grafiken geschrieben.");
}
