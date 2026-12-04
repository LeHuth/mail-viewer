//! JPG export: a headless Chromium-based browser screenshots the rendered mail at a fixed
//! window height, and the page background below the mail is cropped away.

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use image::codecs::jpeg::JpegEncoder;
use image::{ImageFormat, Rgb, RgbImage};
use serde::{Deserialize, Serialize};

use crate::api::{RenderArgs, Session};
use crate::error::{Error, Result};

/// Looked up on the PATH, in this order, when the settings name no browser.
const BROWSERS: [&str; 6] = [
    "google-chrome",
    "google-chrome-stable",
    "chromium",
    "chromium-browser",
    "microsoft-edge",
    "microsoft-edge-stable",
];
/// Device pixels per CSS pixel, so text stays sharp when the image is zoomed.
const SCALE: u32 = 2;
/// The window height in CSS pixels; a taller mail is cut off. At SCALE 2 this stays
/// below the 16384 px texture limit of Chromium.
const WINDOW_HEIGHT: u32 = 7500;
/// Background kept below the mail, in device pixels.
const BOTTOM_MARGIN: u32 = 24 * SCALE;
/// Summed RGB distance from the background above which a pixel counts as content.
const BACKGROUND_TOLERANCE: u32 = 24;
const JPEG_QUALITY: u8 = 90;
const TIMEOUT: Duration = Duration::from_secs(30);

