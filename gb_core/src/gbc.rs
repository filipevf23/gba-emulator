use crate::cpu::CPU;

pub struct GBC {
    cpu: CPU,
}

impl GBC {
    pub fn new() -> Self {
        Self {
            cpu: CPU::new(),
        }
    }

    pub fn next_frame(&mut self) {
        println!("Next Frame func call");
        // Pegar Instrução
        self.cpu.instruction_set();
        
        // Executar Instrução
    }
}