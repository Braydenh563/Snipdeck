//! The pictures the read-only viewer keeps: never a sensitive one, and none once the library
//! locks (audit A2-4).
use super::*;
use snipdeck_store::crypto::{KdfParams, MemoryKeyProvider};

/// A one-pixel PNG.
fn png() -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .expect("header")
        .write_image_data(&[200, 30, 30, 255])
        .expect("pixel");
    out
}

fn picture(w: &mut World, sensitive: bool) -> Item {
    let mut item = Item::new(
        w.links_list,
        "Passport".into(),
        ItemKind::Image,
        at("2026-10-17T09:00:00Z"),
    );
    item.sensitive = sensitive;
    let content = Content::Inline(Inline::new(png()).expect("inline"));
    let formats = Formats::new(vec![Format::Png(content)]).expect("formats");
    w.ctl
        .store
        .insert_item(&item, &formats, Placement::Last)
        .expect("insert");
    item
}

#[test]
fn the_viewer_keeps_no_sensitive_picture_and_the_lock_drops_the_others() {
    let mut w = world_with(None, Settings::default());
    w.ctl
        .set_key_provider(Box::new(MemoryKeyProvider::new().expect("provider")));
    w.ctl
        .set_kdf_params(KdfParams::insecure_for_tests(64, 1, 1).expect("cheap"));
    let password = "a long enough passphrase";
    let job = w
        .ctl
        .begin_set_master_password(password, password)
        .expect("accepted");
    w.ctl.finish_master(job.run()).expect("set");

    let secret = picture(&mut w, true);
    assert!(w.ctl.viewer_content(&secret, true).image.is_some());
    assert!(w.ctl.viewer_pics.borrow().is_empty(), "shown, not kept");

    let plain = picture(&mut w, false);
    assert!(w.ctl.viewer_content(&plain, true).image.is_some());
    assert_eq!(w.ctl.viewer_pics.borrow().len(), 1);
    w.ctl.lock_now();
    assert!(w.ctl.library_locked());
    assert!(w.ctl.viewer_pics.borrow().is_empty(), "gone with the lock");
}
