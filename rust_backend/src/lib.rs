use godot::prelude::*;
use godot::classes::{INode2D, Node2D};

struct SandboxExtension;

#[gdextension]
unsafe impl ExtensionLibrary for SandboxExtension {}

#[derive(GodotClass)]
#[class(base=Node2D)]
pub struct WorldGenerator {
    base: Base<Node2D>,
}

#[godot_api]
impl INode2D for WorldGenerator {
    fn init(base: Base<Node2D>) -> Self {
        Self {
            base
        }
    }

    fn ready(&mut self) {
        godot_print!("System online: WorldGenerator initialized via Rust GDExtension.");
    }
}