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

    /// NEU: Prüft in O(1) Zeit, ob eine globale Position begehbar ist.
    #[func]
    pub fn is_position_walkable(&mut self, global_x: f32, global_y: f32) -> bool {
        let tile_size = 32.0; // Muss exakt Ihrer Kachelgröße in Pixeln entsprechen

        // Umrechnung von Pixeln in Tile-Grid-Koordinaten
        let tile_x = (global_x / tile_size).floor() as i32;
        let tile_y = (global_y / tile_size).floor() as i32;

        // Chunk-Koordinaten ermitteln (div_euclid garantiert korrekte negative Chunk-Zuordnung)
        let chunk_size_i32 = CHUNK_SIZE as i32;
        let chunk_x = tile_x.div_euclid(chunk_size_i32);
        let chunk_y = tile_y.div_euclid(chunk_size_i32);

        // Chunk-Daten aus dem Speicher laden
        let chunk_data = self.get_or_generate_chunk(chunk_x, chunk_y);

        // Lokalen Index im Chunk berechnen
        let local_x = tile_x.rem_euclid(chunk_size_i32);
        let local_y = tile_y.rem_euclid(chunk_size_i32);
        let index = (local_y * chunk_size_i32 + local_x) as usize;

        // 1. Soliditäts-Prüfung: Wasser (Enum-Wert 0)
        if chunk_data[index] == 0 {
            return false;
        }

        // 2. Soliditäts-Prüfung: Bäume (deterministisch via Noise abfragen)
        let scale = 0.5;
        let noise_val = self.noise_generator.get([tile_x as f64 * scale + 1000.0, tile_y as f64 * scale + 1000.0]);
        if noise_val > 0.6 {
            return false; // Kollision mit Baum
        }

        true // Feld ist begehbar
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

    /// NEU: Akzeptiert nun die Welt als Parameter und prüft X- und Y-Achse separat.
    #[func]
    pub fn process_tick(&mut self, input_dir: Vector2, delta_time: f32, mut world: Gd<WorldGenerator>) -> Vector2 {
        let mut direction = input_dir;

        if direction.length_squared() > 1.0 {
            direction = direction.normalized();
        }

        let move_amount = direction * self.speed * delta_time;

        // Separierte Achsen-Kollision (Slide-Effekt an Wänden)
        let new_x = self.position.x + move_amount.x;
        if world.bind_mut().is_position_walkable(new_x, self.position.y) {
            self.position.x = new_x;
        }

        let new_y = self.position.y + move_amount.y;
        if world.bind_mut().is_position_walkable(self.position.x, new_y) {
            self.position.y = new_y;
        }

        self.position
    }
}