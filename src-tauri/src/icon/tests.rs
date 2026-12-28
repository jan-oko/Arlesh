use super::*;

#[test]
fn the_embedded_app_icon_decodes_to_a_128_square_of_rgba() {
    let icon = embedded().expect("the embedded icon must decode");

    assert_eq!(icon.width(), 128);
    assert_eq!(icon.height(), 128);
    assert_eq!(icon.rgba().len(), 128 * 128 * 4);
}

#[test]
fn the_app_icon_is_in_colour_rather_than_a_silhouette() {
    let icon = embedded().expect("the embedded icon must decode");

    let coloured = icon
        .rgba()
        .as_chunks::<4>()
        .0
        .iter()
        .any(|pixel| pixel[3] > 0 && (pixel[0] != pixel[1] || pixel[1] != pixel[2]));

    assert!(
        coloured,
        "the app icon should be the logo, in its own colours"
    );
}

#[test]
fn bytes_that_are_not_a_png_are_an_error_rather_than_a_panic() {
    let error = decode_png(b"not a png at all").expect_err("garbage must not decode");

    assert!(error.to_string().contains("PNG header"), "{error}");
}

#[test]
fn the_tray_mark_is_the_default_size() {
    let mark = tray(TrayMark::Plain).expect("the tray mark must render");

    assert_eq!(mark.width(), TRAY_ICON_SIZE);
    assert_eq!(mark.height(), TRAY_ICON_SIZE);
}

#[test]
fn the_tray_mark_renders_at_whatever_size_a_panel_asks_for() {
    for size in [22u32, 48, 256] {
        let mark = tray_mark(TrayMark::Plain, size).expect("the tray mark must render");
        assert_eq!(mark.width(), size);
        assert_eq!(mark.rgba().len(), (size as usize) * (size as usize) * 4);
    }
}

#[test]
fn the_tray_mark_is_white_everywhere_and_carries_its_shape_in_alpha() {
    let mark = tray(TrayMark::Plain).expect("the tray mark must render");
    let rgba = mark.rgba();

    for pixel in rgba.as_chunks::<4>().0 {
        assert_eq!(
            &pixel[..3],
            &[255, 255, 255],
            "the tray mark must be monochrome white"
        );
    }
    assert!(
        rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[3] == 255),
        "the tray mark must actually draw something"
    );
    assert!(
        rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[3] == 0),
        "the tray mark must be a silhouette, not a filled square"
    );
}

#[test]
fn the_tray_mark_is_the_simplified_three_chevron_one_and_not_the_logo() {
    // The logo has seven chevrons and turns to grey mush below about 60px; the tray mark has three.
    // If anyone ever points the tray back at `icon.svg` this fails, which is the whole reason it is
    // asserted rather than assumed.
    let silhouette = svg::parse(EMBEDDED_SVG).expect("the embedded SVG must parse");

    assert_eq!(silhouette.polygon_count(), 3);
}

#[test]
fn the_tray_mark_keeps_clear_air_between_its_bands_at_the_size_it_is_drawn() {
    // Bands that meet are what "fuzzy" was. Down the centre column of the rendered mark there must
    // be three runs of ink with gaps between them — not one smear.
    let size = TRAY_ICON_SIZE;
    let rgba = tray(TrayMark::Plain).expect("renders").rgba().to_vec();
    let column = size / 2;
    let mut runs = 0;
    let mut ink = false;
    for row in 0..size {
        let index = ((row as usize) * (size as usize) + column as usize) * 4 + 3;
        let lit = rgba[index] > 128;
        if lit && !ink {
            runs += 1;
        }
        ink = lit;
    }

    assert_eq!(runs, 3, "the three bands must not run into each other");
}

#[test]
fn rgba_becomes_argb_by_moving_alpha_to_the_front_of_each_pixel() {
    let mut pixels = vec![1, 2, 3, 4, 5, 6, 7, 8];

    rgba_to_argb32(&mut pixels);

    assert_eq!(pixels, vec![4, 1, 2, 3, 8, 5, 6, 7]);
}

#[test]
fn a_buffer_that_does_not_divide_into_pixels_keeps_its_tail() {
    let mut pixels = vec![1, 2, 3, 4, 9, 9];

    rgba_to_argb32(&mut pixels);

    assert_eq!(pixels, vec![4, 1, 2, 3, 9, 9]);
}

#[test]
fn converting_an_empty_buffer_does_nothing() {
    let mut pixels: Vec<u8> = Vec::new();

    rgba_to_argb32(&mut pixels);

    assert!(pixels.is_empty());
}

#[test]
fn the_tray_mark_in_argb_is_the_same_square_with_alpha_leading() {
    let rgba = tray(TrayMark::Plain)
        .expect("the tray mark must render")
        .rgba()
        .to_vec();
    let (size, argb) = tray_argb32(TrayMark::Plain).expect("the tray mark must render");

    assert_eq!(size, TRAY_ICON_SIZE);
    assert_eq!(argb.len(), (size as usize) * (size as usize) * 4);
    for (from, to) in rgba.as_chunks::<4>().0.iter().zip(argb.as_chunks::<4>().0) {
        assert_eq!(to, &[from[3], from[0], from[1], from[2]]);
    }
}

