

const B: usize = 0;
const C: usize = 1;
const D: usize = 2;
const E: usize = 3;
const H: usize = 4;
const L: usize = 5;

/*
 *  PROBLEMA!! Sempre que aparece r8 nas funções é pra representar um registro! e não um valor.
 *  Ir atrás de implementar isso!
 */

pub struct CPU {
    i: u16,             // address bus
    acc: u8,            // accumulator  A
    zero_flag: bool,     
    n_flag: bool,       // subtraction-flag
    half_carry: bool,   
    carry: bool,            
    pc: u16,            // program counter
    sp: u16,            // stack pointer
    v: [u8; 6],         // general purpose registers   [B, C, D, E, H, L]
    prefix: bool,       // prefix opcode
    ime: bool,          // interrupt master enabled flag
    ime_el_delay: bool, // activates ime after the next instruction
}

impl CPU {
    pub fn new() -> Self {
        Self {
            i: 0u16,
            acc: 0u8, 
            zero_flag: false,
            n_flag: false,
            half_carry: false,
            carry: false, 
            pc: 0u16,
            sp: 0u16,
            v: [0u8; 6],
            prefix: false,
            ime: true,
            ime_el_delay: false,
        }
    }

    /* Matches instruction to function */
    pub fn instruction_set(&mut self, instruction: u8) {
        if self.prefix {
            self.bit_inst(instruction);
            self.prefix = false;
        } 
        else if (instruction < 0o100 && matches!(instruction % 8, 2|6))
            || (instruction >= 0o100 && instruction < 0o200 && instruction != 0o167)
            || matches!(instruction, 0o340|0o342|0o352|0o360|0o362|0o372) {
            self.load_8bit(instruction);
        }
        else if (instruction < 0o100 && matches!(instruction % 8, 4|5))
            || matches!(instruction, 0o47|0o57|0o67|0o77)
            || (instruction >= 0o200 && instruction < 0o300)
            || (instruction >= 0o300 && instruction % 8 == 6) {
            self.alu_8bit(instruction);
        } 
        else if matches!(instruction, 0o0|0o20|0o166|0o313|0o363|0o373) {
            self.misc_control(instruction);
        } 
        else if matches!(instruction, 0o01|0o10|0o21|0o41|0o61
                                        |0o301|0o305|0o321|0o325|0o341
                                        |0o345|0o361|0o365|0o370|0o371) {
            self.load_16bit(instruction);
        } 
        else if matches!(instruction, 0o11|0o33|0o55|0o77|0o350)
            || (instruction < 0o100 && instruction % 8 == 3) {
            self.alu_16bit(instruction);
        } 
        else if (matches!(instruction, 0o30|0o40|0o50|0o60|0o70|0o303|0o311|0o315|0o331|0o351))
            || (instruction >= 0o300 && instruction < 0o340 && matches!(instruction % 8, 0|2|4|7))
            || (instruction >= 0o300 && instruction % 8 == 7) {
            self.jump_calls(instruction);
        }

    }

    // ===========================================
    // DIFFERENT TYPES OF OPCODES
    // ===========================================

    pub fn misc_control(&mut self, instruction: u8, &mut mem:Memory) {
        match instruction {
            0u8 => println!("NOP instruction [NEEDS IMPLEMENTING]"),
            0o20u8 => println!("STOP instruction - CPU low power mode [NEEDS IMPLEMENTING]"),
            0o166u8 => println!("HALT instruction - Depends on pending interrupts! [NEEDS IMPLEMENTING]"),
            0o313u8 => self.prefix = true,
            0o363u8 => self.ime = false,
            0o373u8 => self.ime_el_delay = true,
            _ => println!("Misc/Control Opcode {} not recognised", instruction),
        }
        
    }

    pub fn jump_calls(&mut self, instruction: u8, &mut mem:Memory) {

    }
    pub fn load_8bit(&mut self, instruction: u8, &mut mem:Memory) {

    }
    pub fn load_16bit(&mut self, instruction: u8, &mut mem:Memory) {

    }
    pub fn alu_8bit(&mut self, instruction: u8, &mut mem:Memory) {

    }
    pub fn alu_16bit(&mut self, instruction: u8, &mut mem:Memory) {

    }
    pub fn bit_inst(&mut self, instruction: u8, &mut mem:Memory) {

    }

    // ===========================================
    // SPECIFIC OPCODE FUNCTIONS
    // ===========================================

    /* Misc & Control */

    fn di(&mut self) {
        self.ime = false;
        self.ime_el_delay = false;
    }

