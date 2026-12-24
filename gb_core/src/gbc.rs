use crate::cpu::CPU;
use crate::ppu::PPU;

pub struct GBC {
    cpu: CPU,
    ppu: PPU,
}

impl GBC {
    pub fn new() -> Self {
        Self {
            cpu: CPU::new(),
            ppu: PPU::new(),
        }
    }

    pub fn next_frame(&mut self) {
        println!("Next Frame func call");
        // Pegar Instrução
        self.cpu.instruction_set();
        
        // Executar Instrução
    }
}