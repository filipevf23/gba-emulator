const WRAM: usize = 32768;
const HRAM: usize = 127;

// memory map
const OAM_START: usize = 0xFE00;    // Sprites
const OAM_SIZE: usize = 160;
const IO_START: usize = 0xFF00;     // IO (0xFFFF is also used, 128 contiguos + 1)
const IO_SIZE: usize = 128;
const ADDITIONAL_WRAM: usize = 0xFF80;
const ADDITIONAL_WRAM_SIZE: usize = 127;

pub struct Memory {
    wram: [u8; WRAM],
    hram: [u8; HRAM],
}

impl Memory {
    pub fn New() -> Self {
        Self {
            wram: [0u8; WRAM],
            hram: [0u8; HRAM],
        }
    }

    pub fn add(value:u8, addr:u16) {
        
    }
}