    fn ei(&mut self) {
        self.ime_el_delay = true;
    }

    fn halt(&mut self) {
        println!("line 291, function halt: Must be implemented!");
    }

    /* Jump & Calls */

    fn jp_n16(&mut self, n16: u16) {
        self.pc = n16;
    }

    fn jp_cc_n16(&mut self,cc: bool, n16: u16) {
        if cc {
            self.pc = n16;
        }
    }

    fn jp_hl(&mut self) {
        self.pc = ((self.v[H] as u16 << 8) + self.v[L]) as u16;
    }

    fn jr_n16(&mut self, n16: u16) {
        if (n16 % 0x100) == 0 {
            self.pc += (n16 % 0x100) as u16;
        } else {
            self.pc -= (n16 % 0x100) as u16;
        }
    }

    fn jr_cc_n16(&mut self,cc: bool, n16: u16) {
        if cc {
            if (n16 % 0x100) == 0 {
                self.pc += (n16 % 0x100) as u16;
            } else {
                self.pc -= (n16 % 0x100) as u16;
            }
        }
    }

    /* ALU - 8 bit */

    fn adc_a_r8(&mut self, r8: u8) {
        let x:u16 = r8 + self.acc + (if self.carry {1} else {0});
        self.carry = false;
        if x > 0xFF {self.carry = true;}
        if x > 0xF {self.half_carry = true;}
        if x == 0 {self.zero_flag = true;}
        self.n = false;
        self.acc = (x % 0x100) as u8;
    }

    fn adc_a_hl(&mut self, &mut mem:Memory) {
        let x:u16 = self.acc + mem.wram[(self.v[H] << 8 + self.v[L]) as usize] + (if self.carry {1} else {0});
        self.carry = false;
        if x > 0xFF {self.carry = true;}
        if x > 0xF {self.half_carry = true;}
        if x == 0 {self.zero_flag = true;}
        self.n = false;
        self.acc = (x % 0x100) as u8;
    }

    fn adc_a_n8(&mut self, n8: u8) {
        let x:u16 = self.acc + n8 + (if self.carry {1} else {0});
        self.carry = false;
        if x > 0xFF {self.carry = true;}
        if x > 0xF {self.half_carry = true;}
        if x == 0 {self.zero_flag = true;}
        self.n = false;
        self.acc = (x % 0x100) as u8;
    }

    fn add_a_r8(&mut self, r8: u8) {
        let x:u16 = self.acc + r8;
        self.carry = false;
        if x > 0xFF {self.carry = true;}
        if x > 0xF {self.half_carry = true;}
        if x == 0 {self.zero_flag = true;}
        self.n = false;
        self.acc = (x % 0x100) as u8;
    }

    fn add_a_hl(&mut self, &mut mem:Memory) {
        let x:u16 = self.acc + mem.wram[(self.v[H] << 8 + self.v[L]) as usize];
        self.carry = false;
        if x > 0xFF {self.carry = true;}
        if x > 0xF {self.half_carry = true;}
        if x == 0 {self.zero_flag = true;}
        self.n = false;
        self.acc = (x % 0x100) as u8;
    }

    fn add_a_n8(&mut self, n8: u8) {
        let x:u16 = self.acc + n8;
        self.carry = false;
        if x > 0xFF {self.carry = true;}
        if x > 0xF {self.half_carry = true;}
        if x == 0 {self.zero_flag = true;}
        self.n = false;
        self.acc = (x % 0x100) as u8;
    }

    fn add_sp_e8(&mut self, e8: i8) {
        let x:u16 = self.sp + e8;
        self.zero_flag = false;
        self.n_flag = false;
        if x > 0xF {self.half_carry = true;}
        if x > 0xFF {self.carry = true;}
        self.sp = (x % 0x100) as u8;
    }

    fn and_a_r8(&mut self, r8: u8) {
        self.acc = self.acc & r8;
        self.zero_flag = false;
        self.n_flag = false;
        self.half_carry = true;
        self.carry = false;
    }

    fn and_a_n8(&mut self, n8: u8) {
        self.acc = self.acc & n8;
        self.zero_flag = false;
        self.n_flag = false;
        self.half_carry = true;
        self.carry = false;
    }

    fn dec_r8(&mut self, r: usize) {
        self.half_carry = (self.v[r] % 0x10) < 1;
        self.v[r] -= 1u8;
        self.zero_flag = self.v[r] == 0u8;
        self.n_flag = true;
    }

