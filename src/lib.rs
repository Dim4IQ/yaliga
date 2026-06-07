use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, MouseEvent};

const WIDTH: usize = 25;
const HEIGHT: usize = 25;

struct GameOfLife {
    cells: Vec<bool>,
    cell_size: f64,
}

impl GameOfLife {
    fn new(canvas_width: f64, canvas_height: f64) -> Self {
        let cell_size = (canvas_width / WIDTH as f64).min(canvas_height / HEIGHT as f64);
        
        let mut cells = vec![false; WIDTH * HEIGHT];
        
        // Глайдер ("самолетик") в левом верхнем углу
        let glider: [(usize, usize); 5] = [
            (1, 0), (2, 1), (0, 2), (1, 2), (2, 2)
        ];
        
        for (x, y) in glider {
            if x < WIDTH && y < HEIGHT {
                let idx = y * WIDTH + x;
                cells[idx] = true;
            }
        }
        
        GameOfLife { cells, cell_size }
    }
    
    fn get_index(&self, x: usize, y: usize) -> usize {
        y * WIDTH + x
    }
    
    fn live_neighbor_count(&self, x: usize, y: usize) -> u8 {
        let mut count = 0;
        
        for dy in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                
                if nx >= 0 && nx < WIDTH as i32 && ny >= 0 && ny < HEIGHT as i32 {
                    let idx = self.get_index(nx as usize, ny as usize);
                    if self.cells[idx] {
                        count += 1;
                    }
                }
            }
        }
        
        count
    }
    
    fn live_count(&self) -> usize {
        self.cells.iter().filter(|&&cell| cell).count()
    }
    
    fn next_generation(&mut self) {
        let mut next_cells = self.cells.clone();
        
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let idx = self.get_index(x, y);
                let live_count = self.live_neighbor_count(x, y);
                let is_alive = self.cells[idx];
                
                next_cells[idx] = match (is_alive, live_count) {
                    (true, 2) | (true, 3) => true,
                    (true, _) => false,
                    (false, 3) => true,
                    (false, _) => false,
                };
            }
        }
        
        self.cells = next_cells;
    }
    
    fn draw(&self, ctx: &CanvasRenderingContext2d) {
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let idx = self.get_index(x, y);
                let is_alive = self.cells[idx];
                
                if is_alive {
                    ctx.set_fill_style_str("black");
                } else {
                    ctx.set_fill_style_str("white");
                }
                
                ctx.fill_rect(
                    x as f64 * self.cell_size,
                    y as f64 * self.cell_size,
                    self.cell_size - 1.0,
                    self.cell_size - 1.0,
                );
                
                ctx.set_stroke_style_str("gray");
                ctx.stroke_rect(
                    x as f64 * self.cell_size,
                    y as f64 * self.cell_size,
                    self.cell_size,
                    self.cell_size,
                );
            }
        }
    }
    
    fn toggle_cell(&mut self, x: usize, y: usize) {
        let idx = self.get_index(x, y);
        self.cells[idx] = !self.cells[idx];
    }
    
    fn clear(&mut self) {
        for cell in self.cells.iter_mut() {
            *cell = false;
        }
    }
    
    fn randomize(&mut self) {
        for cell in self.cells.iter_mut() {
            *cell = js_sys::Math::random() < 0.15;
        }
    }

    fn reset_glider(&mut self) {
        self.clear();
        let glider: [(usize, usize); 5] = [
            (1, 0), (2, 1), (0, 2), (1, 2), (2, 2)
        ];
        for (x, y) in glider {
            if x < WIDTH && y < HEIGHT {
                let idx = y * WIDTH + x;
                self.cells[idx] = true;
            }
        }
    }
}

