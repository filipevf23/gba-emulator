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

const   OAM_START:      usize = 0xFE00;
const   OAM_END:        usize = 0xFE9F;


static  GAMEBOY_DMG_COLORS: &'static[u32] = &[0x0F380F, 0x306230, 0x8BAC0F, 0x9BBC0F];
static  CAMEBOY_PKT_COLORS: &'static[u32] = &[0x181818, 0x4A5138, 0x8C926B, 0xC5CAA4];

pub struct PPU {

        tiles:          Vec<[ u8; TILE_SIZE ]>,
        sprites_8x8:    Vec< Sprite_8x8 >,
        sprites_8x16:   Vec< Sprite_8x16 >,


        // Registers

        lcdc:           u8,         // [LCD & PPU enable, tile-map area, win-enable, bg&win_tiles, bg_tile_map, obj_size, obj_enable, bg&win_enab_priority]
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

    }

    
}