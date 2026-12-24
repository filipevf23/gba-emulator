
const   S8_SIZE:    usize = 64;
const   S16_SIZE:   usize = 128;



pub struct Sprite_8x8{

        tile:           [u8; S8_SIZE],       // Color information
        pos_x:          u8,
        pos_y:          u8,

}

impl Sprite_8x8 {

    pub fn new() -> Self {
        Self {
            tile:   [0u8; S8_SIZE],
            pos_x:  0,
            pos_y:  0
        }
    }


}


/**
 *      Sprites 8x16 are stored at 0x8000-0x8FFF.
 *      In 8×16 mode, LCDC bit 2 = 1.
 *      the top 8×8 tile is “NN & $FE”, 
 *      and the bottom 8×8 tile is “NN | $01”.
 */
pub struct Sprite_8x16{

        tile:           [u8; S16_SIZE],      // Color information
        pos_x:          u8,
        pos_y:          u8,

}

impl Sprite_8x16 {
    pub fn new() -> Self {
        Self {
            tile:   [0u8; S16_SIZE],
            pos_x:  0,
            pos_y:  0
        }
    }
}