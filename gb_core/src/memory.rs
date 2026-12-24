use std::sync::{OnceLock, RwLock};

const WRAM: usize = 8000;
const HRAM: usize = 127;
const VRAM: usize = 8000;
const ROM:  usize = 8000000;

// memory map
const OAM_START: usize = 0xFE00;    // Sprites
const OAM_SIZE: usize = 160;
const IO_START: usize = 0xFF00;     // IO (0xFFFF is also used, 128 contiguos + 1)
const IO_SIZE: usize = 128;
const ADDITIONAL_WRAM: usize = 0xFF80;
const ADDITIONAL_WRAM_SIZE: usize = 127;



/*
    VRAM in GBC consists of two banks of 8 kB of memory,
    with register VBK acting as a switcher. 
*/


pub struct Memory {

    wram:       [u8; WRAM],             // Work RAM

    hram:       [u8; HRAM],             // High RAM

    vram:       [u8; VRAM],             // Video RAM

     rom:       [u8;  ROM],             // Game Pak

}

impl Memory {
    pub fn new() -> Self {
        Self {
            wram: [0u8; WRAM],
            hram: [0u8; HRAM],
            vram: [0u8; VRAM],
             rom: [0u8;  ROM],
        }
    }

    fn load_rom(&mut self, data: String) {
        /* Generate all instructions by getting how many  */
        println!("{data} Game Pak inserted.");
    }

    fn data_bus(byte: u8) {
        println!("What to do with {byte}?");
    }

    fn address_bus(addr: u16) {
        println!("What to do with {addr}?");
    }

    fn read(&self, addr: usize) -> u8 {
        self.wram[addr]
    }

    fn write(&mut self, addr: usize, byte: u8) {
        self.wram[addr] = byte;
    }

    fn next_instruction(&self, addr: usize) -> u8 {
        self.rom[addr]
    }

    fn read_vram(&self, addr: usize) -> u8 {
        self.vram[addr]
    }

    fn write_vram(&mut self, addr: usize, byte: u8) {
        self.vram[addr] = byte;
    }
    
}

static MEMORY: OnceLock<RwLock<Memory>> = OnceLock::new();


// function to access instance of Memory (Singleton)
fn instance() -> &'static RwLock<Memory> {
    MEMORY.get_or_init(|| RwLock::new(Memory::new()))
}



// These functions will be called by the CPU ---
pub fn read(addr: usize) -> u8 {
    let guard = instance().read().unwrap();
    guard.read(addr)
}

pub fn write(addr: usize, byte: u8) {
    let mut guard = instance().write().unwrap();
    guard.write(addr, byte);
}

pub fn get_next_instruction_byte(addr: usize) -> u8 {
    let guard = instance().read().unwrap();
    guard.next_instruction(addr)
}
//---


// These function will be called by the GPU ---
pub fn read_ppu(addr: usize) -> u8 {
    let guard = instance().read().unwrap();
    guard.read_vram(addr)
}

pub fn write_ppu(addr: usize, byte: u8) {
    let mut guard = instance().write().unwrap();
    guard.write_vram(addr, byte);
}
//---