#[wasm_bindgen(start)]
pub fn main() -> Result<(), JsValue> {
    console_error_panic_hook::set_once();
    
    let window = web_sys::window().expect("no global `window` exists");
    let document = window.document().expect("should have a document");
    let canvas = document.get_element_by_id("game-canvas").expect("canvas not found");
    let canvas: HtmlCanvasElement = canvas.dyn_into().expect("canvas is not an HtmlCanvasElement");
    
    let ctx = canvas
        .get_context("2d")
        .unwrap()
        .unwrap()
        .dyn_into::<CanvasRenderingContext2d>()
        .unwrap();
    
    let width = canvas.width() as f64;
    let height = canvas.height() as f64;

    // Добавьте отладочный вывод в консоль браузера
    web_sys::console::log_1(&format!("Canvas size: {} x {}", width, height).into());
    let game = GameOfLife::new(width, height);
        
    web_sys::console::log_1(&format!("WIDTH: {}, HEIGHT: {}", WIDTH, HEIGHT).into());
    let game_cell = Rc::new(std::cell::RefCell::new(game));
    let ctx_clone = ctx.clone();
    
    // Клонируем для использования в замыкании
    let game_cell_for_click = game_cell.clone();
    let ctx_for_click = ctx_clone.clone();
    
    // Обработчик клика по клетке
    let click_handler = Closure::<dyn FnMut(_)>::new(move |event: MouseEvent| {
        let rect = event
            .target()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
            .get_bounding_client_rect();
        
        let mouse_x = event.client_x() as f64 - rect.left();
        let mouse_y = event.client_y() as f64 - rect.top();
        
        let canvas_width = rect.width();
        let canvas_height = rect.height();
        let cell_size = (canvas_width / WIDTH as f64).min(canvas_height / HEIGHT as f64);
        
        let cell_x = (mouse_x / cell_size) as usize;
        let cell_y = (mouse_y / cell_size) as usize;
        
        if cell_x < WIDTH && cell_y < HEIGHT {
            let mut game_borrow = game_cell_for_click.borrow_mut();
            game_borrow.toggle_cell(cell_x, cell_y);
            game_borrow.draw(&ctx_for_click);

            // Обновляем счётчик живых клеток в HTML
            let window = web_sys::window().unwrap();
            let document = window.document().unwrap();
            if let Some(elem) = document.get_element_by_id("live-count") {
                elem.set_inner_html(&game_borrow.live_count().to_string());
            }            
        }
    });
    
    canvas.add_event_listener_with_callback("click", click_handler.as_ref().unchecked_ref())?;
    click_handler.forget();
    
    // Функция для следующего поколения
    let next_gen_cell = game_cell.clone();
    let next_gen_ctx = ctx_clone.clone();
    let next_gen_handler = Closure::wrap(Box::new(move |_: JsValue| {
        let mut game_borrow = next_gen_cell.borrow_mut();
        game_borrow.next_generation();
        game_borrow.draw(&next_gen_ctx);
    }) as Box<dyn FnMut(JsValue)>);
    
    let next_gen_fn: &js_sys::Function = next_gen_handler.as_ref().unchecked_ref();
    js_sys::Reflect::set(&window, &"nextGeneration".into(), next_gen_fn)?;
    next_gen_handler.forget();
    
    // Функция очистки
    let clear_cell = game_cell.clone();
    let clear_ctx = ctx_clone.clone();
    let clear_handler = Closure::wrap(Box::new(move |_: JsValue| {
        let mut game_borrow = clear_cell.borrow_mut();
        game_borrow.clear();
        game_borrow.draw(&clear_ctx);
    }) as Box<dyn FnMut(JsValue)>);
    
    let clear_fn: &js_sys::Function = clear_handler.as_ref().unchecked_ref();
    js_sys::Reflect::set(&window, &"clearBoard".into(), clear_fn)?;
    clear_handler.forget();
    
    // Функция подсчёта количества живых клеток
    let live_count_cell = game_cell.clone();
    let live_count_handler = Closure::wrap(Box::new(move |_: JsValue| {
        let game_borrow = live_count_cell.borrow();
        JsValue::from(game_borrow.live_count() as u32)
    }) as Box<dyn FnMut(JsValue) -> JsValue>);
    
    let live_count_fn: &js_sys::Function = live_count_handler.as_ref().unchecked_ref();
    js_sys::Reflect::set(&window, &"getLiveCount".into(), live_count_fn)?;
    live_count_handler.forget();
    
    // Функция случайного поля
    let random_cell = game_cell.clone();
    let random_ctx = ctx_clone.clone();
    let random_handler = Closure::wrap(Box::new(move |_: JsValue| {
        let mut game_borrow = random_cell.borrow_mut();
        game_borrow.randomize();
        game_borrow.draw(&random_ctx);
    }) as Box<dyn FnMut(JsValue)>);
    
    let random_fn: &js_sys::Function = random_handler.as_ref().unchecked_ref();
    js_sys::Reflect::set(&window, &"randomBoard".into(), random_fn)?;
    random_handler.forget();
    
    // Функция сброса глайдера
    let reset_cell = game_cell.clone();
    let reset_ctx = ctx_clone.clone();
    let reset_handler = Closure::wrap(Box::new(move |_: JsValue| {
        let mut game_borrow = reset_cell.borrow_mut();
        game_borrow.reset_glider();
        game_borrow.draw(&reset_ctx);
    }) as Box<dyn FnMut(JsValue)>);
    
    let reset_fn: &js_sys::Function = reset_handler.as_ref().unchecked_ref();
    js_sys::Reflect::set(&window, &"resetGlider".into(), reset_fn)?;
    reset_handler.forget();
    
    // Начальная отрисовка
    game_cell.borrow().draw(&ctx_clone);
    
    Ok(())
}