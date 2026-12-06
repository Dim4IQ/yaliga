//! Thin WASM / DOM layer. All game logic lives in `crate::game`.
//! No `unwrap()`; everything fallible returns `Result`. JS interop stays minimal.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Document, HtmlButtonElement, HtmlCanvasElement, Window};

use crate::cycle::{CycleDetector, Stagnation};
use crate::game::{GameOfLife, HEIGHT, WIDTH};
use crate::GameError;

const NEXT_PERIOD_MS: i32 = 100;

const ALIVE_FILL: &str = "#000000";
const DEAD_FILL: &str = "#ffffff";
const GRID_STROKE: &str = "gray";

struct App {
    window: Window,
    document: Document,
    canvas: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
    game: RefCell<GameOfLife>,
    generation: Cell<u32>,
    auto_interval: Cell<Option<i32>>,
    /// `true` after a no-change generation; auto-start disabled until field is modified.
    stable: Cell<bool>,
    /// `true` after `CYCLE p=2..=5`; auto-start disabled until field is modified.
    cycle: Cell<bool>,
    cycle_period: Cell<Option<usize>>,
    cycle_detector: RefCell<CycleDetector>,
}

pub(crate) fn start() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or(GameError::NoWindow)?;
    let document = window.document().ok_or(GameError::NoDocument)?;

    let canvas = element_by_id(&document, "game-canvas")?
        .dyn_into::<HtmlCanvasElement>()
        .map_err(|_| GameError::NotCanvas("game-canvas".to_owned()))?;

    let ctx = canvas
        .get_context("2d")
        .map_err(|_| GameError::NoContext)?
        .ok_or(GameError::NoContext)?
        .dyn_into::<CanvasRenderingContext2d>()
        .map_err(|_| GameError::NoContext)?;

    let app = Rc::new(App {
        window: window.clone(),
        document: document.clone(),
        canvas,
        ctx,
        game: RefCell::new(GameOfLife::new()),
        generation: Cell::new(0),
        auto_interval: Cell::new(None),
        stable: Cell::new(false),
        cycle: Cell::new(false),
        cycle_period: Cell::new(None),
        cycle_detector: RefCell::new(CycleDetector::new()),
    });

    app.cycle_detector
        .borrow_mut()
        .seed(app.game.borrow().cells());
    wire_ui(&app)?;
    render(&app);
    set_text(&app.document, "gen-counter", "0");
    set_text(&app.document, "game-status", "");
    sync_auto_controls(&app);

    Ok(())
}

fn wire_ui(app: &Rc<App>) -> Result<(), JsValue> {
    // canvas click: toggle cell (robust hit-testing against CSS scaling)
    {
        let app_for_handler = Rc::clone(app);
        let handler =
            Closure::<dyn FnMut(web_sys::MouseEvent)>::new(move |event: web_sys::MouseEvent| {
                on_canvas_click(&app_for_handler, &event);
            });
        app.canvas
            .add_event_listener_with_callback("click", handler.as_ref().unchecked_ref())
            .map_err(|e| GameError::Listener(js_string(&e)))?;
        handler.forget();
    }

    let next_gen = button(app, "next-gen")?;
    on_click(&next_gen, {
        let app = Rc::clone(app);
        move || step(&app)
    })?;

    let clear = button(app, "clear")?;
    on_click(&clear, {
        let app = Rc::clone(app);
        move || clear_board(&app)
    })?;

    let random = button(app, "random")?;
    on_click(&random, {
        let app = Rc::clone(app);
        move || random_board(&app)
    })?;

    let reset = button(app, "reset-glider")?;
    on_click(&reset, {
        let app = Rc::clone(app);
        move || reset_glider(&app)
    })?;

    let auto_start = button(app, "auto-start")?;
    on_click(&auto_start, {
        let app = Rc::clone(app);
        move || start_auto(&app)
    })?;

    let auto_stop = button(app, "auto-stop")?;
    on_click(&auto_stop, {
        let app = Rc::clone(app);
        move || stop_auto(&app)
    })?;

    Ok(())
}

