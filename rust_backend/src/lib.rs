use godot::prelude::*;
use godot::classes::{INode2D, Node2D};
use noise::{NoiseFn, OpenSimplex};
use std::collections::HashMap;

struct SandboxExtension;

#[gdextension]
unsafe impl ExtensionLibrary for SandboxExtension {}

pub const CHUNK_SIZE: usize = 32;

#[derive(Copy, Clone, PartialEq, Eq)]
#[repr(u8)]
pub enum TileType {
    Water = 0,
    Sand = 1,
    Grass = 2,
    Forest = 3,
    Mountain = 4,
    Snow = 5,
}

#[derive(GodotClass)]
#[class(base=Node2D)]
pub struct WorldGenerator {
    base: Base<Node2D>,
    noise_generator: OpenSimplex,
    seed: u32,
    chunks: HashMap<(i32, i32), PackedByteArray>,
}

#[godot_api]
impl INode2D for WorldGenerator {
    fn init(base: Base<Node2D>) -> Self {
        let default_seed = 1337;
        Self {
            base,
            noise_generator: OpenSimplex::new(default_seed),
            seed: default_seed,
            chunks: HashMap::new(),
        }
    }
}

#[godot_api]
impl WorldGenerator {
    #[func]
    pub fn set_seed(&mut self, new_seed: u32) {
        self.seed = new_seed;
        self.noise_generator = OpenSimplex::new(self.seed);
        self.chunks.clear();
    }

    #[func]
    pub fn get_or_generate_chunk(&mut self, chunk_x: i32, chunk_y: i32) -> PackedByteArray {
        let key = (chunk_x, chunk_y);
        if let Some(chunk_data) = self.chunks.get(&key) {
            return chunk_data.clone();
        }
        let chunk_data = self.generate_raw_chunk(chunk_x, chunk_y);
        self.chunks.insert(key, chunk_data.clone());
        chunk_data
    }

    fn generate_raw_chunk(&self, chunk_x: i32, chunk_y: i32) -> PackedByteArray {
        let mut chunk_data = PackedByteArray::new();
        chunk_data.resize(CHUNK_SIZE * CHUNK_SIZE);
        let scale = 0.05;

        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let global_x = (chunk_x * CHUNK_SIZE as i32 + x as i32) as f64;
                let global_y = (chunk_y * CHUNK_SIZE as i32 + y as i32) as f64;
                let noise_val = self.noise_generator.get([global_x * scale, global_y * scale]);
                let index = (y * CHUNK_SIZE + x) as usize;
                chunk_data[index] = Self::determine_biome(noise_val) as u8;
            }
        }
        chunk_data
    }

    #[func]
    pub fn generate_decorations(&self, chunk_x: i32, chunk_y: i32) -> PackedInt32Array {
        let mut decorations = PackedInt32Array::new();
        let scale = 0.5;

        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let global_x = (chunk_x * CHUNK_SIZE as i32 + x as i32) as f64;
                let global_y = (chunk_y * CHUNK_SIZE as i32 + y as i32) as f64;
                let noise_val = self.noise_generator.get([global_x * scale + 1000.0, global_y * scale + 1000.0]);

                if noise_val > 0.6 {
                    decorations.push(x as i32);
                    decorations.push(y as i32);
                    decorations.push(1);
                }
            }
        }
        decorations
    }

    /// Striktes Grid-Blocking: Prüft in O(1) Zeit, ob die 16x16 Kachel begehbar ist.
    #[func]
    pub fn is_position_walkable(&mut self, global_x: f32, global_y: f32) -> bool {
        let tile_size = 16.0;

        // Mathematische Bestimmung der exakten Grid-Zelle
        let tile_x = (global_x / tile_size).floor() as i32;
        let tile_y = (global_y / tile_size).floor() as i32;

        let chunk_size_i32 = CHUNK_SIZE as i32;
        let chunk_x = tile_x.div_euclid(chunk_size_i32);
        let chunk_y = tile_y.div_euclid(chunk_size_i32);

        let chunk_data = self.get_or_generate_chunk(chunk_x, chunk_y);

        let local_x = tile_x.rem_euclid(chunk_size_i32);
        let local_y = tile_y.rem_euclid(chunk_size_i32);
        let index = (local_y * chunk_size_i32 + local_x) as usize;

        // 1. Grid-Prüfung: Ist das Feld Wasser?
        if chunk_data[index] == 0 {
            return false;
        }

        // 2. Grid-Prüfung: Steht ein Entity (Baum) exakt auf diesem Feld?
        let scale = 0.5;
        let noise_val = self.noise_generator.get([tile_x as f64 * scale + 1000.0, tile_y as f64 * scale + 1000.0]);
        if noise_val > 0.6 {
            // Die gesamte Kachel ist als Wand definiert. Kein Hindurchlaufen möglich.
            return false;
        }

        true
    }

    #[inline(always)]
    fn determine_biome(noise_val: f64) -> TileType {
        if noise_val < -0.25 { TileType::Water }
        else if noise_val < -0.10 { TileType::Sand }
        else if noise_val < 0.35 { TileType::Grass }
        else if noise_val < 0.60 { TileType::Forest }
        else if noise_val < 0.80 { TileType::Mountain }
        else { TileType::Snow }
    }
}

#[derive(GodotClass)]
#[class(base=Node2D)]
pub struct PlayerSimulation {
    base: Base<Node2D>,
    position: Vector2,
    speed: f32,
}

#[godot_api]
impl INode2D for PlayerSimulation {
    fn init(base: Base<Node2D>) -> Self {
        Self {
            base,
            position: Vector2::new(16.0, 16.0),
            speed: 150.0,
        }
    }
}

#[godot_api]
impl PlayerSimulation {
    #[func]
    pub fn get_server_position(&self) -> Vector2 {
        self.position
    }

    /// Verzeihende Bounding-Box für das 16x16 Grid
    fn get_collision_corners(pos_x: f32, pos_y: f32) -> [(f32, f32); 4] {
        // Eine 10x10 Pixel große Box. Erlaubt flüssige Bewegung in 16x16 Gängen.
        let half_width = 5.0;
        let height_top = 10.0;
        let height_bottom = 0.0; // Y-Origin ist exakt zwischen den Füßen

        [
            (pos_x - half_width, pos_y - height_top),    // Oben links
            (pos_x + half_width, pos_y - height_top),    // Oben rechts
            (pos_x - half_width, pos_y - height_bottom), // Unten links
            (pos_x + half_width, pos_y - height_bottom), // Unten rechts
        ]
    }

    #[func]
    pub fn process_tick(&mut self, input_dir: Vector2, delta_time: f32, mut world: Gd<WorldGenerator>) -> Vector2 {
        let mut direction = input_dir;

        if direction.length_squared() > 1.0 {
            direction = direction.normalized();
        }

        let move_amount = direction * self.speed * delta_time;
        let mut world_bound = world.bind_mut();

        let new_x = self.position.x + move_amount.x;
        let corners_x = Self::get_collision_corners(new_x, self.position.y);
        let mut can_move_x = true;

        for &(cx, cy) in &corners_x {
            if !world_bound.is_position_walkable(cx, cy) {
                can_move_x = false;
                break;
            }
        }

        if can_move_x {
            self.position.x = new_x;
        }

        let new_y = self.position.y + move_amount.y;
        let corners_y = Self::get_collision_corners(self.position.x, new_y);
        let mut can_move_y = true;

        for &(cx, cy) in &corners_y {
            if !world_bound.is_position_walkable(cx, cy) {
                can_move_y = false;
                break;
            }
        }

        if can_move_y {
            self.position.y = new_y;
        }

        self.position
    }
}