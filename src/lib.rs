//! YALIGA — Yet Another Life Game (Game of Life, Rust + WASM + Trunk).
//!
//! Pure game logic: [`game::GameOfLife`]. Thin WASM/DOM layer: [`wasm`].
//! `#[wasm_bindgen(start)] main` initializes; all UI is wired in Rust (nothing in `index.html`).

mod cycle;
mod game;
mod wasm;

pub use game::GameOfLife;

use wasm_bindgen::prelude::*;

/// Crate error type. `thiserror` in lib; converted to `JsValue` at the WASM boundary.
#[derive(Debug, thiserror::Error)]
pub enum GameError {
    #[error("no global `window`")]
    NoWindow,
    #[error("no `document`")]
    NoDocument,
    #[error("element `#{0}` not found")]
    ElementNotFound(String),
    #[error("element `#{0}` is not an `HtmlCanvasElement`")]
    NotCanvas(String),
    #[error("element `#{0}` is not an `HtmlButtonElement`")]
    NotButton(String),
    #[error("canvas 2d context unavailable")]
    NoContext,
    #[error("event listener registration failed: {0}")]
    Listener(String),
}

impl From<GameError> for JsValue {
    fn from(err: GameError) -> Self {
        JsValue::from_str(&err.to_string())
    }
}

#[wasm_bindgen(start)]
pub fn main() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    wasm::start()
}
