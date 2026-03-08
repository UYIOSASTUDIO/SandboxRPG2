use godot::prelude::*;
use godot::classes::{INode2D, Node2D};
use noise::{NoiseFn, OpenSimplex};

struct SandboxExtension;

#[gdextension]
unsafe impl ExtensionLibrary for SandboxExtension {}

// Feste Chunk-Größe definiert die Kantenlänge eines Quadrats
pub const CHUNK_SIZE: usize = 32;

// Repräsentation der Biome/Tiles als reine numerische Werte (Speichereffizienz)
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
}

#[godot_api]
impl INode2D for WorldGenerator {
    fn init(base: Base<Node2D>) -> Self {
        let default_seed = 1337;
        Self {
            base,
            noise_generator: OpenSimplex::new(default_seed),
            seed: default_seed,
        }
    }

    fn ready(&mut self) {
        godot_print!("WorldGenerator System bereit. OpenSimplex Noise initialisiert.");
    }
}

#[godot_api]
impl WorldGenerator {
    /// Erlaubt es, den Seed der Welt aus Godot heraus neu zu setzen
    #[func]
    pub fn set_seed(&mut self, new_seed: u32) {
        self.seed = new_seed;
        self.noise_generator = OpenSimplex::new(self.seed);
    }

    /// Generiert die Daten für einen spezifischen Chunk.
    /// Gibt ein rohes PackedByteArray zurück, das Godot ohne Serialisierungs-Overhead lesen kann.
    #[func]
    pub fn generate_chunk_data(&self, chunk_x: i32, chunk_y: i32) -> PackedByteArray {
        let mut chunk_data = PackedByteArray::new();
        // Vorab-Allokation des Speichers verhindert Re-Allokationen zur Laufzeit
        chunk_data.resize(CHUNK_SIZE * CHUNK_SIZE);

        let scale = 0.05; // Skalierungsfaktor für die Noise-Frequenz

        for y in 0..CHUNK_SIZE {
            for x in 0..CHUNK_SIZE {
                // Konvertierung in den globalen Koordinatenraum
                let global_x = (chunk_x * CHUNK_SIZE as i32 + x as i32) as f64;
                let global_y = (chunk_y * CHUNK_SIZE as i32 + y as i32) as f64;

                // Generierung des Noise-Wertes (Rückgabe liegt im Bereich -1.0 bis 1.0)
                let noise_val = self.noise_generator.get([global_x * scale, global_y * scale]);

                let tile_type = Self::determine_biome(noise_val);

                // 2D-Koordinaten auf 1D-Index mappen
                let index = (y * CHUNK_SIZE + x) as usize;
                chunk_data[index] = tile_type as u8;
            }
        }

        chunk_data
    }

    /// Weist dem Noise-Wert ein spezifisches Biom zu.
    /// Inline-Direktive erzwingt, dass der Compiler diese Funktion in der Schleife auflöst.
    #[inline(always)]
    fn determine_biome(noise_val: f64) -> TileType {
        if noise_val < -0.25 {
            TileType::Water
        } else if noise_val < -0.10 {
            TileType::Sand
        } else if noise_val < 0.35 {
            TileType::Grass
        } else if noise_val < 0.60 {
            TileType::Forest
        } else if noise_val < 0.80 {
            TileType::Mountain
        } else {
            TileType::Snow
        }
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