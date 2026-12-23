use crate::memory::{read, write, get_next_instruction_byte};

const FLAG_Z:    u8 = 1 << 7;   // Zero flag
const FLAG_N:    u8 = 1 << 6;   // N flag
const FLAG_H:    u8 = 1 << 5;   // Half-Carry flag
const FLAG_C:    u8 = 1 << 4;   // Carry flag
const FLAG_MASK: u8 = 0xF0;

#[derive(PartialEq)]
enum R8 {
    B = 0, 
    C = 1, 
    D = 2, 
    E = 3, 
    H = 4, 
    L = 5, 
    HLMEM = 6, 
    A = 7
}

impl TryFrom<u8> for R8 {
    type Error = u8;
    fn try_from(bits: u8) -> Result<Self, Self::Error> {
        match bits & 0b111 {
            0b000 => Ok(Self::B),
            0b001 => Ok(Self::C),
            0b010 => Ok(Self::D),
            0b011 => Ok(Self::E),
            0b100 => Ok(Self::H),
            0b101 => Ok(Self::L),
            0b110 => Ok(Self::HLMEM),
            0b111 => Ok(Self::A),
            other => Err(other),
        }
    }
}

enum R16 {
    BC = 0, 
    DE = 1, 
    HL = 2,
    SP = 3,
}

impl TryFrom<u8> for R16 {
    type Error = u8;
    fn try_from(bits: u8) -> Result<Self, Self::Error> {
        match bits & 0b11 {
            0b00 => Ok(R16::BC),
            0b01 => Ok(R16::DE),
            0b10 => Ok(R16::HL),
            0b11 => Ok(R16::SP),
            other=> Err(other),
        }
    }
}

/* R16Stack is used for POP r16 and PUSH r16 instructions */
enum R16Stk {
    BC = 0, 
    DE = 1, 
    HL = 2,
    AF = 3
}

impl TryFrom<u8> for R16Stk {
    type Error = u8;
    fn try_from(bits: u8) -> Result<Self, Self::Error> {
        match bits & 0b11 {
            0b00 => Ok(R16Stk::BC),
            0b01 => Ok(R16Stk::DE),
            0b10 => Ok(R16Stk::HL),
            0b11 => Ok(R16Stk::AF),
            other=> Err(other),
        }
    }
}


pub struct CPU {
    i: u16,             // address bus
    acc: u8,            // accumulator  A
    f:u8,               // flag register: [Z, N, H, C, 0, 0, 0, 0]         
    pc: u16,            // program counter
    sp: u16,            // stack pointer
    b: u8,
    c: u8,
    d: u8,
    e: u8,
    l: u8,
    h: u8,
    ime: bool,          // interrupt master enabled flag
    ime_el_delay: bool, // activates ime after the next instruction
}

impl CPU {
    pub fn new() -> Self {
        Self {
            i: 0u16,
            acc: 0u8, 
            f: 0u8, 
            pc: 0u16,
            sp: 0u16,
            b: 0u8,
            c: 0u8,
            d: 0u8,
            e: 0u8,
            l: 0u8,
            h: 0u8,
            ime: true,
            ime_el_delay: false,
        }
    }

    /* Matches instruction to function */
    pub fn instruction_set(&mut self) {
        let instruction: u8 = get_next_instruction_byte(self.pc as usize);
        self.pc_inc();

        if instruction == 0xCB {
            let byte = get_next_instruction_byte(self.pc as usize);
            self.pc_inc();
            self.bit_inst(byte);
            return;
        } 

        if (instruction < 0o100 && matches!(instruction % 8, 2|6))
            || (instruction >= 0o100 && instruction < 0o200 && instruction != 0o167)
            || matches!(instruction, 0o340|0o342|0o352|0o360|0o362|0o372) {
            self.load_8bit(instruction);
            return;
        }

        if (instruction < 0o100 && matches!(instruction % 8, 4|5))
            || matches!(instruction, 0o47|0o57|0o67|0o77)
            || (instruction >= 0o200 && instruction < 0o300)
            || (instruction >= 0o300 && instruction % 8 == 6) {
            self.alu_8bit(instruction);
            return;
        } 

        if matches!(instruction, 0o0|0o20|0o166|0o313|0o363|0o373) {
            self.misc_control(instruction);
            return;
        } 

        if matches!(instruction, 0o01|0o10|0o21|0o41|0o61
                                        |0o301|0o305|0o321|0o325|0o341
                                        |0o345|0o361|0o365|0o370|0o371) {
            self.load_16bit(instruction);
            return;
        } 

        if matches!(instruction, 0o11|0o33|0o55|0o77|0o350)
            || (instruction < 0o100 && instruction % 8 == 3) {
            self.alu_16bit(instruction);
            return;
        } 

        if (matches!(instruction, 0o30|0o40|0o50|0o60|0o70|0o303|0o311|0o315|0o331|0o351))
            || (instruction >= 0o300 && instruction < 0o340 && matches!(instruction % 8, 0|2|4|7))
            || (instruction >= 0o300 && instruction % 8 == 7) {
            self.jump_calls(instruction);
            return;
        }
    }

    /**********************************************
     *                                            *
     *         DIFFERENT TYPES OF OPCODES         *
     *                                            *
     **********************************************/


    pub fn misc_control(&mut self, instruction: u8) {
        match instruction {
            0u8 => self.nop(),
            0o20u8 => {
                let byte_ignored = get_next_instruction_byte(self.pc as usize);
                self.pc_inc();
                self.stop(byte_ignored);
            }
            0o166u8 => self.halt(),
            0o363u8 => self.di(),
            0o373u8 => self.ei(),
            _ => println!("Misc/Control Opcode {} not recognised", instruction),
        } 
    }

