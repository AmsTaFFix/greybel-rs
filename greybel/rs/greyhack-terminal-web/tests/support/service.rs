use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::rc::Rc;

use duplex_channel::{ChannelOptions, NextNotification};
use duplex_client::{Client, ClientChannel};
use greybel_io::{Output, PrintOptions};
use greybel_io_web::protocol::client::{OutputBatch, Program, ShowScreen};
use greybel_terminal_extension::{
    Area, Command, CommandBatch, Placement, Point, SceneKind, SceneRectangle,
};
use greybel_test_support::memory::{Memory, MemoryQueue};
use greyhack_terminal_web::TerminalService;
use page::{
    Draw, Image, LineLimits, Page, PageRouter, Paint, Redraw, Scene, ScreenText, ScreenTextRef,
    SetLineLimits, SetRegionCollapse, SetTerminalSize, TerminalSize, Viewport,
};

pub fn create_scene_commands() -> String {
    create_scene_commands_at(3.0, 4.0)
}

pub fn create_scene_commands_at(x: f64, y: f64) -> String {
    create_scene_commands_in(
        SceneRectangle {
            x,
            y,
            width: 2,
            height: 1,
        },
        1.5,
    )
}

pub fn create_scene_commands_in(area: SceneRectangle, scale: f64) -> String {
    CommandBatch::write_commands(&[
        Command::Palette {
            first: 0,
            colors: vec![0xff00_00ff, 0x00ff_00ff],
        },
        Command::Image {
            image: 1,
            width: 2,
            height: 1,
            has_pivot: false,
            pivot: Point { x: 0.0, y: 0.0 },
            pixels: vec![0, 1],
        },
        Command::Scene {
            kind: SceneKind::Flat,
            area,
            scale,
            background: 0xff,
        },
        Command::Sprite {
            object: 1,
            image: 1,
            source: Area {
                x: 0,
                y: 0,
                width: 2,
                height: 1,
            },
            has_pivot: true,
            pivot: Point { x: 0.0, y: 0.0 },
            placement: Placement {
                x: 0.0,
                y: 0.0,
                rotation: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
            },
            order: 0,
        },
        Command::Show,
    ])
}

pub fn create_game_scene_commands() -> String {
    create_scene_commands_in(
        SceneRectangle {
            x: 0.0,
            y: 0.0,
            width: 448,
            height: 224,
        },
        4.0,
    )
}

pub fn create_viewport(width: f32, height: f32) -> Viewport {
    Viewport {
        width,
        height,
        pixel_ratio: 1.0,
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "test scenes are far below 2^24 pixels wide"
)]
pub fn measure_scene(scene: &Scene) -> (f32, f32, f32) {
    let placement = &scene.placements[0];
    let region = scene.region.as_ref().expect("a region");

    (
        placement.width as f32 * placement.scale,
        placement.height as f32 * placement.scale,
        region.height,
    )
}

pub fn assert_close(actual: f32, reference: f32) {
    assert!(
        (actual - reference).abs() < 0.01,
        "{actual} is not {reference}"
    );
}

pub fn read_pixel(image: &Image, x: u32, y: u32) -> [u8; 4] {
    let index = (y * image.width + x) as usize * 4;

    image.rgba.0[index..index + 4]
        .try_into()
        .expect("four bytes")
}

pub mod page {
    pub use crate::bindings::terminal_client::*;
}

pub const VIEWPORT: Viewport = Viewport {
    width: 1000.0,
    height: 300.0,
    pixel_ratio: 2.0,
};

pub struct TerminalHarness {
    pub queue: MemoryQueue,
    pub page: ClientChannel<Page, Memory>,
    pub program: ClientChannel<Program, Memory>,
    pub redraws: Rc<Cell<usize>>,
    pub screen_texts: Rc<RefCell<Vec<String>>>,
    _terminal: TerminalService<Memory>,
}

impl TerminalHarness {
    pub fn new() -> Self {
        let (page_transport, terminal_transport, queue) = Memory::create_transports();
        let terminal = TerminalService::new(&terminal_transport, &terminal_transport)
            .expect("the terminal listens");
        let mut page = Client::new(&page_transport, ChannelOptions::default());
        let program = Client::new(&page_transport, ChannelOptions::default())
            .connect()
            .expect("the program connects");
        let redraws = Rc::default();
        let screen_texts = Rc::default();

        PageRecorder {
            redraws: Rc::clone(&redraws),
            screen_texts: Rc::clone(&screen_texts),
        }
        .attach(&mut page);

        let page = page.connect().expect("the page connects");

        queue.deliver();

        Self {
            queue,
            page,
            program,
            redraws,
            screen_texts,
            _terminal: terminal,
        }
    }

    pub fn print(&self, text: &str) {
        let entries = [Output::Print {
            text: text.to_owned(),
            options: PrintOptions {
                new_line: true,
                replace: false,
            },
            original: None,
        }];

        self.program
            .send(&OutputBatch {
                entries: Cow::Borrowed(&entries),
                update: None,
            })
            .expect("sent");
        self.queue.deliver();
    }

    pub fn show_screen(&self, entries: &[Output]) {
        self.program
            .send(&ShowScreen {
                entries: Cow::Borrowed(entries),
            })
            .expect("sent");
        self.queue.deliver();
    }

    pub fn set_region_collapse(&self, is_collapsed: bool) {
        self.page
            .send(&SetRegionCollapse { is_collapsed })
            .expect("sent");
        self.queue.deliver();
    }

    pub fn set_line_limits(&self, limits: Option<LineLimits>) {
        self.page.send(&SetLineLimits { limits }).expect("sent");
        self.queue.deliver();
    }

    pub fn set_terminal_size(&self, size: Option<[u32; 2]>) {
        self.page
            .send(&SetTerminalSize {
                size: size.map(|[width, height]| TerminalSize { width, height }),
            })
            .expect("sent");
        self.queue.deliver();
    }

    pub fn draw(&self) -> Scene {
        self.draw_in(VIEWPORT)
    }

    pub fn draw_in(&self, viewport: Viewport) -> Scene {
        let response_future = self.page.send(&Draw { viewport }).expect("sent");

        self.wait(response_future).expect("drawn")
    }

    pub fn paint(&self) -> Image {
        self.paint_in(VIEWPORT)
    }

    pub fn paint_in(&self, viewport: Viewport) -> Image {
        let response_future = self.page.send(&Paint { viewport }).expect("sent");

        self.wait(response_future).expect("painted")
    }

    pub fn wait<F: Future>(&self, future: F) -> F::Output {
        self.queue.drive(future)
    }
}

struct PageRecorder {
    redraws: Rc<Cell<usize>>,
    screen_texts: Rc<RefCell<Vec<String>>>,
}

impl PageRouter for PageRecorder {
    fn handle_redraw(&self, _message: Redraw, _next: NextNotification<Redraw>) {
        self.redraws.set(self.redraws.get() + 1);
    }

    fn handle_screen_text(
        &self,
        message: ScreenTextRef<'_>,
        _next: NextNotification<ScreenText<'static>>,
    ) {
        self.screen_texts.borrow_mut().push(message.text.to_owned());
    }
}
