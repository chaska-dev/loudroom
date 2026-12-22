//! Small previews for the panel. Animated images show their first frame.

use std::collections::{HashMap, HashSet};

use image::RgbaImage;
use slint::{Rgba8Pixel, SharedPixelBuffer};

use crate::{
    designs::{self, DesignKind, DesignStore, SavedDesign},
    images::{self, ImageRef, ImageStore},
    scene::PanelPerson,
};

const MAX_SIDE: u32 = 256;

/// Images kept after their last use, so going back to one is instant. Each takes up to 256 KB.
const MAX_IDLE: usize = 64;

const MIN_ALPHA: u8 = 8;
/// Below this, a pixel is part of a glow and not of the drawing.
const SOLID_ALPHA: u8 = 60;
const TRIM_MARGIN: u32 = 12;

pub type Thumbnail = SharedPixelBuffer<Rgba8Pixel>;

/// Pictures of a person.
pub struct Portraits {
    /// Always in color, so people are easy to recognize.
    pub normal: Thumbnail,
    /// Same as in the overlay.
    pub silent: Thumbnail,
    pub speaking: Thumbnail,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Picture {
    Image(ImageRef),
    /// Portrait of a built-in look or set, silent or speaking.
    Design(&'static str, bool),
    /// The same for a design of the user.
    Saved(String, bool),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Look {
    picture: Picture,
    hue: u16,
    mirror: bool,
    gray: bool,
}

pub struct ThumbnailCache {
    store: ImageStore,
    designs: DesignStore,
    decoded: HashMap<Picture, RgbaImage>,
    finished: HashMap<Look, Thumbnail>,
}

impl ThumbnailCache {
    pub fn new(store: ImageStore, designs: DesignStore) -> Self {
        Self {
            store,
            designs,
            decoded: HashMap::new(),
            finished: HashMap::new(),
        }
    }

    /// Returns the pictures of every person and badge, and forgets old ones.
    pub fn render(
        &mut self,
        people: &[PanelPerson],
        designs: &[SavedDesign],
        badges: [Option<&str>; 2],
    ) -> (Vec<Portraits>, [Option<Thumbnail>; 2]) {
        let mut used = HashSet::new();
        let mut take = |look: Look| {
            let thumbnail = self.thumbnail(look.clone());
            used.insert(look);
            thumbnail
        };
        let portraits = people
            .iter()
            .map(|person| {
                let [normal, silent, speaking] = looks(person, designs).map(&mut take);
                Portraits {
                    normal,
                    silent,
                    speaking,
                }
            })
            .collect();
        let badges = badges.map(|file| {
            file.map(|file| {
                take(Look {
                    picture: Picture::Image(ImageRef::Custom(file.into())),
                    hue: 0,
                    mirror: false,
                    gray: false,
                })
            })
        });
        if self.finished.len() > used.len() + MAX_IDLE {
            self.finished.retain(|look, _| used.contains(look));
        }
        if self.decoded.len() > used.len() + MAX_IDLE {
            self.decoded
                .retain(|picture, _| used.iter().any(|look| look.picture == *picture));
        }
        (portraits, badges)
    }

    fn thumbnail(&mut self, look: Look) -> Thumbnail {
        if let Some(finished) = self.finished.get(&look) {
            return finished.clone();
        }
        let Look {
            picture,
            hue,
            mirror,
            gray,
        } = &look;
        let (store, designs) = (&self.store, &self.designs);
        let mut pixels = match self.decoded.get(picture) {
            Some(pixels) => pixels.clone(),
            None => {
                let Some(pixels) = load(store, designs, picture) else {
                    // Not remembered, because the file can appear later.
                    return Thumbnail::new(1, 1);
                };
                self.decoded.insert(picture.clone(), pixels.clone());
                pixels
            }
        };
        rotate_hue(&mut pixels, *hue);
        if *gray {
            dim(&mut pixels);
        }
        if *mirror {
            image::imageops::flip_horizontal_in_place(&mut pixels);
        }
        clear_faint(&mut pixels);
        let thumbnail =
            Thumbnail::clone_from_slice(pixels.as_raw(), pixels.width(), pixels.height());
        self.finished.insert(look, thumbnail.clone());
        thumbnail
    }
}

/// Normal, silent and speaking.
fn looks(person: &PanelPerson, saved: &[SavedDesign]) -> [Look; 3] {
    let config = &person.config;
    let look = |picture: Picture, gray: bool| Look {
        // Only the base image and the drawings change color.
        hue: match picture {
            Picture::Image(ImageRef::Base) | Picture::Design(..) | Picture::Saved(..) => config.hue,
            Picture::Image(_) => 0,
        },
        picture,
        mirror: config.mirror,
        gray,
    };
    let built_in = person.look.as_deref().and_then(designs::built_in);
    if let Some(design) = built_in.filter(|design| !design.shows_image()) {
        let portrait = |speaking, gray| look(Picture::Design(design.id, speaking), gray);
        // Looks draw their own silence. Sets use the gray of the app.
        let turns_gray = design.kind == DesignKind::Set && config.color;
        return [
            portrait(false, false),
            portrait(false, turns_gray),
            portrait(true, false),
        ];
    }
    let own = saved
        .iter()
        .find(|design| person.look.as_ref() == Some(&design.id))
        .filter(|design| design.captured && design.has_portraits() && !design.traits.shows_image);
    if let Some(design) = own {
        let portrait = |speaking, gray| look(Picture::Saved(design.id.clone(), speaking), gray);
        let turns_gray = config.color && !design.traits.own_effects;
        return [
            portrait(false, false),
            portrait(false, turns_gray),
            portrait(true, false),
        ];
    }
    let idle = Picture::Image(person.image.clone());
    let speaking = config.speaking_image.clone().map_or_else(
        || idle.clone(),
        |file| Picture::Image(ImageRef::Custom(file)),
    );
    let turns_gray = config.color && person.look.is_none();
    [
        look(idle.clone(), false),
        look(idle, turns_gray),
        look(speaking, false),
    ]
}

/// Returns `None` if the file is missing or damaged.
fn load(store: &ImageStore, saved: &DesignStore, picture: &Picture) -> Option<RgbaImage> {
    let bytes = match picture {
        Picture::Image(image) => store.read(image).ok(),
        Picture::Design(id, speaking) => designs::built_in(id).map(|design| {
            design
                .portraits
                .map_or(design.thumbnail, |portraits| {
                    portraits[usize::from(*speaking)]
                })
                .to_vec()
        }),
        Picture::Saved(id, speaking) => {
            let picture = if *speaking {
                designs::Picture::Speaking
            } else {
                designs::Picture::Silent
            };
            saved.picture(id, picture)
        }
    };
    bytes.and_then(|bytes| shrink(&bytes, MAX_SIDE))
}

pub fn decode(bytes: &[u8]) -> Option<Thumbnail> {
    let mut pixels = shrink(bytes, u32::MAX)?;
    clear_faint(&mut pixels);
    Some(Thumbnail::clone_from_slice(
        pixels.as_raw(),
        pixels.width(),
        pixels.height(),
    ))
}

/// Like `decode`, without the empty space around the drawing.
pub fn decode_trimmed(bytes: &[u8]) -> Option<Thumbnail> {
    let pixels = shrink(bytes, u32::MAX)?;
    let solid =
        |(x, y, pixel): (u32, u32, &image::Rgba<u8>)| (pixel.0[3] > SOLID_ALPHA).then_some((x, y));
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for (x, y) in pixels.enumerate_pixels().filter_map(solid) {
        (left, top) = (left.min(x), top.min(y));
        (right, bottom) = (right.max(x), bottom.max(y));
    }
    if left > right {
        return None;
    }
    let left = left.saturating_sub(TRIM_MARGIN);
    let top = top.saturating_sub(TRIM_MARGIN);
    let width = (right + 1 + TRIM_MARGIN).min(pixels.width()) - left;
    let height = (bottom + 1 + TRIM_MARGIN).min(pixels.height()) - top;
    let mut pixels = image::imageops::crop_imm(&pixels, left, top, width, height).to_image();
    clear_faint(&mut pixels);
    Some(Thumbnail::clone_from_slice(
        pixels.as_raw(),
        pixels.width(),
        pixels.height(),
    ))
}

fn shrink(bytes: &[u8], max_side: u32) -> Option<RgbaImage> {
    let decoded = images::decode(bytes).ok()?;
    Some(if decoded.width().max(decoded.height()) > max_side {
        decoded.thumbnail(max_side, max_side).into_rgba8()
    } else {
        decoded.into_rgba8()
    })
}

/// Slint draws some almost transparent pixels as white dots.
fn clear_faint(pixels: &mut RgbaImage) {
    for pixel in pixels.pixels_mut() {
        if pixel.0[3] < MIN_ALPHA {
            pixel.0 = [0; 4];
        }
    }
}

/// Same as the CSS filter `grayscale(1) brightness(0.6)` of the overlay.
fn dim(pixels: &mut RgbaImage) {
    for pixel in pixels.pixels_mut() {
        let [red, green, blue, _] = pixel.0.map(f32::from);
        let gray = (0.2126 * red + 0.7152 * green + 0.0722 * blue) * 0.6;
        pixel.0[..3].fill(gray.round() as u8);
    }
}

/// Same matrix as the CSS `hue-rotate` filter, so the panel matches the overlay.
fn rotate_hue(pixels: &mut RgbaImage, degrees: u16) {
    if degrees == 0 {
        return;
    }
    let (sin, cos) = f32::from(degrees).to_radians().sin_cos();
    let matrix = [
        [
            0.213 + cos * 0.787 - sin * 0.213,
            0.715 - cos * 0.715 - sin * 0.715,
            0.072 - cos * 0.072 + sin * 0.928,
        ],
        [
            0.213 - cos * 0.213 + sin * 0.143,
            0.715 + cos * 0.285 + sin * 0.140,
            0.072 - cos * 0.072 - sin * 0.283,
        ],
        [
            0.213 - cos * 0.213 - sin * 0.787,
            0.715 - cos * 0.715 + sin * 0.715,
            0.072 + cos * 0.928 + sin * 0.072,
        ],
    ];
    for pixel in pixels.pixels_mut() {
        let [red, green, blue, _] = pixel.0.map(f32::from);
        for (channel, row) in pixel.0.iter_mut().zip(matrix) {
            // The cast saturates, which clamps the result to 0..=255.
            *channel = (row[0] * red + row[1] * green + row[2] * blue).round() as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    #[test]
    fn hue_rotation_matches_css() {
        let mut pixels = RgbaImage::from_pixel(1, 1, Rgba([255, 0, 0, 128]));
        rotate_hue(&mut pixels, 180);
        // Value rendered by Chromium for `hue-rotate(180deg)` on pure red.
        assert_eq!(pixels.get_pixel(0, 0).0, [0, 109, 109, 128]);

        let mut gray = RgbaImage::from_pixel(1, 1, Rgba([90, 90, 90, 255]));
        rotate_hue(&mut gray, 77);
        assert_eq!(gray.get_pixel(0, 0).0, [90, 90, 90, 255]);
    }
}