    fn inc_r8(&mut self, r: usize) {
        self.zero_flag = (self.v[r] + 1) == 0u8;
        self.n_flag = false;
        self.half_carry = (self.v[r] % 0x10) == 0xF;
        self.v[r] += 1u8;
    }

    /* ALU - 16 bit */

    fn add_hl_r16(&mut self, r16: u8) {
        let x:u32 = r16 + (self.v[H] << 8) + self.v[L];
        self.n_flag = false;
        if x > 0xFFF {self.half_carry = true;}
        if x > 0xFFFF {self.carry = true;}
        self.v[H] = ((x / 0x100) % 0x100) as u8;
        self.v[L] = (x % 0x100) as u8;
    }

    fn add_hl_sp(&mut self) {
        let x:u32 = self.sp + (self.v[H] << 8) + self.v[L];
        self.n_flag = false;
        if x > 0xFFF {self.half_carry = true;}
        if x > 0xFFFF {self.carry = true;}
        self.v[H] = ((x / 0x100) % 0x100) as u8;
        self.v[L] = (x % 0x100) as u8;
    }

    fn and_a_hl(&mut self, &mut mem:Memory) {
        self.acc = self.acc & mem.wram[(self.v[H] << 8 + self.v[L]) as usize];
        self.zero_flag = false;
        self.n_flag = false;
        self.half_carry = true;
        self.carry = false;
    }
    // There are missing instructions between these two
    fn dec_hl(&mut self, &mut mem:Memory) {
        self.half_carry = (mem.wram[(self.v[H] << 8 + self.v[L]) as usize] % 0x10) < 1;
        self.wram[(self.v[H] << 8 + self.v[L]) as usize] -= 1u8;
        self.zero_flag = self.wram[(self.v[H] << 8 + self.v[L]) as usize] == 0u8;
        self.n_flag = true;
    }

    fn dec_r16(&mut self, r: usize) {
        self.v[r] -= 1u16;
    }

    fn dec_sp(&mut self) {
        self.sp -= 1u16;
    }

    fn inc_hl(&mut self, &mut mem:Memory) {
        self.half_carry = (mem.wram[(self.v[H] << 8 + self.v[L]) as usize] % 0x10) == 0xF;
        mem.wram[(self.v[H] << 8 + self.v[L]) as usize] += 1u8;
        self.zero_flag = mem.wram[(self.v[H] << 8 + self.v[L]) as usize] == 0u8;
        self.n_flag = false;
    }

    fn inc_r16(&mut self, r:usize) {
        if self.v[r+1] == 0xFFu8 {
            self.v[r+1] = 0u8;
            if self.v[r] == 0xFFu8 {
                self.v[r] = 0u8;
            } else {
                self.v[r] += 1;
            }
        } else {
            self.v[r+1] += 1;
        }
    }

    fn inc_sp(&mut self) {
        if self.sp == 0xFFFF {
            self.sp = 0u16;
        } else {
            self.sp += 1u16;
        }
    }

    /* Load - 8 bit */

    fn ld_r8_r8(&mut self, r_save: usize, r_copy: usize) {
        if r_save == r_copy {
            println!("Warning! : Load R8,R8 => Stored register into itself.");
        }
        self.v[r_save] = self.v[r_copy];
    }

    fn ld_r8_n8(&mut self, r: usize, n8: u8) {
        self.v[r] = n8;
    }

    fn ld_hl_n8(&mut self, n8: u8, &mut mem:Memory) {
        mem.wram[((self.v[H] << 8) + self.v[L]) as usize] = n8;
    }

    fn ld_r8_hl(&mut self, r: usize, &mut mem:Memory) {
        self.v[r] = mem.wram[((self.v[H] << 8) + self.v[L]) as usize];
    }

    fn ld_a_hld(&mut self, &mut mem:Memory) {
        self.acc = mem.wram[((self.v[H] as u16) << 8 + self.v[L])  as usize];
        if self.v[L] == 0u8 {
            if self.v[H] == 0u8 {
                self.v[H] = 0xFF;
            } else {
                self.v[H] -= 1u8;
            }
            self.v[L] = 0xFF;
        } else {
            self.v[L] -= 1u8;
        }
    }

    fn ld_a_hli(&mut self, &mut mem:Memory) {
        self.acc = mem.wram[((self.v[H] as u16) << 8 + self.v[L])  as usize];
        if self.v[L] == 0xFF {
            if self.v[H] == 0xFF {
                self.v[H] = 0u8;
            } else {
                self.v[H] += 1u8;
            }
            self.v[L] = 0u8;
        } else {
            self.v[L] += 1u8;
        }
    }

