//! The layers that core/vendor/resvg/INKU_PATCHES.md cuts are no larger than
//! what is seen of them, however large their content is; upstream allocates the
//! content's size. This test binary records the largest allocation.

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

/// The largest allocations of the vendored renderer and of upstream.
fn largest(svg: &str) -> (usize, usize) {
    LARGEST.store(0, Ordering::Relaxed);
    rasterize(
        svg,
        RasterOptions {
            target_width: Some(400),
            target_height: Some(400),
        },
    )
    .expect("raster");
    let vendored = LARGEST.load(Ordering::Relaxed);

    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("parse");
    let mut canvas = tiny_skia::Pixmap::new(400, 400).expect("pixels");
    LARGEST.store(0, Ordering::Relaxed);
    resvg_upstream::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut canvas.as_mut(),
    );
    (vendored, LARGEST.load(Ordering::Relaxed))
}

// One test: the record is the whole process's.
#[test]
fn a_cut_layer_is_no_larger_than_what_is_seen_of_it() {
    // A group in a mask (I-782). The masked rect covers the 400 px canvas, so its
    // layer and its mask are 404 px wide (2 px for antialiasing on each side);
    // the mask's group is 1200.
    let group = r#"<rect x="-400" y="-400" width="1200" height="1200" fill="white"/>"#;
    let nested = format!(r#"<g opacity="0.8"><g opacity="0.55">{group}</g></g>"#);
    for content in [format!(r#"<g opacity="0.55">{group}</g>"#), nested] {
        let (vendored, upstream) = largest(&format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400"><mask id="m" maskUnits="userSpaceOnUse" x="-400" y="-400" width="1200" height="1200">{content}</mask><rect width="400" height="400" fill="#246" mask="url(#m)"/></svg>"##
        ));
        assert!(vendored >= pixmap(400), "the canvas was not recorded");
        assert!(vendored <= pixmap(404), "a layer of {vendored} bytes");
        assert!(upstream >= pixmap(1200));
    }

    // A blur in a clipped group (I-800). The clip's layer is 24 px wide, and a
    // blur of 1 px reaches 24 px past it, so its f64 buffer, twice an RGBA
    // pixmap, stays below the canvas; the blurred rect is 1200 px wide.
    for turn in ["", r#" transform="rotate(30 200 200)""#] {
        let (vendored, upstream) = largest(&format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="400"><filter id="f" x="0" y="0" width="1" height="1"><feGaussianBlur stdDeviation="1"/></filter><clipPath id="c"><rect x="190" y="190" width="20" height="20"/></clipPath><g clip-path="url(#c)"{turn}><rect x="-400" y="-400" width="1200" height="1200" fill="#246" filter="url(#f)"/></g></svg>"##
        ));
        assert_eq!(vendored, pixmap(400), "a layer beside the canvas");
        assert!(upstream >= pixmap(1200));
    }
}