    pub fn jump_calls(&mut self, instruction: u8) {
        match instruction {
            // JR
            0x18 => self.jr_n16(),

            // JR cc
            0x20 => {
                let nz: bool = self.get_flag(FLAG_Z) == 0;
                self.jr_cc_n16(nz);
            }
            0x30 => {
                let nc: bool = self.get_flag(FLAG_C) == 0;
                self.jr_cc_n16(nc);
            }
            0x28 => {
                let z: bool = self.get_flag(FLAG_Z) == 1;
                self.jr_cc_n16(z);
            }
            0x38 => {
                let c: bool = self.get_flag(FLAG_C) == 1;
                self.jr_cc_n16(c);
            }

            // RET
            0xC9 => self.ret(),

            // RETI
            0xD9 => self.reti(),

            // RET cc
            0xC0 => {
                let nz: bool = self.get_flag(FLAG_Z) == 0;
                self.ret_cc(nz); 
            }
            0xD0 => {
                let nc: bool = self.get_flag(FLAG_C) == 0;
                self.ret_cc(nc); 
            }
            0xC8 => {
                let z: bool = self.get_flag(FLAG_Z) == 1;
                self.ret_cc(z); 
            }
            0xD8 => {
                let c: bool = self.get_flag(FLAG_C) == 1;
                self.ret_cc(c); 
            }

            // JP
            0xC3 => {
                let addr: u16 = self.get_two_bytes();
                self.jp_n16(addr);
            }

            // JP HL
            0xE9 => self.jp_hl(),

            // JP cc
            0xC2 => {
                let nz: bool = self.get_flag(FLAG_Z) == 0;
                let addr: u16 = self.get_two_bytes();
                self.jp_cc_n16(nz, addr);
            }
            0xD2 => {
                let nc: bool = self.get_flag(FLAG_C) == 0;
                let addr: u16 = self.get_two_bytes();
                self.jp_cc_n16(nc, addr);
            }
            0xCA => {
                let z: bool = self.get_flag(FLAG_Z) == 1;
                let addr: u16 = self.get_two_bytes();
                self.jp_cc_n16(z, addr);
            }
            0xDA => {
                let c: bool = self.get_flag(FLAG_C) == 1;
                let addr: u16 = self.get_two_bytes();
                self.jp_cc_n16(c, addr);
            }

            // CALL
            0xCD => {
                let addr: u16 = self.get_two_bytes();
                self.call_n16(addr);
            }

            // CALL cc
            0xC4 => {
                let nz: bool = self.get_flag(FLAG_Z) == 0;
                let addr: u16 = self.get_two_bytes();
                self.call_cc_n16(nz, addr);
            }
            0xD4 => {
                let nc: bool = self.get_flag(FLAG_C) == 0;
                let addr: u16 = self.get_two_bytes();
                self.call_cc_n16(nc, addr);
            }
            0xCC => {
                let z: bool = self.get_flag(FLAG_Z) == 1;
                let addr: u16 = self.get_two_bytes();
                self.call_cc_n16(z, addr);
            }
            0xDC => {
                let c: bool = self.get_flag(FLAG_C) == 1;
                let addr: u16 = self.get_two_bytes();
                self.call_cc_n16(c, addr);
            }

            // RST
            0xC7 => self.rst(0),
            0xD7 => self.rst(0x10),
            0xE7 => self.rst(0x20),
            0xF7 => self.rst(0x30),
            0xCF => self.rst(0x08),
            0xDF => self.rst(0x18),
            0xEF => self.rst(0x28),
            0xFF => self.rst(0x38),
            _ => {}
        }
    }
    
    pub fn load_8bit(&mut self, instruction: u8) {
        match instruction {
            // LD R16 A
            0x02 => self.ld_r16_a(0),
            0x12 => self.ld_r16_a(1),

            // LD HLI
            0x22 => self.ld_hli_a(),
            
            // LD HLD
            0x32 => self.ld_hld_a(),

            // LD R8 N8
            0x06 => {
                let n8 = self.get_one_byte();
                self.ld_r8_n8(0, n8);
            }
            0x0E => {
                let n8 = self.get_one_byte();
                self.ld_r8_n8(1, n8);
            }
            0x16 => {
                let n8 = self.get_one_byte();
                self.ld_r8_n8(2, n8);
            }
            0x1E => {
                let n8 = self.get_one_byte();
                self.ld_r8_n8(3, n8);
            }
            0x26 => {
                let n8 = self.get_one_byte();
                self.ld_r8_n8(4, n8);
            }
            0x2E => {
                let n8 = self.get_one_byte();
                self.ld_r8_n8(5, n8);
            }
            0x36 => {
                let n8 = self.get_one_byte();
                self.ld_hl_n8(n8);
            }
            0x3E => {
                let n8 = self.get_one_byte();
                self.ld_r8_n8(7, n8);
            }

            // LD A r16
            0x0A => self.ld_a_r16(0),
            0x1A => self.ld_a_r16(1),

            // LD A HLI
            0x2A => self.ld_a_hli(),

            // LD A HLD
            0x3A => self.ld_a_hld(),

            // LD R8 R8, LD HL R8, LD R8 HL
            0x40..=0x6F => {
                let reg: u8 = ((instruction & 0xF0) - 4u8) * 2 + (((instruction & 0x0F) > 0x07) as u32) as u8;
                let r8 = (instruction & 0x0F) % 8;
                match reg {
                    0..=5 => {
                        if r8 == 6 {
                            self.ld_r8_hl(reg);
                        } else {
                            self.ld_r8_r8(reg, r8);
                        }
                    }
                    6 => {
                        if r8 == 6 {
                            panic!("This opcode points to HALT, and not a load-8-bit instructon.");
                        } else {
                            self.ld_hl_r8(r8);
                        }
                    }
                    7 => {
                        if r8 == 6 {
                            self.ld_r8_hl(reg);
                        } else {
                            self.ld_r8_r8(reg, r8);
                        }
                    }
                    _ => {}
                }
            }   

            // LDH [a8] A
            0xE0 => {
                let a8 = self.get_one_byte();
                self.ldh_a8_a(a8);
            }

            // LDH A [a8]
            0xF0 => {
                let a8 = self.get_one_byte();
                self.ldh_a_a8(a8);
            }

            // LDH [C] A, LDH A [C]
            0xE2 => self.ldh_c_a(),
            0xF2 => self.ldh_a_c(),

            // LD [a16] A
            0xEA => {
                let n16 = self.get_two_bytes();
                self.ld_n16_a(n16);
            }

            // LD A [a16]
            0xFA => {
                let n16 = self.get_two_bytes();
                self.ld_a_n16(n16);
            }

            _ => {}
        }
    }
    
    pub fn load_16bit(&mut self, instruction: u8) {
        match instruction {
            // LD r16 n16
            0x02 => {
                let n16 = self.get_two_bytes();
                self.ld_r16_n16(0, n16);
            }
            0x12 => {
                let n16 = self.get_two_bytes();
                self.ld_r16_n16(1, n16);
            }
            0x22 => {
                let n16 = self.get_two_bytes();
                self.ld_r16_n16(2, n16);
            }
            0x32 => {
                let n16 = self.get_two_bytes();
                self.ld_r16_n16(3, n16);
            }

            // LD [a16] SP
            0x08 => {
                let a16 = self.get_two_bytes();
                self.ld_a16_sp(a16);
            }
            
            // POP
            0xC1 => self.pop_r16(0),
            0xD1 => self.pop_r16(1),
            0xE1 => self.pop_r16(2),
            0xF1 => self.pop_af(),

            // PUSH
            0xC5 => self.push_r16(0),
            0xD5 => self.push_r16(1),
            0xE5 => self.push_r16(2),
            0xF5 => self.push_af(),

            // LD HL, SP + e8
            0xF8 => {
                let e8 = self.get_one_byte();
                self.ld_hl_sp_e8(e8 as i8);
            }

            // LD SP HL
            0xF9 => self.ld_sp_hl(),

            _ => {}
        }
    }

