//! Headless rendering for tests: a software-rendered Slint platform with a frozen clock, plus
//! golden-image comparison.
//!
//! Goldens live in `tests/golden/<name>.png`. `UPDATE_GOLDEN=1 cargo test -p snipdeck-ui` rewrites
//! them; a mismatch writes the actual image to `target/screenshot-diff/<name>.png`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    reason = "test harness: a failure here is a failed test"
)]

use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

use slint::{
    ComponentHandle, PhysicalSize, Rgb8Pixel, SharedPixelBuffer,
    platform::{
        Platform, PlatformError, WindowAdapter,
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
    },
};

thread_local! {
    static WINDOW: RefCell<Option<Rc<MinimalSoftwareWindow>>> = const { RefCell::new(None) };
    static NOW: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

struct HeadlessPlatform;

impl Platform for HeadlessPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        WINDOW.with(|w| *w.borrow_mut() = Some(window.clone()));
        Ok(window)
    }

    fn duration_since_start(&self) -> Duration {
        NOW.with(Cell::get)
    }
}

fn init() {
    // Slint keeps its platform per thread, and the test harness runs one test per thread.
    thread_local! { static DONE: Cell<bool> = const { Cell::new(false) }; }
    if !DONE.with(|d| d.replace(true)) {
        slint::platform::set_platform(Box::new(HeadlessPlatform))
            .unwrap_or_else(|e| panic!("another Slint platform is already installed: {e}"));
    }
}

/// A rendered frame.
pub struct Frame {
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
    /// Row-major RGB, 3 bytes per pixel.
    pub rgb: Vec<u8>,
}

impl Frame {
    /// The colour at physical pixel `(x, y)`.
    ///
    /// # Panics
    /// If the point is outside the frame.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 3] {
        assert!(
            x < self.width && y < self.height,
            "pixel ({x}, {y}) outside {}x{}",
            self.width,
            self.height
        );
        let i = ((y * self.width + x) * 3) as usize;
        [self.rgb[i], self.rgb[i + 1], self.rgb[i + 2]]
    }
}

/// A component under test: owns the component and its window; the clock is frozen at zero and only
/// moves with [`Harness::advance`].
pub struct Harness<C: ComponentHandle> {
    /// The component under test.
    pub component: C,
    window: Rc<MinimalSoftwareWindow>,
    kept: RefCell<Option<SharedPixelBuffer<Rgb8Pixel>>>,
}

impl<C: ComponentHandle> Harness<C> {
    /// Creates the component at `width` x `height` logical pixels (scale factor 1).
    ///
    /// # Panics
    /// If the component cannot be created.
    pub fn new(create: impl FnOnce() -> Result<C, PlatformError>, width: u32, height: u32) -> Self {
        init();
        crate::fonts::register_styles_fallback();
        NOW.with(|n| n.set(Duration::ZERO));
        let component = create().expect("creating the component");
        let window = WINDOW
            .with(|w| w.borrow().clone())
            .expect("platform created a window");
        // `SNIPDECK_SHOT_SCALE` renders at a display scale (README screenshots); the goldens are 1x.
        let scale = shot_scale();
        if (scale - 1.0).abs() > f32::EPSILON {
            window.dispatch_event(slint::platform::WindowEvent::ScaleFactorChanged {
                scale_factor: scale,
            });
        }
        window.set_size(PhysicalSize::new(
            scaled(width, scale),
            scaled(height, scale),
        ));
        component.show().expect("showing the window");
        Self {
            component,
            window,
            kept: RefCell::new(None),
        }
    }

    /// Moves the frozen clock forward and runs timers and animations.
    pub fn advance(&self, by: Duration) {
        NOW.with(|n| n.set(n.get() + by));
        slint::platform::update_timers_and_animations();
    }

    /// Renders the current state.
    ///
    /// # Panics
    /// If the renderer produced no frame.
    #[must_use]
    pub fn render(&self) -> Frame {
        slint::platform::update_timers_and_animations();
        self.try_render().expect("window had nothing to draw")
    }

    /// Like [`Harness::render_settled`], but a window with nothing to draw is fine (a key that changed nothing).
    pub fn settle(&self) {
        slint::platform::update_timers_and_animations();
        for _ in 0..8 {
            if self.try_render().is_none() {
                break;
            }
            slint::platform::update_timers_and_animations();
        }
    }

    /// Renders, then keeps rendering while handlers that run during a frame (`changed` callbacks such
    /// as scroll-into-view, repeater instantiation) leave the window dirty; returns the last frame.
    ///
    /// # Panics
    /// If the renderer produced no frame at all.
    #[must_use]
    pub fn render_settled(&self) -> Frame {
        let mut frame = self.render();
        for _ in 0..8 {
            slint::platform::update_timers_and_animations();
            match self.try_render() {
                Some(next) => frame = next,
                None => break,
            }
        }
        frame
    }

