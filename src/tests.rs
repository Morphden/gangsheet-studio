use crate::{art, export, layout, model::*, project};
use anyhow::Result;
use std::{fs, sync::atomic::AtomicBool};
fn off() -> AtomicBool {
    AtomicBool::new(false)
}
#[test]
fn unit_text_roundtrips() {
    for unit in [Unit::Inches, Unit::Meters] {
        for n in [
            1,
            10,
            254,
            2540,
            6350,
            4 * IN,
            22 * IN,
            39 * IN,
            METER,
            2 * METER,
            99_999_999,
        ] {
            assert_eq!(unit.parse(&unit.text(n)), Some(n));
            assert_eq!(unit.parse(&unit.other().text(n)), Some(n));
        }
        assert_eq!(unit.parse("1 m"), Some(1_000_000));
        assert_eq!(unit.parse("39 IN"), Some(990_600));
        assert_eq!(unit.parse("0,125 m"), Some(125000));
        for invalid in ["", "2 mm", "nan", "-1 m", "1 in m"] {
            assert_eq!(unit.parse(invalid), None);
        }
    }
    assert_eq!(Unit::Meters.text(39 * IN), "0.9906 m");
    assert_eq!(Unit::Inches.text(METER), "39.37008 in");
}
#[test]
fn exact_slices_and_trimmed_pricing() -> Result<()> {
    let mut j = project::sample()?;
    j.mat.roll = true;
    j.mat.slice = Slice::Full;
    j.mat.pricing.basis = Basis::Inch;
    j.mat.limit = 39 * IN;
    layout::arrange(&mut j, &off())?;
    assert_eq!(j.heights(), vec![990600; 3]);
    assert_eq!(j.quote().raw, 117.);
    j.mat.pricing.basis = Basis::Meter;
    assert_eq!(j.quote().raw, 2.9718);
    assert_eq!(j.quote().price, 742.95);
    for (size, pixels) in [(39 * IN, 11700), (METER, 11811)] {
        j.mat.limit = size;
        for f in [Format::Png, Format::Tiff, Format::Pdf] {
            j.mat.format = f;
            layout::arrange(&mut j, &off())?;
            assert_eq!(j.spots.len(), 50);
            assert_eq!(j.heights(), vec![size; 3]);
            assert_eq!(px(size, 300), pixels);
            for s in &j.spots {
                assert!(s.y + j.arts[s.art].size(s.turn).1 + j.mat.bottom <= size);
            }
        }
    }
    assert_eq!(j.quote().price, 750.);
    j.mat.slice = Slice::TrimLast;
    assert_eq!(j.heights(), vec![METER, METER, 629920]);
    assert_eq!(j.quote().price, 657.48);
    j.mat.slice = Slice::Fit;
    assert!(j.length() < 2_629_920);
    j.mat.limit = 6 * METER;
    assert!(j.mat.validate().is_ok());
    for s in [Slice::Full, Slice::TrimLast] {
        j.mat.slice = s;
        assert!(
            j.mat.validate().is_err(),
            "Never silently truncate exact PDF slices"
        );
    }
    j.mat.limit = IN;
    assert!(layout::arrange(&mut j, &off()).is_err());
    Ok(())
}

