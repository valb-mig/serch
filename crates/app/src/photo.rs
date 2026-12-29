use gtk4::gdk::prelude::*;
use gtk4::prelude::*;
use gtk4::{Snapshot, gdk, glib, graphene};
use serch_core::image::Image;
use webkit6::prelude::*;
use webkit6::{SnapshotOptions, SnapshotRegion, WebView};

const DEPTH: usize = 4;
const BLUR: f64 = 16.0;
const RIM: f32 = 24.0;

pub async fn take(view: &WebView) -> Option<Image> {
    let texture = view
        .snapshot_future(SnapshotRegion::Visible, SnapshotOptions::NONE)
        .await
        .ok()?;
    read(&texture)
}

pub fn read(texture: &gdk::Texture) -> Option<Image> {
    let width = usize::try_from(texture.width()).ok()?;
    let height = usize::try_from(texture.height()).ok()?;
    let mut pixels = vec![0; width * height * DEPTH];
    texture.download(&mut pixels, width * DEPTH);
    Some(Image {
        pixels,
        width,
        height,
    })
}

pub fn texture(image: Image) -> Option<gdk::Texture> {
    let texture = gdk::MemoryTexture::new(
        i32::try_from(image.width).ok()?,
        i32::try_from(image.height).ok()?,
        gdk::MemoryFormat::B8g8r8a8Premultiplied,
        &glib::Bytes::from_owned(image.pixels),
        image.width * DEPTH,
    );
    Some(texture.upcast())
}

pub fn blur(texture: &gdk::Texture, widget: &impl IsA<gtk4::Widget>) -> Option<gdk::Texture> {
    let bounds = graphene::Rect::new(
        0.0,
        0.0,
        texture.intrinsic_width() as f32,
        texture.intrinsic_height() as f32,
    );
    let snapshot = Snapshot::new();
    snapshot.push_blur(BLUR);
    snapshot.append_texture(texture, &bounds);
    snapshot.pop();
    let renderer = widget.native()?.renderer()?;
    let inner = bounds.inset_r(RIM, RIM);
    Some(renderer.render_texture(snapshot.to_node()?, Some(&inner)))
}
