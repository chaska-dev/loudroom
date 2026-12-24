//! Pictures of the designs of the user, for the panel.
//!
//! The panel cannot draw HTML, so a browser already installed opens the design without a
//! window, with sample people, and takes one picture. It runs in the same isolated frame as
//! in OBS. Without a browser, designs just keep their icon.

use std::{env, ffi::OsString, fs, path::PathBuf, process::Stdio, time::Duration};

use image::{RgbaImage, imageops};
use tokio::process::Command;

use crate::designs::{DesignKind, DesignStore, Picture, SavedDesign};

const TIMEOUT: Duration = Duration::from_secs(40);
const PAGE_WIDTH: u32 = 1920;
const PAGE_HEIGHT: u32 = 940;
/// Tiles of overlay/capture.js: left, top, width and height.
const WHOLE: [u32; 4] = [0, 0, 960, 540];
const SILENT: [u32; 4] = [0, 540, 400, 400];
const SPEAKING: [u32; 4] = [400, 540, 400, 400];
/// Wide glows do not fit in a portrait, so its edges fade out.
const FADE: u32 = 24;
/// Browsers with the same engine as OBS, from the places where they are installed.
const BROWSERS: [&str; 3] = [
    r"Microsoft\Edge\Application\msedge.exe",
    r"Google\Chrome\Application\chrome.exe",
    r"BraveSoftware\Brave-Browser\Application\brave.exe",
];

/// Takes the pictures of a design and saves them next to it.
pub async fn capture(store: DesignStore, design: SavedDesign, port: u16) -> Result<(), String> {
    let browser = find_browser().ok_or("there is no Edge, Chrome or Brave")?;
    let directory = env::temp_dir().join(format!("loudroom-capture-{}", design.id));
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let result = photograph(browser, &directory, &design, port).await;
    // The browser may need a moment to let its files go.
    for _ in 0..20 {
        if fs::remove_dir_all(&directory).is_ok() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    let sheet = result?;
    tokio::task::spawn_blocking(move || save_tiles(&store, &design, &sheet))
        .await
        .map_err(|error| error.to_string())?
}

async fn photograph(
    browser: PathBuf,
    directory: &std::path::Path,
    design: &SavedDesign,
    port: u16,
) -> Result<RgbaImage, String> {
    let file = directory.join("page.png");
    let kind = match design.kind {
        DesignKind::Scene => "scene",
        DesignKind::Look => "look",
        DesignKind::Set => "set",
    };
    let places_people = if design.traits.places_people {
        "&places-people"
    } else {
        ""
    };
    let with_path = |option: &str, path: &std::path::Path| {
        let mut argument = OsString::from(option);
        argument.push(path);
        argument
    };
    let mut process = Command::new(browser)
        .args([
            "--headless=new",
            "--disable-extensions",
            "--mute-audio",
            "--no-first-run",
            "--no-default-browser-check",
            "--hide-scrollbars",
            "--force-device-scale-factor=1",
            "--default-background-color=00000000",
        ])
        // 3D needs it. The rest is drawn the same without it, and starts sooner.
        .args((!design.traits.is_3d).then_some("--disable-gpu"))
        .arg(format!("--window-size={PAGE_WIDTH},{PAGE_HEIGHT}"))
        // Its own profile, so it never touches the one of the user.
        .arg(with_path("--user-data-dir=", &directory.join("profile")))
        .arg(with_path("--screenshot=", &file))
        .arg(format!(
            "http://127.0.0.1:{port}/capture?kind={kind}&id={}{places_people}",
            design.id
        ))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|error| error.to_string())?;
    tokio::time::timeout(TIMEOUT, process.wait())
        .await
        .map_err(|_| "the browser took too long")?
        .map_err(|error| error.to_string())?;
    let bytes = fs::read(file).map_err(|error| error.to_string())?;
    let sheet = image::load_from_memory(&bytes)
        .map_err(|error| error.to_string())?
        .into_rgba8();
    if sheet.dimensions() == (PAGE_WIDTH, PAGE_HEIGHT) {
        Ok(sheet)
    } else {
        Err("the picture has another size".into())
    }
}

fn find_browser() -> Option<PathBuf> {
    ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
        .into_iter()
        .filter_map(env::var_os)
        .flat_map(|root| BROWSERS.map(|browser| PathBuf::from(&root).join(browser)))
        .find(|path| path.is_file())
}

fn save_tiles(store: &DesignStore, design: &SavedDesign, sheet: &RgbaImage) -> Result<(), String> {
    let mut tiles = Vec::new();
    if design.kind != DesignKind::Look {
        tiles.push((Picture::Whole, WHOLE));
    }
    if design.has_portraits() {
        tiles.push((Picture::Silent, SILENT));
        tiles.push((Picture::Speaking, SPEAKING));
    }
    for (picture, [left, top, width, height]) in tiles {
        let mut tile = imageops::crop_imm(sheet, left, top, width, height).to_image();
        if matches!(picture, Picture::Silent | Picture::Speaking) {
            fade_edges(&mut tile);
        }
        store
            .save_picture(&design.id, picture, &tile)
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn fade_edges(tile: &mut RgbaImage) {
    let (width, height) = tile.dimensions();
    for (x, y, pixel) in tile.enumerate_pixels_mut() {
        let edge = x.min(y).min(width - 1 - x).min(height - 1 - y);
        if edge < FADE {
            pixel.0[3] = (u32::from(pixel.0[3]) * edge / FADE) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    #[test]
    fn portraits_fade_only_at_their_edges() {
        let mut tile = RgbaImage::from_pixel(100, 100, Rgba([9, 9, 9, 240]));
        fade_edges(&mut tile);
        assert_eq!(tile.get_pixel(0, 50).0[3], 0);
        assert_eq!(tile.get_pixel(99, 50).0[3], 0);
        assert_eq!(tile.get_pixel(50, 12).0[3], 120);
        assert_eq!(tile.get_pixel(50, 50).0, [9, 9, 9, 240]);
    }
}
