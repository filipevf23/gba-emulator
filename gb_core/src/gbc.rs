use crate::memory::Memory;
use crate::cpu::CPU;

pub struct GBC {
    rom: Vec::<u8>,
    memory: Memory,
    cpu: CPU,
}

impl GBC {
    pub fn new() -> Self {
        Self {
            rom: Vec::<u8>::new(),
            memory: Memory::new(),
            cpu: CPU::new(),
        }
    }

    pub fn load_rom(&mut self, data: Vec::<u8>) {
        self.rom = data;
        println!("Saved {} bytes", self.rom.len());
    }

    pub fn next_frame(&mut self) {
        println!("Next Frame func call");
        // Pegar Instrução
        // Executar Instrução
    }
}