fn on_click(target: &web_sys::EventTarget, handler: impl FnMut() + 'static) -> Result<(), JsValue> {
    let cb = Closure::<dyn FnMut()>::new(handler);
    target
        .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
        .map_err(|e| GameError::Listener(js_string(&e)))?;
    cb.forget();
    Ok(())
}

fn button(app: &Rc<App>, id: &str) -> Result<HtmlButtonElement, JsValue> {
    element_by_id(&app.document, id)?
        .dyn_into::<HtmlButtonElement>()
        .map_err(|_| GameError::NotButton(id.to_owned()).into())
}

fn element_by_id(document: &Document, id: &str) -> Result<web_sys::Element, JsValue> {
    document
        .get_element_by_id(id)
        .ok_or_else(|| GameError::ElementNotFound(id.to_owned()).into())
}

// ---------------- actions ----------------

fn step(app: &Rc<App>) {
    // advance one generation; remember whether anything actually changed
    let changed = app.game.borrow_mut().next_generation();
    // a no-change move is still counted as a move
    app.generation.set(app.generation.get().saturating_add(1));
    render(app);
    update_generation(app);

    // snapshot current state without holding a borrow
    let current = app.game.borrow().cells().to_vec();

    if !changed {
        // period-1 no-change: stop autoprogression + disable auto-start
        app.stable.set(true);
        app.cycle.set(false);
        app.cycle_period.set(None);
        stop_auto(app);
        set_text(&app.document, "game-status", "no-change / stable");
    } else {
        app.stable.set(false);
        match app.cycle_detector.borrow_mut().observe(&current, changed) {
            Stagnation::Cycle { period } => {
                // CYCLE p=2..=5: stop autoprogression + disable auto-start
                app.cycle.set(true);
                app.cycle_period.set(Some(period));
                stop_auto(app);
                set_text(&app.document, "game-status", &format!("CYCLE p={period}"));
            }
            Stagnation::NoChange | Stagnation::None => {
                // not `no-change`, and not `CYCLE p<=5`; don't claim otherwise
            }
        }
    }
    sync_auto_controls(app);
}

fn clear_board(app: &Rc<App>) {
    app.game.borrow_mut().clear();
    app.generation.set(0);
    stop_auto(app);
    reset_after_modification(app);
    render(app);
    update_generation(app);
    sync_auto_controls(app);
}

fn random_board(app: &Rc<App>) {
    app.game.borrow_mut().randomize_with(js_sys::Math::random);
    app.generation.set(0);
    stop_auto(app);
    reset_after_modification(app);
    render(app);
    update_generation(app);
    sync_auto_controls(app);
}

fn reset_glider(app: &Rc<App>) {
    app.game.borrow_mut().reset_glider();
    app.generation.set(0);
    stop_auto(app);
    reset_after_modification(app); // new glider; can start again
    render(app);
    update_generation(app);
    sync_auto_controls(app);
}

/// clear `stable`/`CYCLE`, reset detector, re-enable auto-start
fn reset_after_modification(app: &Rc<App>) {
    app.stable.set(false);
    app.cycle.set(false);
    app.cycle_period.set(None);
    set_text(&app.document, "game-status", "");
    let current = app.game.borrow().cells().to_vec();
    let mut detector = app.cycle_detector.borrow_mut();
    detector.reset();
    detector.seed(&current);
    drop(detector);
    sync_auto_controls(app);
}

fn start_auto(app: &Rc<App>) {
    // can't start when already running, or when `no-change`, or when `CYCLE p<=5`
    if app.auto_interval.get().is_some() || app.stable.get() || app.cycle.get() {
        sync_auto_controls(app);
        return;
    }
    let app2 = Rc::clone(app);
    let cb = Closure::<dyn FnMut()>::new(move || step(&app2));
    match app
        .window
        .set_interval_with_callback_and_timeout_and_arguments_0(
            cb.as_ref().unchecked_ref(),
            NEXT_PERIOD_MS,
        ) {
        Ok(id) => {
            app.auto_interval.set(Some(id));
            cb.forget();
        }
        Err(_) => {
            // leave UI unchanged on failure
        }
    }
    sync_auto_controls(app);
}

