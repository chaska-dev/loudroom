//! The real overlay inside the panel, drawn by WebView2, which comes with Windows 11.
//!
//! Its processes use much more memory than the whole app, so they only exist while
//! the preview is on screen, and for a moment after, so it comes back at once.

use std::{
    env,
    path::PathBuf,
    process,
    rc::Rc,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use slint::{
    ComponentHandle,
    winit_030::{WinitWindowAccessor, winit::window::Window},
};
use windows_sys::Win32::{
    Foundation::RECT,
    UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId},
};
use wry::{
    Rect, WebContext, WebView, WebViewBuilder, WebViewBuilderExtWindows,
    dpi::{PhysicalPosition, PhysicalSize},
};

use super::{LiveArea, Panel};

/// Switching windows for a moment does not close the preview.
const COVERED_DELAY: Duration = Duration::from_secs(3);
/// How long it waits, hidden, to be on screen again.
const KEPT: Duration = Duration::from_secs(60);
/// Shown after this even if the page never says that it has drawn.
const DRAWING_LIMIT: Duration = Duration::from_secs(4);

/// Sent by overlay/editor.js.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Message {
    /// The page can receive its first state.
    Ready,
    /// The first picture is complete.
    Drawn,
    /// The pointer was used, and the keyboard goes back to the panel.
    Focus,
    /// An empty ID selects nobody.
    Select {
        id: String,
    },
    Place {
        id: String,
        x: i32,
        y: i32,
    },
    Resize {
        id: String,
        x: i32,
        y: i32,
        size: u32,
    },
    /// In a row, someone was dropped on the place of another.
    Order {
        id: String,
        other: String,
    },
    /// Asks for sample people.
    Samples,
}

/// What the page needs to know from the panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct PageState {
    selected: String,
    placed_by_design: bool,
}

pub struct LivePreview {
    // Dropped before its context.
    view: Option<WebView>,
    context: WebContext,
    bounds: Option<Bounds>,
    url: String,
    /// Last state received by the page.
    told: Option<PageState>,
    is_ready: bool,
    is_drawn: bool,
    opened: Instant,
    hidden_since: Option<Instant>,
    covered_since: Option<Instant>,
    on_message: Rc<dyn Fn(Message)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Bounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl Bounds {
    /// Returns `None` if the area has no size yet.
    fn new(area: &LiveArea, scale: f32) -> Option<Self> {
        let edge = |length: f32| (length * scale).round() as i32;
        let (x, y) = (edge(area.x), edge(area.y));
        let width = u32::try_from(edge(area.x + area.width) - x).ok()?;
        let height = u32::try_from(edge(area.y + area.height) - y).ok()?;
        (width > 0 && height > 0).then_some(Self {
            x,
            y,
            width,
            height,
        })
    }
}

impl Bounds {
    /// Same size, but outside of the window. There it draws without being seen. Before its
    /// first picture it is a hole that shows whatever is behind the window.
    fn aside(self) -> Self {
        Self {
            x: -(self.width as i32) - 100,
            ..self
        }
    }
}

impl From<Bounds> for Rect {
    fn from(bounds: Bounds) -> Self {
        Self {
            position: PhysicalPosition::new(bounds.x, bounds.y).into(),
            size: PhysicalSize::new(bounds.width, bounds.height).into(),
        }
    }
}

impl LivePreview {
    pub fn new(on_message: Rc<dyn Fn(Message)>) -> Self {
        // By default, this data would go next to the executable.
        let directory = env::var_os("LOCALAPPDATA")
            .map_or_else(env::temp_dir, PathBuf::from)
            .join("loudroom")
            .join("preview");
        Self {
            view: None,
            context: WebContext::new(Some(directory)),
            bounds: None,
            url: String::new(),
            told: None,
            is_ready: false,
            is_drawn: false,
            opened: Instant::now(),
            hidden_since: None,
            covered_since: None,
            on_message,
        }
    }

    /// Opens, moves or closes the preview, to match what the panel shows now.
    pub fn sync(&mut self, window: &Panel, url: &str) -> Result<(), wry::Error> {
        let bounds = (window.get_live_visible() && self.is_seen(window))
            .then(|| Bounds::new(&window.get_live_area(), window.window().scale_factor()))
            .flatten();
        let Some(bounds) = bounds else {
            return self.hide(window.get_live());
        };
        if self.opened.elapsed() > DRAWING_LIMIT {
            self.is_drawn = true;
        }
        let bounds = if self.is_drawn && self.view.is_some() {
            bounds
        } else {
            bounds.aside()
        };
        if let Some(view) = &self.view {
            if self.hidden_since.take().is_some() {
                view.set_visible(true)?;
            }
            if self.bounds != Some(bounds) {
                view.set_bounds(bounds.into())?;
            }
            if self.url != url {
                // The language of the texts changed.
                self.is_ready = false;
                view.load_url(url)?;
            }
        } else {
            self.is_ready = false;
            self.is_drawn = false;
            self.opened = Instant::now();
            self.hidden_since = None;
            self.open(window, url, bounds)?;
        }
        self.bounds = Some(bounds);
        self.url = url.into();
        self.tell(window)
    }