#[test]
fn saved_slice_settings_and_legacy_default() -> Result<()> {
    let mut j = project::sample()?;
    let mut data = serde_json::to_value(&j.mat)?;
    data.as_object_mut().unwrap().remove("slice");
    let legacy = serde_json::from_value::<Material>(data)?;
    assert_eq!(legacy.slice, Slice::Fit);
    j.mat.roll = true;
    j.mat.limit = METER;
    j.mat.slice = Slice::TrimLast;
    j.mat.pricing.basis = Basis::Inch;
    layout::arrange(&mut j, &off())?;
    let dir = std::env::temp_dir().join(format!("sliced-job-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let path = dir.join("order.gang");
    project::save(&j, &path)?;
    let actual = project::load(&path)?;
    assert_eq!(actual.mat.slice, Slice::TrimLast);
    assert_eq!(actual.mat.pricing.basis, Basis::Inch);
    assert_eq!(actual.spots, j.spots);
    assert_eq!(actual.heights(), j.heights());
    fs::remove_file(path)?;
    fs::remove_dir(dir)?;
    Ok(())
}
#[test]
fn fifty_and_prices() -> Result<()> {
    let mut j = project::sample()?;
    assert_eq!(j.qty(), 50);
    assert_eq!(j.pages(), 3);
    assert_eq!(j.length(), 117 * IN);
    assert_eq!(j.quote().price, 750.);
    for (basis, n) in [(Basis::Material, 2574.), (Basis::Design, 1950.)] {
        j.mat.pricing.basis = basis;
        assert_eq!(j.quote().raw, n);
    }
    j.mat.roll = true;
    layout::arrange(&mut j, &off())?;
    assert_eq!(j.length(), 2443480); // Two parts, including the second set of end margins
    j.mat.limit = 5_000_000;
    layout::arrange(&mut j, &off())?;
    assert_eq!(j.length(), 2433320);
    j.mat.pricing.basis = Basis::Material;
    assert_eq!(j.quote().raw, 2107.6);
    j.mat.pricing.basis = Basis::Meter;
    j.mat.pricing.step = 0.1;
    assert_eq!(j.quote().billed, 2.5);
    j.mat.pricing.minimum = 999.;
    assert_eq!(j.quote().price, 999.);
    Ok(())
}
#[test]
fn stagger() -> Result<()> {
    let mut j = project::sample()?;
    j.arts.remove(0);
    j.spots.clear();
    j.mat.left = 12700;
    j.mat.right = 12700;
    j.mat.top = 12700;
    j.mat.bottom = 12700;
    layout::arrange(&mut j, &off())?;
    assert_eq!(j.pages(), 3);
    j.mat.nest = true;
    layout::arrange(&mut j, &off())?;
    assert_eq!(j.pages(), 2);
    assert!(j.spots.iter().any(|s| s.y > 12700 && s.y < 7 * IN));
    Ok(())
}
#[test]
fn lock_and_clearances() -> Result<()> {
    let mut j = project::sample()?;
    let a = j.spots.first_mut().unwrap();
    a.locked = true;
    let locked = a.clone();
    j.arts[0].qty += 1;
    layout::arrange(&mut j, &off())?;
    assert!(j.spots.contains(&locked));
    assert_eq!(j.spots.len(), 51);
    j.mat.border = 3175;
    assert!(layout::arrange(&mut j, &off()).is_err());
    for s in &mut j.spots {
        s.locked = false
    }
    layout::arrange(&mut j, &off())?;
    assert!(j.spots.iter().all(|s| s.x >= 9525 && s.y >= 9525));
    j.spots[1].x = j.spots[0].x;
    j.spots[1].y = j.spots[0].y;
    assert!(layout::validate(&j).is_err());
    Ok(())
}
#[test]
fn roll_volume_and_cancellation() -> Result<()> {
    let mut j = project::sample()?;
    j.arts.truncate(1);
    j.arts[0].qty = 2000;
    j.mat.roll = true;
    layout::arrange(&mut j, &off())?;
    assert_eq!((j.pages(), j.length()), (34, 62_321_440));
    assert!(layout::arrange(&mut j, &AtomicBool::new(true)).is_err());
    j.mat.limit = IN;
    assert!(layout::arrange(&mut j, &off()).is_err());
    Ok(())
}
#[test]
fn roundtrip() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("studio-test-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let path = dir.join("sample.gang");
    let mut j = project::sample()?;
    j.spots[0].locked = true;
    project::save(&j, &path)?;
    let restored = project::load(&path)?;
    assert_eq!(restored.spots, j.spots);
    assert_eq!(restored.price_text(), j.price_text());
    assert_eq!(restored.arts[0].src.bytes, j.arts[0].src.bytes);
    assert!(export::run(&j, &dir, &AtomicBool::new(true), |_, _| {}).is_err());
    fs::remove_file(path)?;
    fs::remove_dir(dir)?;
    Ok(())
}
#[test]
fn alpha_and_profiles() -> Result<()> {
    let mut i = image::RgbaImage::new(8, 8);
    i.put_pixel(2, 3, image::Rgba([255, 255, 255, 255]));
    i.put_pixel(4, 7, image::Rgba([111, 22, 33, 13]));
    let mut bytes = vec![];
    i.write_to(
        &mut std::io::Cursor::new(&mut bytes),
        image::ImageFormat::Png,
    )?;
    let a = art::from_bytes("a.png".into(), bytes)?;
    assert_eq!(a.src.bounds(true), (2, 3, 3, 5));
    assert_eq!(a.src.bounds(false), (0, 0, 8, 8));
    let p = moxcms::ColorProfile::new_adobe_rgb().encode()?;
    let converted = a.src.pixels(true, 3, 5, &p)?;
    assert_eq!(converted.get_pixel(2, 4)[3], 13);
    assert!(art::profile(b"broken").is_err());
    Ok(())
}
#[test]
fn operator_flow() {
    use crate::app::{Dialog, Studio};
    use eframe::egui::*;
    let ctx = Context::default();
    let mut app = Studio::new(&ctx, None);
    let frame = |s: &mut Studio, events| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1340., 840.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| s.editor(ctx));
    };
    let click = |s: &mut Studio, x: f32, y: f32| {
        let pos = pos2(x, y);
        for pressed in [true, false] {
            frame(
                s,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::default(),
                    },
                ],
            )
        }
        frame(s, vec![]);
    };
    for _ in 0..4 {
        frame(&mut app, vec![])
    }
    let original = app.j.spots.clone();
    click(&mut app, 1082., 35.);
    assert_eq!(app.prefs.unit, Unit::Meters);
    click(&mut app, 1144., 32.);
    assert!(app.prefs.dark && !app.dark_film);
    assert_eq!(app.j.price_text(), "₱ 750.00");
    assert_eq!(app.j.spots, original);
    assert!(!app.dirty && !app.pending);
    click(&mut app, 602., 773.);
    assert_eq!(app.page, 2, "sheet gallery");
    click(&mut app, 360., 773.);
    assert_eq!(app.page, 0);
    click(&mut app, 577., 237.);
    assert!(app.selected.is_some(), "select a copy");
    click(&mut app, 894., 773.);
    assert!(app.j.spots[app.selected.unwrap()].locked, "lock selected");
    click(&mut app, 344., 94.);
    assert!(!app.j.spots.iter().any(|p| p.locked));
    click(&mut app, 402., 94.);
    assert!(app.j.spots.iter().any(|p| p.locked));
    click(&mut app, 266., 675.);
    assert!(matches!(app.modal, Some(Dialog::Rates)));
    app.modal = None;
    for _ in 0..3 {
        frame(&mut app, vec![])
    }
    click(&mut app, 1260., 31.);
    assert!(matches!(app.modal, Some(Dialog::Export)));
    app.modal = None;
    for _ in 0..3 {
        frame(&mut app, vec![])
    }
    click(&mut app, 1221., 278.);
    assert!(app.j.mat.roll && app.pending);
    assert_eq!(app.j.mat.slice, Slice::Full);
    assert_eq!(app.j.mat.limit, METER);
    click(&mut app, 1291., 278.);
    assert_eq!(app.j.mat.limit, 39 * IN);
    click(&mut app, 1254., 243.);
    frame(&mut app, vec![Event::Text("40 in".into())]);
    frame(
        &mut app,
        vec![Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::default(),
        }],
    );
    assert_eq!(app.j.mat.limit, 40 * IN, "enter inches in meter mode");
    click(&mut app, 1254., 243.);
    frame(&mut app, vec![Event::Text("1.23".into())]);
    click(&mut app, 1039., 34.);
    assert_eq!(app.prefs.unit, Unit::Inches);
    assert_eq!(
        app.j.mat.limit, 1_230_000,
        "commit in the original unit when switching focus"
    );
    click(&mut app, 1230., 175.);
    assert_eq!(app.j.mat.limit, 1_230_000);
}
#[test]
fn every_input_format_and_rejected_artwork() -> Result<()> {
    for f in [
        image::ImageFormat::Png,
        image::ImageFormat::Jpeg,
        image::ImageFormat::WebP,
        image::ImageFormat::Tiff,
    ] {
        let img = image::RgbImage::from_pixel(17, 31, image::Rgb([27, 111, 225]));
        let mut buf = std::io::Cursor::new(vec![]);
        img.write_to(&mut buf, f)?;
        let a = art::from_bytes("Logo".into(), buf.into_inner())?;
        assert_eq!(a.src.full, (17, 31));
    }
    assert!(art::from_bytes("broken.png".into(), vec![4, 3, 2]).is_err());
    let linked = br#"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="80">
        <image href="external.png" width="50" height="80"/>
    </svg>"#;
    assert!(art::from_bytes("link.svg".into(), linked.to_vec()).is_err());
    Ok(())
}

