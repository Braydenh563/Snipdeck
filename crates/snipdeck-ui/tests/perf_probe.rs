#![allow(clippy::expect_used, clippy::print_stderr, reason = "probe")]
use slint::ComponentHandle;
use snipdeck_ui::{MainWindow, SettingsPage, testing::Harness};
use std::time::Instant;

#[test]
fn probe() {
    let t = Instant::now();
    let m = Harness::new(MainWindow::new, 1040, 640);
    eprintln!("main create {:?}", t.elapsed());
    let t = Instant::now();
    m.render();
    eprintln!("main first render {:?}", t.elapsed());
    let t = Instant::now();
    m.render();
    eprintln!("main 2nd render {:?}", t.elapsed());
    let t = Instant::now();
    let s = Harness::new(SettingsPage::new, 640, 760);
    eprintln!("settings create+show {:?}", t.elapsed());
    let t = Instant::now();
    s.render();
    eprintln!("settings first render {:?}", t.elapsed());
    let t = Instant::now();
    s.render();
    eprintln!("settings 2nd render {:?}", t.elapsed());
    let _ = s.component.window();
}