    /* Load - 16 bit */

    fn ld_r16_n16(&mut self, r: usize, n16: u16) {
        self.v[r] = (n16 / 0x100) as u8;
        self.v[r+1] = (n16 % 0x100) as u8;
    }

    fn ld_r16_a(&mut self, r: usize, &mut mem:Memory) {
        mem.wram[((self.v[r] << 8) + self.v[r+1]) as usize] = self.acc;
    }

    fn ld_n16_a(&mut self, n16: u16, &mut mem:Memory) {
        mem.wram[n16 as usize] = self.acc;
    }

    fn ldh_n16_a(&mut self, n16: u16, &mut mem:Memory) {
        mem.wram[(0xFF00 + (n16 % 0x100)) as usize] = self.acc;
    }

    fn ldh_c_a(&mut self, &mut mem:Memory) {
        mem.wram[(0xFF00 + self.v[C]) as usize] = self.acc;
    }

    fn ld_a_r16(&mut self, r: usize, &mut mem:Memory) {
        self.acc = mem.wram[((self.v[r] << 8)as u16 + self.v[r+1]) as usize];
    }

    fn ld_a_n16(&mut self, n16: u16, &mut mem:Memory) {
        self.acc = mem.wram[n16 as usize];
    }

    fn ldh_a_n16(&mut self, n16: u16, &mut mem:Memory) {
        self.acc = mem.wram[(0xFF00 + (n16 % 0x100)) as usize];
    }

    fn ldh_a_c(&mut self, &mut mem:Memory) {
        self.acc = mem.wram[(0xFF00 + self.v[C]) as usize];
    }

    fn ld_hli_a(&mut self, &mut mem:Memory) {
        mem.wram[((self.v[H] as u16) << 8 + self.v[L])  as usize] = self.acc;
        if self.v[L] == 0xFF {
            if self.v[H] == 0xFF {
                self.v[H] = 0u8;
            } else {
                self.v[H] += 1u8;
            }
            self.v[L] = 0u8;
        } else {
            self.v[L] += 1u8;
        }
    }

    fn ld_hld_a(&mut self, &mut mem:Memory) {
        mem.wram[((self.v[H] as u16) << 8 + self.v[L])  as usize] = self.acc;
        if self.v[L] == 0u8 {
            if self.v[H] == 0u8 {
                self.v[H] = 0xFF;
            } else {
                self.v[H] -= 1u8;
            }
            self.v[L] = 0xFF;
        } else {
            self.v[L] -= 1u8;
        }
    }

    fn ld_sp_n16(&mut self, n16: u16) {
        self.sp = n16;
    }

    fn ld_n16_sp(&mut self, n16: u16, &mut mem:Memory) {
        let little:u8 = self.sp & 0xFF;
        let big:u8 = (self.sp >> 8) & 0xFF;
        mem.wram[n16 as usize] = little;
        mem.wram[(n16 + 1u16) as usize] = big;
    }

    fn ld_hl_sp_e8(&mut self, e8:u8, &mut mem:Memory) {
        let offset:i8 = e8 as i8;
        let result:u16 = self.sp.wrapping_add_signed(offset as i16);
        self.half_carry = (self.sp & 0x0F) + (e8 & 0x0F) > 0x0F
        self.carry = (self.sp & 0x00FF) + e8 > 0x00FF; 
    }

    fn ld_sp_hl(&mut self) {
        self.sp = ((self.v[H] as u16) << 8) | (self.v[L] as u16);
    }

    fn nop(&mut self) {
    }

    fn or_a_r8(&mut self, r8: u8) {
        self.acc = r8 | acc;
        self.zero_flag = self.acc == 0u8;
    }

    fn or_a_hl(&mut self, &mut mem: Memory) {
        let addr: u16 = ((self.v[H] as u16) << 8) | (self.v[L] as u16);
        self.acc = mem.wram[addr as usize] | acc;
        self.zero_flag = self.acc == 0u8;
    }

    fn or_a_n8(&mut self, n8: u8) {
        self.acc = n8 | acc;
        self.zero_flag = self.acc == 0u8;
    }

    fn pop_af(&mut self) {

    }

    fn pop_r16(&mut self, r16: u16) {

    }

    fn push_af(&mut self) {

    }

    fn push_r16(&mut self, r16: u16) {
        
    }

    fn res_u3_r8(&mut self, r8: u8) {

    }

    fn res_u3_hl(&mut self) {
        
    }
}