    /// Keeps it ready for a while, unless the user turned it off.
    fn hide(&mut self, is_on: bool) -> Result<(), wry::Error> {
        let Some(view) = &self.view else {
            return Ok(());
        };
        let since = match self.hidden_since {
            Some(since) => since,
            None => {
                view.set_visible(false)?;
                *self.hidden_since.insert(Instant::now())
            }
        };
        // Nobody saw it yet, so there is nothing to keep.
        if !is_on || !self.is_drawn || since.elapsed() >= KEPT {
            self.view = None;
            self.bounds = None;
        }
        Ok(())
    }

    fn open(&mut self, window: &Panel, url: &str, bounds: Bounds) -> Result<(), wry::Error> {
        let screen = window.get_screen_color();
        let on_message = self.on_message.clone();
        let builder = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_url(url)
            .with_bounds(bounds.into())
            .with_background_color((screen.red(), screen.green(), screen.blue(), 255))
            .with_focused(false)
            .with_devtools(false)
            .with_default_context_menus(false)
            .with_browser_accelerator_keys(false)
            .with_ipc_handler(move |request| {
                // Designs come from anywhere, so only the page of the app is heard.
                if request.uri().path() != "/overlay" {
                    return;
                }
                if let Ok(message) = serde_json::from_str(request.body()) {
                    on_message(message);
                }
            });
        self.view = window
            .window()
            .with_winit_window(|window| builder.build_as_child(window))
            .transpose()?;
        Ok(())
    }

    pub fn page_is_ready(&mut self, window: &Panel) -> Result<(), wry::Error> {
        self.is_ready = true;
        self.told = None;
        self.tell(window)
    }

    pub fn page_is_drawn(&mut self) {
        self.is_drawn = true;
    }

    /// Without this, the text fields of the panel would not receive the keyboard again.
    pub fn return_focus(&self) {
        if let Some(view) = &self.view {
            let _ = view.focus_parent();
        }
    }

    fn tell(&mut self, window: &Panel) -> Result<(), wry::Error> {
        let state = PageState {
            selected: window.get_live_selected().into(),
            placed_by_design: window.get_placed_by_scene(),
        };
        let Some(view) = self.view.as_ref().filter(|_| self.is_ready) else {
            return Ok(());
        };
        if self.told.as_ref() == Some(&state) {
            return Ok(());
        }
        let detail = serde_json::to_string(&state).expect("the state always serializes");
        view.evaluate_script(&format!(
            "dispatchEvent(new CustomEvent('panel', {{ detail: {detail} }}))"
        ))?;
        self.told = Some(state);
        Ok(())
    }

    /// False while the window is minimized, or behind a game or another large window.
    fn is_seen(&mut self, window: &Panel) -> bool {
        let state = window.window().with_winit_window(|window| {
            (
                window.is_minimized().unwrap_or(false),
                is_covered(window).unwrap_or(false),
            )
        });
        // There is no native window until the first frame.
        let Some((minimized, covered)) = state else {
            return false;
        };
        if !covered {
            self.covered_since = None;
            return !minimized;
        }
        let since = *self.covered_since.get_or_insert_with(Instant::now);
        !minimized && since.elapsed() < COVERED_DELAY
    }
}

/// True if the window in use belongs to another program and hides this one completely.
fn is_covered(window: &Window) -> Option<bool> {
    let place = window.outer_position().ok()?;
    let size = window.outer_size();
    let mut front = RECT::default();
    let mut owner = 0;
    // SAFETY: both pointers are valid during the calls, and Windows accepts any handle,
    // also one that no longer exists.
    let found = unsafe {
        let handle = GetForegroundWindow();
        GetWindowThreadProcessId(handle, &mut owner);
        GetWindowRect(handle, &mut front)
    };
    Some(
        found != 0
            && owner != process::id()
            && front.left <= place.x
            && front.top <= place.y
            && front.right >= place.x + size.width as i32
            && front.bottom >= place.y + size.height as i32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_messages_of_the_page() {
        let read = |text| serde_json::from_str::<Message>(text).ok();
        assert_eq!(read(r#"{"type":"ready"}"#), Some(Message::Ready));
        assert_eq!(read(r#"{"type":"drawn"}"#), Some(Message::Drawn));
        assert_eq!(
            read(r#"{"type":"place","id":"7","x":-5,"y":20}"#),
            Some(Message::Place {
                id: "7".into(),
                x: -5,
                y: 20
            })
        );
        assert_eq!(
            read(r#"{"type":"resize","id":"7","x":-5,"y":20,"size":300}"#),
            Some(Message::Resize {
                id: "7".into(),
                x: -5,
                y: 20,
                size: 300
            })
        );
        assert_eq!(
            read(r#"{"type":"resize","id":"7","x":0,"y":0,"size":-1}"#),
            None
        );
        assert_eq!(
            read(r#"{"type":"order","id":"7","other":"8"}"#),
            Some(Message::Order {
                id: "7".into(),
                other: "8".into()
            })
        );
        assert_eq!(read(r#"{"type":"other"}"#), None);
    }
}
