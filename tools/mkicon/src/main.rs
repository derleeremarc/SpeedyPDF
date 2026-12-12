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
    // Linux: PNG-Symbole für hicolor (Menüeintrag, Taskleiste)
    let lin = assets.join("linux");
    std::fs::create_dir_all(&lin).unwrap();
    for size in [32u32, 48, 64, 128, 256, 512] {
        render(&full, size).save_png(lin.join(format!("speedypdf-{size}.png"))).unwrap();
    }

    // macOS: ICNS nach Apples Raster – Symbol 824 von 1024 px, mit Rand und weichem Schatten
    let open_end = svg.find('>').unwrap() + 1;
    let whole = &svg[open_end..svg.rfind("</svg>").unwrap()];
    let mac_svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024"><defs><filter id="s" x="-20%" y="-20%" width="140%" height="140%"><feGaussianBlur stdDeviation="12"/></filter></defs><rect x="100" y="114" width="824" height="824" rx="180" fill="#000" opacity="0.30" filter="url(#s)"/><g transform="translate(100 100) scale(1.609375)">{whole}</g></svg>"##
    );
    let mac = tree(&mac_svg);
    let mut icns: Vec<u8> = Vec::new();
    for (kind, size) in [
        (b"icp4", 16u32),
        (b"icp5", 32),
        (b"ic11", 32),
        (b"ic12", 64),
        (b"ic07", 128),
        (b"ic13", 256),
        (b"ic08", 256),
        (b"ic14", 512),
        (b"ic09", 512),
        (b"ic10", 1024),
    ] {
        let png = render(&mac, size).encode_png().unwrap();
        icns.extend_from_slice(kind);
        icns.extend_from_slice(&(png.len() as u32 + 8).to_be_bytes());
        icns.extend_from_slice(&png);
    }
    let mut file = b"icns".to_vec();
    file.extend_from_slice(&(icns.len() as u32 + 8).to_be_bytes());
    file.extend_from_slice(&icns);
    std::fs::write(assets.join("speedypdf.icns"), file).unwrap();
    render(&mac, 1024).save_png(assets.join("speedypdf-mac-1024.png")).unwrap();

    // iOS: randloses Quadrat (iOS rundet die Ecken selbst), ohne Alphakanal – sonst lehnt der App Store ab
    let ios = tree(&svg.replacen(bg, r##"<rect width="512" height="512" fill="#c62828"/>"##, 1));
    let pm = render(&ios, 1024);
    let rgb: Vec<u8> = pm.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue()]
    }).collect();
    let dir = root.join("ios/Assets.xcassets/AppIcon.appiconset");
    std::fs::create_dir_all(&dir).unwrap();
    let mut enc = png::Encoder::new(std::fs::File::create(dir.join("icon-1024.png")).unwrap(), 1024, 1024);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&rgb).unwrap();

    println!("Icons geschrieben.");
}