fn stop_auto(app: &Rc<App>) {
    if let Some(id) = app.auto_interval.take() {
        app.window.clear_interval_with_handle(id);
    }
    sync_auto_controls(app);
}

/// `auto-start` disabled when already running OR when `stable`/`CYCLE`; `auto-stop` disabled when not running.
fn sync_auto_controls(app: &Rc<App>) {
    let running = app.auto_interval.get().is_some();
    let blocked = app.stable.get() || app.cycle.get();
    set_disabled(&app.document, "auto-start", running || blocked);
    set_disabled(&app.document, "auto-stop", !running);
}

fn on_canvas_click(app: &Rc<App>, event: &web_sys::MouseEvent) {
    let rect = app.canvas.get_bounding_client_rect();
    let rendered_w = rect.width();
    let rendered_h = rect.height();
    if rendered_w <= 0.0 || rendered_h <= 0.0 {
        return;
    }

    // attribute (canvas) size == drawing space; CSS may scale it. Map back to canvas pixels.
    let canvas_w = f64::from(app.canvas.width());
    let canvas_h = f64::from(app.canvas.height());
    let scale_x = canvas_w / rendered_w;
    let scale_y = canvas_h / rendered_h;

    let mouse_x = (f64::from(event.client_x()) - rect.left()) * scale_x;
    let mouse_y = (f64::from(event.client_y()) - rect.top()) * scale_y;
    if mouse_x < 0.0 || mouse_y < 0.0 {
        return;
    }

    let cell_size = cell_size_for(canvas_w, canvas_h);
    let cell_x = (mouse_x / cell_size).floor() as usize;
    let cell_y = (mouse_y / cell_size).floor() as usize;

    if cell_x < WIDTH && cell_y < HEIGHT {
        app.game.borrow_mut().toggle_cell(cell_x, cell_y);
        reset_after_modification(app); // field changed; can start again
        render(app);
        sync_auto_controls(app);
    }
}

// ---------------- rendering ----------------

fn render(app: &Rc<App>) {
    {
        let game = app.game.borrow();
        draw(&app.ctx, &app.canvas, &game);
    }
    let live = app.game.borrow().live_count();
    set_text(&app.document, "live-count", &live.to_string());
}

fn draw(ctx: &CanvasRenderingContext2d, canvas: &HtmlCanvasElement, game: &GameOfLife) {
    let canvas_w = f64::from(canvas.width());
    let canvas_h = f64::from(canvas.height());
    let cell_size = cell_size_for(canvas_w, canvas_h);

    ctx.clear_rect(0.0, 0.0, canvas_w, canvas_h);

    for (idx, &is_alive) in game.cells().iter().enumerate() {
        let x = (idx % WIDTH) as f64 * cell_size;
        let y = (idx / WIDTH) as f64 * cell_size;

        ctx.set_fill_style_str(if is_alive { ALIVE_FILL } else { DEAD_FILL });
        ctx.fill_rect(x, y, cell_size - 1.0, cell_size - 1.0);

        ctx.set_stroke_style_str(GRID_STROKE);
        ctx.stroke_rect(x, y, cell_size, cell_size);
    }
}

fn cell_size_for(canvas_w: f64, canvas_h: f64) -> f64 {
    (canvas_w / WIDTH as f64)
        .min(canvas_h / HEIGHT as f64)
        .max(1.0)
}

// ---------------- DOM helpers ----------------

fn set_text(document: &Document, id: &str, text: &str) {
    if let Some(el) = document.get_element_by_id(id) {
        el.set_text_content(Some(text));
    }
}

fn update_generation(app: &Rc<App>) {
    set_text(
        &app.document,
        "gen-counter",
        &app.generation.get().to_string(),
    );
}

fn set_disabled(document: &Document, id: &str, disabled: bool) {
    if let Some(el) = document.get_element_by_id(id) {
        if let Ok(btn) = el.dyn_into::<HtmlButtonElement>() {
            btn.set_disabled(disabled);
        }
    }
}

fn js_string(value: &JsValue) -> String {
    value.as_string().unwrap_or_else(|| format!("{value:?}"))
}