    /// Draws the way the Windows backend does: into one buffer that is kept, repainting only what
    /// changed since the last call. Returns the number of pixels the renderer redrew, or `None`
    /// when nothing was dirty (the backend then presents no frame). The first call draws all.
    ///
    /// Use it on its own, not mixed with [`Harness::render`].
    pub fn damaged_area(&self) -> Option<u64> {
        let size = self.window.size();
        let first = self.kept.borrow().is_none();
        let mut kept = self.kept.borrow_mut();
        let buffer = kept
            .get_or_insert_with(|| SharedPixelBuffer::<Rgb8Pixel>::new(size.width, size.height));
        let mut area = None;
        self.window.draw_if_needed(|renderer| {
            renderer.set_repaint_buffer_type(if first {
                RepaintBufferType::NewBuffer
            } else {
                RepaintBufferType::ReusedBuffer
            });
            let region = renderer.render(buffer.make_mut_slice(), size.width as usize);
            let (w, h) = (
                region.bounding_box_size().width,
                region.bounding_box_size().height,
            );
            area = Some(u64::from(w) * u64::from(h));
        });
        area
    }

    fn try_render(&self) -> Option<Frame> {
        let size = self.window.size();
        let mut buffer = SharedPixelBuffer::<Rgb8Pixel>::new(size.width, size.height);
        let drawn = self.window.draw_if_needed(|renderer| {
            renderer.render(buffer.make_mut_slice(), size.width as usize);
        });
        drawn.then(|| {
            let rgb = buffer
                .as_slice()
                .iter()
                .flat_map(|p| [p.r, p.g, p.b])
                .collect();
            Frame {
                width: size.width,
                height: size.height,
                rgb,
            }
        })
    }
}

/// The display scale from `SNIPDECK_SHOT_SCALE` (1 when unset or not a number from 1 to 4).
fn shot_scale() -> f32 {
    std::env::var("SNIPDECK_SHOT_SCALE")
        .ok()
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|s| (1.0..=4.0).contains(s))
        .unwrap_or(1.0)
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "window sizes are small positive pixel counts"
)]
fn scaled(px: u32, scale: f32) -> u32 {
    (px as f32 * scale).round() as u32
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
}

fn diff_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screenshot-diff")
}

fn write_png(path: &Path, frame: &Frame) {
    std::fs::create_dir_all(path.parent().expect("has parent")).expect("creating directory");
    let file = std::fs::File::create(path).expect("creating png");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .expect("png header")
        .write_image_data(&frame.rgb)
        .expect("png data");
}

fn read_png(path: &Path) -> Option<Frame> {
    let file = std::fs::File::open(path).ok()?;
    let mut reader = png::Decoder::new(std::io::BufReader::new(file))
        .read_info()
        .ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    Some(Frame {
        width: info.width,
        height: info.height,
        rgb: buf,
    })
}

/// Compares `frame` to `tests/golden/<name>.png`.
///
/// Per channel up to 2 levels of difference are tolerated on up to 0.1% of pixels (text
/// anti-aliasing across platforms). The Panel's goldens (`panel-*`) tolerate none: on this
/// renderer they reproduce exactly, and 0.1% of a 320x560 frame (179 pixels) is more than a
/// 16 px icon, so a wrong glyph tint would have passed.
///
/// # Panics
/// On a mismatch or a missing golden (run with `UPDATE_GOLDEN=1` to create it).
pub fn assert_golden(name: &str, frame: &Frame) {
    // `SNIPDECK_SHOTS_DIR` collects every render there (README screenshots) instead of comparing.
    if let Some(dir) = std::env::var_os("SNIPDECK_SHOTS_DIR") {
        write_png(&Path::new(&dir).join(format!("{name}.png")), frame);
        return;
    }
    let path = golden_dir().join(format!("{name}.png"));
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        write_png(&path, frame);
        return;
    }
    let Some(golden) = read_png(&path) else {
        write_png(&diff_dir().join(format!("{name}.png")), frame);
        panic!(
            "missing golden {}; run with UPDATE_GOLDEN=1",
            path.display()
        );
    };
    let same_size = (golden.width, golden.height) == (frame.width, frame.height);
    let differing = if same_size {
        golden
            .rgb
            .as_chunks::<3>()
            .0
            .iter()
            .zip(frame.rgb.as_chunks::<3>().0)
            .filter(|(a, b)| a.iter().zip(b.iter()).any(|(x, y)| x.abs_diff(*y) > 2))
            .count()
    } else {
        usize::MAX
    };
    let allowed = if name.starts_with("panel-") {
        0
    } else {
        (frame.rgb.len() / 3) / 1000
    };
    if differing > allowed {
        write_png(&diff_dir().join(format!("{name}.png")), frame);
        panic!(
            "{name}: {differing} pixels differ (allowed {allowed}); actual written to {}",
            diff_dir().join(format!("{name}.png")).display()
        );
    }
}