    pub fn alu_8bit(&mut self, instruction: u8) {
        match instruction {
            // INC r8, DEC r8
            0x04 => self.inc_r8(0),
            0x05 => self.dec_r8(0),
            0x0C => self.inc_r8(1),
            0x0D => self.dec_r8(1),
            0x14 => self.inc_r8(2),
            0x15 => self.dec_r8(2),
            0x1C => self.inc_r8(3),
            0x1D => self.dec_r8(3),
            0x24 => self.inc_r8(4),
            0x25 => self.dec_r8(4),
            0x2C => self.inc_r8(5),
            0x2D => self.dec_r8(5),
            0x34 => self.inc_hl(),
            0x35 => self.dec_hl(),
            0x3C => self.inc_r8(7),
            0x3D => self.dec_r8(7),

            // DAA, SCF, CPL, CCF
            0x27 => self.daa(),
            0x37 => self.scf(),
            0x2F => self.cpl(),
            0x3F => self.ccf(),

            // ADD A r8
            0x80..=0x87 => {
                if instruction == 0x86 {
                    self.add_a_hl();
                    return;
                }
                self.add_a_r8(instruction & 0x0F);
            }

            // ADC A r8
            0x88..=0x8F => {
                if instruction == 0x8E {
                    self.adc_a_hl();
                    return;
                }
                self.adc_a_r8(instruction & 0x0F);
            }

            // SUB A r8
            0x90..=0x97 => {
                if instruction == 0x86 {
                    self.sub_a_hl();
                    return;
                }
                self.sub_a_r8(instruction & 0x0F);
            }

            // SBC A r8
            0x98..=0x9F => {
                if instruction == 0x8E {
                    self.sbc_a_hl();
                    return;
                }
                self.sbc_a_r8(instruction & 0x0F);
            }

            // AND A r8
            0xA0..=0xA7 => {
                if instruction == 0x86 {
                    self.and_a_hl();
                    return;
                }
                self.and_a_r8(instruction & 0x0F);
            }

            // XOR A r8
            0xA8..=0xAF => {
                if instruction == 0x8E {
                    self.xor_a_hl();
                    return;
                }
                self.xor_a_r8(instruction & 0x0F);
            }

            // OR A r8
            0xB0..=0xB7 => {
                if instruction == 0x86 {
                    self.or_a_hl();
                    return;
                }
                self.or_a_r8(instruction & 0x0F);
            }

            // CP A r8
            0xB8..=0xBF => {
                if instruction == 0x8E {
                    self.cp_a_hl();
                    return;
                }
                self.cp_a_r8(instruction & 0x0F);
            }

            // ADD A n8
            0xC6 => {
                let n8 = self.get_one_byte();
                self.add_a_n8(n8);
            }

            // ADC A n8
            0xCE => {
                let n8 = self.get_one_byte();
                self.adc_a_n8(n8);
            }

            // SUB A n8
            0xD6 => {
                let n8 = self.get_one_byte();
                self.sub_a_n8(n8);
            }

            // SBC A n8
            0xDE => {
                let n8 = self.get_one_byte();
                self.sbc_a_n8(n8);
            }

            // AND A n8
            0xE6 => {
                let n8 = self.get_one_byte();
                self.and_a_n8(n8);
            }

            // XOR A n8
            0xEE => {
                let n8 = self.get_one_byte();
                self.xor_a_n8(n8);
            }

            // OR A n8
            0xF6 => {
                let n8 = self.get_one_byte();
                self.or_a_n8(n8);
            }

            // CP A n8
            0xFE => {
                let n8 = self.get_one_byte();
                self.cp_a_n8(n8);
            }

            _ => {}
        }
    }

    pub fn alu_16bit(&mut self, instruction: u8) {
        match instruction {
            // INC r16
            0x03 => self.inc_r16(0),
            0x13 => self.inc_r16(1),
            0x23 => self.inc_r16(2),
            0x33 => self.inc_r16(3),

            // ADD HL r16
            0x09 => self.add_hl_r16(0),
            0x19 => self.add_hl_r16(1),
            0x29 => self.add_hl_r16(2),
            0x39 => self.add_hl_sp(),

            // DEC r16
            0x0B => self.dec_r16(0),
            0x1B => self.dec_r16(1),
            0x2B => self.dec_r16(2),
            0x3B => self.dec_r16(3),

            // ADD 
            0xE8 => {
                let e8 = self.get_one_byte();
                self.add_sp_e8(e8 as i8);
            }

            _ => {}
        }
    }

    pub fn bit_inst(&mut self, instruction: u8) {
        match instruction {
            // RL 
            0x00..=0x05 => self.rlc_r8(instruction & 0x0F),
            0x06 => self.rlc_hl(),
            0x07 => self.rlca(),

            // RRC
            0x08..=0x0D => self.rrc_r8(instruction & 0x0F - 0x08),
            0x0E => self.rrc_hl(),
            0x0F => self.rrca(),

            // RL
            0x10..=0x15 => self.rl_r8(instruction & 0x0F),
            0x16 => self.rl_hl(),
            0x17 => self.rla(),

            // RR
            0x18..=0x1D => self.rr_r8(instruction & 0x0F - 0x08),
            0x1E => self.rr_hl(),
            0x1F => self.rra(),

            // SLA
            0x20..=0x25 => self.sla_r8(instruction & 0x0F),
            0x26 => self.sla_hl(),
            0x27 => self.sla_r8(7),

            // SRA
            0x28..=0x2D => self.sra_r8(instruction & 0x0F - 0x08),
            0x2E => self.sra_hl(),
            0x2F => self.sra_r8(7),

            // SWAP
            0x30..=0x35 => self.swap_r8(instruction & 0x0F),
            0x36 => self.swap_hl(),
            0x37 => self.swap_r8(7),

            // SRL
            0x38..=0x3D => self.srl_r8(instruction & 0x0F - 0x08),
            0x3E => self.srl_hl(),
            0x3F => self.srl_r8(7),

            // BIT
            0x40..=0x7F => {
                let bit: u8 = ((instruction & 0xF0) - 4u8) * 2 + (((instruction & 0x0F) > 0x07) as u32) as u8;
                match instruction & 0x0F {
                    0x06 => self.bit_u3_hl(bit),
                    0x0E => self.bit_u3_hl(bit),
                    r8   => self.bit_u3_r8(bit, r8),
                }
            }

            // RES
            0x80..=0xBF => {
                let bit: u8 = ((instruction & 0xF0) - 4u8) * 2 + (((instruction & 0x0F) > 0x07) as u32) as u8;
                match instruction & 0x0F {
                    0x06 => self.res_u3_hl(bit),
                    0x0E => self.res_u3_hl(bit),
                    r8   => self.res_u3_r8(bit, r8),
                }
            }

            // SET
            0xC0..=0xFF => {
                let bit: u8 = ((instruction & 0xF0) - 4u8) * 2 + (((instruction & 0x0F) > 0x07) as u32) as u8;
                match instruction & 0x0F {
                    0x06 => self.set_u3_hl(bit),
                    0x0E => self.set_u3_hl(bit),
                    r8   => self.set_u3_r8(bit, r8),
                }
            }
        }
        println!("Do something with {instruction}");
    }


    /**********************************************
     *                                            *
     *         SPECIFIC OPCODE FUNCTIONS          *
     *                                            *
     **********************************************/


    /*******************
     * Misc & Controls *
     *******************/

    fn di(&mut self) {
        self.ime = false;
        self.ime_el_delay = false;
    }

    fn ei(&mut self) {
        self.ime_el_delay = true;
    }

    /* Study this Instruction */
    fn halt(&mut self) {
        println!("function HALT: Must be implemented!");
    }

    fn nop(&mut self) {
    }

    /* Study this Instruction */
    fn stop(&mut self, byte: u8) {
        println!("function STOP ignores {byte}: Must be implemented!");
    }


    /**************
     * Jump Calls *
     **************/

    fn call_n16(&mut self, n16: u16) {
        let return_addr: u16 = self.pc;
        /* add to stack */
        self.sp = self.sp.wrapping_sub(1);
        write(self.sp as usize, CPU::get_high(return_addr));
        self.sp = self.sp.wrapping_sub(1);
        write(self.sp as usize, CPU::get_low(return_addr));

        self.pc = n16;
    }

