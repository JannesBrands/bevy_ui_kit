//! PNG files as opaque RGB pixels.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

/// An opaque picture, row by row from the top left.
#[derive(Debug, Clone)]
pub(super) struct Picture {
    /// Width in pixels.
    pub(super) width: usize,
    /// Height in pixels.
    pub(super) height: usize,
    /// One RGB triple per pixel.
    pub(super) pixels: Vec<[u8; 3]>,
}

impl Picture {
    /// Reads a PNG file; the alpha channel is ignored.
    pub(super) fn load(path: &Path) -> Result<Self, String> {
        Self::decode(path).map_err(|error| format!("{}: {error}", path.display()))
    }

    /// Decodes the file behind [`Self::load`].
    fn decode(path: &Path) -> Result<Self, String> {
        let file = File::open(path).map_err(|error| error.to_string())?;
        let mut decoder = png::Decoder::new(BufReader::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|error| error.to_string())?;
        let size = reader.output_buffer_size().ok_or("picture is too large")?;
        let mut buffer = vec![0; size];
        let info = reader
            .next_frame(&mut buffer)
            .map_err(|error| error.to_string())?;
        let channels = info.color_type.samples();
        if channels < 3 {
            return Err("picture is not RGB".to_owned());
        }
        Ok(Self {
            width: usize::try_from(info.width).map_err(|error| error.to_string())?,
            height: usize::try_from(info.height).map_err(|error| error.to_string())?,
            pixels: buffer[..info.buffer_size()]
                .chunks_exact(channels)
                .map(|pixel| [pixel[0], pixel[1], pixel[2]])
                .collect(),
        })
    }

    /// Calls `visit` for every pixel in the square around the pixel `index`.
    pub(super) fn around(&self, index: usize, radius: usize, mut visit: impl FnMut(usize)) {
        let (x, y) = (index % self.width, index / self.width);
        for near_y in y.saturating_sub(radius)..(y + radius + 1).min(self.height) {
            for near_x in x.saturating_sub(radius)..(x + radius + 1).min(self.width) {
                visit(near_y * self.width + near_x);
            }
        }
    }
}