static EXPORT_COUNT: AtomicUsize = AtomicUsize::new(0);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ExportArgs {
    #[serde(flatten)]
    pub(crate) render: RenderArgs,
    /// The width of the browser window in CSS pixels, like the preview frame.
    pub(crate) width: u32,
    /// Where the JPG is written.
    pub(crate) path: PathBuf,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportedImage {
    pub path: PathBuf,
    /// In pixels, SCALE times the CSS size.
    pub width: u32,
    pub height: u32,
    /// The mail is taller than the window and was cut off.
    pub truncated: bool,
}

impl Session {
    pub(crate) fn export_jpg(&self, args: ExportArgs) -> Result<ExportedImage> {
        let output = self.render(args.render)?;
        if let Some(error) = &output.error {
            return Err(Error::Export(format!("the template does not render: {}", error.message)));
        }
        let browser = find_browser(self.workspace().settings()?.browser.as_deref())?;
        let work_dir = std::env::temp_dir().join(format!(
            "mail-viewer-export-{}-{}",
            std::process::id(),
            EXPORT_COUNT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&work_dir).map_err(Error::io(format!("creating {}", work_dir.display())))?;
        let screenshot = capture(&browser, &output.html, args.width.clamp(320, 1600), &work_dir);
        // Only scratch files live there; a leftover folder in the temp dir is harmless.
        let _ = fs::remove_dir_all(&work_dir);
        let (image, truncated) = crop_to_mail(&screenshot?)?;
        write_jpg(&image, &args.path)?;
        Ok(ExportedImage {
            path: args.path,
            width: image.width(),
            height: image.height(),
            truncated,
        })
    }
}

/// The browser from the settings, else the first known one on the PATH.
fn find_browser(configured: Option<&str>) -> Result<String> {
    if let Some(browser) = configured.filter(|browser| !browser.trim().is_empty()) {
        return Ok(browser.to_owned());
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    BROWSERS
        .iter()
        .find(|name| std::env::split_paths(&path).any(|dir| dir.join(name).is_file()))
        .map(|name| (*name).to_owned())
        .ok_or(Error::NoBrowser)
}

/// Screenshots `html` in a headless browser and returns the PNG bytes.
fn capture(browser: &str, html: &str, width: u32, work_dir: &Path) -> Result<Vec<u8>> {
    let page = work_dir.join("mail.html");
    let screenshot = work_dir.join("mail.png");
    let log = work_dir.join("browser.log");
    fs::write(&page, html).map_err(Error::io(format!("writing {}", page.display())))?;
    let log_file = File::create(&log).map_err(Error::io(format!("creating {}", log.display())))?;

    let started = Instant::now();
    let mut child = Command::new(browser)
        .args([
            "--headless=new",
            "--disable-gpu",
            "--hide-scrollbars",
            "--no-first-run",
            "--no-default-browser-check",
            "--mute-audio",
            // Local portals such as portal.sharc.localhost use self-signed certificates.
            "--ignore-certificate-errors",
            // Waits for the mail's remote images before the screenshot.
            "--virtual-time-budget=5000",
        ])
        .arg(format!("--force-device-scale-factor={SCALE}"))
        .arg(format!("--window-size={width},{WINDOW_HEIGHT}"))
        // A profile of its own, so a running browser of the user is neither reused nor locked.
        .arg(format!("--user-data-dir={}", work_dir.join("profile").display()))
        .arg(format!("--screenshot={}", screenshot.display()))
        .arg(format!("file://{}", page.display()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log_file)
        .spawn()
        .map_err(|error| Error::Export(format!("could not start {browser}: {error}")))?;

    while child.try_wait().map_err(Error::io("waiting for the browser"))?.is_none() {
        if started.elapsed() > TIMEOUT {
            // The process is stopped either way; a failed kill means it just exited.
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::ExportTimeout(TIMEOUT.as_secs()));
        }
        thread::sleep(Duration::from_millis(50));
    }
    fs::read(&screenshot).map_err(|_| {
        let log_text = fs::read_to_string(&log).unwrap_or_default();
        let last_lines: Vec<&str> = log_text.lines().rev().take(3).collect();
        Error::Export(format!(
            "{browser} saved no screenshot: {}",
            last_lines.into_iter().rev().collect::<Vec<_>>().join(" ")
        ))
    })
}

/// Crops the page background below the mail; the bottom-left pixel is the background.
fn crop_to_mail(png: &[u8]) -> Result<(RgbImage, bool)> {
    let image = image::load_from_memory_with_format(png, ImageFormat::Png)
        .map_err(|error| Error::Export(format!("the screenshot is not a readable PNG: {error}")))?
        .to_rgb8();
    let (width, height) = image.dimensions();
    if width == 0 || height == 0 {
        return Err(Error::Export("the screenshot is empty".to_owned()));
    }
    let background = *image.get_pixel(0, height - 1);
    let last_content_row = (0..height)
        .rev()
        .find(|&row| (0..width).any(|column| is_content(image.get_pixel(column, row), &background)));
    let Some(last_content_row) = last_content_row else {
        return Ok((image, false));
    };
    let truncated = last_content_row == height - 1;
    let cropped_height = (last_content_row + 1 + BOTTOM_MARGIN).min(height);
    let cropped = image::imageops::crop_imm(&image, 0, 0, width, cropped_height).to_image();
    Ok((cropped, truncated))
}

fn is_content(pixel: &Rgb<u8>, background: &Rgb<u8>) -> bool {
    let distance: u32 = pixel
        .0
        .iter()
        .zip(background.0)
        .map(|(channel, background_channel)| u32::from(channel.abs_diff(background_channel)))
        .sum();
    distance > BACKGROUND_TOLERANCE
}

fn write_jpg(image: &RgbImage, path: &Path) -> Result<()> {
    let file = File::create(path).map_err(Error::io(format!("creating {}", path.display())))?;
    let mut writer = BufWriter::new(file);
    JpegEncoder::new_with_quality(&mut writer, JPEG_QUALITY)
        .encode_image(image)
        .map_err(|error| Error::Export(format!("could not encode the JPG: {error}")))?;
    writer.flush().map_err(Error::io(format!("writing {}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_of(image: &RgbImage) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image.write_to(&mut bytes, ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    #[test]
    fn crops_the_background_below_the_mail() {
        let mut page = RgbImage::from_pixel(10, 400, Rgb([255, 255, 255]));
        for row in 0..100 {
            page.put_pixel(5, row, Rgb([24, 24, 27]));
        }
        let (cropped, truncated) = crop_to_mail(&png_of(&page)).unwrap();
        assert_eq!(cropped.height(), 100 + BOTTOM_MARGIN);
        assert!(!truncated);
    }

    #[test]
    fn reports_a_mail_taller_than_the_window() {
        let mut page = RgbImage::from_pixel(10, 400, Rgb([255, 255, 255]));
        for row in 0..400 {
            page.put_pixel(5, row, Rgb([24, 24, 27]));
        }
        let (cropped, truncated) = crop_to_mail(&png_of(&page)).unwrap();
        assert_eq!(cropped.height(), 400);
        assert!(truncated);
    }
}