    fn call_cc_n16(&mut self, cc: bool, n16: u16) {
        if cc {
            let return_addr: u16 = self.pc;
            /* add to stack */
            self.sp = self.sp.wrapping_sub(1);
            write(self.sp as usize, CPU::get_high(return_addr));
            self.sp = self.sp.wrapping_sub(1);
            write(self.sp as usize, CPU::get_low(return_addr));

            self.pc = n16;
        }
    }

    fn jp_n16(&mut self, n16: u16) {
        self.pc = n16;
    }

    fn jp_cc_n16(&mut self, cc: bool, n16: u16) {
        if cc {
            self.pc = n16;
        }
    }

    fn jp_hl(&mut self) {
        self.pc = self.get_hl();
    }
    
    fn jr_n16(&mut self) {
        let e8: i8 = read(self.pc as usize) as i8;
        self.pc    = self.pc.wrapping_add(1);
        self.pc    = self.pc.wrapping_add(e8 as i16 as u16);
    }

    fn jr_cc_n16(&mut self, cc: bool) {
        if cc {
            let e8: i8 = read(self.pc as usize) as i8;
            self.pc    = self.pc.wrapping_add(1);
            self.pc    = self.pc.wrapping_add(e8 as i16 as u16);
        }
    }

    fn ret(&mut self) {
        let low_byte: u8 = read(self.sp as usize);
        self.sp = self.sp.wrapping_add(1);
        let high_byte: u8 = read(self.sp as usize);
        self.sp = self.sp.wrapping_add(1);
        self.pc = ((high_byte as u16) << 8) | (low_byte as u16);
    }

    fn ret_cc(&mut self, cc: bool) {
        if cc {
            let low_byte: u8 = read(self.sp as usize);
            self.sp = self.sp.wrapping_add(1);
            let high_byte: u8 = read(self.sp as usize);
            self.sp = self.sp.wrapping_add(1);
            self.pc = ((high_byte as u16) << 8) | (low_byte as u16);
        }
    }

    fn reti(&mut self) {
        /* EI */
        self.ime_el_delay = true;
        /* RET */
        let low_byte: u8  = read(self.sp as usize);
        self.sp = self.sp.wrapping_add(1);
        let high_byte: u8  = read(self.sp as usize);
        self.sp = self.sp.wrapping_add(1);
        self.pc = ((high_byte as u16) << 8) | (low_byte as u16);
    }

    /**
     *  This is a shorter and faster equivalent to CALL for suitable values of vec.
     *  Its possible values: (0x00, 0x08, 0x10, 0x18, 0x20, 0x28, 0x30, and 0x38).
     *  (- from: rgbds.gbdev.io)
     */
    fn rst(&mut self, vec: u8) {
        let return_addr: u16 = self.pc;
        /* add to stack */
        self.sp = self.sp.wrapping_sub(1);
        write(self.sp as usize, CPU::get_high(return_addr));
        self.sp = self.sp.wrapping_sub(1);
        write(self.sp as usize, CPU::get_low(return_addr));

        self.pc = vec as u16;
    }

    /***************
     * ALU - 8 bit *
     ***************/

    fn adc_a_r8(&mut self, r8: u8) {
        let r: u8            = self.get_r8(r8);
        let carry: u8        = self.get_flag(FLAG_C);
        let (aux, overflow1) = self.acc.overflowing_add(carry);
        let (sum, overflow2) = r.overflowing_add(aux);

        self.set_flags_on_cond(FLAG_H, (r & 0x0F) + (self.acc & 0x0F) + carry > 0x0F);
        self.set_flags_on_cond(FLAG_C, overflow1 || overflow2);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = sum;
    }

    fn adc_a_hl(&mut self) {
        let hlm: u8           = read(self.get_hl() as usize);
        let carry: u8        = self.get_flag(FLAG_C);
        let (aux, overflow1) = self.acc.overflowing_add(carry);
        let (sum, overflow2) = hlm.overflowing_add(aux);
        
        self.set_flags_on_cond(FLAG_H, (hlm & 0x0F) + (self.acc & 0x0F) + carry > 0x0F);
        self.set_flags_on_cond(FLAG_C, overflow1 || overflow2);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = sum;
    }

