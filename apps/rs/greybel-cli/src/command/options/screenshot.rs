use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use clap::Args;
use greybel_io::TextScreen;
use greyhack_terminal_text::{LineSplitRule, TerminalImage, TerminalReport};

use crate::report::Failure;

#[derive(Debug, Clone, Args)]
pub struct ScreenshotOptions {
    /// Save the terminal window at the end of the run as a PNG, drawn with Grey Hack's fonts and colors.
    #[arg(long, value_name = "FILE")]
    pub screenshot: Option<PathBuf>,
    /// Width of the screenshot's terminal window in pixels.
    #[arg(long, value_name = "PIXELS", default_value_t = 1000, requires = "screenshot", value_parser = clap::value_parser!(u16).range(100..=4000))]
    pub window_width: u16,
    /// Height of the screenshot's terminal window in pixels; the window shows the end of the output.
    #[arg(long, value_name = "PIXELS", default_value_t = 600, requires = "screenshot", value_parser = clap::value_parser!(u16).range(100..=4000))]
    pub window_height: u16,
}

impl ScreenshotOptions {
    pub fn capture(&self) -> Option<Rc<RefCell<TextScreen>>> {
        self.screenshot
            .as_ref()
            .map(|_| Rc::new(RefCell::new(TextScreen::default())))
    }

    pub fn write(
        &self,
        capture: Option<&Rc<RefCell<TextScreen>>>,
        split_rule: LineSplitRule,
        game_image: Option<&Result<Vec<u8>, String>>,
    ) -> Result<(), Failure> {
        let (Some(file), Some(capture)) = (&self.screenshot, capture) else {
            return Ok(());
        };
        let png = match game_image {
            Some(Ok(png)) => png.clone(),
            _ => {
                let screen = capture.borrow();
                let report = TerminalReport::new(
                    screen.lines(),
                    split_rule,
                    f32::from(self.window_width),
                    f32::from(self.window_height),
                );

                TerminalImage::draw_with_scene(
                    report.view(),
                    1.0,
                    &screen.scene_model().region_layout(),
                )
                .encode_png()
            }
        };

        std::fs::write(file, png).map_err(|error| {
            Failure::new(
                "Screenshot failed",
                format!("Can't write {}: {error}", file.display()),
            )
        })?;
        eprintln!("Saved the terminal window to {}.", file.display());
        match game_image {
            Some(Ok(_)) => eprintln!("Screenshot drawn by Grey Hack."),
            Some(Err(reason)) => {
                eprintln!("Screenshot drawn by the simulator: {reason}");
            }
            None => {}
        }

        Ok(())
    }
}