#[test]
fn nesting_can_use_an_open_corner() -> Result<()> {
    let mut j = Job::blank();
    let corner = br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100">
        <path d="M0 0H20V80H100V100H0Z"/>
    </svg>"#;
    let mut l = art::from_bytes("L.svg".into(), corner.to_vec())?;
    l.w = inch(6.);
    l.h = l.w;
    let small = br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">
        <rect width="10" height="10"/>
    </svg>"#;
    let mut square = art::from_bytes("square.svg".into(), small.to_vec())?;
    square.w = inch(2.);
    square.h = square.w;
    j.arts = vec![l, square];
    j.mat.width = inch(7.);
    j.mat.height = inch(7.);
    layout::arrange(&mut j, &off())?;
    assert_eq!(j.pages(), 2);
    j.mat.nest = true;
    layout::arrange(&mut j, &off())?;
    assert_eq!(j.pages(), 1);
    Ok(())
}
#[test]
fn tiny_print_roundtrips() -> Result<()> {
    let mut j = Job::blank();
    let test = std::env::temp_dir().join(format!("print-fixture-{}", std::process::id()));
    fs::create_dir_all(&test)?;
    let mut img = image::RgbaImage::from_pixel(300, 300, image::Rgba([10, 20, 50, 127]));
    img.put_pixel(22, 4, image::Rgba([255, 255, 255, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    img.write_to(&mut bytes, image::ImageFormat::Png)?;
    j.arts
        .push(art::from_bytes("test.png".into(), bytes.into_inner())?);
    j.mat.width = 2 * IN;
    j.mat.height = 2 * IN;
    j.mat.profile = moxcms::ColorProfile::new_adobe_rgb().encode()?.into();
    for f in [Format::Tiff, Format::Png, Format::Pdf] {
        j.mat.format = f;
        for ppi in [150, 240, 300, 600] {
            j.mat.ppi = ppi;
            layout::arrange(&mut j, &off())?;
            let dest = export::run(&j, &test, &off(), |_, _| {})?;
            let path = fs::read_dir(&dest)?.next().unwrap()?.path();
            if f == Format::Pdf {
                let data = fs::read(&path)?;
                assert!(data.starts_with(b"%PDF"));
                assert!(data.windows(6).any(|x| x == b"/SMask"));
            } else {
                let a = art::load(&path)?;
                assert_eq!(a.src.full, (2 * ppi, 2 * ppi));
                assert_eq!(a.src.icc, *j.mat.profile);
                let rgb = image::open(&path)?.into_rgba8();
                assert_eq!(rgb.get_pixel(0, 0)[3], 0);
                assert_eq!(rgb.get_pixel(ppi, ppi)[3], 127);
            }
            fs::remove_file(path)?;
            fs::remove_dir(dest)?;
        }
    }
    fs::remove_dir(test)?;
    Ok(())
}

#[test]
fn release_samples_are_self_contained() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("gangsheet-samples-{}", std::process::id()));
    crate::proof::write_samples(&dir)?;
    let sheet = dir.join("Ridge and Bloom.gang");
    let roll = dir.join("1 m roll - trim last.gang");
    let fixed = project::load(&sheet)?;
    let sliced = project::load(&roll)?;
    assert_eq!(fixed.heights(), vec![39 * IN; 3]);
    assert_eq!(sliced.heights(), vec![METER, METER, 629920]);
    assert_eq!(sliced.quote().price, 657.48);
    assert_eq!(fs::read_dir(&dir)?.count(), 2);
    assert!(crate::proof::write_samples(&dir).is_err());
    fs::remove_file(sheet)?;
    fs::remove_file(roll)?;
    fs::remove_dir(dir)?;
    Ok(())
}

#[test]
fn reject_invalid_placement_coordinates() -> Result<()> {
    let mut job = project::sample()?;
    for x in [-1, i64::MIN, i64::MAX] {
        job.spots[0].x = x;
        assert!(layout::validate(&job).is_err());
    }
    Ok(())
}
