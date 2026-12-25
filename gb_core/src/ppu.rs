// PICTURE PROCESSING UNIT

use crate::{ppu::sprites::{Sprite_8x8, Sprite_8x16}, memory::{read_ppu, write_ppu}};

pub mod sprites;

/* 
    -> Tile: 8x8 pixels 
        . occupies 16 bytes of VRAM

    -> Objects: 8x8 or 8x16
        . 4 bytes stored in OAM for each
        . Byte 0: pos_y
        . Byte 1: pos_x
        . Byte 2: tile_index
        . Byte 3: attributes / flags => [Priority, Y flip, X flip, DMG palette, Bank, CGB palette]

    GB:
    -> Palette: Array of 4 colors that the game boy uses
        . from 0 to 3
        . Background (0..3)
        . Object (0 = transparent, 1..3)
    GBC:
    -> Colors represented by 16 bits: [R-5, G-5, B-5, ignored-1]
    -> New Memory Area called Palette Memory:
        . 8 colors for Background & Window
        . 8 colors for Sprites
    -> CPU has extra DMA to transfer data from Game Pak or WRAM to VRAM.
*/ 

const   GB_WIDTH:       f32   = 160.0;
const   GB_HEIGHT:      f32   = 144.0;
const   SCALE:          f32   = 3.0;
const   GB_FPS:         f64   = 59.7275; 
const   TILE_SIZE:      usize = 16;
const   OBJECT_MAX:     usize = 40;


 /* OAM Address Information */
const   OAM_START:      usize = 0xFE00;
const   OAM_END:        usize = 0xFE9F;

/* Color Vectors for each GameBoy */
static  GAMEBOY_DMG_COLORS: &'static[u32] = &[0x0F380F, 0x306230, 0x8BAC0F, 0x9BBC0F];
static  GAMEBOY_PKT_COLORS: &'static[u32] = &[0x181818, 0x4A5138, 0x8C926B, 0xC5CAA4];
// *) GameBoyColor has 2^15 colors, so vectors aren't used

/* LCDC Flags */
const ENABLE_BACKGROUND_AND_WINDOW_PRIORITY: u8 = 0;
const ENABLE_OBJECT: u8 = 1;
const OBJECT_SIZE: u8 = 2;
const BACKGROUND_TILE_MAP: u8 = 3;
const ENABLE_WINDOW: u8 = 4;
const TILES_BACKGROUND_AND_WINDOW: u8 = 5;
const TILE_MAP_AREA: u8 = 6;
const ENABLE_LCD_AND_PPU: u8 =  7;


pub struct PPU {

        // Maybe these members are useless. Check this.
        tiles:          Vec<[ u8; TILE_SIZE ]>,
        sprites_8x8:    Vec< Sprite_8x8 >,
        sprites_8x16:   Vec< Sprite_8x16 >,


        // Registers
        lcdc:           u8,
}

impl PPU {
    pub fn new() -> Self {
        Self {
            tiles:          Vec::new(),
            sprites_8x8:    Vec::new(),
            sprites_8x16:   Vec::new(),
            lcdc:           0u8,
        }
    }

    pub fn draw_frame(&self) {
        // For loop is wrong here.
        // Order of drawing is by memory address
        // So we do read_sprite8x8(), then read_sprite8x16(),
        // since 8x8 objects are stored first in VRAM.
    }

    

    /* This DMA has priority over other memory accesses.
       Be very careful when to use this, as it can lead to 
       screen tearing (since VRAM access will be blocked.) */
    pub fn general_purpose_DMA() {
        println!("Do something here.");
    }

    /* Transfer occurs during H-Blank periods. This avoids
       screen tearing, but can only transfer batches of 16 bytes. */
    pub fn h_blank_DMA() {
        println!("Do something here.");
    }


    /**************************
     *    HELPER FUNCTIONS    *
     **************************/

    fn get_lcdc_flag(&self, flag: u8) -> u8 {
        (self.lcdc >> flag) & 0x01
    }

    fn set_lcdc_flag(&mut self, flag: u8) {
        self.lcdc |= 1u8 << flag;
    }
    
}