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
    // Der Cache speichert generierte Chunks. Key: (x, y), Value: Chunk-Daten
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
        self.chunks.clear(); // Bei neuem Seed verwerfen wir die alte Welt
    }

    /// Holt einen Chunk aus dem Cache oder generiert ihn neu, falls er nicht existiert.
    #[func]
    pub fn get_or_generate_chunk(&mut self, chunk_x: i32, chunk_y: i32) -> PackedByteArray {
        let key = (chunk_x, chunk_y);

        // Wenn der Chunk bereits existiert, gib eine Kopie der Daten zurück
        if let Some(chunk_data) = self.chunks.get(&key) {
            return chunk_data.clone();
        }

        // Andernfalls: Chunk neu generieren
        let chunk_data = self.generate_raw_chunk(chunk_x, chunk_y);
        self.chunks.insert(key, chunk_data.clone());

        chunk_data
    }

    /// Die eigentliche, rechenintensive Generierung (intern ausgelagert)
    fn generate_raw_chunk(&self, chunk_x: i32, chunk_y: i32) -> PackedByteArray {
        let mut chunk_data = PackedByteArray::new();
        chunk_data.resize(CHUNK_SIZE * CHUNK_SIZE);
        let scale = 0.05;

        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                let global_x = (chunk_x * CHUNK_SIZE as i32 + x as i32) as f64;
                let global_y = (chunk_y * CHUNK_SIZE as i32 + y as i32) as f64;
                let noise_val = self.noise_generator.get([global_x * scale, global_y * scale]);
                let tile_type = Self::determine_biome(noise_val);
                let index = (y * CHUNK_SIZE + x) as usize;
                chunk_data[index] = tile_type as u8;
            }
        }
        chunk_data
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
            // Startposition in der Mitte der Welt
            position: Vector2::new(16.0, 16.0),
            speed: 150.0, // Bewegungsgeschwindigkeit in Pixeln pro Sekunde
        }
    }
}

#[godot_api]
impl PlayerSimulation {
    /// Verarbeitet den rohen Input des Clients und berechnet den neuen deterministischen Zustand.
    /// Gibt die neue, vom Server autorisierte Position zurück.
    #[func]
    pub fn process_tick(&mut self, input_dir: Vector2, delta_time: f32) -> Vector2 {
        let mut direction = input_dir;

        // Normalisierung verhindert den Vektor-Fehler, bei dem diagonales Laufen schneller ist
        if direction.length_squared() > 1.0 {
            direction = direction.normalized();
        }

        self.position += direction * self.speed * delta_time;

        self.position
    }

    /// Ermöglicht es dem Client, die aktuelle Server-Position abzufragen (z.B. für Initialisierung).
    #[func]
    pub fn get_server_position(&self) -> Vector2 {
        self.position
    }
}