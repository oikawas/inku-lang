//! A group inside a mask gets a layer no larger than the mask's pixmap, however
//! large its content is (core/vendor/resvg/INKU_PATCHES.md, I-782). Upstream
//! allocates the content's size. This test binary records the largest allocation.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

use inku_svg_raster::{RasterOptions, rasterize};
use resvg_upstream::{tiny_skia, usvg};

struct Largest;

static LARGEST: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Largest {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LARGEST.fetch_max(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Largest = Largest;

/// Bytes of the square RGBA pixmap with this side.
const fn pixmap(side: usize) -> usize {
    side * side * 4
}

// One test: the record is the whole process's.
#[test]
fn a_group_in_a_mask_is_no_larger_than_the_mask() {
    // The masked rect covers the 400 px canvas, so its layer and its mask are
    // 404 px wide (2 px for antialiasing on each side); the mask's group is 1200.
    let group = r#"<rect x="-400" y="-400" width="1200" height="1200" fill="white"/>"#;
    let nested = format!(r#"<g opacity="0.8"><g opacity="0.55">{group}</g></g>"#);
    for content in [format!(r#"<g opacity="0.55">{group}</g>"#), nested] {
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400"><mask id="m" maskUnits="userSpaceOnUse" x="-400" y="-400" width="1200" height="1200">{content}</mask><rect width="400" height="400" fill="#246" mask="url(#m)"/></svg>"##
        );

        LARGEST.store(0, Ordering::Relaxed);
        rasterize(
            &svg,
            RasterOptions {
                target_width: Some(400),
                target_height: Some(400),
            },
        )
        .expect("raster");
        let largest = LARGEST.load(Ordering::Relaxed);
        assert!(largest >= pixmap(400), "the canvas was not recorded");
        assert!(largest <= pixmap(404), "a layer of {largest} bytes");

        // The same record sees upstream's layer.
        let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).expect("parse");
        let mut canvas = tiny_skia::Pixmap::new(400, 400).expect("pixels");
        LARGEST.store(0, Ordering::Relaxed);
        resvg_upstream::render(
            &tree,
            tiny_skia::Transform::identity(),
            &mut canvas.as_mut(),
        );
        assert!(LARGEST.load(Ordering::Relaxed) >= pixmap(1200));
    }
}
