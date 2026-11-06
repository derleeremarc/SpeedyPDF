//! Erzeugt aus assets/speedypdf.svg alle Icons:
//! Windows-ICO, PNGs, Android-Launcher-Icons (adaptiv) und das Play-Store-Icon.
use std::path::Path;

fn tree(svg: &str) -> resvg::usvg::Tree {
    let mut opt = resvg::usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    resvg::usvg::Tree::from_data(svg.as_bytes(), &opt).expect("SVG parsen")
}

fn render(tree: &resvg::usvg::Tree, size: u32) -> resvg::tiny_skia::Pixmap {
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size).unwrap();
    let scale = size as f32 / tree.size().width();
    resvg::render(tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    pixmap
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let assets = root.join("assets");
    let svg = std::fs::read_to_string(assets.join("speedypdf.svg")).expect("SVG lesen");
    let full = tree(&svg);

    // Windows: ICO + PNG
    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16u32, 20, 24, 32, 40, 48, 64, 128, 256] {
        let pm = render(&full, size);
        let mut rgba = Vec::with_capacity((size * size * 4) as usize);
        for p in pm.pixels() {
            let c = p.demultiply();
            rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
        }
        dir.add_entry(ico::IconDirEntry::encode(&ico::IconImage::from_rgba_data(size, size, rgba)).unwrap());
    }
    dir.write(std::fs::File::create(assets.join("speedypdf.ico")).unwrap()).unwrap();
    render(&full, 256).save_png(assets.join("speedypdf-256.png")).unwrap();

    // Android: Vordergrund ohne roten Hintergrund, in die sichere Zone (66 %) verkleinert
    let bg = r##"<rect width="512" height="512" rx="112" fill="#c62828"/>"##;
    assert!(svg.contains(bg), "Hintergrund-Rechteck nicht gefunden");
    let body = svg.replacen(bg, "", 1);
    let open_end = body.find('>').unwrap() + 1;
    let close = body.rfind("</svg>").unwrap();
    let inner = &body[open_end..close];
    let fg_svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><g transform="translate(256 262) scale(0.62) translate(-256 -256)">{inner}</g></svg>"#
    );
    let fg = tree(&fg_svg);
    let res = root.join("android/app/src/main/res");
    for (dpi, size) in [("mdpi", 108u32), ("hdpi", 162), ("xhdpi", 216), ("xxhdpi", 324), ("xxxhdpi", 432)] {
        let d = res.join(format!("mipmap-{dpi}"));
        std::fs::create_dir_all(&d).unwrap();
        render(&fg, size).save_png(d.join("ic_launcher_foreground.png")).unwrap();
        // klassisches Icon für ältere Launcher (48 dp)
        let legacy = size * 48 / 108;
        render(&full, legacy).save_png(d.join("ic_launcher.png")).unwrap();
        render(&full, legacy).save_png(d.join("ic_launcher_round.png")).unwrap();
    }

    // Windows-Dateisymbol für PDFs: weißes Blatt + Speedy als Plakette unten links
    let doc_svg = std::fs::read_to_string(assets.join("pdf-document.svg")).expect("pdf-document.svg");
    let doc = tree(&doc_svg);
    // Plakette: nur Speedys Kopf (ohne roten Hintergrund), damit das Symbol dezent bleibt
    // weiße Kontur um den Kopf, damit Speedy auch auf dunklem Hintergrund sichtbar ist
    let outlined = inner.replacen(
        r##"fill="#111317"/>"##,
        r##"fill="#111317" stroke="#ffffff" stroke-width="18" stroke-linejoin="round" paint-order="stroke"/>"##,
        1,
    );
    let cat_svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="44 30 448 448">{outlined}</svg>"#);
    let cat = tree(&cat_svg);
    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for size in [16u32, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
        let mut page = render(&doc, size);
        // kleine Größen: Plakette relativ größer, sonst ist Speedy nicht erkennbar
        let f = if size <= 24 { 0.60 } else if size <= 48 { 0.52 } else { 0.46 };
        let b = ((size as f32) * f).round() as u32;
        let badge = render(&cat, b);
        let x = 0;
        let y = size as i32 - b as i32;
        page.draw_pixmap(x, y, badge.as_ref(), &resvg::tiny_skia::PixmapPaint::default(), resvg::tiny_skia::Transform::identity(), None);
        if size == 256 {
            page.save_png(assets.join("pdf-document-256.png")).unwrap();
        }
        let mut rgba = Vec::with_capacity((size * size * 4) as usize);
        for p in page.pixels() {
            let c = p.demultiply();
            rgba.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
        }
        dir.add_entry(ico::IconDirEntry::encode(&ico::IconImage::from_rgba_data(size, size, rgba)).unwrap());
    }
    dir.write(std::fs::File::create(assets.join("pdf-document.ico")).unwrap()).unwrap();

    // Play Store: 512×512, randlos (Google rundet selbst ab)
    let play_svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><rect width="512" height="512" fill="#c62828"/><g transform="translate(256 262) scale(0.80) translate(-256 -256)">{inner}</g></svg>"##
    );
    let store = root.join("android/store");
    std::fs::create_dir_all(&store).unwrap();
    render(&tree(&play_svg), 512).save_png(store.join("playstore-icon-512.png")).unwrap();
    // Feature-Grafik 1024×500 (Deutsch/Englisch)
    let tpl = std::fs::read_to_string(store.join("feature-template.svg")).expect("feature-template.svg");
    for (lang, l1, l2) in [
        ("de", "PDFs ansehen, markieren, beschriften –", "sortieren und zusammenfügen."),
        ("en", "View, highlight and annotate PDFs –", "sort pages and merge files."),
    ] {
        let svg = tpl.replace("{LINE1}", l1).replace("{LINE2}", l2);
        let t = tree(&svg);
        let mut pm = resvg::tiny_skia::Pixmap::new(1024, 500).unwrap();
        resvg::render(&t, resvg::tiny_skia::Transform::identity(), &mut pm.as_mut());
        let icon = render(&full, 236);
        pm.draw_pixmap(70, 132, icon.as_ref(), &resvg::tiny_skia::PixmapPaint::default(), resvg::tiny_skia::Transform::identity(), None);
        pm.save_png(store.join(format!("feature-graphic-{lang}.png"))).unwrap();
    }
    println!("Icons geschrieben.");
}
