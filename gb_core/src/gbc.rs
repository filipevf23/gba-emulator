use crate::cpu::CPU;
use crate::gpu::GPU;

pub struct GBC {
    cpu: CPU,
    gpu: GPU,
}

impl GBC {
    pub fn new() -> Self {
        Self {
            cpu: CPU::new(),
            gpu: GPU::new(),
        }
    }

    pub fn next_frame(&mut self) {
        println!("Next Frame func call");
        // Pegar Instrução
        self.cpu.instruction_set();
        
        // Executar Instrução
    }
}