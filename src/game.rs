//! Pure Game of Life logic. No DOM, no WASM, no I/O — fully testable on host.

pub const WIDTH: usize = 25;
pub const HEIGHT: usize = 25;

/// Glider ("самолетик") in the top-left corner.
const GLIDER: [(usize, usize); 5] = [(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameOfLife {
    cells: Vec<bool>,
}

impl Default for GameOfLife {
    fn default() -> Self {
        Self::new()
    }
}

impl GameOfLife {
    /// Empty field with a glider in the top-left corner.
    #[must_use]
    pub fn new() -> Self {
        let mut game = Self {
            cells: vec![false; WIDTH * HEIGHT],
        };
        game.set_glider();
        game
    }

    #[must_use]
    pub fn cells(&self) -> &[bool] {
        &self.cells
    }

    #[must_use]
    pub fn is_alive(&self, x: usize, y: usize) -> bool {
        self.cells.get(y * WIDTH + x).copied().unwrap_or(false)
    }

    #[must_use]
    pub fn live_count(&self) -> usize {
        self.cells.iter().filter(|&&cell| cell).count()
    }

    pub fn toggle_cell(&mut self, x: usize, y: usize) {
        if let Some(cell) = self.cells.get_mut(y * WIDTH + x) {
            *cell = !*cell;
        }
    }

    pub fn clear(&mut self) {
        self.cells.fill(false);
    }

    pub fn reset_glider(&mut self) {
        self.clear();
        self.set_glider();
    }

    /// `rng` should yield values in `[0.0, 1.0)`. Kept injectable so this stays pure/testable.
    pub fn randomize_with(&mut self, mut rng: impl FnMut() -> f64) {
        for cell in &mut self.cells {
            *cell = rng() < 0.15;
        }
    }

    #[must_use]
    pub fn live_neighbor_count(&self, x: usize, y: usize) -> u8 {
        let mut count = 0;
        for dy in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx >= 0 && nx < WIDTH as i32 && ny >= 0 && ny < HEIGHT as i32 {
                    let idx = ny as usize * WIDTH + nx as usize;
                    if self.cells[idx] {
                        count += 1;
                    }
                }
            }
        }
        count
    }

    /// Advance one generation. Returns `true` if any cell changed (`next != prev`).
    pub fn next_generation(&mut self) -> bool {
        let next_cells: Vec<bool> = self
            .cells
            .iter()
            .enumerate()
            .map(|(idx, &is_alive)| {
                let x = idx % WIDTH;
                let y = idx / WIDTH;
                let live = self.live_neighbor_count(x, y);
                match (is_alive, live) {
                    (true, 2 | 3) => true,
                    (true, _) => false,
                    (false, 3) => true,
                    (false, _) => false,
                }
            })
            .collect();
        let changed = next_cells != self.cells;
        self.cells = next_cells;
        changed
    }

    fn set_glider(&mut self) {
        for (x, y) in GLIDER {
            if x < WIDTH && y < HEIGHT {
                self.cells[y * WIDTH + x] = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_field_has_glider_only() {
        let game = GameOfLife::new();
        assert_eq!(game.live_count(), 5);
        assert!(game.is_alive(1, 0));
        assert!(game.is_alive(2, 1));
        assert!(game.is_alive(0, 2));
        assert!(game.is_alive(1, 2));
        assert!(game.is_alive(2, 2));
    }

    #[test]
    fn clear_makes_everything_dead() {
        let mut game = GameOfLife::new();
        game.clear();
        assert_eq!(game.live_count(), 0);
        assert!(game.cells().iter().all(|&c| !c));
    }

    #[test]
    fn reset_glider_restores_glider() {
        let mut game = GameOfLife::new();
        game.clear();
        game.toggle_cell(10, 10);
        game.reset_glider();
        assert_eq!(game.live_count(), 5);
        assert!(game.is_alive(1, 0));
    }

    #[test]
    fn toggle_cell_flips_and_is_safe_out_of_bounds() {
        let mut game = GameOfLife::new();
        game.clear();
        game.toggle_cell(0, 0);
        assert!(game.is_alive(0, 0));
        game.toggle_cell(0, 0);
        assert!(!game.is_alive(0, 0));
        game.toggle_cell(WIDTH + 10, HEIGHT + 10); // out of bounds: no panic, no change
        assert_eq!(game.live_count(), 0);
    }

    #[test]
    fn neighbor_count_no_wraparound_at_edges() {
        let mut game = GameOfLife::new();
        game.clear();
        // single cell at (0,0): only in-bounds neighbor is (1,1); no wrap to bottom-right
        game.toggle_cell(0, 0);
        // count for (0,0) excludes itself; with only (0,0) alive there are no live neighbors
        assert_eq!(game.live_neighbor_count(0, 0), 0);
        // neighbor (1,1) sees (0,0)
        assert_eq!(game.live_neighbor_count(1, 1), 1);
        // bottom-right corner must not wrap to (0,0)
        assert_eq!(game.live_neighbor_count(WIDTH - 1, HEIGHT - 1), 0);
    }

    #[test]
    fn neighbor_count_counts_eight_neighbors() {
        let mut game = GameOfLife::new();
        game.clear();
        for dy in 0..=2 {
            for dx in 0..=2 {
                game.toggle_cell(dx + 5, dy + 5);
            }
        }
        // center of 3x3 block has 8 live neighbors
        assert_eq!(game.live_neighbor_count(6, 6), 8);
    }

    #[test]
    fn rules_underpopulation_dies() {
        let mut game = GameOfLife::new();
        game.clear();
        game.toggle_cell(5, 5); // lonely live cell, 0 neighbors
        game.next_generation();
        assert!(!game.is_alive(5, 5));
        assert_eq!(game.live_count(), 0);
    }

    #[test]
    fn rules_live_cell_survives_with_two_or_three_neighbors() {
        // block 2x2 stable (each cell has 3 neighbors)
        let mut game = GameOfLife::new();
        game.clear();
        for &(x, y) in &[(5, 5), (6, 5), (5, 6), (6, 6)] {
            game.toggle_cell(x, y);
        }
        let before = game.clone();
        game.next_generation();
        assert_eq!(game, before); // stable block unchanged
    }

    #[test]
    fn rules_dead_cell_born_with_exactly_three_neighbors() {
        let mut game = GameOfLife::new();
        game.clear();
        // three live cells around (5,5); (5,5) dead; it has exactly 3 live neighbors
        game.toggle_cell(4, 4);
        game.toggle_cell(5, 4);
        game.toggle_cell(6, 4);
        assert!(!game.is_alive(5, 5));
        game.next_generation();
        assert!(game.is_alive(5, 5));
    }

    #[test]
    fn rules_overpopulation_dies() {
        let mut game = GameOfLife::new();
        game.clear();
        // 3x3 block; center has 8 neighbors -> dies
        for dy in 0..=2 {
            for dx in 0..=2 {
                game.toggle_cell(dx + 5, dy + 5);
            }
        }
        game.next_generation();
        assert!(!game.is_alive(6, 6));
    }

    #[test]
    fn glider_evolves_and_moves() {
        // classic glider period-4, translated by (+1,+1)
        let mut game = GameOfLife::new(); // glider at top-left
        let start = game.clone();
        assert_ne!(start.cells().len(), 0);
        game.next_generation();
        game.next_generation();
        game.next_generation();
        game.next_generation();
        // after 4 steps, glider is same shape shifted down-right by 1
        assert!(game.is_alive(2, 1));
        assert!(game.is_alive(3, 2));
        assert!(game.is_alive(1, 3));
        assert!(game.is_alive(2, 3));
        assert!(game.is_alive(3, 3));
        assert_eq!(game.live_count(), 5);
    }

    #[test]
    fn randomize_with_uses_injected_rng_and_keeps_size() {
        let mut game = GameOfLife::new();
        game.randomize_with(|| 0.0); // always < 0.15 -> all alive
        assert_eq!(game.live_count(), WIDTH * HEIGHT);
        game.randomize_with(|| 0.99); // never < 0.15 -> all dead
        assert_eq!(game.live_count(), 0);
    }

    #[test]
    fn next_generation_returns_changed_flag() {
        // no-change: empty field
        let mut empty = GameOfLife::new();
        empty.clear();
        assert!(!empty.next_generation(), "empty field: no change");

        // no-change: still-life block
        let mut block = GameOfLife::new();
        block.clear();
        for &(x, y) in &[(5, 5), (6, 5), (5, 6), (6, 6)] {
            block.toggle_cell(x, y);
        }
        assert!(!block.next_generation(), "block is still life: no change");
        assert!(!block.next_generation(), "remains stable: no change");

        // changed: glider
        let mut glider = GameOfLife::new();
        assert!(glider.next_generation(), "glider changes");

        // changed: a cell toggled on an otherwise empty field
        let mut one = GameOfLife::new();
        one.clear();
        one.toggle_cell(10, 10);
        assert!(one.next_generation(), "lone cell dies -> changes");
    }

    #[test]
    fn period_two_oscillator_always_changes_not_no_change() {
        // blinker period-2: changes every step, never a no-change generation
        let mut game = GameOfLife::new();
        game.clear();
        game.toggle_cell(5, 4);
        game.toggle_cell(5, 5);
        game.toggle_cell(5, 6);
        for _ in 0..4 {
            assert!(game.next_generation(), "blinker changes every step");
        }
    }
}