#[test]
fn the_tray_mark_in_argb_still_carries_its_shape_in_the_leading_byte() {
    let (_size, argb) = tray_argb32(TrayMark::Plain).expect("the tray mark must render");

    assert!(
        argb.as_chunks::<4>().0.iter().any(|pixel| pixel[0] == 255),
        "the mark must actually draw something"
    );
    assert!(
        argb.as_chunks::<4>().0.iter().any(|pixel| pixel[0] == 0),
        "the mark must be a silhouette, not a filled square"
    );
}

#[test]
fn on_a_light_taskbar_the_tray_mark_is_black_with_the_same_shape() {
    let white = tray(TrayMark::Plain).expect("renders").rgba().to_vec();
    let black = tray_on(TrayMark::Plain, TrayBackground::Light).expect("renders");

    assert_eq!(black.width(), TRAY_ICON_SIZE);
    assert_eq!(black.rgba().len(), white.len());
    for (from, to) in white
        .as_chunks::<4>()
        .0
        .iter()
        .zip(black.rgba().as_chunks::<4>().0)
    {
        assert_eq!(to, &[0, 0, 0, from[3]]);
    }
}

#[test]
fn on_a_dark_taskbar_the_tray_mark_is_the_white_one() {
    let white = tray(TrayMark::Plain).expect("renders");
    let on_dark = tray_on(TrayMark::Plain, TrayBackground::Dark).expect("renders");

    assert_eq!(on_dark.rgba(), white.rgba());
}

#[test]
fn windows_reports_a_light_taskbar_as_one_and_anything_else_as_dark() {
    assert_eq!(
        TrayBackground::from_system_uses_light_theme(Some(1)),
        TrayBackground::Light
    );
    assert_eq!(
        TrayBackground::from_system_uses_light_theme(Some(0)),
        TrayBackground::Dark
    );
    assert_eq!(
        TrayBackground::from_system_uses_light_theme(None),
        TrayBackground::Dark
    );
}

/// The side, in pixels, at which one unit of the marks' 24-unit grid is one pixel.
const GRID: u32 = 24;

fn alpha_at(rgba: &[u8], size: u32, column: u32, row: u32) -> u8 {
    rgba[((row * size + column) * 4 + 3) as usize]
}

/// The pixels of the square ring `inset` pixels in from the edge, its corners left out.
fn ring(rgba: &[u8], size: u32, inset: u32) -> Vec<u8> {
    let far = size - 1 - inset;
    (inset + 2..far - 1)
        .flat_map(|along| {
            [(along, inset), (along, far), (inset, along), (far, along)]
                .map(|(column, row)| alpha_at(rgba, size, column, row))
        })
        .collect()
}

#[test]
fn an_app_started_as_a_box_wears_the_boxed_mark() {
    assert_eq!(
        TrayMark::from_box_variable(Some("some-branch".as_ref())),
        TrayMark::Boxed
    );
}

#[test]
fn an_app_not_started_as_a_box_wears_the_plain_mark() {
    assert_eq!(TrayMark::from_box_variable(None), TrayMark::Plain);
    assert_eq!(
        TrayMark::from_box_variable(Some("".as_ref())),
        TrayMark::Plain
    );
}

#[test]
fn the_boxed_mark_has_a_square_outline_with_clear_air_inside_it() {
    let mark = tray_mark(TrayMark::Boxed, GRID).expect("renders");
    let rgba = mark.rgba();

    for inset in [0, 1] {
        assert!(
            ring(rgba, GRID, inset).iter().all(|&alpha| alpha == 255),
            "the outline is two solid pixels thick"
        );
    }
    for inset in [2, 3] {
        assert!(
            ring(rgba, GRID, inset).iter().all(|&alpha| alpha == 0),
            "nothing may crowd the outline"
        );
    }
}

#[test]
fn the_boxed_mark_keeps_its_three_bands_apart_inside_the_outline() {
    let size = TRAY_ICON_SIZE;
    let rgba = tray(TrayMark::Boxed).expect("renders").rgba().to_vec();
    let lit: Vec<bool> = (0..size)
        .map(|row| alpha_at(&rgba, size, size / 2, row) > 128)
        .collect();
    let runs = lit.chunk_by(|a, b| a == b).filter(|run| run[0]).count();

    assert_eq!(runs, 5, "outline, three bands, outline");
}

#[test]
fn the_plain_mark_has_no_outline() {
    let mark = tray_mark(TrayMark::Plain, GRID).expect("renders");

    assert!(ring(mark.rgba(), GRID, 0).iter().all(|&alpha| alpha == 0));
}

#[test]
fn both_tray_paths_carry_the_boxed_mark() {
    let boxed = tray(TrayMark::Boxed).expect("renders").rgba().to_vec();
    let light = tray_on(TrayMark::Boxed, TrayBackground::Light).expect("renders");
    let (_size, argb) = tray_argb32(TrayMark::Boxed).expect("renders");

    assert_ne!(boxed, tray(TrayMark::Plain).expect("renders").rgba());
    for (index, pixel) in boxed.as_chunks::<4>().0.iter().enumerate() {
        assert_eq!(light.rgba()[index * 4 + 3], pixel[3]);
        assert_eq!(argb[index * 4], pixel[3]);
    }
}