    fn adc_a_n8(&mut self, n8: u8) {
        let carry: u8        = self.get_flag(FLAG_C);
        let (aux, overflow1) = self.acc.overflowing_add(carry);
        let (sum, overflow2) = n8.overflowing_add(aux);

        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) + (n8 & 0x0F) + carry > 0x0F);
        self.set_flags_on_cond(FLAG_C, overflow1 || overflow2);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = sum;
    }

    fn add_a_r8(&mut self, r8: u8) {
        let r: u8    = self.get_r8(r8);
        let sum: u16 = r as u16 + self.acc as u16;

        self.set_flags_on_cond(FLAG_H, CPU::overflow_bit3_u8(r, self.acc));
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = (sum & 0xFF) as u8;
    }

    fn add_a_hl(&mut self) {
        let hlm: u8 = read(self.get_hl() as usize);
        let sum:u16 = self.acc as u16 + hlm as u16;
        
        self.set_flags_on_cond(FLAG_H, CPU::overflow_bit3_u8(hlm, self.acc));
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = (sum & 0xFF) as u8;
    }

    fn add_a_n8(&mut self, n8: u8) {
        let sum:u16 = n8 as u16 + self.acc as u16;

        self.set_flags_on_cond(FLAG_H, CPU::overflow_bit3_u8(n8, self.acc));
        self.set_flags_on_cond(FLAG_C, sum > 0xFF);
        self.set_flags_on_cond(FLAG_Z, sum == 0);
        self.clear_flags(FLAG_N);
        self.acc = (sum & 0xFF) as u8;
    }

    fn cp_a_r8(&mut self, r8: u8) {
        let r: u8      = self.get_r8(r8);
        let result: u8 = self.acc.wrapping_sub(r);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (r & 0x0F));
        self.set_flags_on_cond(FLAG_C, r > self.acc);
        self.set_flags(FLAG_N);
    }

    fn cp_a_hl(&mut self) {
        let hlm: u8    = read(self.get_hl() as usize);
        let result: u8 = self.acc.wrapping_sub(hlm);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (hlm & 0x0F));
        self.set_flags_on_cond(FLAG_C, hlm > self.acc);
        self.set_flags(FLAG_N);
    }

    fn cp_a_n8(&mut self, n8: u8) {
        let result: u8 = self.acc.wrapping_sub(n8);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (n8 & 0x0F));
        self.set_flags_on_cond(FLAG_C, n8 > self.acc);
        self.set_flags(FLAG_N);
    }

    fn sbc_a_r8(&mut self, r8: u8) {
        let aux: u8    = self.get_r8(r8).wrapping_add(self.get_flag(FLAG_C));
        let result: u8 = self.acc.wrapping_sub(aux);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (aux & 0x0F));
        self.set_flags_on_cond(FLAG_C, aux > self.acc);
        self.set_flags(FLAG_N);
        self.acc = result;
    }

    fn sbc_a_hl(&mut self) {
        let aux: u8    = read(self.get_hl() as usize).wrapping_add(self.get_flag(FLAG_C));
        let result: u8 = self.acc.wrapping_sub(aux);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (aux & 0x0F));
        self.set_flags_on_cond(FLAG_C, aux > self.acc);
        self.set_flags(FLAG_N);
        self.acc = result;
    }

    fn sbc_a_n8(&mut self, n8: u8) {
        let aux: u8    = n8.wrapping_add(self.get_flag(FLAG_C));
        let result: u8 = self.acc.wrapping_sub(aux);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (aux & 0x0F));
        self.set_flags_on_cond(FLAG_C, aux > self.acc);
        self.set_flags(FLAG_N);
        self.acc = result;
    }

    fn sub_a_r8(&mut self, r8: u8) {
        let r: u8      = self.get_r8(r8);
        let result: u8 = self.acc.wrapping_sub(r);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (r & 0x0F));
        self.set_flags_on_cond(FLAG_C, r > self.acc);
        self.set_flags(FLAG_N);
        self.acc = result;
    }

    fn sub_a_hl(&mut self) {
        let hlm: u8    = read(self.get_hl() as usize);
        let result: u8 = self.acc.wrapping_sub(hlm);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (hlm & 0x0F));
        self.set_flags_on_cond(FLAG_C, hlm > self.acc);
        self.set_flags(FLAG_N);
        self.acc = result;
    }

    fn sub_a_n8(&mut self, n8: u8) {
        let result: u8 = self.acc.wrapping_sub(n8);
        self.set_flags_on_cond(FLAG_Z, result == 0);
        self.set_flags_on_cond(FLAG_H, (self.acc & 0x0F) < (n8 & 0x0F));
        self.set_flags_on_cond(FLAG_C, n8 > self.acc);
        self.set_flags(FLAG_N);
        self.acc = result;
    }

    fn and_a_r8(&mut self, r8: u8) {
        self.acc = self.acc & self.get_r8(r8);
        self.set_flags(FLAG_H);
        self.set_flags_on_cond(FLAG_Z, self.acc == 0);
        self.clear_flags(FLAG_N | FLAG_C);
    }

    fn and_a_n8(&mut self, n8: u8) {
        self.acc = self.acc & n8;
        self.set_flags(FLAG_H);
        self.set_flags_on_cond(FLAG_Z, self.acc == 0);
        self.clear_flags(FLAG_N | FLAG_C);
    }

    fn and_a_hl(&mut self) {
        self.acc &= read(self.get_hl() as usize);
        self.set_flags(FLAG_H);
        self.set_flags_on_cond(FLAG_Z, self.acc == 0);
        self.clear_flags(FLAG_N | FLAG_C);
    }

    fn dec_r8(&mut self, r8: u8) {
        let mut  r: u8 = self.get_r8(r8);
        self.set_r8(r8, r.wrapping_sub(1u8));
        r = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_H, r & 0x0F == 0);
        self.set_flags_on_cond(FLAG_Z, r == 0);
        self.set_flags(FLAG_N);
    }

    fn dec_hl(&mut self) {
        let addr: usize = self.get_hl() as usize;
        let hlm: u8 = read(addr as usize);
        write(addr as usize, hlm.wrapping_sub(1u8));
        self.set_flags_on_cond(FLAG_H, hlm & 0x0F == 0);
        self.set_flags_on_cond(FLAG_Z, read(addr as usize) == 0);
        self.set_flags(FLAG_N);
    }

    fn inc_r8(&mut self, r8: u8) {
        let mut r: u8 = self.get_r8(r8);
        self.set_r8(r8, r.wrapping_add(1u8));
        self.set_flags_on_cond(FLAG_H, r & 0x0F == 0x0F);
        r = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z, r == 0);
        self.clear_flags(FLAG_N);
    }

    fn inc_hl(&mut self) {
        let addr: usize = self.get_hl() as usize;
        let hlm: u8     = read(addr);
        write(self.get_hl() as usize, hlm.wrapping_add(1u8));
        self.set_flags_on_cond(FLAG_H, CPU::overflow_bit3_u8(hlm, 1u8));
        self.set_flags_on_cond(FLAG_Z, read(addr) == 0);
        self.clear_flags(FLAG_N);
    }
    
    fn cpl(&mut self) {
        self.acc = !self.acc;
        self.set_flags(FLAG_N | FLAG_H);
    }

    fn or_a_r8(&mut self, r8: u8) {
        self.acc |= self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z, self.acc == 0u8);
        self.clear_flags(FLAG_H | FLAG_C | FLAG_N);
    }

    fn or_a_hl(&mut self) {
        self.acc |= read(self.get_hl() as usize);
        self.set_flags_on_cond(FLAG_Z, self.acc == 0u8);
        self.clear_flags(FLAG_H | FLAG_C | FLAG_N);
    }

    fn or_a_n8(&mut self, n8: u8) {
        self.acc |= n8;
        self.set_flags_on_cond(FLAG_Z, self.acc == 0u8);
        self.clear_flags(FLAG_H | FLAG_C | FLAG_N);
    }

    fn xor_a_r8(&mut self, r8: u8) {
        self.acc ^= self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z, self.acc == 0u8);
        self.clear_flags(FLAG_H | FLAG_C | FLAG_N);
    }

    fn xor_a_hl(&mut self) {
        self.acc ^= read(self.get_hl() as usize);
        self.set_flags_on_cond(FLAG_Z, self.acc == 0u8);
        self.clear_flags(FLAG_H | FLAG_C | FLAG_N);
    }

    fn xor_a_n8(&mut self, n8: u8) {
        self.acc ^= n8;
        self.set_flags_on_cond(FLAG_Z, self.acc == 0u8);
        self.clear_flags(FLAG_H | FLAG_C | FLAG_N);
    }

    fn bit_u3_r8(&mut self, u3: u8, r8: u8) {
        let r: u8 = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z, r & (1u8 << u3) == 0);
        self.set_flags(FLAG_H);
        self.clear_flags(FLAG_N);
    }

    fn bit_u3_hl(&mut self, u3: u8) {
        let hlm: u8 = read(self.get_hl() as usize);
        self.set_flags_on_cond(FLAG_Z, hlm & (1u8 << u3) == 0);
        self.set_flags(FLAG_H);
        self.clear_flags(FLAG_N);
    }

    fn res_u3_r8(&mut self, bit: u8, r8: u8) {
        let value: u8 = self.get_r8(r8) & !(1u8 << bit);
        self.set_r8(r8, value);
    }

    fn res_u3_hl(&mut self, bit: u8) {
        let value: u8 = read(self.get_hl() as usize) & !(1u8 << bit);
        write(self.get_hl() as usize, value);
    }

    fn set_u3_r8(&mut self, u3: u8, r8: u8) {
        let r = self.get_r8(r8);
        self.set_r8(r8, r | (1u8 << u3));
    }

    fn set_u3_hl(&mut self, u3: u8) {
        let addr: usize = self.get_hl() as usize;
        write(addr, read(addr) | (1u8 << u3));
    }

    fn ccf(&mut self) {
        self.f ^= FLAG_C;
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn scf(&mut self) {
        self.f |= FLAG_C;
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rl_r8(&mut self, r8: u8) {
        let mut r: u8 = self.get_r8(r8);
        let fc = self.get_flag(FLAG_C);
        self.set_r8(r8, ((r & 0x7F) << 1) + fc);
        self.set_flags_on_cond(FLAG_C , r & 0x80 != 0);
        r = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z , r == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rl_hl(&mut self) {
        let addr: usize = self.get_hl() as usize;
        let hlm: u8     = read(addr);
        write( addr, ((hlm & 0x7F) << 1) + self.get_flag(FLAG_C) );
        self.set_flags_on_cond(FLAG_C , hlm & 0x80 != 0);
        self.set_flags_on_cond(FLAG_Z , read(addr) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rla(&mut self) {
        let fc: u8 = self.get_flag(FLAG_C);
        self.set_flags_on_cond(FLAG_C , self.acc & 0x80 != 0);
        self.acc = ((self.acc & 0x7F) << 1) + fc;
        self.clear_flags(FLAG_N | FLAG_H | FLAG_Z);
    }

    fn rlc_r8(&mut self, r8: u8) {
        let mut r: u8 = self.get_r8(r8);
        let bit7: u8 = (r & 0x80) >> 7;
        self.set_flags_on_cond(FLAG_C , bit7 != 0);
        self.set_r8(r8, ((r & 0x7F) << 1) + (bit7 as u8));
        r = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z , r == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rlc_hl(&mut self) {
        let addr: usize = self.get_hl() as usize;
        let hlm: u8     = read(addr);
        let bit7: u8    = (hlm & 0x80) >> 7;
        write(addr as usize, ((hlm & 0x7F) << 1) + (bit7 as u8));
        self.set_flags_on_cond(FLAG_C , bit7 != 0);
        self.set_flags_on_cond(FLAG_Z , read(addr) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rlca(&mut self) {
        let bit7: u8 = (self.acc & 0x80) >> 7;
        self.acc = ((self.acc & 0x7F) << 1) + (bit7 as u8);
        self.set_flags_on_cond(FLAG_C , bit7 != 0);
        self.clear_flags(FLAG_N | FLAG_H | FLAG_Z);
    }

    fn rr_r8(&mut self, r8: u8) {
        let mut r: u8 = self.get_r8(r8);
        let fc = self.get_flag(FLAG_C);
        self.set_r8(r8, ((r & 0xFE) >> 1) + (fc << 7));
        self.set_flags_on_cond(FLAG_C , r & 0x01 != 0);
        r = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z , r == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rr_hl(&mut self) {
        let addr: usize = self.get_hl() as usize;
        let hlm: u8     = read(addr);
        write(addr, ((hlm & 0xFE) >> 1) + (self.get_flag(FLAG_C) << 7));
        self.set_flags_on_cond(FLAG_C , hlm & 0x01 != 0);
        self.set_flags_on_cond(FLAG_Z , read(addr) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rra(&mut self) {
        let fc: u8 = self.get_flag(FLAG_C);
        self.set_flags_on_cond(FLAG_C , self.acc & 0x01 != 0);
        self.acc = ((self.acc & 0xFE) >> 1) + (fc << 7);
        self.clear_flags(FLAG_N | FLAG_H | FLAG_Z);
    }

    fn rrc_r8(&mut self, r8: u8) {
        let mut r: u8 = self.get_r8(r8);
        let bit0: u8 = (r & 0x01) << 7;
        self.set_flags_on_cond(FLAG_C , bit0 != 0);
        self.set_r8(r8, ((r & 0xFE) >> 1) + (bit0 as u8));
        r = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z , r == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rrc_hl(&mut self) {
        let addr: usize = self.get_hl() as usize;
        let hlm: u8     = read(addr);
        let bit0: u8    = (hlm & 0x01) << 7;
        write(addr, ((hlm & 0xFE) >> 1) + (bit0 as u8));
        self.set_flags_on_cond(FLAG_C , bit0 != 0);
        self.set_flags_on_cond(FLAG_Z , read(addr) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn rrca(&mut self) {
        let bit0: u8 = (self.acc & 0x01) << 7;
        self.acc     = ((self.acc & 0xFE) >> 1) + (bit0 as u8);
        self.set_flags_on_cond(FLAG_C , bit0 != 0);
        self.clear_flags(FLAG_N | FLAG_H | FLAG_Z);
    }

    fn sla_r8(&mut self, r8: u8) {
        let mut r: u8 = self.get_r8(r8);
        self.set_r8(r8, (r & 0x7F) << 1);
        self.set_flags_on_cond(FLAG_C , r & 0x80 != 0);
        r = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z , r == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn sla_hl(&mut self) {
        let addr: usize = self.get_hl() as usize;
        let hlm: u8 = read(self.get_hl() as usize);
        write(addr, (hlm & 0x7F) << 1);
        self.set_flags_on_cond(FLAG_C , hlm & 0x80 != 0);
        self.set_flags_on_cond(FLAG_Z , read(addr) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn sra_r8(&mut self, r8: u8) {
        let mut r: u8 = self.get_r8(r8);
        self.set_r8(r8, ((r & 0xFE) >> 1) | (r & 0x80));
        self.set_flags_on_cond(FLAG_C , r & 0x01 != 0);
        r = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z , r == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn sra_hl(&mut self) {
        let addr: usize = self.get_hl() as usize;
        let hlm: u8     = read(addr);
        write(addr, ((hlm & 0xFE) >> 1) | (hlm & 0x80));
        self.set_flags_on_cond(FLAG_C , hlm & 0x01 != 0);
        self.set_flags_on_cond(FLAG_Z , read(addr) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn srl_r8(&mut self, r8: u8) {
        let mut r: u8 = self.get_r8(r8);
        self.set_r8(r8, (r & 0xFE) >> 1);
        self.set_flags_on_cond(FLAG_C , r & 0x01 != 0);
        r = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z , r == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn srl_hl(&mut self) {
        let addr: usize = self.get_hl() as usize;
        let hlm: u8     = read(addr);
        write(addr, (hlm & 0xFE) >> 1);
        self.set_flags_on_cond(FLAG_C , hlm & 0x01 != 0);
        self.set_flags_on_cond(FLAG_Z , read(addr) == 0);
        self.clear_flags(FLAG_N | FLAG_H);
    }

    fn swap_r8(&mut self, r8: u8) {
        let r: u8 = self.get_r8(r8);
        self.set_flags_on_cond(FLAG_Z, r == 0);
        self.set_r8(r8, ((r & 0x0F) << 4) | ((r & 0xF0) >> 4));
        self.clear_flags(FLAG_N | FLAG_H | FLAG_C);
    }

    fn swap_hl(&mut self) {
        let addr: usize = self.get_hl() as usize;
        let hlm: u8 = read(addr);
        self.set_flags_on_cond(FLAG_Z, hlm == 0);
        write(addr, ((hlm & 0x0F) << 4) | ((hlm & 0xF0) >> 4));
        self.clear_flags(FLAG_N | FLAG_H | FLAG_C);
    }

    fn daa(&mut self) {
        let n = self.get_flag(FLAG_N);
        let mut adjust = 0;
        if n == 1 {
            if self.get_flag(FLAG_H) == 1 {
                adjust += 0x6;
            }
            if self.get_flag(FLAG_C) == 1 {
                adjust += 0x60;
            }
            self.acc = self.acc.wrapping_sub(adjust);
        } else {
            if self.get_flag(FLAG_H) == 1 || (self.acc & 0x0F > 0x09) {
                adjust += 0x6;
            }
            if self.get_flag(FLAG_C) == 1 || (self.acc > 0x99) {
                adjust += 0x60;
                self.set_flags(FLAG_C);
            }
            self.acc = self.acc.wrapping_add(adjust);
        }
        self.set_flags_on_cond(FLAG_Z, self.acc == 0);
        self.clear_flags(FLAG_H);
    }

    /****************
     * ALU - 16 bit *
     ****************/

    fn add_hl_r16(&mut self, r16: u8) {
        let hl: u16 = self.get_hl();
        let r: u16  = self.get_r16(r16);
        let sum: u32 = hl as u32 + r as u32;

        self.clear_flags(FLAG_N);
        self.set_flags_on_cond(FLAG_H, CPU::overflow_bit11_u16(hl, r));
        self.set_flags_on_cond(FLAG_C, sum > 0xFFFF);
        self.set_hl((sum & 0xFFFF) as u16);
    }

    fn add_hl_sp(&mut self) {
        let hl: u16 = self.get_hl();
        let sum: u32 = self.sp as u32 + hl as u32;
        self.clear_flags(FLAG_N);
        self.set_flags_on_cond(FLAG_H, CPU::overflow_bit11_u16(hl, self.sp));
        self.set_flags_on_cond(FLAG_C, sum > 0xFFFF);
        self.set_hl((sum & 0xFFFF) as u16);
    }

    fn add_sp_e8(&mut self, e8: i8) {
        let aux: i16 = self.sp.wrapping_add(e8 as u8 as u16) as i16;
        let sum: u16 = aux.cast_unsigned();

        self.set_flags_on_cond(FLAG_H, CPU::overflow_bit3_u8(e8.cast_unsigned(), CPU::get_low(self.sp)));
        self.set_flags_on_cond(FLAG_C, CPU::overflow_bit7_u16(self.sp, e8 as u8 as u16));
        self.clear_flags(FLAG_N | FLAG_Z);
        self.sp = sum;
    }

    fn dec_r16(&mut self, r16: u8) {
        let value = self.get_r16(r16).wrapping_sub(1u16);
        self.set_r16(r16, value);
    }

    fn inc_r16(&mut self, r16: u8) {
        let value = self.get_r16(r16).wrapping_add(1u16);
        self.set_r16(r16, value);
    }


    /****************
     * Load - 8 bit *
     ****************/

    fn ld_r8_r8(&mut self, r_save: u8, r_copy: u8) {
        /*  Storing a register into itself is a no-op; however, some Game Boy emulators 
         *  interpret LD B,B as a breakpoint, or LD D,D as a debug message (such as BGB). 
         *  (from: rgbds.gbdev.io) */
        if r_save == r_copy {
            println!("Warning! : Load R8,R8 => Stored register into itself.");
        }
        let r = self.get_r8(r_copy);
        self.set_r8(r_save, r);
    }

    fn ld_r8_n8(&mut self, r8: u8, n8: u8) {
        self.set_r8(r8, n8);
    }

    fn ld_hl_r8(&mut self, r8: u8) {
        let r = self.get_r8(r8);
        write(self.get_hl() as usize, r);
    }

    fn ld_hl_n8(&mut self, n8: u8) {
        write(self.get_hl() as usize, n8);
    }

    fn ld_r8_hl(&mut self, r8: u8) {
        let value: u8 = read(self.get_hl() as usize);
        self.set_r8(r8, value);
    }

    fn ld_a_hld(&mut self) {
        let hl: u16 = self.get_hl();
        self.acc = read(hl as usize);
        self.set_hl(hl.wrapping_sub(1u16));
    }

    fn ld_a_hli(&mut self) {
        let hl: u16 = self.get_hl();
        self.acc = read(hl as usize);
        self.set_hl(hl.wrapping_add(1u16));
    }

    fn ldh_a_a8(&mut self, a8: u8) {
        let addr = (a8 as u16) | 0xFF00;
        self.acc = read(addr as usize);
    }

    fn ldh_a8_a(&mut self, a8: u8) {
        let addr = (a8 as u16) | 0xFF00;
        write(addr as usize, self.acc);
    }

    fn ld_hli_a(&mut self) {
        let hl: u16 = self.get_hl();
        write(hl as usize, self.acc);
        self.set_hl(hl.wrapping_add(1u16));
    }

    fn ld_hld_a(&mut self) {
        let hl: u16 = self.get_hl();
        write(hl as usize, self.acc);
        self.set_hl(hl.wrapping_sub(1u16));
    }


    /*****************
     * Load - 16 bit *
     *****************/

    fn ld_r16_n16(&mut self, r16: u8, n16: u16) {
        self.set_r16(r16, n16);
    }

    fn ld_r16_a(&mut self, r16: u8) {
        write(self.get_r16(r16) as usize, self.acc);
    }

    fn ld_n16_a(&mut self, n16: u16) {
        write(n16 as usize, self.acc);
    }

    fn ldh_c_a(&mut self) {
        let a = self.acc;
        write((0xFF00 | self.c as u16) as usize, a);
    }

    fn ld_a16_sp(&mut self, a16: u16) {
        let high = CPU::get_high(self.sp);
        let low = CPU::get_low(self.sp);
        write(a16 as usize, low);
        write(a16.wrapping_add(1) as usize, high);
    }

    fn ld_a_r16(&mut self, r16: u8) {
        self.acc = read(self.get_r16(r16) as usize);
    }

    fn ld_a_n16(&mut self, n16: u16) {
        self.acc = read(n16 as usize);
    }

    fn ldh_a_c(&mut self) {
        let addr: u16 = 0xFF00;
        self.acc = read((addr.wrapping_add(self.c as u16)) as usize);
    }

    fn ld_hl_sp_e8(&mut self, e8:i8) {
        let offset:u8 = e8.cast_unsigned();
        let result = self.sp.wrapping_add(offset as u16);
        self.set_flags_on_cond(FLAG_H, CPU::overflow_bit3_u8(CPU::get_low(self.sp), offset));
        self.set_flags_on_cond(FLAG_C, CPU::overflow_bit7_u16(self.sp, offset as u16));
        self.clear_flags(FLAG_N | FLAG_Z);
        self.set_hl(result);
    }

    fn ld_sp_hl(&mut self) {
        self.sp = self.get_hl();
    }

    /* 
     *  Load 2 bytes from [SP] to 2 registers AF;
     */
    fn pop_af(&mut self) {
        /* Zero F */
        self.f &= FLAG_MASK;
        /* Set F */
        let low_byte: u8 = read(self.sp as usize);
        self.set_flags(low_byte & 0xF0);
        self.sp = self.sp.wrapping_add(1u16);
        /* Set A */
        let high_byte: u8 = read(self.sp as usize);
        self.sp = self.sp.wrapping_add(1u16);
        self.acc = high_byte;
    }

    /* 
     *  Load 2 bytes from [SP] to 2 registers paired as [hbyte, lbyte] 
     *  in one of the following ways: [B,C] [D, E] [L, H];
     */
    fn pop_r16(&mut self, r16: u8) {
        let low_byte: u8 = read(self.sp as usize);
        self.sp = self.sp.wrapping_add(1u16);
        let high_byte: u8 = read(self.sp as usize);
        self.sp = self.sp.wrapping_add(1u16);

        self.set_r16_stk(r16, (high_byte as u16) << 8 | low_byte as u16);
    }

    fn push_af(&mut self) {
        self.sp = self.sp.wrapping_sub(1u16);
        write(self.sp as usize, self.acc);
        self.sp = self.sp.wrapping_sub(1u16);
        write(self.sp as usize, self.f);
    }

    fn push_r16(&mut self, r16: u8) {
        let value: u16 = self.get_r16_stk(r16);
        self.sp = self.sp.wrapping_sub(1u16);
        write(self.sp as usize, CPU::get_high(value));
        self.sp = self.sp.wrapping_sub(1u16);
        write(self.sp as usize, CPU::get_low(value));
    }


    /**********************************************
     *                                            *
     *              HELPER FUNCTIONS              *
     *                                            *
     **********************************************/


    #[inline]
    fn get_high(value: u16) -> u8 {
        return ((value & 0xFF00) >> 8) as u8;
    }

    #[inline]
    fn get_low(value: u16) -> u8 {
        return (value & 0x00FF) as u8;
    }

    #[inline]
    fn overflow_bit3_u8(a: u8, b: u8) -> bool {
        (a & 0x0F) + (b & 0x0F) > 0x0F
    }

    #[inline]
    fn overflow_bit7_u16(a: u16, b: u16) -> bool {
        return (a & 0x00FF) + (b & 0x00FF) > 0x00FF;
    }

    #[inline]
    fn overflow_bit11_u16(a: u16, b: u16) -> bool {
        return (a & 0x0FFF) + (b & 0x0FFF) > 0x0FFF;
    }

    #[inline]
    fn set_flags(&mut self, flags: u8) {
        debug_assert!(flags & !FLAG_MASK == 0, "Invalid bits used in flags: {flags:#04x}");
        self.f |= flags & 0xF0;
    }

    #[inline]
    fn set_flags_on_cond(&mut self, flags:u8, cond: bool) {
        if cond {
            self.set_flags(flags);
        } else {
            self.clear_flags(flags);
        }
    }

    #[inline]
    fn clear_flags(&mut self, flags: u8) {
        debug_assert!(flags & !FLAG_MASK == 0, "Invalid bits used in flags: {flags:#04x}");
        self.f &= !flags;
    }

    #[inline]
    fn get_flag(&mut self, flag: u8) -> u8 {
        debug_assert!(flag & !FLAG_MASK == 0, "Invalid bits used in flags: {flag:#04x}");
        if self.f & flag != 0 {
            return 1u8;
        }
        return 0u8;
    }

    #[inline]
    fn set_r8(&mut self, r8: u8, byte: u8) {
        let r: R8 = R8::try_from(r8).expect("Register r8 not valid.");
        debug_assert!(r != R8::HLMEM, "Use function set_hl_mem() in this case.");
        match r {
            R8::B => {self.b = byte;}
            R8::C => {self.c = byte;}
            R8::D => {self.d = byte;}
            R8::E => {self.e = byte;}
            R8::H => {self.h = byte;}
            R8::L => {self.l = byte;}
            R8::A => {self.acc = byte;}
            _ => {}
        }
    }

    #[inline]
    fn get_r8(&mut self, r8: u8) -> u8 {
        let r = R8::try_from(r8).expect("Register r8 not valid.");
        debug_assert!(r != R8::HLMEM, "Use function get_hl_mem() in this case.");
        match r {
            R8::B => {return self.b;}
            R8::C => {return self.c;}
            R8::D => {return self.d;}
            R8::E => {return self.e;}
            R8::L => {return self.l;}
            R8::H => {return self.h;}
            R8::A => {return self.acc;}
            _ => {return 0;}
        }
    }

    #[inline]
    fn set_r16(&mut self, r16: u8, value:u16) {
        let r = R16::try_from(r16).expect("Register code not valid.");
        match r {
            R16::BC => {self.set_bc(value);}
            R16::DE => {self.set_de(value);}
            R16::HL => {self.set_hl(value);}
            R16::SP => {self.sp = value;}
        }
    }

    #[inline]
    fn get_r16(&mut self, r16: u8) -> u16 {
        let r = R16::try_from(r16).expect("Register code not valid.");
        match r {
            R16::BC => {return self.get_bc();}
            R16::DE => {return self.get_de();}
            R16::HL => {return self.get_hl();}
            R16::SP => {return self.sp;}
        }
    }

    #[inline]
    fn set_r16_stk(&mut self, r16: u8, value:u16) {
        let r = R16Stk::try_from(r16).expect("Register code not valid.");
        match r {
            R16Stk::BC => {self.set_bc(value);}
            R16Stk::DE => {self.set_de(value);}
            R16Stk::HL => {self.set_hl(value);}
            R16Stk::AF => {self.set_af(value);}
        }
    }

    #[inline]
    fn get_r16_stk(&mut self, r16: u8) -> u16 {
        let r = R16Stk::try_from(r16).expect("Register code not valid.");
        match r {
            R16Stk::BC => {self.get_bc()}
            R16Stk::DE => {self.get_de()}
            R16Stk::HL => {self.get_hl()}
            R16Stk::AF => {self.get_af()}
        }
    }

    #[inline]
    fn get_bc(&mut self) -> u16 {
        return ((self.b as u16) << 8) | (self.c as u16);
    }

    #[inline]
    fn set_bc(&mut self, value: u16) {
        self.b = CPU::get_high(value);
        self.c = CPU::get_low(value);
    }

    #[inline]
    fn get_de(&mut self) -> u16 {
        return ((self.d as u16) << 8) | (self.e as u16);
    }

    #[inline]
    fn set_de(&mut self, value: u16) {
        self.d = CPU::get_high(value);
        self.e = CPU::get_low(value);
    }

    #[inline]
    fn get_hl(&mut self) -> u16 {
        return ((self.h as u16) << 8) | (self.l as u16);
    }

    #[inline]
    fn set_hl(&mut self, value: u16) {
        self.h = CPU::get_high(value);
        self.l = CPU::get_low(value);
    }

    #[inline]
    fn set_af(&mut self, value: u16) {
        self.acc = CPU::get_high(value);
        self.f = CPU::get_low(value) & 0xF0;
    }

    #[inline]
    fn get_af(&mut self) -> u16 {
        CPU::join_bytes(self.acc, self.f)
    }

    #[inline]
    fn pc_inc(&mut self) {
        self.pc = self.pc.wrapping_add(1);
    }

    #[inline]
    fn join_bytes(high: u8, low: u8) -> u16 {
        ((high as u16) << 8) | (low as u16)
    }

    #[inline] // For instructions that read n16 and a16 from ROM
    fn get_two_bytes(&mut self) -> u16 {
        let high: u8  = get_next_instruction_byte(self.pc as usize);
        self.pc_inc();
        let  low: u8  = get_next_instruction_byte(self.pc as usize);
        self.pc_inc();
        CPU::join_bytes(high, low)
    }

    #[inline]
    fn get_one_byte(&mut self) -> u8 {
        let byte: u8 = get_next_instruction_byte(self.pc as usize);
        self.pc_inc();
        return byte;
    }
}